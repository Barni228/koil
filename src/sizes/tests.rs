use std::fs;
use std::time::{Duration, Instant};

use super::*;

/// What `sizes` knows of `dir` once it's no longer counting (failing after
/// a few seconds).
fn counted(sizes: &Sizes, dir: &Path) -> Option<DirSize> {
    counted_by(sizes, dir, Measure::Size)
}

/// As `counted`, measured by `measure`.
fn counted_by(sizes: &Sizes, dir: &Path, measure: Measure) -> Option<DirSize> {
    let start = Instant::now();
    loop {
        let size = sizes.known(measure).size_of(dir);
        let counting = matches!(size, Some(DirSize::Counting(_) | DirSize::Stale(_)));
        if !counting || start.elapsed() > Duration::from_secs(5) {
            return size;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// What `sizes` knows of `dir` now.
fn known(sizes: &Sizes, dir: &Path) -> Option<DirSize> {
    sizes.known(Measure::Size).size_of(dir)
}

/// Counts what `state` has to count on this thread, by size, with the
/// paths of the dirs it reads in `reads`, running `between` after each is
/// read, before what it found is added.
fn count_here(state: &mut State, reads: &mut Vec<PathBuf>, between: impl Fn(&mut State, &Path)) {
    while let Some(job) = state.take() {
        let read = read(&job);
        reads.push(job.path.clone());
        between(state, &job.path);
        state.add(job.dir, read);
    }
}

/// As `count_here`, until `dir` is read.
fn count_until(state: &mut State, reads: &mut Vec<PathBuf>, dir: &Path) {
    while let Some(job) = state.take() {
        let read = read(&job);
        reads.push(job.path.clone());
        state.add(job.dir, read);
        if job.path == dir {
            return;
        }
    }
}

/// Whether no dir is in `reads` twice.
fn once(reads: &[PathBuf]) -> bool {
    let read: BTreeSet<&PathBuf> = reads.iter().collect();
    read.len() == reads.len()
}

/// A temp dir with `a` with 100 bytes in it, `a/b/c` with 20 and `a/d` with
/// 3 (and an empty `a/d/e`, so it isn't small), and an empty `empty`.
fn tree() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for dir in ["a/b/c", "a/d/e", "empty"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(root.join("a/top"), "x".repeat(100)).unwrap();
    fs::write(root.join("a/b/c/deep"), "x".repeat(20)).unwrap();
    fs::write(root.join("a/d/.hidden"), "123").unwrap();
    temp
}

#[test]
fn test_counts_dirs() {
    let temp = tree();
    let root = temp.path();
    let sizes = Sizes::default();
    let (a, empty) = (root.join("a"), root.join("empty"));
    sizes.want([a.clone(), empty.clone(), root.join("gone")], Measure::Size);
    assert_eq!(counted(&sizes, &a), Some(DirSize::Counted(123)));
    assert_eq!(counted(&sizes, &empty), Some(DirSize::Counted(0)));
    assert_eq!(
        counted(&sizes, &root.join("gone")),
        Some(DirSize::Unreadable)
    );

    // asked for again, it isn't counted again
    fs::write(root.join("a/more"), "x".repeat(1000)).unwrap();
    assert!(!sizes.want([a.clone()], Measure::Size));
    assert_eq!(known(&sizes, &a), Some(DirSize::Counted(123)));
    // nor once it wasn't asked for
    sizes.want([], Measure::Size);
    assert!(!sizes.want([a.clone()], Measure::Size));
    assert_eq!(known(&sizes, &a), Some(DirSize::Counted(123)));
    // until it's forgotten, which it still shows until it's asked for
    sizes.forget();
    assert_eq!(known(&sizes, &a), Some(DirSize::Counted(123)));
    assert!(sizes.want([a.clone()], Measure::Size));
    assert_eq!(counted(&sizes, &a), Some(DirSize::Counted(1123)));

    // a small dir isn't kept, but counted again before `want` is done
    assert!(sizes.want([empty.clone()], Measure::Size));
    assert_eq!(known(&sizes, &empty), Some(DirSize::Counted(0)));
}

#[test]
fn test_keeps_dirs_in_it() {
    let temp = tree();
    let root = temp.path();
    let sizes = Sizes::default();
    let a = root.join("a");
    sizes.want([a.clone()], Measure::Size);
    assert_eq!(counted(&sizes, &a), Some(DirSize::Counted(123)));
    // known before they're asked for
    let (b, c, d) = (a.join("b"), a.join("b/c"), a.join("d"));
    assert_eq!(known(&sizes, &b), Some(DirSize::Counted(20)));
    assert_eq!(known(&sizes, &d), Some(DirSize::Counted(3)));
    // but small ones, counted again before `want` is done
    assert_eq!(known(&sizes, &c), None);
    assert!(sizes.want([c.clone()], Measure::Size));
    assert_eq!(known(&sizes, &c), Some(DirSize::Counted(20)));
    assert!(!sizes.want([b.clone(), d.clone()], Measure::Size));
    assert_eq!(known(&sizes, &b), Some(DirSize::Counted(20)));
    // and back
    assert!(!sizes.want([a.clone()], Measure::Size));
    assert_eq!(known(&sizes, &a), Some(DirSize::Counted(123)));
}

#[test]
fn test_small() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let (few, many, deep) = (root.join("few"), root.join("many"), root.join("deep"));
    fs::create_dir_all(deep.join("in")).unwrap();
    for (dir, files) in [(&few, SMALL - 1), (&many, SMALL)] {
        fs::create_dir(dir).unwrap();
        for i in 0..files {
            fs::write(dir.join(i.to_string()), "x").unwrap();
        }
    }
    let sizes = Sizes::default();
    sizes.want([root.to_path_buf()], Measure::Size);
    let bytes = 2 * SMALL as u64 - 1;
    assert_eq!(counted(&sizes, root), Some(DirSize::Counted(bytes)));
    sizes.want([], Measure::Size);
    for (dir, kept) in [(root, true), (&few, false), (&many, true), (&deep, true)] {
        assert_eq!(known(&sizes, dir).is_some(), kept, "{dir:?}");
    }
}

#[test]
fn test_changed() {
    let temp = tree();
    let root = temp.path();
    let sizes = Sizes::default();
    let a = root.join("a");
    let (b, c, d) = (a.join("b"), a.join("b/c"), a.join("d"));
    sizes.want([a.clone()], Measure::Size);
    assert_eq!(counted(&sizes, &a), Some(DirSize::Counted(123)));

    // the dirs it's in, and it
    fs::write(c.join("deep"), "x".repeat(40)).unwrap();
    sizes.changed(&c.join("deep"));
    // shown until it's asked for again
    assert_eq!(known(&sizes, &a), Some(DirSize::Counted(123)));
    sizes.want([], Measure::Size);
    assert_eq!(known(&sizes, &a), Some(DirSize::Stale(123)));
    assert_eq!(known(&sizes, &b), Some(DirSize::Stale(20)));
    assert_eq!(known(&sizes, &d), Some(DirSize::Counted(3)));
    fs::write(d.join(".hidden"), "1234").unwrap();
    sizes.want([a.clone()], Measure::Size);
    // `d` was kept, so it isn't read again
    assert_eq!(counted(&sizes, &a), Some(DirSize::Counted(143)));
    assert_eq!(known(&sizes, &b), Some(DirSize::Counted(40)));

    // a dir changed itself (a file added): not the dirs in it
    sizes.changed(&a);
    assert_eq!(known(&sizes, &b), Some(DirSize::Counted(40)));
    // a dir renamed: what was in it isn't there
    fs::rename(&d, a.join("f")).unwrap();
    sizes.changed(&d);
    sizes.changed(&a.join("f"));
    assert_eq!(known(&sizes, &d), None);
    assert_eq!(known(&sizes, &b), Some(DirSize::Counted(40)));
    // changes in it missed
    sizes.lost(&a);
    assert_eq!(known(&sizes, &b), Some(DirSize::Stale(40)));
}

#[test]
fn test_stale() {
    let temp = tree();
    let root = temp.path();
    let mut state = State::default();
    let a = root.join("a");
    let b = a.join("b");
    state.want([a.clone()], Measure::Size);
    count_here(&mut state, &mut Vec::new(), |_, _| {});
    fs::write(b.join("c/deep"), "x".repeat(40)).unwrap();
    state.changed(&b.join("c/deep"), Change::Gone);
    // counted again, what it was until it's done
    assert!(!state.want([a.clone(), b.clone()], Measure::Size).is_empty());
    assert_eq!(state.size_of(&a, Measure::Size), Some(DirSize::Stale(123)));
    assert_eq!(state.size_of(&b, Measure::Size), Some(DirSize::Stale(20)));
    count_here(&mut state, &mut Vec::new(), |_, _| {});
    assert_eq!(
        state.size_of(&a, Measure::Size),
        Some(DirSize::Counted(143))
    );
    assert_eq!(state.size_of(&b, Measure::Size), Some(DirSize::Counted(40)));
}

#[test]
fn test_changed_while_counting() {
    let temp = tree();
    let root = temp.path();
    let mut state = State::default();
    let a = root.join("a");
    let (b, c, d) = (a.join("b"), a.join("b/c"), a.join("d"));
    state.want([a.clone()], Measure::Size);
    let mut reads = Vec::new();
    let deep = c.join("deep");
    count_here(&mut state, &mut reads, |state, dir| {
        // after it was read
        if dir == c {
            state.changed(&deep, Change::Gone);
        }
    });
    assert_eq!(
        state.size_of(&a, Measure::Size),
        Some(DirSize::Counted(123))
    );
    // what it's in is kept stale, as the change may have come before
    for dir in [&a, &b] {
        assert!(state.kept[0][dir.as_path()].stale, "{dir:?}");
    }
    let kept = Kept {
        bytes: 3,
        links: None,
        stale: false,
    };
    assert_eq!(state.kept[0].get(&d), Some(&kept));
    // counted again, what was kept isn't read
    assert!(!state.want([a.clone()], Measure::Size).is_empty());
    reads.clear();
    count_here(&mut state, &mut reads, |_, _| {});
    assert_eq!(reads, [a.clone(), b, c]);
    assert!(state.kept[0].contains_key(&a));
}

/// A dir asked for once one in it that's being counted changed (`-` from
/// it) was counted with what that one had before: it's counted again too.
#[test]
fn test_changed_before_dir_above_asked_for() {
    let temp = tree();
    let root = temp.path();
    let a = root.join("a");
    let mut state = State::default();
    state.want([a.clone()], Measure::Size);
    count_until(&mut state, &mut Vec::new(), &a);
    fs::write(a.join("new"), "x".repeat(1000)).unwrap();
    state.changed(&a.join("new"), Change::Gone);
    let (none, mut reads) = (|_: &mut State, _: &Path| {}, Vec::new());
    state.want([root.to_path_buf()], Measure::Size);
    count_here(&mut state, &mut reads, none);
    // while it stays listed, and listed again
    for asked in [&[root.to_path_buf()][..], &[]] {
        state.want(asked.iter().cloned(), Measure::Size);
        count_here(&mut state, &mut reads, none);
    }
    assert!(!state.kept[0][root].stale);
    state.want([root.to_path_buf()], Measure::Size);
    let size = state.size_of(root, Measure::Size);
    assert_eq!(size, Some(DirSize::Counted(1123)));
}

#[test]
fn test_waits_for_counts_in_it() {
    let temp = tree();
    let root = temp.path();
    let mut state = State::default();
    let a = root.join("a");
    let (b, d) = (a.join("b"), a.join("d"));
    state.want([b.clone(), d.clone()], Measure::Size);
    let mut reads = Vec::new();
    count_until(&mut state, &mut reads, &b);
    // the dir they're in (`-`): what's read of them isn't read again
    assert!(!state.want([a.clone()], Measure::Size).is_empty());
    count_here(&mut state, &mut reads, |_, _| {});
    assert!(once(&reads), "{reads:#?}");
    assert_eq!(
        state.size_of(&a, Measure::Size),
        Some(DirSize::Counted(123))
    );
    assert_eq!(state.kept[0].get(&b).map(|k| k.bytes), Some(20));
    assert!(state.dirs.is_empty() && state.counts.is_empty());

    // not in a dir counted, they stop
    state.forget();
    state.want([b.clone()], Measure::Size);
    reads.clear();
    count_until(&mut state, &mut reads, &b);
    state.want([d.clone()], Measure::Size);
    count_here(&mut state, &mut reads, |_, _| {});
    assert_eq!(reads, [b.clone(), d.clone(), d.join("e")]);
    assert_eq!(state.size_of(&d, Measure::Size), Some(DirSize::Counted(3)));
    assert!(state.dirs.is_empty() && state.paths.is_empty());
}

#[test]
fn test_counts_in_count_go_on() {
    let temp = tree();
    let root = temp.path();
    let mut state = State::default();
    let a = root.join("a");
    let (b, d) = (a.join("b"), a.join("d"));
    state.want([a.clone()], Measure::Size);
    let mut reads = Vec::new();
    count_until(&mut state, &mut reads, &b);
    // the dirs in it (Enter): what's read of them isn't read again
    assert!(!state.want([b.clone(), d.clone()], Measure::Size).is_empty());
    assert_eq!(state.size_of(&b, Measure::Size), Some(DirSize::Counting(0)));
    count_here(&mut state, &mut reads, |_, _| {});
    assert!(once(&reads), "{reads:#?}");
    assert_eq!(state.size_of(&b, Measure::Size), Some(DirSize::Counted(20)));
    assert_eq!(state.size_of(&d, Measure::Size), Some(DirSize::Counted(3)));
    // the rest of it stopped
    assert_eq!(state.size_of(&a, Measure::Size), None);
    assert!(state.dirs.is_empty() && state.counts.is_empty());
}

#[test]
fn test_watches() {
    let temp = tree();
    let root = temp.path();
    let sizes = Sizes::default();
    let (a, b, empty) = (root.join("a"), root.join("a/b"), root.join("empty"));
    sizes.want([b.clone()], Measure::Size);
    assert_eq!(sizes.watches(), [b.as_path()]);
    assert_eq!(counted(&sizes, &b), Some(DirSize::Counted(20)));
    sizes.want([a.clone(), empty.clone()], Measure::Size);
    assert_eq!(counted(&sizes, &a), Some(DirSize::Counted(123)));
    assert_eq!(counted(&sizes, &empty), Some(DirSize::Counted(0)));
    // not one in another
    assert_eq!(sizes.watches(), [a.clone(), empty.clone()]);
    // nor one that's neither asked for nor kept
    sizes.want([a.clone()], Measure::Size);
    assert_eq!(sizes.watches(), [a.as_path()]);
    sizes.unwatched(&a);
    assert_eq!(known(&sizes, &b), None);
    sizes.want([], Measure::Size);
    assert!(sizes.watches().is_empty());

    // many in one dir: that dir
    let dirs: Vec<PathBuf> = (0..=SIBLINGS).map(|i| root.join(format!("{i}"))).collect();
    for dir in &dirs {
        fs::create_dir(dir).unwrap();
    }
    sizes.want(dirs.clone(), Measure::Size);
    assert_eq!(sizes.watches(), [root]);
    sizes.want(dirs[1..].to_vec(), Measure::Size);
    assert_eq!(sizes.watches(), &dirs[1..]);
}

#[test]
fn test_counts_items() {
    let temp = tree();
    let root = temp.path();
    let (a, d, empty) = (root.join("a"), root.join("a/d"), root.join("empty"));
    let sizes = Sizes::default();
    sizes.want(
        [a.clone(), empty.clone(), root.join("gone")],
        Measure::Items,
    );
    let items = |dir: &Path| counted_by(&sizes, dir, Measure::Items);
    // the files and the dirs in it, at any depth, hidden ones too, not itself
    assert_eq!(items(&a), Some(DirSize::Counted(7)));
    assert_eq!(items(&empty), Some(DirSize::Counted(0)));
    assert_eq!(items(&root.join("gone")), Some(DirSize::Unreadable));
    // kept for the dirs in it, as if they were counted on their own, and
    // apart from their sizes
    assert!(!sizes.want([d.clone()], Measure::Items));
    assert_eq!(items(&d), Some(DirSize::Counted(2)));
    assert_eq!(known(&sizes, &d), None);
    sizes.want([a.clone()], Measure::Size);
    assert_eq!(counted(&sizes, &a), Some(DirSize::Counted(123)));
    // one it's added to, kept, has it once
    sizes.want([root.to_path_buf()], Measure::Items);
    assert_eq!(items(root), Some(DirSize::Counted(9)));
    // a file added makes it stale, and it's counted again
    fs::write(d.join("new"), "").unwrap();
    sizes.changed(&d.join("new"));
    sizes.want([root.to_path_buf()], Measure::Items);
    assert_eq!(items(root), Some(DirSize::Counted(10)));
}

/// Each path is an item, also of a file with others (hard links), and a
/// link to a dir is one, without what's in it.
#[cfg(unix)]
#[test]
fn test_items_of_links() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let dir = root.join("dir");
    for d in ["x/in", "y/in"] {
        fs::create_dir_all(dir.join(d)).unwrap();
    }
    fs::write(dir.join("x/same"), "").unwrap();
    fs::hard_link(dir.join("x/same"), dir.join("y/same")).unwrap();
    let link = root.join("link");
    std::os::unix::fs::symlink(&dir, &link).unwrap();
    std::os::unix::fs::symlink(&dir, dir.join("up")).unwrap();
    let sizes = Sizes::default();
    sizes.want([dir.clone(), link.clone()], Measure::Items);
    let items = |dir: &Path| counted_by(&sizes, dir, Measure::Items);
    assert_eq!(items(&dir), Some(DirSize::Counted(7)));
    // it says nothing, rather than that there's nothing in it
    assert_eq!(items(&link), Some(DirSize::Unreadable));
}

#[cfg(unix)]
#[test]
fn test_links_not_followed() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir_all(root.join("dir/inside")).unwrap();
    fs::write(root.join("dir/inside/file"), "x".repeat(500)).unwrap();
    fs::create_dir(root.join("links")).unwrap();
    std::os::unix::fs::symlink(root.join("dir"), root.join("links/to-dir")).unwrap();
    std::os::unix::fs::symlink(root.join("dir"), root.join("dir-link")).unwrap();
    let sizes = Sizes::default();
    sizes.want([root.join("links"), root.join("dir-link")], Measure::Size);
    // a link's own size: its target's path
    let link = root.join("dir").as_os_str().len() as u64;
    assert_eq!(
        counted(&sizes, &root.join("links")),
        Some(DirSize::Counted(link))
    );
    assert_eq!(
        counted(&sizes, &root.join("dir-link")),
        Some(DirSize::Counted(link))
    );
}

#[cfg(unix)]
#[test]
fn test_hard_links_once() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let dir = root.join("dir");
    // not small
    for d in ["deps/in", "x/in", "y/in"] {
        fs::create_dir_all(dir.join(d)).unwrap();
    }
    fs::write(dir.join("deps/build"), "x".repeat(1000)).unwrap();
    fs::hard_link(dir.join("deps/build"), dir.join("build")).unwrap();
    fs::hard_link(dir.join("deps/build"), root.join("elsewhere")).unwrap();
    fs::write(dir.join("x/same"), "x".repeat(10)).unwrap();
    fs::hard_link(dir.join("x/same"), dir.join("y/same")).unwrap();
    // counted in another count first, which has them once too
    let sizes = Sizes::default();
    sizes.want([dir.join("x")], Measure::Size);
    assert_eq!(counted(&sizes, &dir.join("x")), Some(DirSize::Counted(10)));
    sizes.want([dir.clone()], Measure::Size);
    assert_eq!(counted(&sizes, &dir), Some(DirSize::Counted(1010)));
    // each dir in it as if it was counted on its own
    for (d, bytes) in [("deps", 1000), ("x", 10), ("y", 10)] {
        assert_eq!(known(&sizes, &dir.join(d)), Some(DirSize::Counted(bytes)));
    }
}

/// A file linked again after dirs with it were counted (snapshots, as
/// `rsync --link-dest` makes them) still counts once, though one of those
/// isn't told that it has more links now.
#[cfg(unix)]
#[test]
fn test_linked_after_counted() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let dirs = ["1", "2", "3", "4"].map(|name| root.join(name));
    let mut state = State::default();
    for (i, dir) in dirs.iter().enumerate() {
        // not small
        fs::create_dir_all(dir.join("in")).unwrap();
        let file = dir.join("file");
        match i {
            0 => fs::write(&file, "x".repeat(1000)).unwrap(),
            _ => {
                fs::hard_link(dirs[i - 1].join("file"), &file).unwrap();
                // what macOS tells: the link, and the dir of the one linked
                state.changed(&file, Change::Gone);
                state.changed(&dirs[i - 1], Change::Itself);
            }
        }
        for asked in [&dirs[..=i], &[root.to_path_buf()]] {
            state.want(asked.iter().cloned(), Measure::Size);
            count_here(&mut state, &mut Vec::new(), |_, _| {});
        }
        let size = state.size_of(root, Measure::Size);
        assert_eq!(size, Some(DirSize::Counted(1000)), "{} links", i + 1);
    }
}

#[cfg(unix)]
#[test]
fn test_adds_kept_with_hard_links() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let dir = root.join("dir");
    let (x, y, z) = (dir.join("x"), dir.join("y"), dir.join("z"));
    // not small
    for d in [&x, &y, &z] {
        fs::create_dir_all(d.join("in")).unwrap();
    }
    // in `x` and `y`, and in `x` and elsewhere, and twice in `z`
    fs::write(x.join("both"), "x".repeat(10)).unwrap();
    fs::hard_link(x.join("both"), y.join("both")).unwrap();
    fs::write(x.join("out"), "x".repeat(100)).unwrap();
    fs::hard_link(x.join("out"), root.join("out")).unwrap();
    fs::write(z.join("twice"), "x".repeat(1000)).unwrap();
    fs::hard_link(z.join("twice"), z.join("in/twice")).unwrap();
    let mut state = State::default();
    state.want([x.clone(), y.clone(), z.clone()], Measure::Size);
    count_here(&mut state, &mut Vec::new(), |_, _| {});
    // what `z` has both links of is forgotten
    assert_eq!(state.kept[0][&z].links, None);
    assert_eq!(state.kept[0][&x].links.as_ref().map(|l| l.len()), Some(2));
    // they're added, not read again, each file once
    let mut reads = Vec::new();
    state.want([dir.clone()], Measure::Size);
    count_here(&mut state, &mut reads, |_, _| {});
    assert_eq!(reads, [dir.as_path()]);
    assert_eq!(
        state.size_of(&dir, Measure::Size),
        Some(DirSize::Counted(1110))
    );
    let links = state.kept[0][&dir].links.as_ref().unwrap();
    assert_eq!(links.values().map(|l| l.size).collect::<Vec<_>>(), [100]);
}

#[cfg(unix)]
#[test]
fn test_counts_disk_size() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    // not small
    fs::create_dir_all(root.join("dir/inside/more")).unwrap();
    fs::write(root.join("dir/inside/written"), vec![1; 100_000]).unwrap();
    // bigger, but with nothing on disk
    let sparse = fs::File::create(root.join("dir/sparse")).unwrap();
    sparse.set_len(10_000_000).unwrap();
    let dir = root.join("dir");
    let sizes = Sizes::default();
    sizes.want([dir.clone()], Measure::Size);
    assert_eq!(counted(&sizes, &dir), Some(DirSize::Counted(10_100_000)));

    // measured the other way, it's counted again
    assert!(sizes.want([dir.clone()], Measure::Disk));
    let Some(DirSize::Counted(bytes)) = counted_by(&sizes, &dir, Measure::Disk) else {
        panic!("not counted");
    };
    // the file's blocks, and the dirs' own, as `du` counts
    let du = std::process::Command::new("du")
        .args(["-skx".as_ref(), dir.as_os_str()])
        .output()
        .unwrap();
    let du = String::from_utf8(du.stdout).unwrap();
    let kb: u64 = du.split_whitespace().next().unwrap().parse().unwrap();
    assert_eq!(bytes / 1024, kb, "{bytes}");
    assert!(bytes < 1_000_000, "{bytes}");
    // both are kept
    assert!(!sizes.want([dir.clone()], Measure::Size));
    assert_eq!(known(&sizes, &dir), Some(DirSize::Counted(10_100_000)));

    // the dir in it as if it was counted on its own
    let inside = dir.join("inside");
    let Some(DirSize::Counted(kept)) = counted_by(&sizes, &inside, Measure::Disk) else {
        panic!("not kept");
    };
    sizes.forget();
    sizes.want([inside.clone()], Measure::Disk);
    assert_eq!(
        counted_by(&sizes, &inside, Measure::Disk),
        Some(DirSize::Counted(kept))
    );
}

/// On Windows, the space the files take as the dir they're in has it, also of
/// one that can't be opened, like `C:\\pagefile.sys`: here one that's deleted
/// once what has it open lets go of it.
#[cfg(windows)]
#[test]
fn test_counts_disk_size_on_windows() {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        DELETE, FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle,
    };
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("dir");
    fs::create_dir_all(dir.join("inside")).unwrap();
    let files = [("written", 100_000), ("tiny", 3), ("inside/locked", 50_000)];
    for (name, len) in files {
        fs::write(dir.join(name), vec![1; len]).unwrap();
    }
    let paths = files.map(|(name, _)| dir.join(name));
    let all = paths.iter().chain([&dir]);
    let on_disk = |path: &PathBuf| koil_core::disk_size(path, &fs::metadata(path).unwrap());
    let inside = on_disk(&dir.join("inside")).unwrap();
    let right = inside + all.map(|path| on_disk(path).unwrap()).sum::<u64>();
    assert!(right > 150_000, "{right}");

    let locked = &paths[2];
    let file = (fs::OpenOptions::new().access_mode(DELETE))
        .open(locked)
        .unwrap();
    let delete = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: the handle is open while `file` is, and `delete` is as big as
    // is said.
    let set = unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&raw const delete).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    };
    assert!(set != 0 && fs::File::open(locked).is_err());
    let sizes = Sizes::default();
    sizes.want([dir.clone()], Measure::Disk);
    let size = counted_by(&sizes, &dir, Measure::Disk);
    assert_eq!(size, Some(DirSize::Counted(right)));
}

/// A folder whose entries would be downloaded to be read isn't, on its own or
/// in another, which has the rest.
#[test]
fn test_not_downloaded() {
    let temp = tree();
    // As told by its metadata: here, that it can't be written.
    let mut permissions = fs::metadata(temp.path().join("a/b")).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(temp.path().join("a/b"), permissions.clone()).unwrap();
    let online = |meta: &fs::Metadata| meta.is_dir() && meta.permissions().readonly();
    let read_dir = |dir: &str| {
        let job = Job {
            dir: 0,
            path: temp.path().join(dir),
            own: true,
            device: None,
            measure: Measure::Size,
        };
        read_but(&job, online)
    };
    let a = read_dir("a");
    let dirs: Vec<_> = a.dirs.iter().map(|(dir, _)| dir.clone()).collect();
    assert_eq!(dirs, [temp.path().join("a/d")]);
    assert_eq!((a.bytes, a.unreadable), (100, false));
    let b = read_dir("a/b");
    assert!(b.unreadable && b.dirs.is_empty() && b.entries == 0);
    // so it can be deleted
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(temp.path().join("a/b"), permissions).unwrap();
}

/// macOS's data volume, which is on the same device as the system's, isn't
/// counted in the dirs it's in (`/System` had all of the user's files), but
/// is on its own, and so are the dirs in it.
#[cfg(target_os = "macos")]
#[test]
fn test_data_volume() {
    let read_dir = |path: &str| {
        read(&Job {
            dir: 0,
            path: path.into(),
            own: true,
            device: None,
            measure: Measure::Size,
        })
    };
    let has = |read: &Read, dir: &str| read.dirs.iter().any(|(d, _)| d == Path::new(dir));
    let volumes = read_dir("/System/Volumes");
    let data = read_dir("/System/Volumes/Data");
    assert!(!has(&volumes, "/System/Volumes/Data"));
    assert!(has(&data, "/System/Volumes/Data/Users"));
    // Others there are in it, as any dir.
    assert!(has(&read_dir("/System"), "/System/Volumes"));
    assert!(has(
        &read_dir("/System/Volumes/Data/Users"),
        "/System/Volumes/Data/Users/Shared"
    ));
    let sizes = Sizes::default();
    sizes.want(["/System/Volumes".into()], Measure::Size);
    let size = counted(&sizes, Path::new("/System/Volumes"));
    assert!(matches!(size, Some(DirSize::Counted(_))), "{size:?}");
}
