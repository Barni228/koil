use std::fs;

use koil_core::Settings;

use super::*;

/// What the pane shows of `path`, which the system knows nothing of.
fn read(path: &Path, settings: &Settings) -> Preview {
    read_with(path, settings, |_| Properties::default())
}

/// What the pane shows of `path`, of which the system knows `properties`.
fn read_with(
    path: &Path,
    settings: &Settings,
    properties: impl FnOnce(&Path) -> Properties,
) -> Preview {
    super::read(path, settings, properties, |_| false, &Arc::default())
}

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

/// A file that may have no picture has its details, which need no reading
/// for one shown otherwise.
#[test]
fn file_details() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("setup.EXE");
    fs::write(&path, [b"MZ\0".as_slice(), &[0; 1197]].concat()).unwrap();
    let known = |_: &Path| Properties {
        kind: "Application".into(),
        description: " Setup\nof it ".into(),
        version: "1.2".into(),
        ..Properties::default()
    };
    let preview = read_with(&path, &Settings::default(), known);
    assert_eq!(
        (preview.kind, preview.name.as_str()),
        (Kind::Picture, "setup.EXE")
    );
    let (modified, rest) = preview.details.split_last().unwrap();
    let row = |label, value: &str| (label, value.to_string());
    assert_eq!(
        rest,
        [
            row("Type", "Application"),
            // On one line, what isn't known left out.
            row("Description", "Setup\u{fffd}of it"),
            row("Version", "1.2"),
            row("Size", "1.2 KB"),
        ]
    );
    assert_eq!(modified.0, "Modified");
    assert!(modified.1.ends_with(" (just now)"), "{}", modified.1);
    // Its icon in the listing, with its colors.
    assert!(preview.colors.contains_key(&preview.icon));
    // Without the system, the type is the extension's.
    let unknown = read(&path, &Settings::default());
    assert_eq!(unknown.details[0], row("Type", "EXE file"));
    assert_eq!(of_file("noext", b"\0").details[0], row("Type", "File"));
    // Text isn't asked about.
    let text = dir.path().join("a.txt");
    fs::write(&text, "hi").unwrap();
    let read = read_with(&text, &Settings::default(), |_| panic!("asked"));
    assert!(read.details.is_empty());
}

/// A sound has its details whether or not it has a picture.
#[test]
fn sound() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mp3");
    fs::write(&path, b"ID3\0").unwrap();
    let known = |cover| {
        read_with(&path, &Settings::default(), move |_| Properties {
            sound: true,
            cover,
            // Not taken for an app's size, which is counted.
            title: COUNTING.into(),
            ..Properties::default()
        })
    };
    let (plain, covered) = (known(false), known(true));
    assert_eq!(
        (plain.kind, plain.detailed, plain.cover),
        (Kind::Picture, true, false)
    );
    assert!(covered.detailed && covered.cover);
    assert_eq!(given(plain, &path).len(), 1);
    // Any other file only if it has none.
    assert!(!of_file("a.bin", b"\0").detailed);
}

/// What `with_size` gives for the `preview` of `path`: each time, its size.
fn given(preview: Preview, path: &Path) -> Vec<Option<String>> {
    let mut given = Vec::new();
    with_size(
        preview,
        path,
        &Sizes::default(),
        || false,
        |preview| {
            let size = preview.details.iter().find(|(label, _)| *label == "Size");
            given.push(size.map(|(_, size)| size.clone()));
        },
    );
    given
}

/// An app, a folder on macOS, has its details, with its size counted.
#[test]
fn app() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Some.app");
    fs::create_dir_all(path.join("Contents/MacOS")).unwrap();
    fs::write(path.join("Contents/Info.plist"), [b'x'; 200]).unwrap();
    fs::write(path.join("Contents/MacOS/Some"), [b'x'; 1000]).unwrap();
    let known = |_: &Path| Properties {
        kind: "Application".into(),
        version: "1.2".into(),
        copyright: "© Some".into(),
        app: true,
        ..Properties::default()
    };
    let read_app = |path: &Path| read_with(path, &Settings::default(), known);
    let preview = read_app(&path);
    assert_eq!(
        (preview.kind, preview.name.as_str(), preview.detailed),
        (Kind::Picture, "Some.app", true)
    );
    let row = |label, value: &str| (label, value.to_string());
    assert_eq!(
        preview.details[..4],
        [
            row("Type", "Application"),
            row("Version", "1.2"),
            row("Copyright", "© Some"),
            row("Size", COUNTING),
        ]
    );
    // Counted in all of it, as K does, last if it took a while.
    assert_eq!(
        given(preview, &path).pop().unwrap().as_deref(),
        Some("1.2 KB")
    );
    // A link to one is one, with its size, not the link's.
    #[cfg(unix)]
    {
        let link = dir.path().join("Link.app");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        let size = given(read_app(&link), &link).pop().unwrap();
        assert_eq!(size.as_deref(), Some("1.2 KB"));
    }
    // Only called one, and any other folder, which the system isn't asked
    // about: its entries.
    let folder = read(&path, &Settings::default());
    assert_eq!(
        (folder.kind, names(&folder)),
        (Kind::Folder, vec!["Contents/"])
    );
    let contents = read_with(&path.join("Contents"), &Settings::default(), |_| {
        panic!("asked")
    });
    assert_eq!(contents.kind, Kind::Folder);
}

/// What isn't downloaded isn't read, nor asked about, whatever it is, but
/// has what the disk has of it. No test can make one, so it's taken for one.
#[test]
fn online() {
    let dir = tempfile::tempdir().unwrap();
    let read = |name: &str| {
        let asked = |_: &Path| panic!("asked");
        super::read(
            &dir.path().join(name),
            &Settings::default(),
            asked,
            |_| true,
            &Arc::default(),
        )
    };
    let row = |label, value: &str| (label, value.to_string());
    let bytes = vec![b'x'; 1200];
    for (name, kind) in [
        ("notes.txt", "TXT file"),
        ("song.mp3", "MP3 file"),
        ("a.zip", "ZIP file"),
        ("noext", "File"),
    ] {
        fs::write(dir.path().join(name), &bytes).unwrap();
        let preview = read(name);
        assert_eq!((preview.kind, preview.name.as_str()), (Kind::Picture, name));
        assert!(preview.online && preview.detailed && !preview.cover && !preview.picture);
        assert_eq!(preview.text, "");
        assert!(preview.colors.contains_key(&preview.icon));
        let [kind_row, size, modified, status] = preview.details.as_slice() else {
            panic!("{:?}", preview.details);
        };
        assert_eq!(
            (kind_row, size),
            (&row("Type", kind), &row("Size", "1.2 KB"))
        );
        assert_eq!(
            (modified.0, status),
            ("Modified", &row("Status", "Not downloaded"))
        );
        // With nothing to count.
        assert_eq!(
            given(preview, &dir.path().join(name)),
            [Some("1.2 KB".into())]
        );
    }
    // Nor are a folder's entries listed, or counted, or an app's.
    for name in ["photos", "Some.app"] {
        fs::create_dir(dir.path().join(name)).unwrap();
        fs::write(dir.path().join(name).join("a"), &bytes).unwrap();
        let preview = read(name);
        assert_eq!((preview.kind, preview.text.as_str()), (Kind::Picture, ""));
        let labels: Vec<&str> = preview.details.iter().map(|&(label, _)| label).collect();
        assert_eq!(labels, ["Type", "Modified", "Status"]);
        assert_eq!(preview.details[0], row("Type", "Folder"));
        assert_eq!(given(preview, &dir.path().join(name)), [None]);
    }
}

/// What git ignores is left out of a folder, unless what says so isn't
/// downloaded: then it's shown, rather than that read.
#[test]
fn ignores_not_downloaded() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("sub");
    for made in [".git/info", "sub"] {
        fs::create_dir_all(dir.path().join(made)).unwrap();
    }
    fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    // Told apart by their sizes below.
    fs::write(dir.path().join(".gitignore"), "a.txt\n# 1\n").unwrap();
    fs::write(dir.path().join(".git/info/exclude"), "b.txt\n# 234\n").unwrap();
    for name in ["a.txt", "b.txt", "c.txt"] {
        fs::write(sub.join(name), "").unwrap();
    }
    let shown = |gitignore: bool, online: u64| {
        let settings = Settings {
            respect_gitignore: gitignore,
            ..Settings::default()
        };
        let online = |meta: &Metadata| meta.is_file() && meta.len() == online;
        let known = |_: &Path| Properties::default();
        let preview = super::read(&sub, &settings, known, online, &Arc::default());
        names(&preview).join(" ")
    };
    let all = "a.txt b.txt c.txt";
    assert_eq!(shown(true, 0), "c.txt");
    assert_eq!(shown(true, "a.txt\n# 1\n".len() as u64), all);
    assert_eq!(shown(true, "b.txt\n# 234\n".len() as u64), all);
    assert_eq!(shown(false, 0), all);
}

/// Once nobody waits for it, it reads no more.
#[test]
fn stopped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.bin");
    fs::write(&path, b"\0").unwrap();
    for path in [path.as_path(), dir.path(), &dir.path().join("gone")] {
        let stop = Arc::new(AtomicBool::new(true));
        let asked = |_: &Path| panic!("asked");
        let preview = super::read(path, &Settings::default(), asked, |_| panic!("read"), &stop);
        assert_eq!(preview, Preview::default());
    }
    // While it's read: after its metadata, and a folder's entries.
    let stop = Arc::new(AtomicBool::new(false));
    let stop_now = |_: &Metadata| {
        stop.store(true, Ordering::Relaxed);
        false
    };
    let asked = |_: &Path| panic!("asked");
    let preview = super::read(&path, &Settings::default(), asked, stop_now, &stop);
    assert_eq!(preview, Preview::default());
    let folder = super::folder(dir.path(), &Settings::default(), |_| false, &stop);
    assert_eq!((folder.kind, folder.count), (Kind::None, 0));
}

/// What macOS says of an app and a sound (see fileProperties in native.h).
#[cfg(target_os = "macos")]
#[test]
fn known_by_macos() {
    use cxx_qt_lib::QString;
    let properties = |path: &Path| -> Properties {
        let json = crate::ffi::file_properties(&QString::from(&*path.to_string_lossy()));
        serde_json::from_str(&json.to_string()).unwrap()
    };
    // Also a link, as Safari's is.
    let safari = properties(Path::new("/Applications/Safari.app"));
    assert!(safari.app && !safari.sound);
    assert!(!safari.version.is_empty());
    let dir = tempfile::tempdir().unwrap();
    let fake = dir.path().join("x.app");
    fs::create_dir(&fake).unwrap();
    assert!(!properties(&fake).app);
    // A second of silence: 8000 samples, 8 bits each.
    let wav = dir.path().join("a.wav");
    let mut bytes = b"RIFF\x64\x1f\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    bytes.extend(b"\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x40\x1f\0\0");
    bytes.extend([128; 8000]);
    fs::write(&wav, bytes).unwrap();
    let sound = properties(&wav);
    assert!(sound.sound && !sound.cover && !sound.app);
    assert_eq!((sound.duration, sound.bitrate), (1000.0, 64_000.0));
}

/// What Windows says of a sound (see fileProperties in native.h).
#[cfg(windows)]
#[test]
fn known_by_windows() {
    use cxx_qt_lib::QString;
    let dir = tempfile::tempdir().unwrap();
    // A second of silence: 8000 samples, 8 bits each.
    let wav = dir.path().join("a.wav");
    let mut bytes = b"RIFF\x64\x1f\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    bytes.extend(b"\x40\x1f\0\0\x40\x1f\0\0\x01\0\x08\0data\x40\x1f\0\0");
    bytes.extend([128; 8000]);
    fs::write(&wav, bytes).unwrap();
    let json = crate::ffi::file_properties(&QString::from(&*wav.to_string_lossy()));
    let sound: Properties = serde_json::from_str(&json.to_string()).unwrap();
    assert!(sound.sound && !sound.cover && !sound.app);
    assert_eq!((sound.duration, sound.bitrate), (1000.0, 64_000.0));
}

/// What macOS and Windows say is a sound, also one that can't be read.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn broken_sound() {
    use cxx_qt_lib::QString;
    let dir = tempfile::tempdir().unwrap();
    let properties = |name: &str| -> Properties {
        let path = dir.path().join(name);
        fs::write(&path, b"\0\x01nothing").unwrap();
        let json = crate::ffi::file_properties(&QString::from(&*path.to_string_lossy()));
        serde_json::from_str(&json.to_string()).unwrap()
    };
    let sound = properties("a.wav");
    assert!(sound.sound && !sound.cover);
    assert!(!properties("a.exe").sound);
}

#[test]
fn sound_details() {
    assert_eq!(length(0.0), "");
    assert_eq!(length(400.0), "0.4 s");
    assert_eq!(length(5800.0), "0:06");
    assert_eq!(length(285_360.0), "4:45");
    assert_eq!(length(3_723_000.0), "1:02:03");
    assert_eq!(kbps(0.0), "");
    assert_eq!(kbps(320_000.0), "320 kbps");
    assert_eq!(kbps(127_900.0), "128 kbps");
    // An MP3's with a cover, which isn't its sound's.
    assert_eq!(bits_a_second(128_000.0, 65_000.0, 5_000_000), 128_000.0);
    // Windows' of an Ogg, and of an Opus.
    assert_eq!(kbps(bits_a_second(705_600.0, 65_000.0, 113_188)), "14 kbps");
    assert_eq!(kbps(bits_a_second(0.0, 65_006.5, 673_089)), "83 kbps");
    assert_eq!(bits_a_second(0.0, 0.0, 1000), 0.0);
}

/// What the system gives, as native.cpp writes it.
#[test]
fn properties_read() {
    let json = r#"{"artist":"A; B","bitrate":320000,"duration":28536,"kind":"MP3 File"}"#;
    let known: Properties = serde_json::from_str(json).unwrap();
    assert_eq!(
        (
            known.kind.as_str(),
            known.artist.as_str(),
            known.title.as_str()
        ),
        ("MP3 File", "A; B", "")
    );
    assert_eq!((known.duration, known.bitrate), (28536.0, 320_000.0));
}

/// A zip with `files`, by name, each of 1000 bytes, or a dir.
fn zip_of(files: &[&str]) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for name in files {
        zip.start_file(*name, options).unwrap();
        if !name.ends_with('/') {
            zip.write_all(&[b'x'; 1000]).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn zip_contents() {
    // Its top, dirs first, as the listing has them: also those only in the
    // paths of files, once, and hidden ones.
    let zip = zip_of(&["b.txt", "src/main.rs", "src/a/b.rs", ".git/", ".hidden"]);
    let preview = of_file("a.ZIP", &zip);
    assert_eq!(preview.kind, Kind::Archive);
    assert_eq!(names(&preview), [".git/", "src/", ".hidden", "b.txt"]);
    assert_eq!(preview.count, 4);
    assert_eq!(preview.summary, "4 files, 4.0 KB unpacked");
    for line in preview.text.lines() {
        let icon = line.split_once("  ").unwrap().0;
        assert!(preview.colors.contains_key(icon), "{icon}");
    }
    // By its contents, whatever its name, but a document isn't one.
    assert_eq!(of_file("pack.mcpack", &zip).kind, Kind::Archive);
    assert_eq!(of_file("noext", &zip).kind, Kind::Archive);
    assert_eq!(of_file("report.docx", &zip).kind, Kind::Picture);
    // All in one dir: what's in that, without what macOS adds beside it.
    let one = of_file(
        "a.zip",
        &zip_of(&[
            "app/",
            "app/x/1",
            "app/x/2",
            "app/README",
            "__MACOSX/app/._README",
        ]),
    );
    assert_eq!(names(&one), ["x/", "README"]);
    assert_eq!(one.summary, "3 files, 3.0 KB unpacked, in app/");
    // The same names' start isn't a dir.
    let start = of_file("a.zip", &zip_of(&["app1/a", "app2/a"]));
    assert_eq!(names(&start), ["app1/", "app2/"]);
    assert_eq!(names(&of_file("a.zip", &zip_of(&["a/b/c.txt"]))), ["c.txt"]);
    // Only an empty dir.
    let empty_dir = of_file("a.zip", &zip_of(&["a/", "a/b/"]));
    assert_eq!(names(&empty_dir), ["b/"]);
    assert_eq!(empty_dir.summary, "0 files, 0 B unpacked, in a/");
    assert_eq!(names(&of_file("a.zip", &zip_of(&["a/"]))), ["a/"]);
}

#[test]
fn odd_zips() {
    let empty = of_file("a.zip", &zip_of(&[]));
    assert_eq!((empty.kind, empty.count), (Kind::Archive, 0));
    // Names that aren't a path in it, or would be two lines.
    let odd = of_file("a.zip", &zip_of(&["/abs", "./here", "..\\up", "a\nb"]));
    assert_eq!(names(&odd), ["../", "a\u{fffd}b", "abs", "here"]);
    // One that's cut short is a file like any other.
    let mut cut = zip_of(&["a.txt"]);
    cut.truncate(40);
    let cut = of_file("a.zip", &cut);
    assert_eq!(cut.kind, Kind::Picture);
    assert_eq!(cut.details[0].1, "ZIP file");
    // As many as a pane has room for, but all of them counted.
    let many: Vec<String> = (0..LINES + 5).map(|i| format!("{i:04}")).collect();
    let many = of_file(
        "a.zip",
        &zip_of(&many.iter().map(String::as_str).collect::<Vec<_>>()),
    );
    assert_eq!((many.text.lines().count(), many.count), (LINES, LINES + 5));
    assert!(many.summary.starts_with("305 files, "));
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
