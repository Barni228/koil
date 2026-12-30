use std::time::{Duration, UNIX_EPOCH};

use koil_core::apply::Undo;

use super::*;

/// An apply made `at` seconds after the epoch, whose undo trashes `path`.
fn applied(at: u64, path: &str) -> Applied {
    Applied {
        time: UNIX_EPOCH + Duration::from_secs(at),
        dir: PathBuf::from("/dir"),
        steps: vec![Undo::Trash(PathBuf::from(path))],
    }
}

#[test]
fn test_merge_new_ones() {
    let (a, b, c) = (applied(1, "/a"), applied(2, "/b"), applied(3, "/c"));
    // `c` applied here, `b` by another Koil, in time order
    let merged = merge(
        &[a.clone(), b.clone()],
        &[a.clone(), c.clone()],
        std::slice::from_ref(&a),
    );
    assert_eq!(vec![a, b, c], merged);
}

#[test]
fn test_merge_undone_ones() {
    let (a, b, c) = (applied(1, "/a"), applied(2, "/b"), applied(3, "/c"));
    let last = [a.clone(), b.clone(), c.clone()];
    // `b` undone here, `c` by another Koil
    let merged = merge(&[a.clone(), b.clone()], &[a.clone(), c.clone()], &last);
    assert_eq!(vec![a], merged);
}

#[test]
fn test_merge_changed_ones() {
    let (a, b) = (applied(1, "/a"), applied(2, "/b"));
    let (a2, b2) = (
        Applied {
            dir: PathBuf::from("/moved"),
            ..a.clone()
        },
        Applied {
            dir: PathBuf::from("/moved"),
            ..b.clone()
        },
    );
    // `a` changed here, `b` by another Koil: each keeps the change
    let merged = merge(&[a.clone(), b2.clone()], &[a2.clone(), b.clone()], &[a, b]);
    assert_eq!(vec![a2, b2], merged);
}

#[test]
fn test_merge_keeps_newest() {
    let ours: Vec<Applied> = (0..KEPT as u64 + 5).map(|i| applied(i, "/a")).collect();
    let merged = merge(&[], &ours, &[]);
    assert_eq!(&ours[5..], merged);
}

#[test]
fn test_two_koils_share_a_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("data/history.json");
    let (mut one, mut two) = (History::at(Some(path.clone())), History::at(Some(path)));
    let (mut koil_one, mut koil_two) = (Koil::default(), Koil::default());
    let (a, b) = (applied(1, "/a"), applied(2, "/b"));

    // each sees what the other applied
    koil_one.set_history(vec![a.clone()]);
    one.merge(&mut koil_one);
    koil_two.set_history(vec![b.clone()]);
    two.merge(&mut koil_two);
    assert_eq!([a.clone(), b.clone()], koil_two.history());
    one.merge(&mut koil_one);
    assert_eq!([a.clone(), b.clone()], koil_one.history());

    // and what it undid
    koil_one.set_history(vec![b.clone()]);
    one.merge(&mut koil_one);
    two.merge(&mut koil_two);
    assert_eq!(std::slice::from_ref(&b), koil_two.history());

    // and a new Koil starts with it
    let mut koil = Koil::default();
    History::at(Some(temp.path().join("data/history.json"))).merge(&mut koil);
    assert_eq!([b], koil.history());
}

/// What another Koil wrote is merged before a sync, but not read again and
/// again while nothing did.
#[test]
fn test_merge_new() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    let (mut a, mut b) = (History::at(Some(path.clone())), History::at(Some(path)));
    let (mut koil_a, mut koil_b) = (Koil::default(), Koil::default());
    // There's no file yet.
    b.merge_new(&mut koil_b);
    koil_a.set_history(vec![applied(1, "a")]);
    a.merge(&mut koil_a);
    b.merge_new(&mut koil_b);
    assert_eq!(koil_b.history(), koil_a.history());
    // This one's own changes aren't written by it, nor lost.
    koil_a.set_history(Vec::new());
    a.merge_new(&mut koil_a);
    assert!(koil_a.history().is_empty());
}

#[test]
fn test_file_that_cant_be_read() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    let mut history = History::at(Some(path.clone()));
    let mut koil = Koil::default();
    let a = applied(1, "/a");
    koil.set_history(vec![a.clone()]);
    history.merge(&mut koil);

    // half written by something else: not a history whose applies were undone
    fs::write(&path, "[{\"time\":").unwrap();
    history.merge(&mut koil);
    assert_eq!(std::slice::from_ref(&a), koil.history());
    // and once there's more to keep, it's written whole again
    let b = applied(2, "/b");
    koil.set_history(vec![a.clone(), b.clone()]);
    history.merge(&mut koil);
    assert_eq!(Read::Applies(vec![a, b], vec![]), read(&path));
    // what was there is kept too
    let broken = fs::read_to_string(temp.path().join("history.json.broken")).unwrap();
    assert_eq!("[{\"time\":", broken);
}

#[test]
fn test_forget() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    let (mut one, mut two) = (
        History::at(Some(path.clone())),
        History::at(Some(path.clone())),
    );
    let (mut koil_one, mut koil_two) = (Koil::default(), Koil::default());
    let (a, b, c) = (applied(1, "/a"), applied(2, "/b"), applied(3, "/c"));
    koil_one.set_history(vec![a.clone(), b.clone()]);
    one.merge(&mut koil_one);
    // the other Koil's own goes too
    koil_two.set_history(vec![c.clone()]);
    two.merge(&mut koil_two);

    // as they were shown, before a sync changed their steps' paths
    let shown = |applied: &Applied| Applied {
        steps: vec![Undo::Trash(PathBuf::from("/moved"))],
        ..applied.clone()
    };
    one.forget(&mut koil_one, &[(shown(&b), vec![0]), (shown(&c), vec![0])]);
    assert_eq!(std::slice::from_ref(&a), koil_one.history());
    assert_eq!(Read::Applies(vec![a.clone()], vec![]), read(&path));
    two.merge(&mut koil_two);
    assert_eq!([a], koil_two.history());
}

/// Forgetting some of an apply's steps leaves it with the others, for
/// other Koils too.
#[test]
fn test_forget_steps() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    let (mut one, mut two) = (
        History::at(Some(path.clone())),
        History::at(Some(path.clone())),
    );
    let (mut koil_one, mut koil_two) = (Koil::default(), Koil::default());
    let step = |path: &str| Undo::Trash(PathBuf::from(path));
    let a = Applied {
        steps: vec![step("/a"), step("/b"), step("/c")],
        ..applied(1, "/a")
    };
    let b = applied(2, "/d");
    koil_one.set_history(vec![a.clone(), b.clone()]);
    one.merge(&mut koil_one);
    two.merge(&mut koil_two);
    assert_eq!([a.clone(), b.clone()], koil_two.history());

    one.forget(&mut koil_one, &[(a.clone(), vec![0, 2])]);
    let left = Applied {
        steps: vec![step("/b")],
        ..a.clone()
    };
    assert_eq!([left.clone(), b.clone()], koil_one.history());
    two.merge(&mut koil_two);
    assert_eq!([left.clone(), b.clone()], koil_two.history());

    // not as it was shown before that: its steps are others now
    two.forget(&mut koil_two, &[(a.clone(), vec![0])]);
    assert_eq!([left.clone(), b.clone()], koil_two.history());
    // its last step takes it out
    two.forget(&mut koil_two, &[(left.clone(), vec![0])]);
    assert_eq!(std::slice::from_ref(&b), koil_two.history());
    one.merge(&mut koil_one);
    assert_eq!([b], koil_one.history());
}

/// The names of what's next to the history at `path`, but the lock.
fn others(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = (fs::read_dir(path.parent().unwrap()).unwrap())
        .map(|item| item.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != "history.json" && name != "history.lock")
        .collect();
    names.sort();
    names
}

/// An apply that has something this Koil doesn't know, as a newer one can
/// keep, stays in the file, also when this one starts with it.
#[test]
fn test_apply_of_a_newer_koil() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    let (a, b, c) = (applied(1, "/a"), applied(2, "/b"), applied(3, "/c"));
    let mut kept = serde_json::to_value([&a, &b]).unwrap();
    kept[1]["steps"][0] = serde_json::json!({ "Later": "/b" });
    fs::write(&path, kept.to_string()).unwrap();

    let mut koil = Koil::default();
    let mut history = History::at(Some(path.clone()));
    history.merge(&mut koil);
    assert_eq!(std::slice::from_ref(&a), koil.history());
    koil.set_history(vec![a.clone(), c.clone()]);
    history.merge(&mut koil);
    assert_eq!(
        Read::Applies(vec![a, c.clone()], vec![kept[1].clone()]),
        read(&path)
    );
    // and what's undone here goes without it
    koil.set_history(vec![c.clone()]);
    history.merge(&mut koil);
    assert_eq!(Read::Applies(vec![c], vec![kept[1].clone()]), read(&path));
    assert!(others(&path).is_empty());
}

/// What an apply or an undo of a killed Koil had done is in the history of
/// the next one that reads it, but not while that Koil still runs.
#[test]
fn test_killed_koil() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("data/history.json");
    let (a, b) = (applied(1, "/a"), applied(2, "/b"));
    let ran = |apply: &Applied| Ran::Applied {
        time: apply.time,
        dir: apply.dir.clone(),
        undo: apply.steps[0].clone(),
    };
    let mut koil = Koil::default();
    let mut history = History::at(Some(path.clone()));

    // one that ends well leaves nothing
    let running = history.start().unwrap();
    assert!(!path.parent().unwrap().exists());
    running.add(&ran(&a));
    assert_eq!(1, others(&path).len());
    koil.set_history(vec![a.clone()]);
    history.merge(&mut koil);
    assert!(others(&path).is_empty());
    assert_eq!(std::slice::from_ref(&a), koil.history());

    // another reads the history while an apply runs, then after its Koil is gone
    let running = history.start().unwrap();
    running.add(&ran(&b));
    let (mut koil, mut other) = (Koil::default(), History::at(Some(path.clone())));
    other.merge(&mut koil);
    assert_eq!(std::slice::from_ref(&a), koil.history());
    drop((history, running));
    other.merge(&mut koil);
    assert_eq!([a.clone(), b.clone()], koil.history());
    assert_eq!(
        Read::Applies(vec![a.clone(), b.clone()], vec![]),
        read(&path)
    );
    assert!(others(&path).is_empty());

    // an undo that had undone `a`, whose last line is cut short
    let mut killed = History::at(Some(path.clone()));
    let running = killed.start().unwrap();
    running.add(&Ran::Undone {
        time: a.time,
        step: a.steps[0].clone(),
    });
    let file = temp.path().join("data").join(&others(&path)[0]);
    // it can be read once it isn't locked (on Windows)
    drop((killed, running));
    let mut text = fs::read_to_string(&file).unwrap();
    text.push_str("{\"Undone\":{\"ti");
    fs::write(&file, text).unwrap();
    other.merge(&mut koil);
    assert_eq!([b], koil.history());
    assert!(others(&path).is_empty());
}

/// While another Koil holds the file for longer than one waits for it, a
/// merge changes nothing, there or here, and the next one brings it all
/// together: writing it anyway lost what the other wrote meanwhile.
#[test]
fn test_merge_while_another_does() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    let (mut koil, mut history) = (Koil::default(), History::at(Some(path.clone())));
    let running = history.start().unwrap();
    koil.set_history(vec![applied(1, "/a")]);
    running.add(&Ran::Applied {
        time: applied(1, "/a").time,
        dir: "/a".into(),
        undo: applied(1, "/a").steps[0].clone(),
    });
    let held = File::create(path.with_extension("lock")).unwrap();
    held.lock().unwrap();
    history.merge(&mut koil);
    assert_eq!(vec![applied(1, "/a")], koil.history());
    assert!(!path.exists());
    // what the other has in it by then
    write(&path, &[applied(2, "/b")], &[]).unwrap();
    // it's kept for the next Koil too, if this one is gone by then
    assert!(running.path.exists());
    drop(held);
    history.merge(&mut koil);
    let both = vec![applied(1, "/a"), applied(2, "/b")];
    assert_eq!(both, koil.history());
    assert_eq!(Read::Applies(both, Vec::new()), read(&path));
    assert!(!running.path.exists());
}

/// What couldn't be written is written with the next one: it was taken for
/// what another Koil had undone, and was gone here too.
#[test]
fn test_merge_after_one_that_cannot_write() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    let (mut koil, mut history) = (Koil::default(), History::at(Some(path.clone())));
    koil.set_history(vec![applied(1, "/a")]);
    history.merge(&mut koil);
    // a dir where it writes first
    let temp_file = path.with_extension(format!("json.{}.new", std::process::id()));
    fs::create_dir(&temp_file).unwrap();
    koil.set_history(vec![applied(1, "/a"), applied(2, "/b")]);
    history.merge(&mut koil);
    let both = vec![applied(1, "/a"), applied(2, "/b")];
    assert_eq!(both, koil.history());
    // and an undo
    fs::remove_dir(&temp_file).unwrap();
    history.merge(&mut koil);
    assert_eq!(both, koil.history());
    assert_eq!(Read::Applies(both, Vec::new()), read(&path));
    fs::create_dir(&temp_file).unwrap();
    koil.set_history(vec![applied(2, "/b")]);
    history.merge(&mut koil);
    fs::remove_dir(&temp_file).unwrap();
    history.merge(&mut koil);
    assert_eq!(vec![applied(2, "/b")], koil.history());
    assert_eq!(
        Read::Applies(vec![applied(2, "/b")], Vec::new()),
        read(&path)
    );
}

/// Koils that merge at the same moment keep each other's applies.
#[test]
fn test_koils_merge_at_once() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    std::thread::scope(|scope| {
        for one in 0..3 {
            let path = path.clone();
            scope.spawn(move || {
                let (mut koil, mut history) = (Koil::default(), History::at(Some(path)));
                for i in 0..20 {
                    let mut all = koil.history().to_vec();
                    all.push(applied(1 + one + i * 3, "/a"));
                    all.sort_by_key(|applied| applied.time);
                    koil.set_history(all);
                    history.merge(&mut koil);
                }
                // One that waited for too long, on a busy computer, is
                // brought in by the next.
                while history.last != koil.history() {
                    history.merge(&mut koil);
                }
            });
        }
    });
    let Read::Applies(applies, _) = read(&path) else {
        panic!("it can't be read");
    };
    assert_eq!(60, applies.len());
}

/// A history that couldn't be read is kept for a while from when it was set
/// aside, however old it was, and then goes.
#[test]
fn test_old_broken_goes() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("history.json");
    let broken = temp.path().join("history.json.broken");
    let date = |path: &Path, days: u64| {
        let time = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(time).unwrap();
    };
    // none there
    take_old_broken_of(&path);
    assert!(!path.with_extension("lock").exists());

    fs::write(&path, "[{").unwrap();
    date(&path, 400);
    let mut koil = Koil::default();
    koil.set_history(vec![applied(1, "/a")]);
    History::at(Some(path.clone())).merge(&mut koil);
    take_old_broken_of(&path);
    assert_eq!("[{", fs::read_to_string(&broken).unwrap());
    date(&broken, 29);
    take_old_broken_of(&path);
    assert!(broken.exists());

    // not while another Koil merges, which could set one aside
    date(&broken, 31);
    let held = lock(&path);
    take_old_broken_of(&path);
    assert!(broken.exists());
    drop(held);
    take_old_broken_of(&path);
    assert!(!broken.exists());
    // the history stays, however old
    date(&path, 400);
    take_old_broken_of(&path);
    assert_eq!(Read::Applies(vec![applied(1, "/a")], vec![]), read(&path));
}

/// Whether `value` has all that `sample` has, as it is there: it can have
/// more, a field that came later.
fn has_all(value: &Value, sample: &Value) -> bool {
    match (value, sample) {
        (Value::Object(value), Value::Object(sample)) => (sample.iter())
            .all(|(key, sample)| value.get(key).is_some_and(|value| has_all(value, sample))),
        (Value::Array(value), Value::Array(sample)) => {
            value.len() == sample.len() && value.iter().zip(sample).all(|(v, s)| has_all(v, s))
        }
        _ => value == sample,
    }
}

/// The history as format 1 has it (see docs/formats.md), which users have:
/// if this fails, the format changed, and needs a migration, not another
/// sample.
#[test]
fn test_reads_format_1() {
    let sample = if cfg!(target_os = "macos") {
        include_str!("../../tests/formats/history-1-macos.json")
    } else {
        include_str!("../../tests/formats/history-1-windows.json")
    };
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("history.json"), sample).unwrap();
    let mut koil = Koil::default();
    History::at(Some(temp.path().join(FILE))).merge(&mut koil);
    let (read, sample) = (
        serde_json::to_value(koil.history()).unwrap(),
        serde_json::from_str(sample).unwrap(),
    );
    assert!(has_all(&read, &sample), "{read:#}\nisn't\n{sample:#}");
}

/// As `test_reads_format_1`, for what a Koil that was killed left (see
/// `History::start`), which the update that follows may be the one to read.
#[test]
fn test_reads_running_format_1() {
    let sample = include_str!("../../tests/formats/running-1.jsonl");
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("running-1-1.jsonl"), sample).unwrap();
    let path = temp.path().join(FILE);
    let stopped = stopped(&path);
    let read = serde_json::to_value(&stopped[0].1).unwrap();
    let lines = sample.lines().map(serde_json::from_str);
    let sample = Value::Array(lines.collect::<Result<_, _>>().unwrap());
    assert!(has_all(&read, &sample), "{read:#}\nisn't\n{sample:#}");

    let mut koil = Koil::default();
    History::at(Some(path)).merge(&mut koil);
    let step = Undo::Rename("/Users/me/docs/b.txt".into(), "/Users/me/docs/a.txt".into());
    assert_eq!(vec![step], koil.history()[0].steps);
}
