use super::*;

/// What a disk that's full after a few bytes does.
fn full(file: &mut File) -> io::Result<()> {
    file.write_all(b"ne")?;
    Err(io::ErrorKind::StorageFull.into())
}

/// What `dir` has, by name.
fn names(dir: &Path) -> Vec<String> {
    let items = fs::read_dir(dir).unwrap().map(|item| item.unwrap());
    let mut names: Vec<String> = items
        .map(|item| item.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn test_write() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("notes.txt");
    // a new file, then over it, longer and shorter
    for text in ["new", "something longer", "", "short"] {
        write(&file, text.as_bytes()).unwrap();
        assert_eq!(text, fs::read_to_string(&file).unwrap());
    }
    assert_eq!(vec!["notes.txt"], names(temp.path()));
    // as long a name as one may be
    let long = temp.path().join("n".repeat(255));
    write(&long, b"old").unwrap();
    write(&long, b"new").unwrap();
    assert_eq!("new", fs::read_to_string(&long).unwrap());
    // a dir can't be
    assert!(write(temp.path(), b"new").is_err());
}

/// A write that fails leaves the file as it was, and nothing else.
#[test]
fn test_write_fails() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("notes.txt");
    fs::write(&file, "saved before").unwrap();
    type Write = fn(&Path, fn(&mut File) -> io::Result<()>) -> io::Result<()>;
    let ways: [Write; 2] = [write_with, in_place];
    for write in ways {
        let error = write(&file, full).unwrap_err();
        assert_eq!(io::ErrorKind::StorageFull, error.kind());
        assert_eq!("saved before", fs::read_to_string(&file).unwrap());
        // one that wasn't there isn't after
        assert!(write(&temp.path().join("new.txt"), full).is_err());
        assert_eq!(vec!["notes.txt"], names(temp.path()));
    }
}

/// What's saved is the same file to anything else: a link stays one, a hard
/// link has the new text, and its permissions stay.
#[cfg(unix)]
#[test]
fn test_write_keeps_the_file() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    let temp = tempfile::tempdir().unwrap();
    let path = |name: &str| temp.path().join(name);
    let read = |name: &str| fs::read_to_string(path(name)).unwrap();
    fs::create_dir(path("dir")).unwrap();
    fs::write(path("dir/script"), "old").unwrap();
    fs::set_permissions(path("dir/script"), fs::Permissions::from_mode(0o750)).unwrap();
    symlink("dir/script", path("link")).unwrap();

    write(&path("link"), b"new").unwrap();
    assert!(path("link").symlink_metadata().unwrap().is_symlink());
    assert_eq!("new", read("dir/script"));
    let meta = fs::metadata(path("dir/script")).unwrap();
    assert_eq!(0o750, meta.mode() & 0o777);
    assert_eq!(vec!["script"], names(&path("dir")));

    // a link to nothing makes what it links to, as `fs::write` does
    symlink("made", path("dangling")).unwrap();
    write(&path("dangling"), b"new").unwrap();
    assert_eq!("new", read("made"));

    fs::hard_link(path("made"), path("same")).unwrap();
    write(&path("made"), b"newer").unwrap();
    assert_eq!("newer", read("same"));
    assert!(write_with(&path("made"), full).is_err());
    assert_eq!("newer", read("same"));
}

/// A file that can't be written stays so, though its dir could take a new
/// one in its place; and one that can be is, though its dir takes none.
#[cfg(unix)]
#[test]
fn test_write_without_permission() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("notes.txt");
    let set_mode =
        |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    fs::write(&file, "old").unwrap();

    set_mode(&file, 0o444);
    let error = write(&file, b"new").unwrap_err();
    assert_eq!(io::ErrorKind::PermissionDenied, error.kind());
    assert_eq!("old", fs::read_to_string(&file).unwrap());

    set_mode(&file, 0o644);
    set_mode(temp.path(), 0o555);
    let written = write(&file, b"new");
    let failed = write_with(&file, full);
    set_mode(temp.path(), 0o755);
    written.unwrap();
    assert!(failed.is_err());
    assert_eq!("new", fs::read_to_string(&file).unwrap());
    assert_eq!(vec!["notes.txt"], names(temp.path()));
}

/// What macOS keeps with a file stays: its tags (an extended attribute),
/// its creation date, and its group, where a new file's is its dir's.
#[cfg(target_os = "macos")]
#[test]
fn test_write_keeps_what_macos_does() {
    use std::os::unix::fs::{MetadataExt, chown};
    use std::process::Command;
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("notes.txt");
    fs::write(&file, "old").unwrap();
    let xattr = |args: &[&str]| {
        let mut xattr = Command::new("/usr/bin/xattr");
        let ran = xattr.args(args).arg(&file).output().unwrap();
        String::from_utf8(ran.stdout).unwrap()
    };
    // `everyone`, which anyone is in
    chown(&file, None, Some(12)).unwrap();
    xattr(&["-w", "user.tag", "red"]);
    let before = fs::metadata(&file).unwrap();

    write(&file, b"new").unwrap();
    let after = fs::metadata(&file).unwrap();
    assert_eq!("new", fs::read_to_string(&file).unwrap());
    // it's another file, or this tests nothing
    assert_ne!(before.ino(), after.ino());
    assert_eq!("red", xattr(&["-p", "user.tag"]).trim());
    assert_eq!(before.created().unwrap(), after.created().unwrap());
    assert_eq!((before.uid(), 12), (after.uid(), after.gid()));
}

/// What a Koil that was killed while it saved left is taken away by the next
/// save there, but only what can't be a save that's still going on.
#[cfg(target_os = "macos")]
#[test]
fn test_leftovers() {
    let (day, now) = (24 * 60 * 60, 5);
    let none = |_: i32| false;
    assert!(is_leftover(".koil-123-456789", day, none));
    assert!(!is_leftover(".koil-123-456789", now, none));
    assert!(!is_leftover(".koil-123-456789", day, |pid| pid == 123));
    for other in [
        ".koil-notes",
        ".koil-1-",
        ".koil--1",
        ".koil-1-2.txt",
        "x.koil-1-2",
    ] {
        assert!(!is_leftover(other, day, none), "{other}");
    }

    // One that was just made stays, as another computer's can.
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("notes.txt");
    fs::write(temp.path().join(".koil-999999999-1"), "half").unwrap();
    write(&file, b"old").unwrap();
    write(&file, b"new").unwrap();
    assert_eq!(vec![".koil-999999999-1", "notes.txt"], names(temp.path()));
}

/// Writing to a pipe would wait for a reader for good.
#[cfg(unix)]
#[test]
fn test_pipe() {
    let temp = tempfile::tempdir().unwrap();
    let pipe = temp.path().join("pipe");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    let error = write(&pipe, b"new").unwrap_err();
    assert_eq!("it's a pipe, not a file", error.to_string());
}
