use std::fs;

use koil_core::Settings;

use super::*;

/// What the pane shows of the file `name` in a temp dir, with `bytes`.
fn of_file(name: &str, bytes: &[u8]) -> Preview {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    fs::write(&path, bytes).unwrap();
    read(&path, &Settings::default())
}

/// A folder's lines without their icons.
fn names(preview: &Preview) -> Vec<&str> {
    let lines = preview.text.lines();
    lines.map(|line| line.split_once("  ").unwrap().1).collect()
}

#[test]
fn text() {
    let preview = of_file("main.rs", b"fn main() {\r\n\tprintln!(\"hi\");\r\n}\r\n");
    assert_eq!(preview.kind, Kind::Text);
    assert_eq!(preview.text, "fn main() {\n\tprintln!(\"hi\");\n}");
    assert!(!preview.picture);
    // Empty is text too, of nothing.
    let empty = of_file("empty.txt", b"");
    assert_eq!((empty.kind, empty.text.as_str()), (Kind::Text, ""));
    // After a BOM, as Koil opens one.
    assert_eq!(of_file("bom.txt", b"\xef\xbb\xbfhi").text, "hi");
    let utf16 = [
        &[0xff, 0xfe][..],
        &"hé\n🙂"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    ]
    .concat();
    assert_eq!(of_file("ps.txt", &utf16).text, "hé\n🙂");
}

#[test]
fn not_text() {
    // A NUL, which no text has, as a PNG's header.
    let png = of_file("a.png", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR");
    assert_eq!((png.kind, png.text.as_str()), (Kind::Picture, ""));
    // Not UTF-8, nor cut short.
    assert_eq!(
        of_file("latin1.txt", b"caf\xe9 au lait").kind,
        Kind::Picture
    );
    // UTF-16 with a NUL in it.
    assert_eq!(
        of_file("a.bin", &[0xff, 0xfe, 0, 0, b'a', 0]).kind,
        Kind::Picture
    );
}

#[test]
fn text_shown_by_its_picture() {
    let svg = of_file("logo.SVG", b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>");
    assert_eq!(svg.kind, Kind::Text);
    assert!(svg.picture);
    assert!(svg.text.starts_with("<svg"));
}

#[test]
fn long_text() {
    // As many lines as a pane has room for, each as long.
    let many: String = (0..1000).map(|i| format!("{i}\n")).collect();
    let preview = of_file("many.txt", many.as_bytes());
    assert_eq!(preview.text.lines().count(), LINES);
    assert_eq!(preview.text.lines().last(), Some("299"));
    let wide = "é".repeat(COLUMNS + 10);
    assert_eq!(
        of_file("wide.txt", wide.as_bytes()).text.chars().count(),
        COLUMNS
    );
    // Read only so far, which can end halfway through a character: still
    // text, without it.
    let mut cut = "a".repeat(TEXT_BYTES as usize - 1).into_bytes();
    cut.extend_from_slice("é and more".as_bytes());
    let preview = of_file("cut.txt", &cut);
    assert_eq!(preview.kind, Kind::Text);
    assert_eq!(preview.text, "a".repeat(COLUMNS));
    // So can UTF-16, halfway through a pair.
    let mut units = vec![u16::from(b'a'); TEXT_BYTES as usize / 2 - 2];
    units.extend("🙂🙂".encode_utf16());
    let bytes: Vec<u8> = [0xfeff]
        .into_iter()
        .chain(units)
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(of_file("cut16.txt", &bytes).kind, Kind::Text);
}

#[test]
fn folder() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("b.txt"), "").unwrap();
    fs::write(dir.path().join(".hidden"), "").unwrap();
    fs::create_dir(dir.path().join("a")).unwrap();
    fs::create_dir(dir.path().join("c")).unwrap();
    let preview = read(dir.path(), &Settings::default());
    assert_eq!(preview.kind, Kind::Folder);
    // As its listing: dirs first, by name, hidden entries hidden.
    assert_eq!(names(&preview), ["a/", "c/", "b.txt"]);
    assert_eq!(preview.count, 3);
    // Each icon has its colors, in a dark and a light theme.
    for line in preview.text.lines() {
        let icon = line.split_once("  ").unwrap().0;
        assert!(preview.colors.contains_key(icon), "{icon}");
    }
    // With the listing's settings.
    let settings = Settings {
        show_hidden: true,
        ..Settings::default()
    };
    assert_eq!(
        names(&read(dir.path(), &settings)),
        ["a/", "c/", ".hidden", "b.txt"]
    );
    // Empty.
    let empty = read(&dir.path().join("a"), &Settings::default());
    assert_eq!(
        (empty.kind, empty.count, empty.text.as_str()),
        (Kind::Folder, 0, "")
    );
}

#[test]
fn big_folder() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..LINES + 5 {
        fs::write(dir.path().join(format!("{i:04}")), "").unwrap();
    }
    let preview = read(dir.path(), &Settings::default());
    // The lines a pane has room for, but all of them counted.
    assert_eq!(preview.text.lines().count(), LINES);
    assert_eq!(preview.count, LINES + 5);
}

#[test]
fn nothing() {
    let dir = tempfile::tempdir().unwrap();
    let gone = read(&dir.path().join("gone"), &Settings::default());
    assert_eq!(gone.kind, Kind::None);
    assert!(
        gone.message.starts_with("Can't read it: "),
        "{}",
        gone.message
    );
}

// A pipe isn't read, which would wait for a writer forever.
#[cfg(unix)]
#[test]
fn pipe() {
    let dir = tempfile::tempdir().unwrap();
    let pipe = dir.path().join("pipe");
    let made = std::process::Command::new("mkfifo")
        .arg(&pipe)
        .status()
        .unwrap();
    assert!(made.success());
    assert_eq!(read(&pipe, &Settings::default()), Preview::default());
}
