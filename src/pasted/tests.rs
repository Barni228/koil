use std::path::Path;

use koil_core::{Action, KoilError, Settings};

use super::*;
use crate::archive::tests::zip_of;
use crate::listing::{Target, Updated};

/// A dir with a zip in it, `a.zip`, and a dir, `out`, which koil has open.
fn koil(files: &[(&str, &[u8])]) -> (tempfile::TempDir, Koil) {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join("a.zip"), zip_of(files)).unwrap();
    fs::create_dir(temp.path().join("out")).unwrap();
    fs::write(temp.path().join("out/there"), "there").unwrap();
    let mut koil = Koil::default();
    koil.open(temp.path().join("out")).unwrap();
    (temp, koil)
}

/// The line of the entry `name` of the folder `at` in the zip `zip`, as
/// it's yanked there, with what its icon hides.
fn yanked(zip: &Path, at: &str, name: &str) -> (String, String) {
    let (view, _) = archive::view(zip, at, true).unwrap();
    let i = view.names.iter().position(|n| n == name).unwrap();
    let line = view.text.lines().nth(i).unwrap();
    (line.to_string(), view.hidden[i].text.clone())
}

/// The listing of `koil` with `lines` pasted at its end.
fn paste(koil: &Koil, lines: &[(String, String)]) -> (String, Vec<Hidden>) {
    let rendered = listing::render(koil, &HashMap::new());
    let (mut text, mut hidden) = (rendered.text, rendered.hidden);
    for (line, place) in lines {
        text.push('\n');
        hidden.push(Hidden {
            at: listing::utf16_len(&text),
            icon: line.chars().next().unwrap().to_string(),
            text: place.clone(),
        });
        text += line;
    }
    (text, hidden)
}

/// What an update does with the listing `text`, as `Koil.update` does it.
fn update(pasted: &mut Pasted, koil: &mut Koil, text: &str, mut hidden: Vec<Hidden>) -> Updated {
    let mut unpacking = pasted.unpacking().unwrap();
    let given = unpacking.give_ids(koil, text, &mut hidden);
    pasted.keep(unpacking);
    if let Err(problem) = given {
        return Updated {
            message: problem.message.clone(),
            problems: vec![problem],
            ..Updated::default()
        };
    }
    let path = listing::show_location(koil);
    listing::update(koil, &path, text, &hidden, &Settings::default(), None, None)
}

fn actions(koil: &Koil) -> Vec<String> {
    let mut actions: Vec<String> = (listing::actions(koil).into_iter())
        .map(|line| line.text)
        .collect();
    actions.sort();
    actions
}

/// How many times something was unpacked.
fn unpacked(pasted: &mut Pasted) -> usize {
    fs::read_dir(pasted.temp.path().unwrap()).unwrap().count()
}

#[test]
fn copies() {
    let inner = zip_of(&[("b.txt", b"in both")]);
    let (temp, mut koil) = koil(&[
        ("src/main.rs", b"fn main"),
        ("src/deep/x.txt", b"x"),
        ("src/empty/", b""),
        ("more.mcpack", &inner),
        ("top", b"not it"),
        ("big", &[b'x'; 200_000]),
    ]);
    let (zip, out) = (temp.path().join("a.zip"), temp.path().join("out"));
    let before = fs::read(&zip).unwrap();
    let shown = listing::show_path(&zip);
    let mut pasted = Pasted::default();
    let renamed = |(line, place): (String, String), from: &str, to: &str| {
        assert!(line.ends_with(from));
        (line.replace(from, to), place)
    };
    let lines = [
        yanked(&zip, "src/", "main.rs"),
        renamed(yanked(&zip, "", "src/"), "src/", "new/code/"),
        yanked(&zip, "more.mcpack/", "b.txt"),
        // A zip in it is a file, until it's opened.
        yanked(&zip, "", "more.mcpack"),
        // More than Koil reads into memory.
        yanked(&zip, "", "big"),
    ];
    let (text, hidden) = paste(&koil, &lines);

    // Before the update, they're new entries with nothing wrong, counted
    // as the copies it makes them.
    let checked = listing::check(&koil, &text, &hidden);
    assert_eq!(checked.problems, []);
    assert_eq!(checked.pending.unwrap().text, "5 COPY · 1 ADD");
    let pending = listing::pending_lines(&koil, &text, &hidden, &Default::default());
    assert_eq!(pending.pending, [1, 2, 3, 4, 5]);
    // Enter copies one, rather than creating it.
    let target = listing::target_on_line(&koil, &text, &hidden, 1);
    assert_eq!(
        target,
        Some(Target::Copy {
            path: koil.current_dir().join("main.rs").display().to_string(),
            name: "main.rs".into(),
            from: format!("{shown}/src/main.rs"),
            dir: false,
        })
    );

    let updated = update(&mut pasted, &mut koil, &text, hidden.clone());
    assert!(updated.ok, "{updated:?}");
    let expected = [
        "ADD    new/".to_string(),
        format!("COPY   {shown}/big -> big"),
        format!("COPY   {shown}/more.mcpack -> more.mcpack"),
        format!("COPY   {shown}/more.mcpack/b.txt -> b.txt"),
        format!("COPY   {shown}/src/ -> new/code"),
        format!("COPY   {shown}/src/main.rs -> main.rs"),
    ];
    assert_eq!(actions(&koil), expected);
    // A command changes none of them, so they needn't be made first.
    assert_eq!(
        listing::copies_of(&koil, None, None),
        Ok(Default::default())
    );
    // The hover says where one is from, rather than in Koil's temp dir.
    let ids = listing::render(&koil, &HashMap::new()).hidden;
    let from: Vec<_> = (ids.iter())
        .map(|h| listing::id_path(&koil, &h.text).unwrap())
        .collect();
    assert!(from.contains(&format!("{shown}/src/main.rs")), "{from:?}");
    let main = ids.iter().find(|h| {
        listing::id_path(&koil, &h.text).is_some_and(|path| path.ends_with("/src/main.rs"))
    });
    let main = main.unwrap().text.clone();
    let looks = listing::pasted_looks(&koil, std::slice::from_ref(&main));
    assert_eq!(looks.infos[&main], format!("{shown}/src/"));
    let unpacked_to = koil.path_of(Id(main.parse().unwrap())).unwrap();
    let error = KoilError::ApplyFailed {
        action: Action::Copy(unpacked_to.to_path_buf(), out.join("main.rs")),
        done: 0,
        total: 1,
        partly: false,
        source: io::Error::other("why"),
    };
    let why = listing::describe_apply(&koil, &error);
    assert!(why.contains("a.zip/src/main.rs -> "), "{why}");
    assert!(!why.contains("paste-1"), "{why}");
    // Read again, as after undo, it's unpacked no more.
    assert!(update(&mut pasted, &mut koil, &text, hidden).ok);
    assert_eq!(
        (actions(&koil), unpacked(&mut pasted)),
        (expected.into(), 1)
    );

    koil.apply().unwrap();
    let read = |path: &str| fs::read_to_string(out.join(path)).unwrap();
    assert_eq!(read("main.rs"), "fn main");
    assert_eq!(read("new/code/main.rs"), "fn main");
    assert_eq!(read("new/code/deep/x.txt"), "x");
    assert!(out.join("new/code/empty").is_dir());
    assert_eq!(read("b.txt"), "in both");
    assert_eq!(fs::read(out.join("more.mcpack")).unwrap(), inner);
    assert_eq!(read("big").len(), 200_000);
    assert!(!out.join("top").exists());
    assert_eq!(fs::read(&zip).unwrap(), before);
    // Gone with the window.
    let dir = pasted.temp.path().unwrap();
    drop(pasted);
    assert!(!dir.exists());
}

/// What's pasted again is what the zip has now, or had last.
#[test]
fn zip_changed() {
    let (temp, mut koil) = koil(&[("a", b"old")]);
    let zip = temp.path().join("a.zip");
    let mut pasted = Pasted::default();
    let line = yanked(&zip, "", "a");
    let copy_to = |pasted: &mut Pasted, koil: &mut Koil, name: &str| {
        let line = (line.0.replace("  a", &format!("  {name}")), line.1.clone());
        let (text, hidden) = paste(koil, &[line]);
        let updated = update(pasted, koil, &text, hidden);
        assert!(updated.ok, "{updated:?}");
        koil.apply().unwrap();
        fs::read_to_string(temp.path().join("out").join(name)).unwrap()
    };
    assert_eq!(copy_to(&mut pasted, &mut koil, "one"), "old");
    fs::write(&zip, zip_of(&[("a", b"newer")])).unwrap();
    assert_eq!(copy_to(&mut pasted, &mut koil, "two"), "newer");
    fs::remove_file(&zip).unwrap();
    assert_eq!(copy_to(&mut pasted, &mut koil, "three"), "newer");
    assert_eq!(unpacked(&mut pasted), 2);
}

#[test]
fn cannot() {
    let (temp, mut koil) = koil(&[
        ("a", b"a"),
        ("bad/../../out.txt", b"out"),
        ("..", b"odd name"),
    ]);
    let zip = temp.path().join("a.zip");
    let mut pasted = Pasted::default();
    let shown = listing::show_path(&zip);
    // A folder with a file that goes out of it, on the line it's on, and
    // the one before it isn't kept.
    let lines = [yanked(&zip, "", "a"), yanked(&zip, "", "bad/")];
    let (text, hidden) = paste(&koil, &lines);
    let updated = update(&mut pasted, &mut koil, &text, hidden);
    let why = "Can't unpack `out.txt`: no file here can have its name";
    assert_eq!((updated.ok, updated.message.as_str()), (false, why));
    let problem = &updated.problems[0];
    assert_eq!((problem.line, problem.column), (2, 3));
    assert!(!koil.has_changes());
    assert_eq!(unpacked(&mut pasted), 0);
    // But a file can have any name, as it's given another.
    let (line, place) = yanked(&zip, "", "..");
    let (text, hidden) = paste(&koil, &[(line.replace("..", "fine"), place)]);
    assert!(update(&mut pasted, &mut koil, &text, hidden).ok);
    koil.apply().unwrap();
    let fine = fs::read_to_string(temp.path().join("out/fine")).unwrap();
    assert_eq!(fine, "odd name");
    // Stopped, it leaves nothing.
    let (text, mut hidden) = paste(&koil, &[yanked(&zip, "", "a")]);
    let mut unpacking = pasted.unpacking().unwrap();
    unpacking
        .stop
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(unpacking.give_ids(&mut koil, &text, &mut hidden).is_err());
    assert_eq!(unpacked(&mut pasted), 1);
    // An update never makes one empty.
    let path = listing::show_location(&koil);
    let updated = listing::update(
        &mut koil,
        &path,
        &text,
        &hidden,
        &Settings::default(),
        None,
        None,
    );
    assert_eq!(updated.message, "Koil can't copy this out of its zip");
    assert!(!koil.has_changes());
    // The zip is gone.
    fs::remove_file(&zip).unwrap();
    let updated = update(&mut pasted, &mut koil, &text, hidden);
    let why = format!("Can't copy `{shown}/a`: its zip isn't there any more");
    assert_eq!((updated.ok, updated.message), (false, why));
}

/// What appears on disk with the name of one pasted isn't taken for it.
#[test]
fn appeared() {
    let (temp, mut koil) = koil(&[("a", b"mine")]);
    let (text, hidden) = paste(&koil, &[yanked(&temp.path().join("a.zip"), "", "a")]);
    fs::write(temp.path().join("out/a"), "theirs").unwrap();
    let synced = listing::sync(
        &mut koil,
        &HashMap::new(),
        &text,
        &hidden,
        &listing::Steps::default(),
    );
    assert!(synced.questions.is_empty());
    let [edit] = synced.merge.edits.as_slice() else {
        panic!("{synced:?}");
    };
    assert_eq!(edit.start, edit.end, "a line of its own");
    assert!(edit.text.contains("  a"));
}

/// Each shell command's dir is a new one, apart from what's pasted.
#[test]
fn for_commands() {
    let mut pasted = Pasted::default();
    let first = pasted.for_command().unwrap();
    fs::create_dir(&first).unwrap();
    let paste = pasted.unpacking().unwrap().into;
    let second = pasted.for_command().unwrap();
    assert!(!second.exists() && !paste.exists());
    assert!(first != second && second != paste);
}

/// Files copied in Finder paste as lines that copy them, from where they
/// are, and one that's listed is that entry, however its path was given.
#[test]
fn copied_files() {
    let (temp, mut koil) = koil(&[("a", b"a")]);
    let root = koil.current_dir().parent().unwrap().to_path_buf();
    fs::create_dir_all(root.join("from/dir/sub")).unwrap();
    fs::write(root.join("from/a.txt"), "a").unwrap();
    fs::write(root.join("from/dir/b"), "b").unwrap();
    // as the temp dir has it, through a symlink on macOS
    let given = ["from/a.txt", "from/dir/", "out/there"].map(|name| temp.path().join(name));
    let disk = root.ancestors().last().unwrap().to_path_buf();
    let files = as_on_disk(&koil, &[given.as_slice(), &[disk]].concat());
    let expected = [
        ("from/a.txt", false),
        ("from/dir", true),
        ("out/there", false),
    ];
    assert_eq!(files, expected.map(|(name, dir)| (root.join(name), dir)));

    let there = koil.id_of(&root.join("out/there")).unwrap();
    let lines = listing::copy_lines(&mut koil, files);
    let names: Vec<&str> = lines
        .text
        .lines()
        .map(|l| l.split_once("  ").unwrap().1)
        .collect();
    assert_eq!(names, ["a.txt", "dir/", "there"]);
    assert!(lines.text.ends_with('\n') && lines.message.is_empty());
    assert_eq!(lines.hidden[2].text, there.0.to_string());
    // again, they're the same entries
    let again = as_on_disk(&koil, &given);
    assert_eq!(listing::copy_lines(&mut koil, again), lines);

    let pasted = lines.text.lines().zip(&lines.hidden).take(2);
    let pasted: Vec<_> = pasted
        .map(|(line, h)| (line.to_string(), h.text.clone()))
        .collect();
    let (text, hidden) = paste(&koil, &pasted);
    assert!(update(&mut Pasted::default(), &mut koil, &text, hidden).ok);
    koil.apply().unwrap();
    for file in [
        "out/a.txt",
        "out/dir/b",
        "out/there",
        "from/a.txt",
        "from/dir/b",
    ] {
        assert!(root.join(file).is_file(), "{file}");
    }
    assert!(root.join("out/dir/sub").is_dir());
}

/// Files cut in Explorer, or pasted with Cmd+Option+V, are moved, while a
/// line of theirs is there: without one they stay where they are. One in
/// the open dir already isn't pasted.
#[test]
fn moved_files() {
    let (temp, mut koil) = koil(&[("a", b"a")]);
    let root = koil.current_dir().parent().unwrap().to_path_buf();
    fs::create_dir_all(root.join("from/dir")).unwrap();
    for file in ["from/a.txt", "from/dir/b"] {
        fs::write(root.join(file), file).unwrap();
    }
    let given = ["from/a.txt", "out/there", "from/dir"].map(|name| temp.path().join(name));
    let files = as_on_disk(&koil, &given);
    let lines = listing::copy_lines(&mut koil, files);
    let moving = listing::moving_lines(&koil, &lines.text, &lines.hidden);
    assert_eq!(moving.message, "`there` is already here");
    let names: Vec<&str> = (moving.text.lines())
        .map(|l| l.split_once("  ").unwrap().1)
        .collect();
    assert_eq!(names, ["a.txt", "dir/"]);
    let pasted: Vec<_> = (moving.text.lines().zip(&moving.hidden))
        .map(|(line, h)| (line.to_string(), h.text.clone()))
        .collect();
    let (text, hidden) = paste(&koil, &pasted);
    assert!(update(&mut Pasted::default(), &mut koil, &text, hidden).ok);
    let moves = actions(&koil);
    assert_eq!(moves.len(), 2, "{moves:?}");
    assert!(
        moves.iter().all(|line| line.starts_with("MOVE ")),
        "{moves:?}"
    );

    // a line taken away: that one stays
    let (text, hidden) = paste(&koil, &[]);
    let line = text
        .lines()
        .position(|line| line.ends_with("a.txt"))
        .unwrap();
    let start = text
        .split('\n')
        .take(line)
        .map(|l| listing::utf16_len(l) + 1)
        .sum();
    let left: Vec<&str> = (text.split('\n').enumerate())
        .filter_map(|(i, l)| (i != line).then_some(l))
        .collect();
    let gone = listing::utf16_len(text.split('\n').nth(line).unwrap()) + 1;
    let hidden = (hidden.into_iter().filter(|h| h.at != start))
        .map(|h| Hidden {
            at: if h.at > start { h.at - gone } else { h.at },
            ..h
        })
        .collect();
    assert!(update(&mut Pasted::default(), &mut koil, &left.join("\n"), hidden).ok);
    let moves = actions(&koil);
    assert!(
        matches!(&moves[..], [one] if one.starts_with("MOVE ")),
        "{moves:?}"
    );

    let ran: Vec<Action> = koil.compute_actions();
    koil.apply().unwrap();
    assert!(root.join("from/a.txt").is_file() && !root.join("out/a.txt").exists());
    assert!(root.join("out/dir/b").is_file() && !root.join("from/dir").exists());
    // the clipboard has nothing left once all of it was moved
    assert!(all_moved(&koil, &given[2..], &ran));
    assert!(!all_moved(&koil, &given, &ran));
    assert!(!all_moved(&koil, &[], &ran));
    // another of its name
    assert!(!all_moved(&koil, &[root.join("out/dir")], &ran));
}

/// An accent is written as on disk, where macOS finds the file however it's
/// written.
#[cfg(target_os = "macos")]
#[test]
fn copied_files_with_accents() {
    let (_temp, koil) = koil(&[("a", b"a")]);
    let dir = koil.current_dir().to_path_buf();
    let (one, two) = ("\u{e9}t\u{e9}", "e\u{301}te\u{301}");
    for (made, given) in [(one, two), (two, one), (one, one)] {
        fs::write(dir.join(made), "").unwrap();
        // another name of the same file
        fs::hard_link(dir.join(made), dir.join("other")).unwrap();
        let files = as_on_disk(&koil, &[dir.join(given), dir.join("other")]);
        let found = |i: usize| files[i].0.file_name().unwrap().to_str().unwrap();
        assert!([made, "other"].contains(&found(0)) && found(1) == "other");
        fs::remove_file(dir.join("other")).unwrap();
        let files = as_on_disk(&koil, &[dir.join(given)]);
        assert_eq!(files, [(dir.join(made), false)]);
        fs::remove_file(dir.join(made)).unwrap();
    }
}
