use super::*;

fn url(server: &str, share: &str, path: &[&str]) -> ShareUrl {
    ShareUrl {
        server: server.to_string(),
        share: share.to_string(),
        path: path.iter().map(ToString::to_string).collect(),
    }
}

/// An SMB URL is its server (with the user and port as written), its share
/// and the path in it, each name decoded; anything else isn't one.
#[test]
fn share_urls() {
    let parse = ShareUrl::parse;
    assert_eq!(parse("smb://nas/media"), Some(url("nas", "media", &[])));
    assert_eq!(
        parse("SMB://me@nas.local:4445/My%20Files/a%2Fb/c/"),
        Some(url("me@nas.local:4445", "My Files", &["a/b", "c"]))
    );
    assert_eq!(parse("smb://nas"), Some(url("nas", "", &[])));
    // `//` between names is one.
    assert_eq!(
        parse("smb://nas//share//x"),
        Some(url("nas", "share", &["x"]))
    );
    for not in [
        "smb://",
        "smb:/nas/share",
        "/Volumes/share",
        "nas/share",
        "smb",
        "",
    ] {
        assert_eq!(parse(not), None, "{not}");
        assert!(share_path(not).is_none());
    }
    let full = parse("smb://me:secret@nas:139/share").unwrap();
    assert_eq!(full.host(), "nas:139");
    assert_eq!(full.shown(), "nas:139/share");
    assert_eq!(full.share_url(), "smb://me:secret@nas:139/share");
    assert_eq!(
        url("nas", "My Files", &[]).share_url(),
        "smb://nas/My%20Files"
    );
    assert_eq!(url("nas", "", &[]).share_url(), "smb://nas");
}

/// `%` and two hex digits are the byte they stand for, and anything else
/// is as it is: a `%` without them, and what isn't ASCII.
#[test]
fn decoding() {
    assert_eq!(decode("a%20b%e2%82%AC"), "a b€");
    assert_eq!(decode("100%"), "100%");
    assert_eq!(decode("%zz%4"), "%zz%4");
    assert_eq!(decode("é"), "é");
    assert_eq!(encode("My Files/é~x"), "My%20Files%2F%C3%A9~x");
    assert_eq!(decode(&encode("a b/ü%")), "a b/ü%");
}

/// A mount is a URL's share if it has the same host (and port) and share,
/// in any case, whoever mounted it.
#[test]
fn mounts_of_shares() {
    let share = ShareUrl::parse("smb://koil@127.0.0.1:4445/share").unwrap();
    assert!(same_share(&share, "//koil@127.0.0.1:4445/share"));
    assert!(same_share(&share, "//other@127.0.0.1:4445/SHARE"));
    assert!(!same_share(&share, "//koil@127.0.0.1/share"));
    assert!(!same_share(&share, "//koil@127.0.0.1:4445/other"));
    assert!(!same_share(&share, "/dev/disk3s1"));
    let spaced = ShareUrl::parse("smb://NAS/My Files").unwrap();
    assert!(same_share(&spaced, "//GUEST:@nas/My%20Files"));
}

/// A local dir isn't on a share, nor is a path in it that isn't there
/// (its closest dir is asked about).
#[test]
fn local_dirs() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!is_network(dir.path()));
    assert!(!is_network(&dir.path().join("not/there")));
    assert!(!is_network(Path::new("relative/path")));
    assert_eq!(share_of(dir.path()), None);
    assert!(!any_network([dir.path(), Path::new("/")]) && !any_network([]));
}

/// A dir of `KOIL_TEST_SHARE` (a share the system mounted: on macOS, `mkdir
/// mnt && mount_smbfs //user:password@host/share mnt`), and one that isn't
/// there yet, is on a share. Nothing without it.
#[test]
fn shares() {
    let Some(share) = std::env::var_os("KOIL_TEST_SHARE") else {
        return;
    };
    let share = PathBuf::from(share);
    assert!(is_network(&share));
    assert!(is_network(&share.join("not/there")));
    // All of one share is told as one.
    let mounted = share_of(&share).unwrap();
    assert!(share.starts_with(&mounted));
    assert_eq!(share_of(&share.join("not/there")), Some(mounted));
    assert!(any_network([Path::new("/"), &share]));
}

/// Watching a dir tells each change of what's in it once (or a few times),
/// soon: a file made, renamed and deleted; not a change in a dir in it, nor
/// in one that isn't watched any more.
#[cfg(target_os = "macos")]
#[test]
fn watching_dirs() {
    use std::sync::mpsc;
    use std::time::Duration;
    let dir = tempfile::tempdir().unwrap();
    let dir = std::fs::canonicalize(dir.path()).unwrap();
    let (inner, other) = (dir.join("inner"), dir.join("other"));
    std::fs::create_dir(&inner).unwrap();
    std::fs::create_dir(&other).unwrap();
    let (sender, changed) = mpsc::channel();
    let watch = DirWatch::new(move |dir: &Path| sender.send(dir.to_path_buf()).unwrap()).unwrap();
    watch.set(vec![dir.clone(), other.clone()]);
    // Its thread opens the dirs: a change before may not be told.
    std::thread::sleep(Duration::from_millis(200));
    let told = |what: &str| {
        let dir = changed.recv_timeout(Duration::from_secs(5));
        let dir = dir.unwrap_or_else(|_| panic!("{what} wasn't told"));
        // Each change may be told more than once.
        while changed.recv_timeout(Duration::from_millis(100)).is_ok() {}
        dir
    };
    std::fs::write(dir.join("a"), "").unwrap();
    assert_eq!(told("a file made"), dir);
    std::fs::rename(dir.join("a"), dir.join("b")).unwrap();
    assert_eq!(told("a rename"), dir);
    std::fs::write(other.join("c"), "").unwrap();
    assert_eq!(told("a file made in the other dir"), other);
    std::fs::write(inner.join("d"), "").unwrap();
    assert!(changed.recv_timeout(Duration::from_millis(300)).is_err());
    watch.set(vec![dir.clone()]);
    std::thread::sleep(Duration::from_millis(200));
    std::fs::write(other.join("e"), "").unwrap();
    assert!(changed.recv_timeout(Duration::from_millis(300)).is_err());
    std::fs::remove_file(dir.join("b")).unwrap();
    assert_eq!(told("a delete"), dir);
    drop(watch);
}
