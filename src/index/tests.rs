use std::fs;

use super::*;

/// A dir with `files` in it, its path as the path field has it, and a Koil.
fn dir_with(files: &[&str]) -> (tempfile::TempDir, String, Arc<koil_core::Koil>) {
    let temp = tempfile::tempdir().unwrap();
    for file in files {
        fs::write(temp.path().join(file), "").unwrap();
    }
    let dir = temp.path().to_string_lossy().into_owned();
    (temp, dir, Arc::default())
}

/// What `indexes` has words found in, in `dir`, waiting for it.
fn index(indexes: &Indexes, koil: &Arc<koil_core::Koil>, dir: &str) -> Arc<FindIndex> {
    match indexes.get(koil, dir, &Settings::default(), &AtomicBool::new(false)) {
        Found::Index(index) => index,
        _ => panic!("{dir} isn't walked"),
    }
}

/// Words are found in a walk made once, for as long as it's fresh, and with
/// other settings in another.
#[test]
fn walked_once() {
    let (_temp, dir, koil) = dir_with(&["a", "b"]);
    let indexes = Indexes::default();
    let first = index(&indexes, &koil, &dir);
    assert_eq!(first.len(), 2);
    assert!(Arc::ptr_eq(&first, &index(&indexes, &koil, &dir)));
    indexes.prepare(Arc::clone(&koil), &dir, &Settings::default(), || {});
    assert!(Arc::ptr_eq(&first, &index(&indexes, &koil, &dir)));
    let hidden = Settings {
        show_hidden: true,
        ..Settings::default()
    };
    let stop = AtomicBool::new(false);
    let Found::Index(other) = indexes.get(&koil, &dir, &hidden, &stop) else {
        panic!("not walked with hidden entries shown");
    };
    assert!(!Arc::ptr_eq(&first, &other));
}

/// A walk from before something changed on disk isn't fresh, nor is one that
/// was still going on.
#[test]
fn walked_again_once_changed() {
    let (temp, dir, koil) = dir_with(&["a"]);
    let indexes = Indexes::default();
    let first = index(&indexes, &koil, &dir);
    fs::rename(temp.path().join("a"), temp.path().join("b")).unwrap();
    indexes.changed();
    let prepare = || {
        let (said, done) = std::sync::mpsc::channel();
        indexes.prepare(Arc::clone(&koil), &dir, &Settings::default(), move || {
            said.send(()).unwrap()
        });
        done
    };
    let done = prepare();
    done.recv_timeout(Duration::from_secs(10)).unwrap();
    let again = index(&indexes, &koil, &dir);
    assert!(!Arc::ptr_eq(&first, &again));
    // and that one is
    prepare();
    assert!(indexes.0.0.lock().unwrap().walking.is_none());

    // one of it that's going on, which isn't let to end here
    let key = Key::new(&dir, &Settings::default());
    let stop = Arc::<AtomicBool>::default();
    let started = Instant::now();
    indexes.0.0.lock().unwrap().walking = Some((key, Arc::clone(&stop), started));
    prepare();
    assert!(!stop.load(Ordering::Relaxed));
    indexes.changed();
    let done = prepare();
    assert!(stop.load(Ordering::Relaxed));
    done.recv_timeout(Duration::from_secs(10)).unwrap();
}

/// Once it isn't fresh, it's walked again when words are about to be typed,
/// and the one before is used until then, and then it says so.
#[test]
fn walked_again() {
    let (temp, dir, koil) = dir_with(&["a"]);
    let indexes = Indexes::default();
    let first = index(&indexes, &koil, &dir);
    let stale = Instant::now() - FRESH * 2;
    indexes.0.0.lock().unwrap().done.as_mut().unwrap().2 = stale;
    fs::write(temp.path().join("b"), "").unwrap();
    let (said, done) = std::sync::mpsc::channel();
    indexes.prepare(Arc::clone(&koil), &dir, &Settings::default(), move || {
        said.send(()).unwrap()
    });
    done.recv_timeout(Duration::from_secs(10)).unwrap();
    let again = index(&indexes, &koil, &dir);
    assert!(!Arc::ptr_eq(&first, &again));
    assert_eq!(again.len(), 2);
}

/// What can't be walked has words found walking it at each key, and waiting
/// for a walk stops.
#[test]
fn not_walked() {
    let (temp, dir, koil) = dir_with(&["a"]);
    let indexes = Indexes::default();
    let file = temp.path().join("a").to_string_lossy().into_owned();
    let stop = AtomicBool::new(false);
    assert!(matches!(
        indexes.get(&koil, &file, &Settings::default(), &stop),
        Found::Walk
    ));
    let stop = AtomicBool::new(true);
    assert!(matches!(
        indexes.get(&koil, &dir, &Settings::default(), &stop),
        Found::Stopped
    ));
}
