use std::fs;
use std::io::Write;

use super::*;
use crate::stored::Encoding;

/// A zip with `files`: their names, a folder's with a `/` after it, and
/// what they have.
pub fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// What Koil shows at `at` in a zip with `files`.
fn view_of(files: &[(&str, &[u8])], at: &str) -> Result<(View, Stored), String> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    fs::write(&path, zip_of(files)).unwrap();
    view(&path, at, true)
}

#[test]
fn zips_told_apart() {
    let zip = zip_of(&[("a", b"")]);
    assert!(is_zip("a.zip", &zip));
    assert!(is_zip("a.mcpack", &zip));
    assert!(is_zip("noext", &zip));
    assert!(is_zip("a.zip", &zip_of(&[])));
    assert!(!is_zip("a.DOCX", &zip));
    assert!(!is_zip("a.zip", b"text"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.jar");
    assert!(!is_zip_file(&path));
    fs::write(&path, &zip).unwrap();
    assert!(is_zip_file(&path));
    assert!(!is_zip_file(dir.path()));
}

#[test]
fn folders() {
    let files: &[(&str, &[u8])] = &[
        ("b.txt", b"hi"),
        ("src/main.rs", b""),
        ("src/a/b.rs", b""),
        (".hidden", b""),
        ("empty/", b""),
        ("__MACOSX/._b.txt", b""),
    ];
    // As a listing: dirs first, also one only in its files' paths, once.
    let (top, _) = view_of(files, "").unwrap();
    assert!(top.dir);
    assert_eq!(top.names, ["empty/", "src/", ".hidden", "b.txt"]);
    let lines: Vec<&str> = top.text.lines().collect();
    assert_eq!(lines.len(), 4);
    for (line, name) in lines.iter().zip(&top.names) {
        let (icon, shown) = line.split_once("  ").unwrap();
        assert_eq!(shown, name);
        assert!(top.colors.contains_key(icon));
    }
    // Each icon hides where its entry is, from where it is in the text.
    let units: Vec<u16> = top.text.encode_utf16().collect();
    for (hidden, name) in top.hidden.iter().zip(&top.names) {
        let icon: Vec<u16> = hidden.icon.encode_utf16().collect();
        assert!(units[hidden.at..].starts_with(&icon));
        assert!(hidden.text.starts_with("zip:"), "{}", hidden.text);
        assert!(hidden.text.ends_with(&format!("/a.zip/{name}")));
    }
    let (src, _) = view_of(files, "src/").unwrap();
    assert_eq!(
        (src.at.as_str(), src.names),
        ("src/", vec!["a/".into(), "main.rs".into()])
    );
    assert!(src.hidden[1].text.ends_with("/a.zip/src/main.rs"));
    let (empty, _) = view_of(files, "empty/").unwrap();
    assert_eq!((empty.text.as_str(), empty.names.len()), ("", 0));
    let gone = view_of(files, "gone/").unwrap_err();
    assert_eq!(gone, "Can't open `gone`: it isn't in the zip any more");
}

#[test]
fn files() {
    let files: &[(&str, &[u8])] = &[
        ("src/main.rs", b"fn main() {}\n"),
        ("bom.txt", b"\xef\xbb\xbfhi"),
        ("a.png", b"\x89PNG\r\n\x1a\n"),
        ("big.txt", &[b'x'; 200_000]),
    ];
    let (main, stored) = view_of(files, "src/main.rs").unwrap();
    assert_eq!((main.dir, main.text.as_str()), (false, "fn main() {}\n"));
    assert_eq!(
        (main.at.as_str(), stored.encoding),
        ("src/main.rs", Encoding::Utf8)
    );
    let (bom, stored) = view_of(files, "bom.txt").unwrap();
    assert_eq!(
        (bom.text.as_str(), stored.encoding),
        ("hi", Encoding::Utf8Bom)
    );
    assert_eq!(
        view_of(files, "a.png").unwrap_err(),
        "Can't open `a.png`: it isn't UTF-8 text"
    );
    // Small in the zip, but not unpacked.
    assert_eq!(
        view_of(files, "big.txt").unwrap_err(),
        "Can't open `big.txt`: it's 200 KB, and Koil reads up to 100 KB from a zip"
    );
}

/// A zip in a zip (a .mcaddon has .mcpacks) is a folder in it.
#[test]
fn zips_in_zips() {
    let deepest = zip_of(&[("c.txt", b"deep")]);
    let inner = zip_of(&[("scripts/a.js", b"let a"), ("more.zip", &deepest)]);
    let files: &[(&str, &[u8])] = &[
        ("packs/b.mcpack", &inner),
        ("broken.zip", b"PK\x03\x04 not one"),
        ("text.zip", b"hi"),
    ];
    let (pack, _) = view_of(files, "packs/b.mcpack").unwrap();
    assert!(pack.dir);
    assert_eq!(pack.at, "packs/b.mcpack/");
    assert_eq!(pack.names, ["scripts/", "more.zip"]);
    assert!(
        pack.hidden[0]
            .text
            .ends_with("/a.zip/packs/b.mcpack/scripts/")
    );
    let (script, _) = view_of(files, "packs/b.mcpack/scripts/a.js").unwrap();
    assert_eq!(script.text, "let a");
    let (deep, _) = view_of(files, "packs/b.mcpack/more.zip/c.txt").unwrap();
    assert_eq!(deep.text, "deep");
    assert!(
        view_of(files, "broken.zip")
            .unwrap_err()
            .starts_with("Can't open `broken.zip`: ")
    );
    // By what it has, not its name.
    assert_eq!(view_of(files, "text.zip").unwrap().0.text, "hi");
    // As deep as Koil goes: 8 in the one on disk.
    let deeper = |zips| (0..zips).fold(b"deep".to_vec(), |inner, _| zip_of(&[("a", &inner)]));
    let (at, into) = ("a/".repeat(8), |zip: &[u8], at: &str| {
        view_of(&[("a", zip)], at)
    });
    assert_eq!(
        into(&deeper(8), &(at.clone() + "a")).unwrap().0.text,
        "deep"
    );
    let why = "Can't open `a`: Koil goes no deeper than 8 zips in each other";
    assert_eq!(into(&deeper(9), &(at + "a")).unwrap_err(), why);
}

#[test]
fn not_a_zip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    fs::write(&path, "PK\x03\x04").unwrap();
    assert!(
        view(&path, "", true)
            .unwrap_err()
            .starts_with("Can't open `a.zip`: ")
    );
    fs::remove_file(&path).unwrap();
    assert!(
        view(&path, "", true)
            .unwrap_err()
            .starts_with("Can't open `a.zip`: ")
    );
}

#[test]
fn visible_names() {
    assert_eq!(visible("a\nb\u{202e}c é"), "a\u{fffd}b\u{fffd}c é");
    // The name itself is kept, to open it by.
    let (odd, _) = view_of(&[("a\nb.txt", b"hi")], "").unwrap();
    assert_eq!(odd.names, ["a\nb.txt"]);
    assert!(odd.text.ends_with("a\u{fffd}b.txt"));
    assert_eq!(
        view_of(&[("a\nb.txt", b"hi")], "a\nb.txt").unwrap().0.text,
        "hi"
    );
}

/// What a command in a zip is given: copies of what's on the lines it's on.
#[test]
fn unpacked() {
    let inner = zip_of(&[("scripts/a.js", b"let a"), ("b.txt", b"")]);
    let files: &[(&str, &[u8])] = &[
        ("src/main.rs", b"fn main"),
        ("src/deep/x.txt", b"x"),
        ("src/empty/", b""),
        ("srcs.txt", b"not in src"),
        ("pack.mcpack", &inner),
        ("../out.txt", b"out"),
        ("bad/../../out.txt", b"out"),
        ("big/1", &[b'x'; 60_000]),
        ("big/2", &[b'x'; 60_000]),
        // One file here.
        ("twice/a", b"1"),
        ("twice\\a", b"2"),
    ];
    let temp = tempfile::tempdir().unwrap();
    let zip = temp.path().join("a.zip");
    fs::write(&zip, zip_of(files)).unwrap();
    let before = fs::read(&zip).unwrap();
    let into = temp.path().join("into");
    let unpack = |places: &[&str]| {
        let places: Vec<String> = places.iter().map(|place| place.to_string()).collect();
        // Each command's is a dir of its own.
        let _ = fs::remove_dir_all(&into);
        unpack(&zip, &places, &into, &AtomicBool::new(false))
    };
    let read = |path: &str| fs::read_to_string(into.join(path)).unwrap();
    // A file, by its own name, and a folder, with all it has and no more.
    assert_eq!(unpack(&["src/main.rs"]), Ok(vec![into.join("src/main.rs")]));
    assert_eq!(read("src/main.rs"), "fn main");
    assert!(!into.join("src/deep").exists());
    let both = unpack(&["src/", "srcs.txt"]).unwrap();
    assert_eq!(both, [into.join("src"), into.join("srcs.txt")]);
    assert_eq!(read("src/deep/x.txt"), "x");
    assert!(into.join("src/empty").is_dir());
    // In a zip in it.
    let script = unpack(&["pack.mcpack/scripts/"]).unwrap();
    assert_eq!(script, [into.join("pack.mcpack/scripts")]);
    assert_eq!(read("pack.mcpack/scripts/a.js"), "let a");
    // Nothing goes out of the dir.
    let out = "no file here can have its name";
    assert!(unpack(&["../out.txt"]).unwrap_err().ends_with(out));
    assert!(unpack(&["../"]).unwrap_err().ends_with(out));
    assert!(unpack(&["bad/"]).unwrap_err().ends_with(out));
    assert!(!temp.path().join("out.txt").exists());
    // Too much together, and what isn't there.
    assert_eq!(
        unpack(&["big/"]).unwrap_err(),
        "Can't unpack `big`: Koil unpacks up to 100 KB for a command"
    );
    assert_eq!(
        unpack(&["gone"]).unwrap_err(),
        "Can't unpack `gone`: it isn't in the zip any more"
    );
    // Neither is lost without a word.
    assert_eq!(
        unpack(&["twice/"]).unwrap_err(),
        "Can't unpack `a`: its zip has another of that name"
    );
    assert_eq!(fs::read(&zip).unwrap(), before);
}

/// What's unpacked in turn opens the zip it's in once, and a zip in it once
/// for all that's in that, until the zip changes.
#[test]
fn opened_once() {
    let inner = zip_of(&[("b.txt", b"b"), ("deep/c.txt", b"c")]);
    let files: &[(&str, &[u8])] = &[
        ("a.txt", b"a"),
        ("in.zip", &inner),
        ("in.zip.txt", b"beside"),
        ("other.zip", &inner),
    ];
    let temp = tempfile::tempdir().unwrap();
    let (zip, second) = (temp.path().join("1.zip"), temp.path().join("2.zip"));
    fs::write(&zip, zip_of(files)).unwrap();
    fs::write(&second, zip_of(files)).unwrap();
    let mut zips = Zips::default();
    // Those open for `place`, and whether each was before: then it has a
    // size that none has as it's opened, which it's given here.
    let mut open = |path: &Path, place: &str| -> Vec<(String, bool)> {
        zips.resolve(path, place).map(|_| ()).unwrap();
        let archives = zips.0.as_mut().unwrap().archives.iter_mut();
        (archives.map(|(at, archive)| {
            let size = &mut archive.entries[0].size;
            (at.clone(), std::mem::replace(size, 12_345) == 12_345)
        }))
        .collect()
    };
    let expect = |open: Vec<(String, bool)>, expected: &[(&str, bool)]| {
        let open: Vec<(&str, bool)> = open.iter().map(|(at, was)| (at.as_str(), *was)).collect();
        assert_eq!(open, expected);
    };
    expect(open(&zip, "a.txt"), &[("", false)]);
    expect(open(&zip, "in.zip"), &[("", true)]);
    expect(
        open(&zip, "in.zip/b.txt"),
        &[("", true), ("in.zip/", false)],
    );
    expect(open(&zip, "in.zip/deep/"), &[("", true), ("in.zip/", true)]);
    // Not in it, though it's called nearly so.
    expect(open(&zip, "in.zip.txt"), &[("", true)]);
    expect(
        open(&zip, "other.zip/b.txt"),
        &[("", true), ("other.zip/", false)],
    );
    expect(open(&second, "a.txt"), &[("", false)]);
    // Changed, it's read again.
    fs::write(&second, zip_of(&[("a.txt", b"longer"), ("new", b"")])).unwrap();
    expect(open(&second, "new"), &[("", false)]);
    fs::remove_file(&second).unwrap();
    assert!(zips.resolve(&second, "new").is_err());
    // And as a command is given them, in any order.
    let into = temp.path().join("into");
    let places = [
        "in.zip/deep/",
        "a.txt",
        "in.zip/b.txt",
        "other.zip/b.txt",
        "in.zip.txt",
    ];
    let paths = unpack(
        &zip,
        &places.map(String::from),
        &into,
        &AtomicBool::new(false),
    );
    assert_eq!(paths.unwrap().len(), 5);
    for (path, text) in [
        ("in.zip/deep/c.txt", "c"),
        ("a.txt", "a"),
        ("in.zip/b.txt", "b"),
        ("other.zip/b.txt", "b"),
        ("in.zip.txt", "beside"),
    ] {
        assert_eq!(fs::read_to_string(into.join(path)).unwrap(), text, "{path}");
    }
}

/// One that's stopped, or can't be all unpacked, leaves nothing.
#[test]
fn unpacked_whole() {
    let temp = tempfile::tempdir().unwrap();
    let (zip, into) = (temp.path().join("a.zip"), temp.path().join("into"));
    fs::write(&zip, zip_of(&[("a", b"a"), ("../b", b"b")])).unwrap();
    let unpack = |places: &[&str], stop: bool| {
        let places: Vec<String> = places.iter().map(|place| place.to_string()).collect();
        unpack(&zip, &places, &into, &AtomicBool::new(stop))
    };
    assert_eq!(
        unpack(&["a"], true).unwrap_err(),
        "Can't unpack `a`: stopped"
    );
    assert!(!into.exists());
    assert!(unpack(&["a", "../b"], false).is_err());
    assert!(!into.exists());
    assert_eq!(unpack(&["a"], false), Ok(vec![into.join("a")]));
}

/// What's unpacked was modified when the zip says, in seconds or in the
/// local time.
#[test]
fn modified_when() {
    let temp = tempfile::tempdir().unwrap();
    let zip_path = temp.path().join("a.zip");
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let local = |month| zip::DateTime::from_date_and_time(2001, month, 3, 4, 5, 6).unwrap();
    for (name, month) in [("winter", 1), ("summer", 7)] {
        let options = options.last_modified_time(local(month));
        zip.start_file(name, options).unwrap();
    }
    let none = options.last_modified_time(zip::DateTime::default());
    zip.start_file("none", none).unwrap();
    let mut exact = zip::write::FullFileOptions::default().last_modified_time(local(1));
    let seconds = [&[1u8][..], &1_000_000_007u32.to_le_bytes()].concat();
    exact.add_extra_field(0x5455, &seconds[..], false).unwrap();
    zip.start_file("exact", exact).unwrap();
    fs::write(&zip_path, zip.finish().unwrap().into_inner()).unwrap();

    let into = temp.path().join("into");
    let places = ["winter", "summer", "none", "exact"].map(String::from);
    let stop = AtomicBool::new(false);
    let paths = unpack(&zip_path, &places, &into, &stop).unwrap();
    let times: Vec<SystemTime> = (paths.iter())
        .map(|path| fs::metadata(path).unwrap().modified().unwrap())
        .collect();
    let shown = |i: usize| {
        let time = listing::local_time(times[i]);
        time.strftime("%Y-%m-%d %H:%M:%S").to_string()
    };
    assert_eq!(shown(0), "2001-01-03 04:05:06");
    assert_eq!(shown(1), "2001-07-03 04:05:06");
    assert!(times[2].elapsed().unwrap() < Duration::from_secs(60));
    assert_eq!(times[3], UNIX_EPOCH + Duration::from_secs(1_000_000_007));
}

#[test]
fn paths_on_disk() {
    assert_eq!(
        path_of("a/b c.txt"),
        Some(PathBuf::from("a").join("b c.txt"))
    );
    assert_eq!(path_of("COMA.txt"), Some("COMA.txt".into()));
    for out in [
        "../a",
        "a/../../b",
        "/a",
        "a//b",
        ".",
        "a/./b",
        "a\0b",
        "",
        "/",
    ] {
        assert_eq!(path_of(out), None, "{out}");
    }
    for odd in [
        "C:a", "a:b", "a\\..\\b", "nul", "Com1.txt", "a.", "a ", "a?", "a\nb",
    ] {
        assert_eq!(path_of(odd).is_none(), cfg!(windows), "{odd}");
    }
    // as long as one may be, and longer
    assert!(path_of(&"n".repeat(255)).is_some());
    assert_eq!(path_of(&format!("a/{}", "n".repeat(256))), None);
}
