use super::*;
use std::fs;
use std::time::{Duration, Instant};
use tempfile::TempDir;

/// A temp dir with `a/b/c/d` and `a/x` in it, its path as koil-core has it,
/// and what the watcher tells of what `dirs` (in it) ask for.
fn watched(dirs: &[(&str, bool)]) -> (TempDir, PathBuf, DirWatch, mpsc::Receiver<Event>) {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(root.join("a/b/c/d")).unwrap();
    fs::create_dir(root.join("a/x")).unwrap();
    let (tell, told) = mpsc::channel();
    let mut watch = DirWatch::new(move |event| tell.send(event.unwrap()).unwrap_or(()));
    let dirs = dirs.iter().map(|&(dir, all)| (root.join(dir), all));
    assert_eq!(watch.set(&dirs.collect()), BTreeSet::new());
    (temp, root, watch, told)
}

/// Waits until `wanted` is told of `path`, and returns what was told before.
fn wait_for(told: &mpsc::Receiver<Event>, path: &Path, kind: EventKind) -> Vec<Event> {
    let end = Instant::now() + Duration::from_secs(10);
    let mut before = Vec::new();
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let event = told.recv_timeout(left);
        let event = event.unwrap_or_else(|_| panic!("nothing of {path:?}, but {before:?}"));
        if event.kind == kind && event.paths == [path] {
            return before;
        }
        before.push(event);
    }
}

const CREATED: EventKind = EventKind::Create(CreateKind::Any);
const RENAMED: EventKind = EventKind::Modify(ModifyKind::Name(RenameMode::From));

/// A dir can be renamed while one deep in it is watched, which Windows
/// refuses while that one is open, and that's told.
#[test]
fn holds_nothing_deeper() {
    let (_temp, root, mut watch, told) = watched(&[("a/b", false), ("a/b/c", false)]);
    fs::rename(root.join("a"), root.join("a2")).unwrap();
    wait_for(&told, &root.join("a"), RENAMED);
    let dirs = Dirs::from([(root.join("a2/b/c"), false)]);
    assert_eq!(watch.set(&dirs), BTreeSet::new());
    fs::write(root.join("a2/b/c/new"), "").unwrap();
    wait_for(&told, &root.join("a2/b/c/new"), CREATED);
    fs::rename(root.join("a2/b"), root.join("a2/b2")).unwrap();
    wait_for(&told, &root.join("a2/b"), RENAMED);
    drop(watch);
}

/// Only what's asked for is told: what's in a dir, but in its dirs only if
/// that is too, and nothing of what's beside it.
#[test]
fn tells_what_is_wanted() {
    let (_temp, root, mut watch, told) = watched(&[("a/b/c", false)]);
    for other in ["a/x/1", "a/b/1", "a/b/c/d/1", "a/b/cc"] {
        fs::write(root.join(other), "").unwrap();
    }
    fs::write(root.join("a/b/c/in"), "").unwrap();
    let before = wait_for(&told, &root.join("a/b/c/in"), CREATED);
    // `d`'s own time changed
    let of_d = |event: &Event| event.paths == [root.join("a/b/c/d")];
    assert!(before.iter().all(of_d), "{before:?}");

    let dirs = Dirs::from([(root.join("a/b"), true)]);
    assert_eq!(watch.set(&dirs), BTreeSet::new());
    fs::write(root.join("a/x/2"), "").unwrap();
    fs::write(root.join("a/b/c/d/2"), "").unwrap();
    let before = wait_for(&told, &root.join("a/b/c/d/2"), CREATED);
    let of_x = |event: &Event| event.paths[0].starts_with(root.join("a/x"));
    assert!(!before.iter().any(of_x), "{before:?}");
}

/// More changes than there's room for, while those before are told, are told
/// as missed, which `notify` doesn't.
#[test]
fn says_what_it_missed() {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    let (tell, told) = mpsc::channel();
    let (go_on, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let mut watch = DirWatch::new(move |event| {
        // The first is kept until all are made.
        let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(20));
        let _ = tell.send(event.unwrap());
    });
    assert_eq!(
        watch.set(&Dirs::from([(root.clone(), false)])),
        BTreeSet::new()
    );
    let name = "n".repeat(150);
    for i in 0..1500 {
        fs::write(root.join(format!("{name}{i}")), "").unwrap();
    }
    drop(go_on);
    let end = Instant::now() + Duration::from_secs(20);
    while !(told.recv_timeout(end.saturating_duration_since(Instant::now())))
        .expect("what was missed isn't told")
        .need_rescan()
    {}
    fs::write(root.join("after"), "").unwrap();
    wait_for(&told, &root.join("after"), CREATED);
}

/// A dir on a share that's gone for a while, as when its server is off, is
/// watched again once it's back, and all of it told as missed. Nothing without
/// `KOIL_TEST_SHARE`.
#[test]
fn watches_a_share_again() {
    let Some(share) = std::env::var_os("KOIL_TEST_SHARE") else {
        return;
    };
    let temp = tempfile::tempdir_in(share).unwrap();
    let dir = temp.path().join("dir");
    fs::create_dir(&dir).unwrap();
    let (tell, told) = mpsc::channel();
    let mut watch = DirWatch::new(move |event| tell.send(event.unwrap()).unwrap_or(()));
    let dirs = Dirs::from([(dir.clone(), false)]);
    assert_eq!(watch.set(&dirs), BTreeSet::new());
    fs::remove_dir(&dir).unwrap();
    // Told as it's gone, and again once it's back.
    let gone = |events: Vec<Event>| assert!(events.is_empty(), "{events:?}");
    gone(wait_for(&told, &dir, EventKind::Other));
    fs::create_dir(&dir).unwrap();
    gone(wait_for(&told, &dir, EventKind::Other));
    assert!(!watch.is_broken());
    fs::write(dir.join("after"), "").unwrap();
    wait_for(&told, &dir.join("after"), CREATED);
    // One that isn't asked for any more isn't looked for.
    fs::remove_file(dir.join("after")).unwrap();
    fs::remove_dir(&dir).unwrap();
    wait_for(&told, &dir, EventKind::Other);
    assert_eq!(watch.set(&Dirs::new()), BTreeSet::new());
    fs::create_dir(&dir).unwrap();
    let more = told.recv_timeout(Duration::from_millis(500));
    assert!(more.is_err(), "{more:?}");
}

/// Where the drives' roots are, and the dirs in them, is what's opened.
#[test]
fn opens_the_top() {
    let temp = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(temp.path()).unwrap();
    let drive = root.ancestors().last().unwrap().to_path_buf();
    let top = root.ancestors().nth(root.ancestors().count() - 2).unwrap();
    let top = top.to_path_buf();
    let expected = vec![(drive.clone(), false), (top.clone(), true)];
    assert_eq!(places(&root, false), expected);
    assert_eq!(places(&root, true), expected);
    let itself = vec![(drive.clone(), false), (top.clone(), false)];
    assert_eq!(places(&top, false), itself);
    assert_eq!(places(&drive, true), [(drive, true)]);
    let share = Path::new(r"\\nowhere-koil\share\a\b");
    assert_eq!(places(share, false), [(share.to_path_buf(), false)]);
}

/// What's asked for: a dir's own entries, or all that's in it, and it or one
/// it's in renamed, wherever what's opened is.
#[test]
fn wants_only_that() {
    let chars = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    let check = |dir: &str, all: bool, at: &str, name: &str| {
        let wanted = vec![(wide(Path::new(dir)).collect(), all)];
        let [at, name] = [chars(at), chars(name)];
        [false, true].map(|modified| wants(&wanted, &at, &name, modified))
    };
    let (never, always, unless_modified) = ([false; 2], [true; 2], [true, false]);
    let deep = |all, name| check(r"C:\a\b", all, r"C:\a\", name);
    assert_eq!(deep(false, r"b\c"), always);
    assert_eq!(deep(false, r"b\c\d"), never);
    assert_eq!(deep(true, r"b\c\d"), always);
    assert_eq!(deep(true, "b"), unless_modified);
    for name in ["bb", r"bb\c", "x", r"x\b"] {
        assert_eq!(deep(true, name), never, "{name}");
    }
    let root = |dir, all, name| check(dir, all, r"C:\", name);
    assert_eq!(root(r"C:\a\b", false, "a"), unless_modified);
    assert_eq!(root(r"C:\a\b", false, "ab"), never);
    // the dir asked for is the one that's open, or it's in that
    assert_eq!(root(r"C:\", false, "a"), always);
    assert_eq!(root(r"C:\", false, r"a\b"), never);
    assert_eq!(root(r"C:\", true, r"a\b"), always);
    assert_eq!(check(r"C:\", false, r"C:\a\", "b"), never);
    assert_eq!(check(r"C:\", true, r"C:\a\", "b"), always);
    assert_eq!(check(r"C:\a", false, r"C:\a\", "b"), always);
}

/// A dir that can't be opened, as it isn't on any drive.
#[test]
fn says_what_it_cannot_watch() {
    let mut watch = DirWatch::new(|_| {});
    let nowhere = PathBuf::from(r"\\?\Volume{0}\x");
    let failed = watch.set(&Dirs::from([(nowhere.clone(), false)]));
    assert_eq!(failed, BTreeSet::from([nowhere]));
}
