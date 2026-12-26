use std::fs::{self, File};
use std::time::Duration;

use super::*;

#[test]
fn test_is_leftover() {
    let (day, now) = (24 * 60 * 60, 5);
    let none = |_: u32| false;
    assert!(is_leftover(".koil-", ".koil-123-456789", day, none));
    assert!(!is_leftover(".koil-", ".koil-123-456789", now, none));
    assert!(!is_leftover(".koil-", ".koil-123-456789", day, |pid| pid == 123));
    for other in [
        ".koil-notes",
        ".koil-1-",
        ".koil--1",
        ".koil-1-2.txt",
        "x.koil-1-2",
    ] {
        assert!(!is_leftover(".koil-", other, day, none), "{other}");
    }
    assert!(runs(std::process::id()));
    assert!(!runs(999_999_999));
}

/// Only a dir of a Koil that doesn't run, and not one just made.
#[test]
fn test_take_leftovers() {
    let temp = tempfile::tempdir().unwrap();
    let own = format!("koil-{}-1", std::process::id());
    let day_ago = SystemTime::now() - Duration::from_secs(24 * 60 * 60);
    let old = ["koil-999999999-1", &own, "koil-notes", "koil-999999999-1x"];
    for name in old.iter().chain(&["koil-999999999-2"]) {
        let dir = temp.path().join(name);
        fs::create_dir_all(dir.join("paste-1")).unwrap();
        fs::write(dir.join("paste-1/a.txt"), "").unwrap();
    }
    fs::write(temp.path().join("koil-999999999-3"), "a file").unwrap();
    for name in old.iter().chain(&["koil-999999999-3"]) {
        set_modified(&temp.path().join(name), day_ago);
    }
    take_leftovers_in(temp.path());
    let mut left: Vec<String> = (fs::read_dir(temp.path()).unwrap())
        .map(|item| item.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    let mut kept = vec!["koil-999999999-1x", "koil-999999999-2", "koil-999999999-3"];
    kept.extend(["koil-notes", &own]);
    kept.sort();
    assert_eq!(left, kept);
}

/// Of a file or a dir, which Windows opens only when told so.
fn set_modified(path: &Path, time: SystemTime) {
    let mut options = File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_BACKUP_SEMANTICS
        options.write(true).custom_flags(0x0200_0000);
    }
    #[cfg(not(windows))]
    options.read(true);
    options.open(path).unwrap().set_modified(time).unwrap();
}
