use std::ffi::{OsStr, OsString};
use std::fs;
use std::time::Duration;

use koil_core::{Entry, Koil, Settings, Sort, SortBy};
use tempfile::TempDir;

use super::*;
use crate::sizes::DirSizes;

/// The listing, with none of its dirs' sizes counted.
fn render(koil: &Koil) -> Rendered {
    super::render(koil, &DirSizes::new())
}

/// [`super::sync`], with none of the dirs' sizes counted.
fn sync(koil: &mut Koil, text: &str, hidden: &[Hidden]) -> Synced {
    sync_steps(koil, text, hidden, &Steps::default())
}

fn sync_steps(koil: &mut Koil, text: &str, hidden: &[Hidden], steps: &Steps) -> Synced {
    super::sync(koil, &DirSizes::new(), text, hidden, steps)
}

/// The lines of entries applying would change (see [`pending_lines`]).
fn pending(koil: &Koil, text: &str, hidden: &[Hidden]) -> Vec<usize> {
    pending_lines(koil, text, hidden, &HashSet::new()).pending
}

/// `name` (with `/` between its parts) in the dir `koil` has open, as QML
/// takes a path: with `\` on Windows.
fn path_in(koil: &Koil, name: &str) -> String {
    let mut path = koil.current_dir().to_path_buf();
    path.extend(name.split('/'));
    unicode(&path).unwrap()
}

/// The lines of what applying would do.
fn action_texts(koil: &Koil) -> Vec<String> {
    actions(koil).into_iter().map(|line| line.text).collect()
}

/// A temp dir with `dir/`, `.hidden`, `file.rs` and `notes`, and a Koil that
/// has it open.
fn koil() -> (TempDir, Koil) {
    koil_with(&["dir"], &[".hidden", "file.rs", "notes"])
}

/// A temp dir with `dirs` (and the dirs they're in) and the empty files
/// `files`, each with a key of its own (see `own_key`), and a Koil that has
/// it open.
fn koil_with(dirs: &[&str], files: &[&str]) -> (TempDir, Koil) {
    let temp = tempfile::tempdir().unwrap();
    for dir in dirs {
        fs::create_dir_all(temp.path().join(dir)).unwrap();
    }
    for file in files {
        fs::write(temp.path().join(file), "").unwrap();
    }
    let made: HashSet<&Path> = (dirs.iter().chain(files))
        .flat_map(|path| Path::new(path).ancestors())
        .filter(|path| !path.as_os_str().is_empty())
        .collect();
    for path in made {
        own_key(&temp.path().join(path));
    }
    let mut koil = Koil::default();
    koil.open(temp.path()).unwrap();
    (temp, koil)
}

/// Gives what was made at `path` a creation time of its own on Windows,
/// which is how koil-core's sync knows a file there (its `FileKey`): files
/// made in the same tick of the clock get the same one, and a key two
/// files share is never followed, so a test that renames one on disk had
/// it taken for gone and new, most of the time (`test_sync_asks`).
pub(super) fn own_key(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
        use std::sync::atomic::{AtomicU64, Ordering};
        use std::time::SystemTime;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
        };
        static MADE: AtomicU64 = AtomicU64::new(0);
        // A millisecond apart, in 2020, so nothing else made by then has it.
        let made = MADE.fetch_add(1, Ordering::Relaxed);
        let created = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        let times = fs::FileTimes::new().set_created(created + Duration::from_millis(made));
        // Opening a dir takes FILE_FLAG_BACKUP_SEMANTICS.
        let file = fs::OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .unwrap();
        file.set_times(times).unwrap();
    }
    #[cfg(not(windows))]
    let _ = path;
}

/// `hidden` is what koil-core's listing leaves out without hidden entries.
#[test]
fn test_hidden() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path();
    let names = ["plain", ".dot", "attribute", ".dir"];
    for name in &names[..3] {
        fs::write(path.join(name), "").unwrap();
    }
    fs::create_dir(path.join(".dir")).unwrap();
    #[cfg(windows)]
    {
        let attrib = std::process::Command::new("attrib")
            .arg("+h")
            .arg(path.join("attribute"))
            .status()
            .unwrap();
        assert!(attrib.success());
    }
    let mut koil = Koil::default();
    koil.open(path).unwrap();
    let listed: Vec<PathBuf> = koil.listing().into_iter().map(|e| e.name).collect();
    for name in names {
        let shown = listed.contains(&PathBuf::from(name));
        assert_eq!(hidden(&path.join(name)), !shown, "{name}");
    }
    assert_eq!(hidden(&path.join("attribute")), cfg!(windows));
    // a dir's, written with a `/` after it
    assert!(hidden(&path.join(".dir/")));
    assert!(!hidden(&path.join("gone")));
}

/// Updates the listing as it's rendered, with `path` in the path field,
/// opening `open`.
/// [`super::update`], with no words to find.
fn update(
    koil: &mut Koil,
    path: &str,
    text: &str,
    hidden: &[Hidden],
    settings: &Settings,
    open: Option<&str>,
) -> Updated {
    super::update(koil, path, text, hidden, settings, open, None)
}

/// Finds `words` in the dir `path`, as the path field does with them.
fn navigate_finding(koil: &mut Koil, path: &str, words: &str, settings: &Settings) -> Updated {
    let rendered = render(koil);
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    super::update(koil, path, text, hidden, settings, None, Some(words))
}

fn navigate(koil: &mut Koil, path: &str, settings: &Settings, open: Option<&str>) -> Updated {
    let rendered = render(koil);
    update(koil, path, &rendered.text, &rendered.hidden, settings, open)
}

/// The rendered listing with each line changed by `edit`, which gets the
/// line's name and returns the new lines, or `None` to remove it. The hidden
/// texts stay with their lines, and go with a copy of a line too (a line of
/// the new ones that starts with its icon, as `yyp` pastes it).
fn edited(
    rendered: &Rendered,
    edit: impl Fn(&str, &str) -> Option<String>,
) -> (String, Vec<Hidden>) {
    let mut text = String::new();
    let mut hidden = Vec::new();
    let mut old_at = 0;
    for (line, name) in rendered.text.split('\n').zip(&rendered.names) {
        let h = rendered.hidden.iter().find(|h| h.at == old_at);
        for new in edit(line, name).iter().flat_map(|new| new.split('\n')) {
            if !text.is_empty() {
                text.push('\n');
            }
            // An icon keeps its hidden text if the line still starts with it.
            if let Some(h) = h
                && new.starts_with(&h.icon)
            {
                hidden.push(Hidden {
                    at: utf16_len(&text),
                    ..h.clone()
                });
            }
            text.push_str(new);
        }
        old_at += utf16_len(line) + 1;
    }
    (text, hidden)
}

/// Updates with the path that's open.
fn update_listing(koil: &mut Koil, text: &str, hidden: &[Hidden]) -> Updated {
    let settings = koil.settings().clone();
    let path = show_location(koil);
    update(koil, &path, text, hidden, &settings, None)
}

#[test]
fn test_render() {
    let (_temp, koil) = koil();
    let rendered = render(&koil);
    let lines: Vec<&str> = rendered.text.split('\n').collect();
    assert_eq!(rendered.path, show_path(koil.current_dir()));
    assert_eq!(rendered.names, ["dir/", "file.rs", "notes"]);
    // dirs first, each line an icon, two spaces and the name
    assert_eq!(lines.len(), 3);
    for (line, name) in lines.iter().zip(&rendered.names) {
        let icon = line.chars().next().unwrap();
        assert!(is_private_use(icon), "{line}");
        assert_eq!(&line[icon.len_utf8()..], format!("  {name}"));
    }
    // each icon hides its entry's ID
    assert_eq!(rendered.hidden.len(), 3);
    for (h, entry) in rendered.hidden.iter().zip(koil.listing()) {
        let utf16: Vec<u16> = rendered.text.encode_utf16().collect();
        let icon: Vec<u16> = h.icon.encode_utf16().collect();
        assert_eq!(&utf16[h.at..h.at + icon.len()], icon.as_slice());
        assert_eq!(h.text, entry.id.unwrap().0.to_string());
    }
    assert_eq!(rendered.colors.len(), 3);
}

#[test]
fn test_icon_by_name() {
    // Only its `/` makes it a dir's, not what's on disk: the tests run in
    // the crate, which has a `src` dir.
    assert!(Path::new("src").is_dir());
    assert_eq!(icon("src").0, FILE_ICON);
    let dir = icon("src/").0;
    assert_ne!(dir, FILE_ICON);
    assert_eq!(icon("target/").0, dir);
    assert_eq!(icon("main.rs").0, icon("lib.rs").0);
    assert_ne!(icon("main.rs").0, FILE_ICON);
    // Nor has it a file type's, or a file's, that is named as it is.
    for name in ["sub/", "lib/", "go/", "c/", "bin/", "git/", "build/"] {
        assert_eq!(icon(name), icon("src/"), "{name}");
    }
    assert_ne!(icon("lib").0, dir);
    // The one name devicons has for a dir.
    assert_ne!(icon("node_modules/").0, dir);
}

#[test]
fn test_pending_color_apart() {
    // devicons' white and near-white icons, and its darkest light ones
    assert_eq!(apart("#ffffff", true), "#cccccc");
    assert_eq!(apart("#fff2f2", true), "#ccc2c2");
    assert_eq!(apart("#ffffcd", true), "#cccca4");
    assert_eq!(apart("#2f2f2f", false), "#585858");
    assert_eq!(apart("#000000", false), "#333333");
    // the rest stay
    assert_eq!(apart("#c8c8c8", true), "#c8c8c8");
    assert_eq!(apart("#ffffff", false), "#ffffff");
    assert_eq!(apart("#000000", true), "#000000");
    assert_eq!(apart("#e44d26", true), "#e44d26");
    assert_eq!(apart("not a color", true), "not a color");

    // files devicons gives white icons
    let (_temp, koil) = koil_with(&[], &["vercel.json", "gtkrc", "board.kicad_pcb"]);
    assert_eq!(icon("vercel.json").1[0], "#cccccc");
    let rendered = render(&koil);
    assert_eq!(rendered.pending_color, PENDING_COLOR);
    for colors in rendered.colors.values() {
        assert_ne!(colors[0], PENDING_COLOR[0]);
        assert_ne!(colors[1], PENDING_COLOR[1]);
    }
}

#[test]
fn test_pending_lines() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    assert!(pending(&koil, &rendered.text, &rendered.hidden).is_empty());

    // file.rs renamed, notes copied as notes2, and a new file
    let lines: Vec<&str> = rendered.text.split('\n').collect();
    let text = [
        lines[0].to_string(),
        lines[1].replace("file.rs", "main.rs"),
        lines[2].to_string(),
        lines[2].replace("notes", "notes2"),
        "new.txt".to_string(),
    ]
    .join("\n");
    // Each line's icon keeps the ID of the line it came from.
    let ids = [Some(0), Some(1), Some(2), Some(2), None];
    let mut hidden = Vec::new();
    let mut at = 0;
    for (line, id) in text.split('\n').zip(ids) {
        if let Some(id) = id {
            hidden.push(Hidden {
                at,
                ..rendered.hidden[id].clone()
            });
        }
        at += utf16_len(line) + 1;
    }
    assert_eq!(pending(&koil, &text, &hidden), [1, 3, 4]);

    // still pending once koil has read them, until they're applied
    let updated = update_listing(&mut koil, &text, &hidden);
    assert!(updated.ok, "{updated:?}");
    let rendered = render(&koil);
    let lines = pending(&koil, &rendered.text, &rendered.hidden);
    let mut names: Vec<&str> = lines.iter().map(|&l| rendered.names[l].as_str()).collect();
    names.sort();
    assert_eq!(names, ["main.rs", "new.txt", "notes2"]);

    // an entry pasted into another dir is moved there
    let path = show_location(&koil);
    let updated = update(
        &mut koil,
        &path,
        &rendered.text,
        &rendered.hidden,
        &Settings::default(),
        Some("dir"),
    );
    assert!(updated.ok, "{updated:?}");
    let notes = rendered.names.iter().position(|n| n == "notes").unwrap();
    let line = rendered.text.split('\n').nth(notes).unwrap();
    let h = rendered
        .hidden
        .iter()
        .find(|h| h.text == hidden[2].text)
        .unwrap();
    let moved = [Hidden { at: 0, ..h.clone() }];
    assert_eq!(pending(&koil, line, &moved), [0]);
}

/// A symlink's target as it's written, after its line, and broken if
/// nothing's there; and files that can be run, whose lines are green
/// wherever they're moved or copied.
#[cfg(unix)]
#[test]
fn test_looks() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (temp, mut koil) = koil_with(&["dir"], &["run.sh", "text"]);
    let path = temp.path();
    fs::set_permissions(path.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    symlink("dir", path.join("to-dir")).unwrap();
    symlink("gone", path.join("broken")).unwrap();
    symlink(path.join("text"), path.join("absolute")).unwrap();
    let settings = Settings::default();
    assert!(navigate(&mut koil, &path.to_string_lossy(), &settings, None).ok);
    let rendered = render(&koil);
    let id_of = |name: &str| {
        let line = rendered.names.iter().position(|n| n == name).unwrap();
        let ls = rendered
            .text
            .split('\n')
            .take(line)
            .map(|l| utf16_len(l) + 1)
            .sum::<usize>();
        rendered
            .hidden
            .iter()
            .find(|h| h.at == ls)
            .unwrap()
            .text
            .clone()
    };
    let link = |target: &str, broken| LinkTarget {
        target: target.to_string(),
        broken,
    };
    let links = &rendered.looks.links;
    assert_eq!(links.get(&id_of("to-dir/")), Some(&link("dir", false)));
    assert_eq!(links.get(&id_of("broken")), Some(&link("gone", true)));
    let absolute = show_path(&path.join("text"));
    assert_eq!(links.get(&id_of("absolute")), Some(&link(&absolute, false)));
    assert_eq!(links.len(), 3);
    // Without asking the disk, it's all there but these.
    let read = render_read(&koil, &DirSizes::new());
    assert_eq!((&read.path, &read.text), (&rendered.path, &rendered.text));
    assert_eq!(
        (&read.hidden, &read.names),
        (&rendered.hidden, &rendered.names)
    );
    assert_eq!(read.colors, rendered.colors);
    assert!(read.looks.links.is_empty() && read.looks.files.is_empty());
    let executables = &rendered.looks.executables;
    let run = Id(id_of("run.sh").parse().unwrap());
    assert_eq!(executables.iter().collect::<Vec<_>>(), [&run]);
    // a dir isn't one, though it can be entered
    assert!(fs::metadata(path.join("dir")).unwrap().permissions().mode() & 0o111 != 0);
    // every file, for the watcher to tell a chmod from a write
    let real = |name: &str| fs::canonicalize(path.join(name)).unwrap();
    let files = &rendered.looks.files;
    assert_eq!(files.get(&real("run.sh")), Some(&true));
    assert_eq!(files.get(&real("text")), Some(&false));
    assert_eq!(files.len(), 2);
    assert!(runs(&path.join("run.sh")));
    assert!(!runs(&path.join("text")) && !runs(&path.join("dir")) && !runs(&path.join("gone")));

    let lines = pending_lines(&koil, &rendered.text, &rendered.hidden, executables);
    let line = rendered.names.iter().position(|n| n == "run.sh").unwrap();
    assert_eq!(lines.executable, [line]);
    // renamed and copied, it's still the file
    let run_line = rendered.text.lines().nth(line).unwrap();
    let icon = run_line.chars().next().unwrap().to_string();
    let hidden = |at| Hidden {
        at,
        icon: icon.clone(),
        text: run.0.to_string(),
    };
    let text = format!("{icon}  go.sh\n{icon}  run.sh");
    let second = utf16_len(&format!("{icon}  go.sh\n"));
    let lines = pending_lines(&koil, &text, &[hidden(0), hidden(second)], executables);
    assert_eq!(lines.executable, [0, 1]);
    assert_eq!(lines.pending, [0]);

    // and sync finds them too
    let synced = sync(&mut koil, &rendered.text, &rendered.hidden);
    assert_eq!(synced.looks.links, rendered.looks.links);
    assert_eq!(synced.looks.executables, rendered.looks.executables);

    // The scratchpad shows the same of those pasted there, and of one
    // that isn't in the open dir, the dir it's in.
    let ids = ["to-dir/", "run.sh", "text"].map(id_of);
    let mut pasted = pasted_looks(&koil, &ids);
    assert!(pasted.infos.is_empty());
    assert_eq!(pasted.links.get(&ids[0]), Some(&link("dir", false)));
    assert_eq!(pasted.links.len(), 1);
    assert_eq!(pasted.executable, [ids[1].clone()]);
    let dir = path.join("dir").to_string_lossy().into_owned();
    assert!(navigate(&mut koil, &dir, &settings, None).ok);
    pasted = pasted_looks(&koil, &ids);
    let above = slashed(show_path(&fs::canonicalize(path).unwrap()), true);
    let infos: HashMap<_, _> = ids.iter().map(|id| (id.clone(), above.clone())).collect();
    assert_eq!(pasted.infos, infos);
    assert_eq!(pasted.executable, [ids[1].clone()]);
    // where they're from is known without the disk
    let from = PastedLooks {
        infos,
        ..PastedLooks::default()
    };
    assert_eq!(pasted_from(&koil, &ids), from);
    assert_eq!(
        pasted_looks(&koil, &["x".to_string(), "99999".to_string()]),
        PastedLooks::default()
    );
}

/// Where what's pasted is from is known without the disk, which a share may
/// not answer: also once it's gone.
#[test]
fn test_pasted_from() {
    let (temp, mut koil) = koil();
    let settings = koil.settings().clone();
    let rendered = render(&koil);
    let line = (rendered.names.iter()).position(|name| name == "file.rs");
    let ids = [rendered.hidden[line.unwrap()].text.clone()];
    let dir = show_path(koil.current_dir());
    assert_eq!(pasted_from(&koil, &ids), PastedLooks::default());
    assert!(navigate(&mut koil, &format!("{dir}/dir"), &settings, None).ok);
    fs::remove_file(temp.path().join("file.rs")).unwrap();
    let infos = HashMap::from([(ids[0].clone(), slashed(dir, true))]);
    let from = PastedLooks {
        infos,
        ..PastedLooks::default()
    };
    assert_eq!(pasted_from(&koil, &ids), from);
}

/// A dir with enough entries to read them on threads (see `read_all`):
/// each is what it is, wherever its thread read it.
#[cfg(unix)]
#[test]
fn test_looks_many() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let names: Vec<String> = (0..5000).map(|i| format!("f{i:04}")).collect();
    let files: Vec<&str> = names.iter().map(String::as_str).collect();
    let (temp, mut koil) = koil_with(&["dir"], &files);
    let path = temp.path();
    let runs = |i: usize| i % 7 == 3;
    for (_, name) in names.iter().enumerate().filter(|&(i, _)| runs(i)) {
        fs::set_permissions(path.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    // a link last, in the last thread's part
    symlink("f0003", path.join("f4999z")).unwrap();
    assert!(
        navigate(
            &mut koil,
            &path.to_string_lossy(),
            &Settings::default(),
            None
        )
        .ok
    );
    let rendered = render(&koil);
    let entries = koil.listing();
    assert_eq!(entries.len(), 5002);
    let id_of = |name: &str| {
        entries
            .iter()
            .find(|e| e.name == Path::new(name))
            .unwrap()
            .id
            .unwrap()
    };
    let mut executables: Vec<Id> = rendered.looks.executables.iter().copied().collect();
    executables.sort();
    let mut expected: Vec<Id> = (0..names.len())
        .filter(|&i| runs(i))
        .map(|i| id_of(&names[i]))
        .collect();
    expected.sort();
    assert_eq!(executables, expected);
    assert_eq!(rendered.looks.files.len(), 5000);
    let link = LinkTarget {
        target: "f0003".to_string(),
        broken: false,
    };
    let links: Vec<_> = rendered.looks.links.iter().collect();
    assert_eq!(links, [(&id_of("f4999z").0.to_string(), &link)]);
    // the dir is no file
    assert!(!rendered.looks.files.keys().any(|p| p.ends_with("dir")));
}

/// What a dir with many files is read for is what's asked of each alone, on
/// Windows, a junction too, which is a link there.
#[test]
fn test_looks_of_many() {
    let names: Vec<String> = (0..150).map(|i| format!("f{i:03}")).collect();
    let files: Vec<&str> = names.iter().map(String::as_str).collect();
    let (temp, mut koil) = koil_with(&["dir", "to"], &files);
    let link = temp.path().join("link");
    #[cfg(unix)]
    std::os::unix::fs::symlink(temp.path().join("to"), &link).unwrap();
    #[cfg(windows)]
    {
        let mut command = std::process::Command::new("cmd");
        let command = command.args(["/c", "mklink", "/J"]);
        let made = command.arg(&link).arg(temp.path().join("to")).output();
        assert!(made.unwrap().status.success());
    }
    koil.refresh().unwrap();
    let ids: Vec<Id> = koil.listing().iter().filter_map(|e| e.id).collect();
    assert_eq!(ids.len(), 153);
    let all = looks(&koil, ids.iter().copied());
    assert_eq!((all.files.len(), all.links.len()), (150, 1));
    let mut each = Looks::default();
    for id in ids {
        let one = looks(&koil, [id]);
        each.links.extend(one.links);
        each.files.extend(one.files);
        each.executables.extend(one.executables);
    }
    assert_eq!(all.links, each.links);
    assert_eq!(all.files, each.files);
    assert_eq!(all.executables, each.executables);
}

#[test]
fn test_parse_rendered() {
    let (_temp, koil) = koil();
    let rendered = render(&koil);
    let parsed = parse(&rendered.text, &rendered.hidden);
    assert_eq!(parsed.problems, []);
    assert_eq!(parsed.entries, koil.listing());
    // the names start after the icon and two spaces
    assert_eq!(parsed.spots, [(0, 3), (1, 3), (2, 3)]);
}

#[test]
fn test_render_empty() {
    let (_temp, koil) = koil_with(&[], &[]);
    let rendered = render(&koil);
    assert_eq!(rendered.text, "");
    assert_eq!(rendered.names, Vec::<String>::new());
    assert_eq!(parse(&rendered.text, &rendered.hidden).entries, []);
}

#[test]
fn test_parse_new_entries() {
    let text = "  new.txt  \n\n\u{f016}  icon but no ID\nsub/dir/";
    let parsed = parse(text, &[]);
    assert_eq!(parsed.problems, []);
    let new = |name: &str, is_dir| Entry {
        id: None,
        name: name.into(),
        is_dir,
    };
    assert_eq!(
        parsed.entries,
        [
            new("new.txt", false),
            new("icon but no ID", false),
            new("sub/dir", true),
        ]
    );
    assert_eq!(parsed.spots, [(0, 2), (2, 3), (3, 0)]);
}

#[test]
fn test_parse_not_an_id() {
    let hidden = [Hidden {
        at: 5,
        icon: "\u{f016}".into(),
        text: "Poppy".into(),
    }];
    let parsed = parse("new/\n\u{f016}  file", &hidden);
    assert_eq!(parsed.problems[0].line, 1);
    assert_eq!(
        parsed.problems[0].message,
        "The icon hides `Poppy`, which isn't an ID"
    );
    assert_eq!(parsed.entries.len(), 1);
}

/// An entry yanked in a zip is new until it's unpacked (see pasted.rs), and
/// a dir if it's one there, whatever it's named.
#[test]
fn test_parse_zipped() {
    let new = |name: &str, is_dir| Entry {
        id: None,
        name: name.into(),
        is_dir,
    };
    let zipped = |at: usize, text: &str| Hidden {
        at,
        icon: "\u{f016}".into(),
        text: text.into(),
    };
    let hidden = [
        zipped(4, "zip:~/a.zip/b.txt"),
        zipped(13, "zip:~/a.zip/src/"),
    ];
    let parsed = parse("new\n\u{f016}  b.txt\n\u{f016}  lib", &hidden);
    assert_eq!(parsed.problems, []);
    assert_eq!(
        parsed.entries,
        [new("new", false), new("b.txt", false), new("lib", true)]
    );
    assert_eq!(parsed.spots, [(0, 0), (1, 3), (2, 3)]);
    let places: Vec<(usize, &str)> = (parsed.zipped.iter())
        .map(|z| (z.entry, z.place.as_str()))
        .collect();
    assert_eq!(places, [(1, "~/a.zip/b.txt"), (2, "~/a.zip/src/")]);
}

/// Lines pasted to move their entries: those with an ID have one that
/// moves, others are as they were, and what's in the open dir already is
/// left out, the lines after it with their icons where they are then.
#[test]
fn test_moving_lines() {
    let (temp, mut koil) = koil_with(&["to", "from"], &["to/here", "from/a", "from/b"]);
    koil.open(temp.path().join("to")).unwrap();
    let dir = koil.current_dir().to_path_buf();
    let from = dir.parent().unwrap().join("from");
    let paths = ["a", "b"].map(|name| from.join(name));
    let [a, b] = koil.ids_for(paths.to_vec())[..] else {
        panic!("an ID each");
    };
    let here = koil.id_of(&dir.join("here")).unwrap();
    let hidden = |at, text: String| Hidden {
        at,
        icon: "\u{f15b}".to_string(),
        text,
    };
    let text = "\u{f15b}  here\n\u{f15b}  a\nnew\n\u{f15b}  zipped\n \u{f15b}  b\n";
    let given = [
        hidden(0, here.0.to_string()),
        hidden(8, a.0.to_string()),
        hidden(17, "zip:/x.zip/zipped".to_string()),
        hidden(28, b.0.to_string()),
    ];
    let lines = moving_lines(&koil, text, &given);
    assert_eq!(lines.text, text[text.find('\n').unwrap() + 1..]);
    let expected = [
        hidden(0, a.moving().0.to_string()),
        hidden(9, "zip:/x.zip/zipped".to_string()),
        hidden(20, b.moving().0.to_string()),
    ];
    assert_eq!(lines.hidden, expected);
    assert_eq!(lines.message, "`here` is already here");
    // they're the same files to all that asks what's on a line
    let moving = &lines.hidden[0].text;
    assert_eq!(id_path(&koil, moving), id_path(&koil, &a.0.to_string()));
    // again, they stay so
    assert_eq!(moving_lines(&koil, &lines.text, &expected).hidden, expected);

    let only = moving_lines(&koil, "\u{f15b}  here\n", &given[..1]);
    assert_eq!((only.text.as_str(), only.hidden.len()), ("", 0));
    assert_eq!(only.message, "`here` is already here");
    let twice = "\u{f15b}  here\n\u{f15b}  here\n";
    let given = [0, 8].map(|at| hidden(at, here.0.to_string()));
    assert_eq!(
        moving_lines(&koil, twice, &given).message,
        "They're already here"
    );
    assert_eq!(moving_lines(&koil, "text\n", &[]).text, "text\n");
}

/// How many of each kind of change an apply or undo made, most first, and
/// where their words are, from where they start in its message.
#[test]
fn test_kinds() {
    let actions = [
        Action::DeleteFile("a".into()),
        Action::Copy("a".into(), "b".into()),
        Action::Rename("c".into(), "d".into()),
        Action::DeleteDir("e".into()),
        Action::Rename("f".into(), "g".into()),
        Action::DeleteFile("h".into()),
    ];
    let (text, words) = kinds(&action_kinds(&actions), 20);
    assert_eq!(text, "3 DELETE · 2 MOVE · 1 COPY");
    assert_eq!(words, [[22, 6], [33, 4], [42, 4]]);
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let word =
        |[start, length]: [usize; 2]| String::from_utf16(&utf16[start - 20..][..length]).unwrap();
    let found: Vec<String> = words.iter().copied().map(word).collect();
    assert_eq!(found, ["DELETE", "MOVE", "COPY"]);
    assert_eq!(kinds(&[], 0), (String::new(), Vec::new()));
    // an undo's, as the undo history lists its steps
    let steps = [
        Undo::Rename("d".into(), "c".into()),
        Undo::Trash("b".into()),
        Undo::Lost("a".into()),
        Undo::Trash("i".into()),
    ];
    let (text, words) = kinds(&undo_kinds(&steps), 0);
    assert_eq!(text, "2 TRASH · 1 MOVE · 1 RESTORE");
    assert_eq!(words, [[2, 5], [12, 4], [21, 7]]);
}

#[test]
fn test_update_actions() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "file.rs" => Some(line.replace("file.rs", "main.rs")),
        "notes" => None,
        "dir/" => Some(format!("{line}\nnew/inside.txt")),
        _ => Some(line.to_string()),
    });
    let updated = update_listing(&mut koil, &text, &hidden);
    assert!(updated.ok, "{updated:?}");
    assert!(!updated.moved);
    let mut actions = action_texts(&koil);
    actions.sort();
    assert_eq!(
        actions,
        [
            "ADD    new/",
            "ADD    new/inside.txt",
            "DELETE notes",
            "MOVE   file.rs -> main.rs"
        ]
    );
    // only the delete says it deletes
    let deletes: Vec<_> = (super::actions(&koil).into_iter())
        .filter(|line| line.deletes)
        .map(|line| line.text)
        .collect();
    assert_eq!(deletes, ["DELETE notes"]);
    // the listing shows the changes, and reads back the same
    let rendered = render(&koil);
    assert_eq!(rendered.names, ["dir/", "main.rs", "new/"]);
    let parsed = parse(&rendered.text, &rendered.hidden);
    assert_eq!(parsed.entries, koil.listing());
}

#[test]
fn test_update_errors() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "file.rs" => Some(line.replace("file.rs", "notes")),
        _ => Some(line.to_string()),
    });
    let before = koil.compute_actions();
    let updated = update_listing(&mut koil, &text, &hidden);
    assert!(!updated.ok);
    assert_eq!(koil.compute_actions(), before);
    let problems: Vec<(usize, usize, Severity, &str)> = updated
        .problems
        .iter()
        .map(|p| (p.line, p.column, p.severity, p.message.as_str()))
        .collect();
    assert_eq!(
        problems,
        [(
            2,
            3,
            Severity::Error,
            "`notes` appears more than once, first on line 2"
        )]
    );
    assert_eq!(updated.message, problems[0].3);
    // check says the same, without changing anything
    assert_eq!(check(&koil, &text, &hidden).problems, updated.problems);
}

/// `text` as the editor gives it back: Qt ends a line at each of these, or
/// takes them for the end of one, and makes a no-break space a space.
fn from_editor(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\u{a0}', " ");
    text.replace(['\r', '\u{2028}', '\u{2029}'], "\n")
}

/// Names the editor would change, or `parse` trim, are shown so that they
/// come back as they are, with the entries after them where they were: a
/// folder with an icon of its own on macOS has an `Icon\r`, and applying
/// what was read emptied all the files after it. So is the dir's own.
#[test]
fn test_names_the_editor_changes() {
    let mut names = vec!["a\u{a0}b", "z"];
    if cfg!(not(windows)) {
        names.extend(["Icon\r", " c", "c ", "c", "d\ne", " "]);
    }
    let dir = if cfg!(windows) { "d\u{a0}" } else { "d\u{a0} " };
    let files: Vec<String> = names.iter().map(|name| format!("{dir}/{name}")).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let (temp, mut koil) = koil_with(&[dir], &files);
    let rendered = render(&koil);
    let opened = target_on_line(&koil, &rendered.text, &rendered.hidden, 0);
    assert_eq!(opened, Some(Target::Dir(dir.into())));
    // In the dir above, and in it, by its path as the field gives it back.
    for open in [Some(dir), None] {
        let rendered = render(&koil);
        let text = from_editor(&rendered.text);
        assert_eq!(text, rendered.text);
        assert_eq!(text.split('\n').count(), rendered.names.len());
        let path = from_editor(&rendered.path);
        let settings = Settings::default();
        let updated = update(&mut koil, &path, &text, &rendered.hidden, &settings, None);
        assert!(updated.ok && !updated.moved, "{updated:?}");
        assert!(actions(&koil).is_empty());
        assert!(open.is_none() || navigate(&mut koil, &path, &settings, open).ok);
    }
    // Its path is read anywhere, also before a pattern, and so is a file's.
    let shown = show_location(&koil);
    let file = file_at(&koil, &format!("{shown}/a␣b"));
    koil.open(temp.path()).unwrap();
    koil.open(from_editor(&format!("{shown}/*"))).unwrap();
    assert_eq!(koil.current_dir().file_name(), Some(OsStr::new(dir)));
    assert_eq!(show_location(&koil), format!("{shown}/*"));
    assert_eq!(file, Some(koil.current_dir().join("a\u{a0}b")));
}

/// A dir named `~` is opened, not the home dir.
#[test]
fn test_dir_named_as_the_home_dir() {
    let (_temp, mut koil) = koil_with(&["~", "~x"], &[]);
    let rendered = render(&koil);
    let root = koil.current_dir().to_path_buf();
    for (line, name) in ["~", "~x"].into_iter().enumerate() {
        let target = target_on_line(&koil, &rendered.text, &rendered.hidden, line);
        let Some(Target::Dir(dir)) = target else {
            panic!("{target:?}");
        };
        navigate(&mut koil, &rendered.path, &Settings::default(), Some(&dir));
        assert_eq!(koil.current_dir(), root.join(name));
        koil.open(&root).unwrap();
    }
}

#[test]
fn test_check_warnings() {
    let (_temp, koil) = koil();
    let text = format!("{}\n-dash", render(&koil).text);
    let checked = check(&koil, &text, &render(&koil).hidden);
    let problems = checked.problems;
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].line, 3);
    assert_eq!(problems[0].severity, Severity::Warning);
    // it can be applied all the same
    assert_eq!(checked.pending.unwrap().text, "1 ADD");
}

/// What's pending is counted as the listing is edited, before an update
/// reads it: what applying would list after one.
#[test]
fn test_check_pending() {
    let (_temp, mut koil) = koil();
    let pending = |koil: &Koil, text: &str, hidden: &[Hidden]| check(koil, text, hidden).pending;
    let rendered = render(&koil);
    assert_eq!(
        pending(&koil, &rendered.text, &rendered.hidden),
        Some(Pending::default())
    );
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "file.rs" => Some(line.replace("file.rs", "main.rs")),
        "notes" => None,
        _ => Some(format!("{line}\nnew/inside.txt")),
    });
    let found = pending(&koil, &text, &hidden).unwrap();
    assert_eq!(found.text, "2 ADD · 1 DELETE · 1 MOVE");
    assert_eq!(found.spans, [[2, 3], [10, 6], [21, 4]]);
    assert!(!koil.has_changes());
    // the update has as many
    assert!(update_listing(&mut koil, &text, &hidden).ok);
    let rendered = render(&koil);
    let shown = pending(&koil, &rendered.text, &rendered.hidden);
    let mut texts = action_texts(&koil);
    texts.sort();
    assert_eq!(
        texts.iter().map(|t| &t[..3]).collect::<Vec<_>>(),
        ["ADD", "ADD", "DEL", "MOV"]
    );
    assert_eq!(shown.unwrap().text, found.text);

    // those of another dir count too
    let settings = koil.settings().clone();
    navigate(&mut koil, &rendered.path, &settings, Some("dir"));
    let rendered = render(&koil);
    let text = format!("{}\nmore", rendered.text);
    let found = pending(&koil, &text, &rendered.hidden).unwrap();
    assert_eq!(found.text, "3 ADD · 1 DELETE · 1 MOVE");

    // with an error there's no telling: the same name twice, and an icon
    // that hides no ID, whose line would count as deleted
    let twice = format!("{text}\nmore");
    assert_eq!(pending(&koil, &twice, &rendered.hidden), None);
    let icon = "\u{f15b}".to_string();
    let hidden = [Hidden {
        at: 0,
        text: "no ID".into(),
        icon: icon.clone(),
    }];
    assert_eq!(pending(&koil, &format!("{icon}  a"), &hidden), None);
}

#[test]
fn test_navigate() {
    let (temp, mut koil) = koil();
    let root = koil.current_dir().to_path_buf();
    let settings = Settings::default();

    // Enter on a dir
    let rendered = render(&koil);
    assert_eq!(
        target_on_line(&koil, &rendered.text, &rendered.hidden, 0),
        Some(Target::Dir("dir".into()))
    );
    let updated = navigate(&mut koil, &rendered.path, &settings, Some("dir"));
    assert!(updated.ok && updated.moved, "{updated:?}");
    assert_eq!(koil.current_dir(), root.join("dir"));
    assert_eq!(updated.from, "");

    // `-`, which comes from `dir/`
    let path = show_location(&koil);
    let updated = navigate(&mut koil, &path, &settings, Some(".."));
    assert!(updated.ok && updated.moved);
    assert_eq!(koil.current_dir(), root);
    assert_eq!(updated.from, "dir/");

    // a changed path, even with spaces around it
    let path = format!("  {}  ", show_path(&temp.path().join("dir")));
    let updated = navigate(&mut koil, &path, &settings, None);
    assert!(updated.ok && updated.moved);
    assert_eq!(koil.current_dir(), root.join("dir"));

    // the same path reads the listing again, without moving
    let path = show_location(&koil);
    let updated = navigate(&mut koil, &path, &settings, None);
    assert!(updated.ok && !updated.moved);

    // one that can't be opened, which the path field says
    let updated = navigate(&mut koil, " [", &settings, None);
    assert!(!updated.ok);
    assert_eq!(updated.problems, []);
    assert_eq!(updated.path_problems.len(), 1);
    assert_eq!(updated.path_problems[0].column, 1);
    assert_eq!(updated.path_problems[0].message, updated.message);
    assert_eq!(koil.current_dir(), root.join("dir"));

    // one that isn't a dir, which the message names from its first part
    // that isn't one
    let cases = [
        ("missing/deeper", "missing", "doesn't exist"),
        ("missing/*.rs", "missing", "doesn't exist"),
        ("file.rs/inside", "file.rs", "is a file, not a directory"),
    ];
    for (path, part, problem) in cases {
        let updated = navigate(&mut koil, &show_path(&root.join(path)), &settings, None);
        assert!(!updated.ok, "{path}: {updated:?}");
        let part = show_path(&root.join(part));
        assert_eq!(updated.message, format!("`{part}` {problem}"));
        assert_eq!(updated.path_problems.len(), 1);
        assert_eq!(updated.path_problems[0].message, updated.message);
        assert_eq!(koil.current_dir(), root.join("dir"));
    }

    // no path at all
    let updated = navigate(&mut koil, "  ", &settings, None);
    assert!(!updated.ok);
    assert_eq!(updated.message, "Write the path to open");
    assert_eq!(updated.path_problems[0].line, 0);
}

#[test]
fn test_target_on_line() {
    let (_temp, koil) = koil();
    let rendered = render(&koil);
    // file.rs renamed on its line, and a new file
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "file.rs" => Some(format!("{}\nnew.txt", line.replace("file.rs", "main.rs"))),
        _ => Some(line.to_string()),
    });
    let target = |line| target_on_line(&koil, &text, &hidden, line);
    assert_eq!(target(0), Some(Target::Dir("dir".into())));
    assert_eq!(
        target(1),
        Some(Target::File {
            path: path_in(&koil, "file.rs"),
            name: "main.rs".into()
        })
    );
    assert_eq!(
        target(2),
        Some(Target::New {
            path: path_in(&koil, "new.txt"),
            name: "new.txt".into()
        })
    );
    assert_eq!(target(4), None);
    // a new dir, a blank line, and a dir whose `/` was taken off
    let text = format!("new/\n\n{}dir", rendered.hidden[0].icon);
    let hidden = [Hidden {
        at: 6,
        ..rendered.hidden[0].clone()
    }];
    assert_eq!(
        target_on_line(&koil, &text, &hidden, 0),
        Some(Target::Dir("new".into()))
    );
    assert_eq!(target_on_line(&koil, &text, &hidden, 1), None);
    assert_eq!(
        target_on_line(&koil, &text, &hidden, 2),
        Some(Target::Dir("dir".into()))
    );
}

#[test]
fn test_target_on_line_copies() {
    let (_temp, koil) = koil();
    let rendered = render(&koil);
    // dir and notes copied, and file.rs copied and renamed (to its last line)
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "dir/" => Some(format!("{line}\n{}", line.replace("dir/", "dir2/"))),
        "file.rs" => Some(format!(
            "{}\n{}",
            line.replace("file.rs", "copy.rs"),
            line.replace("file.rs", "main.rs")
        )),
        "notes" => Some(format!("{line}\n{}", line.replace("notes", "notes 2"))),
        _ => Some(line.to_string()),
    });
    let target = |line| target_on_line(&koil, &text, &hidden, line);
    assert_eq!(target(0), Some(Target::Dir("dir".into())));
    assert_eq!(
        target(1),
        Some(Target::Copy {
            path: path_in(&koil, "dir2"),
            name: "dir2".into(),
            from: "dir/".into(),
            dir: true
        })
    );
    assert_eq!(
        target(2),
        Some(Target::Copy {
            path: path_in(&koil, "copy.rs"),
            name: "copy.rs".into(),
            from: "file.rs".into(),
            dir: false
        })
    );
    // the file it copies, which applying renames
    assert_eq!(
        target(3),
        Some(Target::File {
            path: path_in(&koil, "file.rs"),
            name: "main.rs".into()
        })
    );
    assert_eq!(
        target(4),
        Some(Target::File {
            path: path_in(&koil, "notes"),
            name: "notes".into()
        })
    );
    assert!(matches!(target(5), Some(Target::Copy { .. })));
    // a dir renamed is opened where it is on disk, as a file is
    let (text, hidden) = edited(&rendered, |line, _| Some(line.replace("dir/", "renamed/")));
    assert_eq!(
        target_on_line(&koil, &text, &hidden, 0),
        Some(Target::Dir("dir".into()))
    );
    // with errors, a line can't be told to be a copy, and the update says why
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => Some(format!(
            "{line}\n{}\nfile.rs",
            line.replace("notes", "notes 2")
        )),
        _ => Some(line.to_string()),
    });
    assert!(matches!(
        target_on_line(&koil, &text, &hidden, 3),
        Some(Target::File { .. })
    ));
}

#[test]
fn test_file_at() {
    let (_temp, koil) = koil();
    let root = koil.current_dir().to_path_buf();
    for name in ["my file.txt", "a[1].txt", "~x"] {
        fs::write(root.join(name), "").unwrap();
    }
    let file = |location| file_at(&koil, location);
    // `~` is the home dir only as a whole part
    assert_eq!(file("~x"), Some(root.join("~x")));
    assert_eq!(file("file.rs"), Some(root.join("file.rs")));
    assert_eq!(file(" notes "), Some(root.join("notes")));
    assert_eq!(file("dir/../notes"), Some(root.join("notes")));
    let absolute = root.join("file.rs");
    assert_eq!(file(absolute.to_str().unwrap()), Some(absolute.clone()));
    // read as the path field reads it, but as written first
    assert_eq!(file("\"my file.txt\""), Some(root.join("my file.txt")));
    assert_eq!(file("a[1].txt"), Some(root.join("a[1].txt")));
    // listed, or not there
    for location in ["dir", "dir/", ".", "*.rs", "missing.txt", "file.rs/x", ""] {
        assert_eq!(file(location), None, "{location}");
    }
    assert_eq!(file("~"), None);
}

#[test]
fn test_written_path() {
    let (_temp, koil) = koil();
    let root = koil.current_dir().to_path_buf();
    let home = std::env::home_dir().unwrap();
    let path = |location| written_path(&koil, location);
    assert_eq!(path("new.txt"), root.join("new.txt"));
    assert_eq!(path(" dir/../a b.txt "), root.join("a b.txt"));
    assert_eq!(path("~/notes.md"), home.join("notes.md"));
    assert_eq!(path("~x"), root.join("~x"));
    // as written: not a pattern, and no quotes taken off
    assert_eq!(path("*.rs"), root.join("*.rs"));
    // an absolute one as it is (on Windows, one with a drive: `/tmp/x` is on
    // the open dir's)
    let absolute = home.join("x.txt");
    assert_eq!(path(absolute.to_str().unwrap()), absolute);
}

#[test]
fn test_path_on_line() {
    let (_temp, koil) = koil();
    let rendered = render(&koil);
    // dir renamed on its line, and a new file and dir
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "dir/" => Some(format!(
            "{}\nnew.txt\n   new/",
            line.replace("dir/", "renamed/")
        )),
        _ => Some(line.to_string()),
    });
    let path = |line| path_on_line(&koil, &text, &hidden, line);
    let new = |name| {
        Err(format!(
            "“{name}” isn't on disk until the changes are applied"
        ))
    };
    assert_eq!(path(0), Ok(path_in(&koil, "dir")));
    assert_eq!(path(1), new("new.txt"));
    assert_eq!(path(2), new("new/"));
    assert_eq!(path(3), Ok(path_in(&koil, "file.rs")));
    let none = Err("No entry on this line".to_string());
    assert_eq!(path(5), none);
    // a blank line
    assert_eq!(path_on_line(&koil, "\n", &[], 0), none);
    // a copy isn't the file it copies
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => Some(format!("{line}\n{}", line.replace("notes", "notes 2"))),
        _ => Some(line.to_string()),
    });
    let path = |line| path_on_line(&koil, &text, &hidden, line);
    assert_eq!(path(2), Ok(path_in(&koil, "notes")));
    assert_eq!(path(3), new("notes 2"));
    assert_eq!(
        paths_on_lines(&koil, &text, &hidden, &[(1, 3)]),
        Err("“notes 2” isn't on disk until the changes are applied".into())
    );
}

#[test]
fn test_paths_on_lines() {
    let (_temp, koil) = koil();
    let rendered = render(&koil);
    // dir renamed on its line, then a blank line and a new file
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "dir/" => Some(format!("{}\n\nnew.txt", line.replace("dir/", "renamed/"))),
        _ => Some(line.to_string()),
    });
    let paths = |lines: &[(usize, usize)]| paths_on_lines(&koil, &text, &hidden, lines);
    assert_eq!(paths(&[(0, 1)]), Ok(vec![path_in(&koil, "dir")]));
    assert_eq!(
        paths(&[(3, 4)]),
        Ok(vec![path_in(&koil, "file.rs"), path_in(&koil, "notes")])
    );
    assert_eq!(
        paths(&[(0, 2)]),
        Err("“new.txt” isn't on disk until the changes are applied".into())
    );
    assert_eq!(paths(&[(1, 1)]), Err("No entry on this line".into()));
    assert_eq!(paths(&[(7, 9)]), Err("No entries on these lines".into()));
    // several renamed are each where they are on disk, but not the one
    // among them that's a copy
    let renamed = |copied: bool| {
        edited(&rendered, |line, name| {
            let moved = line.replace(name, &format!("new {name}"));
            Some(match copied && name == "notes" {
                true => format!("{line}\n{moved}"),
                false => moved,
            })
        })
    };
    let all = &[(0, usize::MAX)];
    let (moved, ids) = renamed(false);
    assert_eq!(
        paths_on_lines(&koil, &moved, &ids, all),
        paths_on_lines(&koil, &rendered.text, &rendered.hidden, all)
    );
    let (moved, ids) = renamed(true);
    assert_eq!(
        paths_on_lines(&koil, &moved, &ids, all),
        Err("“new notes” isn't on disk until the changes are applied".into())
    );
    // marked lines, apart: not the new file and file.rs between them
    assert_eq!(
        paths(&[(0, 0), (4, 4)]),
        Ok(vec![path_in(&koil, "dir"), path_in(&koil, "notes")])
    );
    assert_eq!(
        paths(&[(1, 1), (7, 7)]),
        Err("No entries on these lines".into())
    );
}

#[test]
fn test_paths_in_field() {
    let (_temp, mut koil) = koil_with(&["dir"], &["a.rs", "b.rs", "c.rs", "notes"]);
    // a plain dir: the dir itself
    let rendered = render(&koil);
    let paths = paths_in_field(&koil, &rendered.text, &rendered.hidden);
    assert_eq!(paths, Ok(vec![unicode(koil.current_dir()).unwrap()]));
    // a pattern: the entries listed, where their IDs are on disk
    koil.open("*.rs").unwrap();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "a.rs" => Some(line.replace("a.rs", "renamed.rs")),
        "b.rs" => None,
        _ => Some(line.to_string()),
    });
    let paths = paths_in_field(&koil, &text, &hidden);
    assert_eq!(
        paths,
        Ok(vec![path_in(&koil, "a.rs"), path_in(&koil, "c.rs")])
    );
    // a new one isn't on disk yet, as for a range
    let (text, hidden) = edited(&rendered, |line, _| Some(format!("{line}\nnew.rs")));
    assert_eq!(
        paths_in_field(&koil, &text, &hidden),
        Err("“new.rs” isn't on disk until the changes are applied".into())
    );
    koil.open("*.txt").unwrap();
    let rendered = render(&koil);
    assert_eq!(
        paths_in_field(&koil, &rendered.text, &rendered.hidden),
        Err("No entries are listed".into())
    );
}

#[test]
fn test_links_on_lines() {
    let (_temp, koil) = koil();
    let root = koil.current_dir().to_path_buf();
    fs::write(root.join("dir/inner.txt"), "").unwrap();
    // an entry pasted with its ID, renamed on its line
    let text = "file.rs\n\n  inner.txt \n\u{e612}  renamed\nmissing\nhttps://a.b\n~\n M dir/inner.txt\n\
                see `file.rs`, then";
    let hidden = [Hidden {
        at: 22,
        icon: "\u{e612}".into(),
        text: id_text(&koil, "notes"),
    }];
    let dirs = [root.join("dir"), root.clone()];
    // With `/`: a link's path has them (see link::target), and an entry's
    // is as QML takes it, with `\` on Windows; `<cfile>` takes either.
    let slashed = |path: String| path.replace('\\', "/");
    let links = |lines: &[(usize, usize)], at| {
        links_on_lines(&koil, text, &hidden, lines, at, &dirs)
            .map(|paths| paths.into_iter().map(slashed).collect::<Vec<_>>())
    };
    let paths = |lines: &[(usize, usize)]| links(lines, None);
    let path = |name| slashed(path_in(&koil, name));
    // each line's first, a relative one in the first of the dirs it's in
    assert_eq!(
        paths(&[(0, 3)]),
        Ok(vec![path("file.rs"), path("dir/inner.txt"), path("notes")])
    );
    assert_eq!(paths(&[(1, 1)]), Err("No file name on this line".into()));
    assert_eq!(
        paths(&[(1, 1), (9, 9)]),
        Err("No file names on these lines".into())
    );
    assert_eq!(
        paths(&[(0, 0), (4, 4)]),
        Err("E447: Can't find file \"missing\" in path".into())
    );
    assert_eq!(paths(&[(5, 5)]), Ok(vec!["https://a.b".to_string()]));
    let home = std::env::home_dir().unwrap();
    assert_eq!(paths(&[(6, 6)]), Ok(vec![slashed(unicode(&home).unwrap())]));
    // a path before a name: not ` M`
    assert_eq!(paths(&[(7, 7)]), Ok(vec![path("dir/inner.txt")]));
    // at the cursor, as gf takes it: there or after it
    assert_eq!(links(&[(8, 8)], Some(5)), Ok(vec![path("file.rs")]));
    assert_eq!(links(&[(8, 8)], Some(3)), Ok(vec![path("file.rs")]));
    assert_eq!(
        links(&[(8, 8)], Some(0)),
        Err("E447: Can't find file \"see\" in path".into())
    );
    let none = Err("E446: No file name under cursor".into());
    assert_eq!(links(&[(2, 2)], Some(11)), none);
    assert_eq!(links(&[(1, 1)], Some(0)), none);
    // the entry, wherever the cursor is on its line
    assert_eq!(links(&[(3, 3)], Some(5)), Ok(vec![path("notes")]));
}

#[test]
fn test_pasted_entry() {
    let (_temp, koil) = koil();
    let icon = |at, text: String| Hidden {
        at,
        icon: "\u{e612}".into(),
        text,
    };
    let notes = Some(Ok(path_in(&koil, "notes")));
    // renamed on its line, indented
    let hidden = [icon(0, id_text(&koil, "notes"))];
    assert_eq!(pasted_entry(&koil, "\u{e612}  renamed", &hidden), notes);
    let hidden = [icon(2, id_text(&koil, "notes"))];
    assert_eq!(pasted_entry(&koil, "  \u{e612}  notes", &hidden), notes);
    // none: no icon, or one hiding what isn't an ID koil knows
    assert_eq!(pasted_entry(&koil, "notes", &[]), None);
    let hidden = [icon(0, "999999".into())];
    assert_eq!(pasted_entry(&koil, "\u{e612}  notes", &hidden), None);
}

/// `start` and a part that isn't Unicode, as a name can be on Linux (a
/// byte that isn't UTF-8) or Windows (a lone surrogate), not on macOS.
fn not_unicode(start: &str) -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        OsString::from_vec([start.as_bytes(), b"\xff"].concat())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        let mut wide: Vec<u16> = start.encode_utf16().collect();
        wide.push(0xd800);
        OsString::from_wide(&wide)
    }
}

/// `koil` with an entry listed whose name is `name`: through its saved
/// state, as koil-core gives no other way to have one that isn't on disk,
/// and no such file can be made on macOS.
fn with_entry(koil: &Koil, name: &OsStr) -> Koil {
    let mut state: serde_json::Value = serde_json::from_str(&koil.save_state()).unwrap();
    let ids = state["ids"].as_array_mut().unwrap();
    let path = koil.current_dir().join(name);
    ids.push(serde_json::to_value(path.as_os_str()).unwrap());
    let id = ids.len() - 1;
    state["current_listing"]
        .as_array_mut()
        .unwrap()
        .push(id.into());
    Koil::load_state(&state.to_string()).unwrap()
}

#[test]
fn test_name_not_unicode() {
    // shown with `�`, it's read back as it is, and what QML is given of
    // it is JSON, but Koil can't open it, nor give a command its path
    let (_temp, koil) = koil();
    let name = not_unicode("a");
    let koil = with_entry(&koil, &name);
    let rendered = render(&koil);
    serde_json::to_string(&rendered).unwrap();
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    let line = (rendered.names.iter())
        .position(|n| *n == name.to_string_lossy())
        .unwrap();
    assert_eq!(pending(&koil, text, hidden), Vec::<usize>::new());
    assert_eq!(check(&koil, text, hidden).problems, []);
    let path = koil.current_dir().join(&name);
    let why = format!(
        "Koil can't use `{}`, as its path isn't valid Unicode",
        show_path(&path)
    );
    let target = target_on_line(&koil, text, hidden, line);
    assert_eq!(target, Some(Target::Error(why.clone())));
    assert_eq!(path_on_line(&koil, text, hidden, line), Err(why.clone()));
    let paths = paths_on_lines(&koil, text, hidden, &[(0, line)]);
    assert_eq!(paths, Err(why));
}

#[test]
fn test_update_name_not_unicode() {
    // unchanged, it isn't renamed to what it's shown as
    let (_temp, koil) = koil();
    let mut koil = with_entry(&koil, &not_unicode("a"));
    let path = show_location(&koil);
    let updated = navigate(&mut koil, &path, &Settings::default(), None);
    assert!(updated.ok, "{}", updated.message);
    assert_eq!(action_texts(&koil), Vec::<String>::new());
}

#[test]
fn test_id_path() {
    let (_temp, mut koil) = koil();
    let root = koil.current_dir().to_path_buf();
    let rendered = render(&koil);
    let id = |name: &str| {
        let line = rendered.names.iter().position(|n| n == name).unwrap();
        let at: usize = rendered
            .text
            .split('\n')
            .take(line)
            .map(|l| utf16_len(l) + 1)
            .sum();
        let h = rendered.hidden.iter().find(|h| h.at == at).unwrap();
        h.text.clone()
    };
    assert_eq!(id_path(&koil, &id("dir/")), Some("dir/".into()));
    assert_eq!(id_path(&koil, &id("file.rs")), Some("file.rs".into()));
    // not an ID, or one koil doesn't know
    assert_eq!(id_path(&koil, "mushroom"), None);
    assert_eq!(id_path(&koil, "999999"), None);
    // outside the open dir: as show_path gives it
    koil.open(root.join("dir")).unwrap();
    let file = show_path(&root.join("file.rs"));
    assert_eq!(id_path(&koil, &id("file.rs")), Some(file));
}

// `g.` while the path field has a path that isn't there: the update fails,
// and koil keeps the settings the listing was shown with, so once the path
// is fixed the hidden entries the editor didn't show aren't deleted.
#[test]
fn test_failed_open_keeps_settings() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    let settings = Settings {
        show_hidden: true,
        ..Settings::default()
    };
    let missing = show_path(&koil.current_dir().join("missing"));
    for path in [missing.as_str(), " [", rendered.path.as_str()] {
        let updated = update(
            &mut koil,
            path,
            &rendered.text,
            &rendered.hidden,
            &settings,
            None,
        );
        assert_eq!(updated.ok, path == rendered.path, "{path}: {updated:?}");
    }
    assert_eq!(koil.compute_actions(), []);
    assert_eq!(render(&koil).names, ["dir/", ".hidden", "file.rs", "notes"]);
}

#[test]
fn test_settings() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    let settings = Settings {
        show_hidden: true,
        ..Settings::default()
    };
    let updated = navigate(&mut koil, &rendered.path, &settings, None);
    assert!(updated.ok && updated.moved);
    assert_eq!(render(&koil).names, ["dir/", ".hidden", "file.rs", "notes"]);

    // regex changes how the path is read, not what's shown
    let rendered = render(&koil);
    let settings = Settings {
        regex: true,
        ..settings
    };
    let updated = navigate(&mut koil, &rendered.path, &settings, None);
    assert!(updated.ok && !updated.moved);
    assert!(koil.settings().regex);

    // and so does the order
    let rendered = render(&koil);
    let settings = Settings {
        sort: Sort {
            by: SortBy::Name,
            reverse: true,
            ..Sort::default()
        },
        ..settings
    };
    let updated = navigate(&mut koil, &rendered.path, &settings, None);
    assert!(updated.ok && !updated.moved);
    assert_eq!(render(&koil).names, ["dir/", "notes", "file.rs", ".hidden"]);
}

/// The settings with the listing sorted by `by`.
fn sorted_by(by: SortBy) -> Settings {
    Settings {
        sort: Sort {
            by,
            ..Sort::default()
        },
        ..Settings::default()
    }
}

/// The ID of `name` in the open dir, as its icon hides it.
fn id_text(koil: &Koil, name: &str) -> String {
    let id = koil.id_of(&koil.current_dir().join(name)).unwrap();
    id.0.to_string()
}

/// What an apply says of how far it is: only what there's more than one of,
/// and what there is to copy, or was deleted for good.
#[test]
fn test_progress_text() {
    let text = |done, total, copied, to_copy, deleted| {
        let so_far = SoFar {
            done,
            total,
            copied,
            to_copy,
            deleted,
        };
        progress_text("Applying", &so_far)
    };
    assert_eq!(text(0, 0, 0, 0, 0), "Applying");
    assert_eq!(text(0, 1, 0, 0, 0), "Applying");
    // the change it's at, not how many are done
    assert_eq!(text(0, 12, 0, 0, 0), "Applying 1 of 12");
    assert_eq!(text(1233, 8000, 0, 0, 0), "Applying 1,234 of 8,000");
    assert_eq!(text(12, 12, 0, 0, 0), "Applying 12 of 12");
    let gb = 1_000_000_000;
    assert_eq!(
        text(0, 1, 6 * gb / 5, 27 * gb / 10, 0),
        "Applying: 1.2 of 2.7 GB"
    );
    assert_eq!(
        text(2, 12, gb / 2, 27 * gb / 10, 0),
        "Applying 3 of 12: 500 MB of 2.7 GB"
    );
    // more than was counted
    assert_eq!(text(0, 1, 2 * gb, gb, 0), "Applying: 2.0 GB");
    assert_eq!(text(0, 1, 0, 0, 1234), "Applying: 1,234 deleted");
    assert_eq!(text(1, 2, 5, 5, 1), "Applying 2 of 2: 5 of 5 B, 1 deleted");
}

#[test]
fn test_show_size() {
    let sizes = [0, 999, 1000, 1234, 9949, 9950, 12_345, 999_499];
    assert_eq!(
        sizes.map(show_size),
        [
            "0 B", "999 B", "1.0 KB", "1.2 KB", "9.9 KB", "10 KB", "12 KB", "999 KB"
        ]
    );
    assert_eq!(show_size(999_999), "1.0 MB");
    assert_eq!(show_size(5_600_000_000), "5.6 GB");
    assert_eq!(show_size(u64::MAX), "18 EB");
}

#[test]
fn test_infos() {
    let (temp, mut koil) = koil();
    fs::write(temp.path().join("notes"), "x".repeat(1234)).unwrap();
    fs::write(temp.path().join("dir/a"), "").unwrap();
    // nothing to show when sorted by name
    assert!(render(&koil).notes.infos.is_empty());

    koil.set_settings(sorted_by(SortBy::Size)).unwrap();
    let rendered = render(&koil);
    assert_eq!(rendered.names, ["dir/", "notes", "file.rs"]);
    let info = |name| rendered.notes.infos[&id_text(&koil, name)].as_str();
    // a dir's size isn't counted yet
    assert_eq!(
        [info("dir"), info("notes"), info("file.rs")],
        ["...", "1.2 KB", "0 B"]
    );
    assert_eq!(rendered.notes.busy, [id_text(&koil, "dir")]);
    let dir = koil.current_dir().join("dir");
    assert_eq!(rendered.notes.dirs, [(koil.id_of(&dir).unwrap(), dir)]);

    koil.set_settings(sorted_by(SortBy::Modified)).unwrap();
    let rendered = render(&koil);
    // how long ago, which changes as time goes on
    assert_eq!(rendered.notes.infos[&id_text(&koil, "notes")], "just now");
    assert_eq!(rendered.notes.times.len(), 3);
    assert!(rendered.notes.times_change.is_some_and(|secs| secs <= 60));
}

#[test]
fn test_time_ago() {
    const HOUR: u64 = 60 * 60;
    const DAY: u64 = 24 * HOUR;
    let now = SystemTime::now();
    let ago = |secs| {
        let (shown, change) = time_ago(now - Duration::from_secs(secs), now);
        (shown, change.unwrap_or(0))
    };
    let shown = |secs| ago(secs).0;
    // rounded down, with how long till it changes
    assert_eq!(ago(0), ("just now".to_string(), 60));
    assert_eq!(ago(59), ("just now".to_string(), 1));
    assert_eq!(ago(5 * 60 + 30), ("5 min ago".to_string(), 30));
    assert_eq!(shown(HOUR - 1), "59 min ago");
    assert_eq!(ago(HOUR), ("1 hour ago".to_string(), HOUR));
    assert_eq!(shown(3 * HOUR), "3 hours ago");
    assert_eq!(ago(2 * DAY + HOUR), ("2 days ago".to_string(), DAY - HOUR));
    assert_eq!(shown(7 * DAY), "1 week ago");
    // a month is 30 days, so 4 weeks are a month in a day
    assert_eq!(ago(29 * DAY), ("4 weeks ago".to_string(), DAY));
    assert_eq!(shown(30 * DAY), "1 month ago");
    assert_eq!(shown(5 * 30 * DAY), "5 months ago");
    assert_eq!(ago(363 * DAY), ("11 months ago".to_string(), 2 * DAY));
    // a year or more is the time itself, like 2025-10-22 14:03
    let (year, change) = time_ago(now - Duration::from_secs(365 * DAY), now);
    let digits: String = year.chars().filter(char::is_ascii_digit).collect();
    assert_eq!((year.len(), digits.len(), change), (16, 12, None), "{year}");
    // a clock a moment off is now, more is the time too
    assert_eq!(time_ago(now + Duration::from_secs(5), now).0, "just now");
    assert_eq!(time_ago(now + Duration::from_secs(HOUR), now).1, None);

    // how old it is, by what it's counted in
    let old = |secs| age(now - Duration::from_secs(secs), now);
    assert_eq!([old(0), old(DAY - 1)], ["today", "today"]);
    assert_eq!([old(DAY), old(7 * DAY - 1)], ["days", "days"]);
    assert_eq!([old(7 * DAY), old(30 * DAY - 1)], ["weeks", "weeks"]);
    assert_eq!([old(30 * DAY), old(365 * DAY - 1)], ["months", "months"]);
    assert_eq!(old(365 * DAY), "years");
    assert_eq!(age(now + Duration::from_secs(5), now), "today");
    assert_eq!(age(now + Duration::from_secs(HOUR), now), "years");
}

/// A time past the last jiff has (a broken file's) is that one.
#[test]
fn test_local_time_far_off() {
    let year = |secs| local_time(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)).year();
    assert_eq!(year(1_000_000_000), 2001);
    // the year 14645
    assert_eq!(year(400_000_000_000), 9999);
}

#[test]
fn test_sync_sorted() {
    let (temp, mut koil) = koil();
    let root = temp.path();
    fs::write(root.join("notes"), "1234").unwrap();
    koil.set_settings(sorted_by(SortBy::Size)).unwrap();
    let rendered = render(&koil);
    assert_eq!(rendered.names, ["dir/", "notes", "file.rs"]);
    // new files go where they sort, with what's shown after them
    fs::write(root.join("big"), "x".repeat(100)).unwrap();
    fs::write(root.join("mid"), "12").unwrap();
    let (synced, text, hidden) = synced_text(&mut koil, &rendered.text, &rendered.hidden);
    assert_eq!(names(&text), ["dir/", "big", "notes", "mid", "file.rs"]);
    assert_eq!(synced.notes.infos[&id_text(&koil, "big")], "100 B");
    // a file written to stays where it is, but shows its new size
    fs::write(root.join("file.rs"), "x".repeat(5000)).unwrap();
    let (synced, text, _) = synced_text(&mut koil, &text, &hidden);
    assert!(synced.merge.edits.is_empty());
    assert_eq!(names(&text), ["dir/", "big", "notes", "mid", "file.rs"]);
    assert_eq!(synced.notes.infos[&id_text(&koil, "file.rs")], "5.0 KB");
}

#[test]
fn test_disk_size_infos() {
    let (_temp, mut koil) = koil();
    let notes = koil.current_dir().join("notes");
    fs::write(&notes, vec![1; 100_000]).unwrap();
    koil.set_settings(sorted_by(SortBy::Disk)).unwrap();
    let rendered = render(&koil);
    assert_eq!(rendered.names, ["dir/", "notes", "file.rs"]);
    let info = |name| rendered.notes.infos[&id_text(&koil, name)].as_str();
    let on_disk = koil_core::disk_size(&notes, &notes.symlink_metadata().unwrap()).unwrap();
    assert_eq!(info("notes"), show_size(on_disk));
    // a dir's is counted, as by size
    assert_eq!(info("dir"), "...");
    assert_eq!(rendered.notes.busy, [id_text(&koil, "dir")]);
    let sizes = DirSizes::from([(koil.current_dir().join("dir"), DirSize::Counted(1))]);
    let rendered = super::render(&koil, &sizes);
    assert_eq!(rendered.notes.infos[&id_text(&koil, "dir")], "1 B");
}

#[test]
fn test_dir_sizes() {
    let (_temp, mut koil) = koil();
    let root = koil.current_dir().to_path_buf();
    for dir in ["big", "mid", "small", "unread"] {
        fs::create_dir(root.join(dir)).unwrap();
    }
    // Koil's own order is by how many entries each has
    fs::write(root.join("small/a"), "").unwrap();
    fs::write(root.join("small/b"), "").unwrap();
    koil.set_settings(sorted_by(SortBy::Size)).unwrap();
    assert_eq!(
        render(&koil).names,
        [
            "small/", "big/", "dir/", "mid/", "unread/", "file.rs", "notes"
        ]
    );
    // the ones counted go first, by size, as far as they're counted
    let sizes = DirSizes::from([
        (root.join("big"), DirSize::Counted(5000)),
        (root.join("mid"), DirSize::Counting(1234)),
        (root.join("small"), DirSize::Counted(10)),
        (root.join("unread"), DirSize::Unreadable),
    ]);
    let rendered = super::render(&koil, &sizes);
    assert_eq!(
        rendered.names,
        [
            "big/", "small/", "dir/", "mid/", "unread/", "file.rs", "notes"
        ]
    );
    let info = |name| rendered.notes.infos.get(&id_text(&koil, name)).cloned();
    assert_eq!(
        ["big", "small", "dir", "mid", "unread"].map(info),
        [
            Some("5.0 KB".into()),
            Some("10 B".into()),
            Some("...".into()),
            Some("1.2 KB...".into()),
            None
        ]
    );
    let mut busy = rendered.notes.busy.clone();
    busy.sort();
    let mut expected = [id_text(&koil, "dir"), id_text(&koil, "mid")];
    expected.sort();
    assert_eq!(busy, expected);
    // counted again, it stays where it was, with what it was
    let mut stale = sizes.clone();
    stale.insert(root.join("small"), DirSize::Stale(10));
    let rendered = super::render(&koil, &stale);
    assert_eq!(
        rendered.names,
        [
            "big/", "small/", "dir/", "mid/", "unread/", "file.rs", "notes"
        ]
    );
    let small = id_text(&koil, "small");
    assert_eq!(rendered.notes.infos[&small], "10 B...");
    assert!(rendered.notes.busy.contains(&small));
    // the other way round, the ones not counted first
    koil.set_settings(Settings {
        sort: Sort {
            by: SortBy::Size,
            reverse: true,
            ..Sort::default()
        },
        ..Settings::default()
    })
    .unwrap();
    assert_eq!(
        super::render(&koil, &sizes).names,
        [
            "unread/", "mid/", "dir/", "small/", "big/", "notes", "file.rs"
        ]
    );

    // a dir made on disk goes where its size puts it
    koil.set_settings(sorted_by(SortBy::Size)).unwrap();
    let rendered = super::render(&koil, &sizes);
    fs::create_dir(root.join("huge")).unwrap();
    let mut sizes = sizes;
    sizes.insert(root.join("huge"), DirSize::Counted(9000));
    let synced = super::sync(
        &mut koil,
        &sizes,
        &rendered.text,
        &rendered.hidden,
        &Steps::default(),
    );
    let (text, _) = merged(&rendered.text, &rendered.hidden, &synced.merge.edits);
    assert_eq!(
        names(&text),
        [
            "huge/", "big/", "small/", "dir/", "mid/", "unread/", "file.rs", "notes"
        ]
    );
    assert_eq!(synced.notes.infos[&id_text(&koil, "huge")], "9.0 KB");
}

#[test]
fn test_dir_items() {
    let (_temp, mut koil) = koil();
    let root = koil.current_dir().to_path_buf();
    for dir in ["target", "one", "more"] {
        fs::create_dir(root.join(dir)).unwrap();
    }
    fs::write(root.join("notes"), "x".repeat(1234)).unwrap();
    let sizes = DirSizes::from([
        (root.join("one"), DirSize::Counted(1)),
        (root.join("target"), DirSize::Counted(1_204_331)),
        (root.join("more"), DirSize::Counting(5000)),
    ]);
    // also sorted together, the files go last, as they have none
    for dirs_first in [true, false] {
        koil.set_settings(Settings {
            sort: Sort {
                by: SortBy::Items,
                reverse: false,
                dirs_first,
            },
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(size_dirs(&koil).len(), 4);
        let rendered = super::render(&koil, &sizes);
        assert_eq!(
            rendered.names,
            ["target/", "one/", "dir/", "more/", "file.rs", "notes"]
        );
        let info = |name| rendered.notes.infos.get(&id_text(&koil, name)).cloned();
        assert_eq!(
            ["target", "one", "dir", "more", "notes"].map(info),
            [
                Some("1,204,331 items".into()),
                Some("1 item".into()),
                Some("...".into()),
                Some("5,000 items...".into()),
                None
            ]
        );
    }
}

#[test]
fn test_dir_sizes_with_files() {
    let (_temp, mut koil) = koil();
    let root = koil.current_dir().to_path_buf();
    fs::create_dir(root.join("big")).unwrap();
    fs::write(root.join("notes"), "x".repeat(100)).unwrap();
    fs::write(root.join("file.rs"), "x".repeat(10)).unwrap();
    let mixed = |reverse| Settings {
        sort: Sort {
            by: SortBy::Size,
            reverse,
            dirs_first: false,
        },
        ..Settings::default()
    };
    koil.set_settings(mixed(false)).unwrap();
    // Koil puts the dirs after the files, as it doesn't know their sizes
    assert_eq!(render(&koil).names, ["notes", "file.rs", "big/", "dir/"]);
    // the ones counted go among the files, by size
    let mut sizes = DirSizes::from([(root.join("big"), DirSize::Counted(50))]);
    let rendered = super::render(&koil, &sizes);
    assert_eq!(rendered.names, ["notes", "big/", "file.rs", "dir/"]);
    // and so do a dir and a file made on disk
    fs::create_dir(root.join("huge")).unwrap();
    sizes.insert(root.join("huge"), DirSize::Counted(1000));
    fs::write(root.join("mid"), "x".repeat(20)).unwrap();
    let synced = super::sync(
        &mut koil,
        &sizes,
        &rendered.text,
        &rendered.hidden,
        &Steps::default(),
    );
    let (text, _) = merged(&rendered.text, &rendered.hidden, &synced.merge.edits);
    assert_eq!(
        names(&text),
        ["huge/", "notes", "big/", "mid", "file.rs", "dir/"]
    );
    // the other way round, the ones not counted first
    koil.set_settings(mixed(true)).unwrap();
    assert_eq!(
        super::render(&koil, &sizes).names,
        ["dir/", "file.rs", "mid", "big/", "notes", "huge/"]
    );
}

#[test]
fn test_dirs_pattern() {
    let (_temp, mut koil) = koil();
    let settings = Settings {
        regex: true,
        ..Settings::default()
    };
    let dir = render(&koil).path;

    // a pattern ending with `/` keeps it, and shows the dirs
    let path = format!("{dir}/,*/");
    let updated = navigate(&mut koil, &path, &settings, None);
    assert!(updated.ok && updated.moved, "{updated:?}");
    let rendered = render(&koil);
    assert_eq!(rendered.path, path);
    assert_eq!(rendered.names, ["dir/"]);
    // so the same path is what's open
    assert!(!navigate(&mut koil, &path, &settings, None).moved);
    assert_eq!(render(&koil).path, path);

    // without the `/`, it's another listing (the files)
    let path = format!("{dir}/,*");
    assert!(navigate(&mut koil, &path, &settings, None).moved);
    assert_eq!(render(&koil).path, path);
    assert_eq!(render(&koil).names, ["file.rs", "notes"]);
}

#[test]
fn test_pattern_smart_case() {
    let (_temp, mut koil) = koil();
    let dir = render(&koil).path;
    let updated = navigate(
        &mut koil,
        &format!("{dir}/**/*FILE*"),
        &Settings::default(),
        None,
    );
    assert!(updated.ok && render(&koil).names.is_empty());
    let path = format!("{dir}/**/file*");
    let updated = navigate(&mut koil, &path, &Settings::default(), None);
    // everything there is searched, so there's nothing to tell
    assert_eq!(updated.message, "");
    assert_eq!(render(&koil).names, ["file.rs"]);

    // a regex too, where an escape's letters don't count
    let regex = Settings {
        regex: true,
        ..Settings::default()
    };
    for (pattern, names) in [(r".*FILE\S*", &[][..]), (r".*file\S*", &["file.rs"])] {
        let updated = navigate(&mut koil, &format!("{dir}/{pattern}"), &regex, None);
        assert!(updated.ok && render(&koil).names == names, "{pattern}");
    }
}

#[test]
fn test_home() {
    let Some(home) = std::env::home_dir() else {
        return;
    };
    assert_eq!(show_path(&home), "~");
    // with `/`, also on Windows
    assert_eq!(show_path(&home.join("a").join("b")), "~/a/b");
    // only the home dir is read, so a pattern's `\` and trailing `/` stay
    let shown = with_slashes(&home).to_string_lossy().into_owned();
    assert_eq!(with_tilde(&format!(r"{shown}/\w+/")), r"~/\w+/");
    assert_eq!(with_tilde(&format!("{shown}x")), format!("{shown}x"));
}

/// The parts of `regex` as (text, kind).
fn parts(regex: &str) -> Vec<(&str, &str)> {
    let parts = regex_parts(regex).into_iter();
    parts.map(|(s, e, kind)| (&regex[s..e], kind)).collect()
}

#[test]
fn test_regex_parts() {
    assert_eq!(
        parts(r"src/.*\.rs"),
        [(".", "anchor"), ("*", "quantifier"), (r"\.", "escape")]
    );
    assert_eq!(
        parts("(?:a|b)+?[^]x[:digit:]]{2,3}z{x},^$"),
        [
            ("(?:", "group"),
            ("|", "group"),
            (")", "group"),
            ("+?", "quantifier"),
            ("[^]x[:digit:]]", "class"),
            ("{2,3}", "quantifier"),
            (",", "anchor"),
            ("^", "anchor"),
            ("$", "anchor")
        ]
    );
    // what looks around starts at once, a name is the group's
    assert_eq!(
        parts(r",*(?<!\.min)(?=x)(?<n>a)(?>b)(?!c)(?<=d)"),
        [
            (",", "anchor"),
            ("*", "quantifier"),
            ("(?<!", "group"),
            (r"\.", "escape"),
            (")", "group"),
            ("(?=", "group"),
            (")", "group"),
            ("(?<n>", "group"),
            (")", "group"),
            ("(?>", "group"),
            (")", "group"),
            ("(?!", "group"),
            (")", "group"),
            ("(?<=", "group"),
            (")", "group"),
        ]
    );
    assert_eq!(
        parts(r"a++b*+c?+d{2}+\k<n>\1\p{Lu}\x{1F600}\d"),
        [
            ("++", "quantifier"),
            ("*+", "quantifier"),
            ("?+", "quantifier"),
            ("{2}+", "quantifier"),
            (r"\k<n>", "escape"),
            (r"\1", "escape"),
            (r"\p{Lu}", "escape"),
            (r"\x{1F600}", "escape"),
            (r"\d", "escape"),
        ]
    );
    // unfinished, as it is while it's typed
    assert_eq!(parts(r"(?P<n[a\"), [("(?P<n[a\\", "group")]);
    assert_eq!(parts(r"(?<"), [("(?<", "group")]);
    assert_eq!(parts(r"\k<n"), [(r"\k", "escape")]);
}

/// The parts of `glob` as (text, kind).
fn glob(glob: &str) -> Vec<(&str, &str)> {
    let parts = glob_parts(glob).into_iter();
    parts.map(|(s, e, kind)| (&glob[s..e], kind)).collect()
}

#[test]
fn test_glob_parts() {
    assert_eq!(
        glob(r"src/**/?\*.rs"),
        [
            ("*", "anchor"),
            ("*", "anchor"),
            ("?", "anchor"),
            (r"\*", "escape")
        ]
    );
    // a `,` only between braces, and a `]` first in a class
    assert_eq!(
        glob("a,{b,[]}]}[!x]"),
        [
            ("{", "group"),
            (",", "group"),
            ("[]}]", "class"),
            ("}", "group"),
            ("[!x]", "class")
        ]
    );
    // unfinished, as it is while it's typed
    assert_eq!(glob("[a{"), [("[a{", "class")]);
}

#[test]
fn test_path_syntax() {
    let (_temp, koil) = koil();
    let dir = show_path(koil.current_dir());
    let spans = |line: &str, regex| -> Vec<(String, &str)> {
        let utf16: Vec<u16> = line.encode_utf16().collect();
        let spans = path_syntax(&koil, line, regex).into_iter();
        let text = |s: &Span| String::from_utf16(&utf16[s.start..s.start + s.length]).unwrap();
        spans.map(|s| (text(&s), s.kind)).collect()
    };
    // after the dirs, from the first part with a special character (`x`
    // isn't a dir, but it's plain, so the regex is in it)
    let line = format!("  {dir}/dir/x/.+\\.rs");
    assert_eq!(
        spans(&line, true),
        [
            (".+\\.rs".to_string(), "pattern"),
            (".".to_string(), "anchor"),
            ("+".to_string(), "quantifier"),
            ("\\.".to_string(), "escape")
        ]
    );
    // as a glob, it has no special character, so it's a path
    assert_eq!(spans(&line, false), []);
    // a glob's, in the dirs
    assert_eq!(
        spans(&format!("{dir}/dir/*.{{rs,md}}"), false),
        [
            ("*.{rs,md}".to_string(), "pattern"),
            ("*".to_string(), "anchor"),
            ("{".to_string(), "group"),
            (",".to_string(), "group"),
            ("}".to_string(), "group")
        ]
    );
    // a dir, even with a special character, and the path that's open
    assert_eq!(spans(&dir, true), []);
    assert_eq!(spans("dir", true), []);
    // after a `/`, `\` is the regex's, also on Windows
    assert_eq!(
        spans("dir/\\w+", true),
        [
            ("\\w+".to_string(), "pattern"),
            ("\\w".to_string(), "escape"),
            ("+".to_string(), "quantifier")
        ]
    );
}

#[test]
fn test_show_location() {
    let (_temp, mut koil) = koil();
    let dir = show_path(koil.current_dir());
    let settings = Settings {
        regex: true,
        ..koil.settings().clone()
    };
    koil.set_settings(settings.clone()).unwrap();
    koil.open(r"dir/\w+").unwrap();
    // the dir, then the pattern as written
    let rendered = render(&koil);
    assert_eq!(rendered.path, format!(r"{dir}/dir/\w+"));
    // which reads as what's open, so it isn't opened again
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    let updated = update(&mut koil, &rendered.path, text, hidden, &settings, None);
    assert!(updated.ok && !updated.moved, "{updated:?}");
}

#[test]
fn test_pasted_path() {
    let (temp, mut koil) = koil();
    let dir = koil.current_dir().to_path_buf();
    // a path as the OS writes it (with `\` on Windows), like a pasted one,
    // opens, and is then shown with `/`
    let pasted = dir.join("dir").display().to_string();
    let rendered = render(&koil);
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    let settings = koil.settings().clone();
    let updated = update(&mut koil, &pasted, text, hidden, &settings, None);
    assert!(updated.ok && updated.moved, "{updated:?}");
    let path = render(&koil).path;
    assert_eq!(path, show_path(&dir.join("dir")));
    assert!(!path.contains('\\'), "{path}");
    // so a pattern written after it is one in that dir
    fs::write(temp.path().join("dir/a.rs"), "").unwrap();
    let location = join_shown(path, "*.rs");
    let rendered = render(&koil);
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    let updated = update(&mut koil, &location, text, hidden, &settings, None);
    assert!(updated.ok && updated.moved, "{updated:?}");
    assert_eq!(koil.current_dir(), dir.join("dir"));
    assert_eq!(koil.pattern(), Some(&Pattern::Glob("*.rs".into())));
    assert_eq!(render(&koil).path, location);
}

#[test]
fn test_regex_setting() {
    let (_temp, mut koil) = koil();
    let dir = render(&koil).path;
    let glob = koil.settings().clone();
    let regex = Settings {
        regex: true,
        ..glob.clone()
    };
    // a regex written while patterns are globs matches nothing
    let updated = navigate(&mut koil, &format!("{dir}/.*rs"), &glob, None);
    assert!(updated.ok, "{updated:?}");
    assert!(render(&koil).names.is_empty());
    // the setting reads it again as a regex, though the path didn't change
    let path = render(&koil).path;
    let updated = navigate(&mut koil, &path, &regex, None);
    assert!(updated.ok && updated.moved, "{updated:?}");
    assert_eq!(koil.pattern(), Some(&Pattern::Regex(".*rs".into())));
    assert_eq!(render(&koil).names, ["file.rs"]);
    // and back
    let path = render(&koil).path;
    assert!(navigate(&mut koil, &path, &glob, None).moved);
    assert_eq!(koil.pattern(), Some(&Pattern::Glob(".*rs".into())));
    // one that isn't a regex is the path field's error, and koil stays
    let updated = navigate(&mut koil, &format!("{dir}/*.rs"), &glob, None);
    assert!(updated.ok, "{updated:?}");
    let path = render(&koil).path;
    let updated = navigate(&mut koil, &path, &regex, None);
    assert!(
        !updated.ok && !updated.path_problems.is_empty(),
        "{updated:?}"
    );
    assert_eq!(koil.pattern(), Some(&Pattern::Glob("*.rs".into())));
}

#[test]
fn test_up() {
    let (_temp, mut koil) = koil_with(&["dir/src"], &["dir/a.rs", "dir/src/main.rs"]);
    let settings = koil.settings().clone();
    let up = |koil: &Koil, name: &str, count| {
        let rendered = render(koil);
        let line = rendered.names.iter().position(|n| n == name).unwrap();
        super::up(koil, &rendered.text, &rendered.hidden, line, count)
    };
    let to = |open: &str, from: &str| Up {
        open: open.to_string(),
        from: from.to_string(),
    };
    // a dir's parents
    assert_eq!(up(&koil, "dir/", 1), to("..", ""));
    assert_eq!(up(&koil, "dir/", 3), to("../../..", ""));
    // a pattern is a level of its own: its base dir, on what the entry is in
    let path = format!("{}/dir/**/*.rs", render(&koil).path);
    assert!(navigate(&mut koil, &path, &settings, None).ok);
    assert_eq!(render(&koil).names, ["a.rs", "src/main.rs"]);
    assert_eq!(up(&koil, "src/main.rs", 1), to(".", "src/"));
    assert_eq!(up(&koil, "a.rs", 0), to(".", "a.rs"));
    assert_eq!(up(&koil, "a.rs", 2), to("..", ""));
    // which opens the base dir, without the pattern
    let dir = koil.current_dir().to_path_buf();
    assert!(navigate(&mut koil, &path, &settings, Some(".")).moved);
    assert_eq!((koil.current_dir(), koil.pattern()), (dir.as_path(), None));
    assert_eq!(render(&koil).names, ["src/", "a.rs"]);
}

/// Where `g-` goes from the entry `name` of the listing `text`, once it's
/// opened: the listing there, and the line `g-` puts the cursor on.
fn go_to_folder(
    koil: &mut Koil,
    (text, hidden): (&str, &[Hidden]),
    name: &str,
) -> (Rendered, Option<usize>) {
    let line = text.split('\n').position(|line| line.ends_with(name));
    let to = folder_on_line(koil, text, hidden, line.unwrap());
    assert_eq!((to.message.as_str(), to.hidden), ("", false));
    let (path, settings) = (show_path(koil.current_dir()), koil.settings().clone());
    let updated = super::update(koil, &path, text, hidden, &settings, Some(&to.open), None);
    assert!(updated.ok && updated.moved, "{updated:?}");
    let rendered = render(koil);
    let on = rendered.names.iter().position(|name| *name == to.from);
    (rendered, on)
}

#[test]
fn test_folder_on_line() {
    let files = ["a/b/bob.rs", "a/b/z", "a/.bob/x", "bob", "~/bob"];
    let (_temp, mut koil) = koil_with(&["a/b/bobs", "a/.bob", "~"], &files);
    let dir = show_path(koil.current_dir());
    let settings = koil.settings().clone();
    // in a dir's own listing there's nowhere to go
    let rendered = render(&koil);
    let on = |koil: &Koil, line| folder_on_line(koil, &rendered.text, &rendered.hidden, line);
    assert_eq!(on(&koil, 0), Folder::default());
    assert_eq!(on(&koil, 9).message, NO_ENTRY);
    // but there is for what words find in it: the dir a file is in
    let find = |koil: &mut Koil| {
        assert!(navigate_finding(koil, &dir, "bob", &settings).ok);
        let rendered = render(koil);
        (rendered.text, rendered.hidden)
    };
    let (text, hidden) = find(&mut koil);
    let (there, at) = go_to_folder(&mut koil, (&text, &hidden), "a/b/bob.rs");
    assert_eq!((there.path, there.finds), (format!("{dir}/a/b"), None));
    assert_eq!(there.names, ["bobs/", "bob.rs", "z"]);
    assert_eq!(at, Some(1));
    // the one a dir is in, not the dir
    let (text, hidden) = find(&mut koil);
    let (there, at) = go_to_folder(&mut koil, (&text, &hidden), "a/b/bobs/");
    assert_eq!((there.path, at), (format!("{dir}/a/b"), Some(0)));
    // the open dir itself, without the words
    let (text, hidden) = find(&mut koil);
    let (there, at) = go_to_folder(&mut koil, (&text, &hidden), "  bob");
    assert_eq!((there.path, there.finds), (dir.clone(), None));
    assert_eq!(there.names[at.unwrap()], "bob");
    // a dir named as the home dir is written
    let (text, hidden) = find(&mut koil);
    let (there, at) = go_to_folder(&mut koil, (&text, &hidden), "~/bob");
    assert_eq!((there.path, at), (format!("{dir}/~"), Some(0)));
}

#[test]
fn test_folder_on_line_edited() {
    let files = ["a/bob.rs", "a/z", "b/y"];
    let (_temp, mut koil) = koil_with(&["a", "b"], &files);
    let dir = show_path(koil.current_dir());
    let settings = koil.settings().clone();
    assert!(navigate_finding(&mut koil, &dir, "bob", &settings).ok);
    // one renamed, copied and moved is on the line it then has there
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, _| {
        Some(format!(
            "{}\n{}",
            line.replace("bob", "rob"),
            line.replace("a/bob", "b/bob")
        ))
    });
    let mut other = koil.clone();
    let (there, at) = go_to_folder(&mut koil, (&text, &hidden), "a/rob.rs");
    assert_eq!(
        (there.names, at),
        (vec!["rob.rs".to_string(), "z".to_string()], Some(0))
    );
    let (there, at) = go_to_folder(&mut other, (&text, &hidden), "b/bob.rs");
    assert_eq!(
        (there.names, at),
        (vec!["bob.rs".to_string(), "y".to_string()], Some(0))
    );
}

#[test]
fn test_folder_on_line_hidden() {
    let (_temp, mut koil) = koil_with(&["a"], &["a/.env"]);
    let dir = show_path(koil.current_dir());
    let settings = koil.settings().clone();
    // words find a hidden file they name, which its dir's listing leaves out
    assert!(navigate_finding(&mut koil, &dir, ".env", &settings).ok);
    let rendered = render(&koil);
    let to = folder_on_line(&koil, &rendered.text, &rendered.hidden, 0);
    let expected = Folder {
        open: "a".to_string(),
        from: ".env".to_string(),
        hidden: true,
        message: String::new(),
    };
    assert_eq!(to, expected);
}

#[test]
fn test_slashed() {
    assert_eq!(slashed("dir", true), "dir/");
    assert_eq!(slashed("file", false), "file");
    // a root has its `/` already
    assert_eq!(slashed("/", true), "/");
    assert_eq!(slashed("C:/", true), "C:/");
}

#[cfg(windows)]
#[test]
fn test_drives() {
    let (temp, mut koil) = koil();
    let settings = koil.settings().clone();
    let root = koil.current_dir().ancestors().last().unwrap().to_path_buf();
    let drive = root.to_str().unwrap().trim_end_matches('\\').to_string();
    let path = render(&koil).path;
    assert!(navigate(&mut koil, &path, &settings, Some(&drive)).ok);
    assert_eq!(koil.current_dir(), root);
    // `-` from a drive's root goes to the drives, on that drive
    let rendered = render(&koil);
    let up = super::up(&koil, &rendered.text, &rendered.hidden, 0, 1);
    let updated = navigate(&mut koil, &rendered.path, &settings, Some(&up.open));
    assert!(updated.ok && updated.moved);
    assert_eq!(updated.from, format!("{drive}/"));
    let rendered = render(&koil);
    assert_eq!(rendered.path, "/");
    let line = (rendered.names.iter()).position(|n| *n == format!("{drive}/"));
    let line = line.expect("the drive is listed");
    let text = rendered.text.split('\n').nth(line).unwrap();
    assert_eq!(text, format!("{DRIVE_ICON}  {drive}/"));
    assert!(pending(&koil, &rendered.text, &rendered.hidden).is_empty());
    let checked = check(&koil, &rendered.text, &rendered.hidden);
    assert_eq!(checked.problems, []);
    // Enter opens it, and `%` is it, as from the path field it's every drive
    let target = target_on_line(&koil, &rendered.text, &rendered.hidden, line);
    assert_eq!(target, Some(Target::Dir(drive.clone())));
    let on_line = path_on_line(&koil, &rendered.text, &rendered.hidden, line);
    assert_eq!(on_line, unicode(&root));
    let field = paths_in_field(&koil, &rendered.text, &rendered.hidden).unwrap();
    assert!(field.contains(&unicode(&root).unwrap()));
    // a file isn't looked for on the current drive
    assert_eq!(file_at(&koil, "Windows/notepad.exe"), None);
    // nor on the open one, as a folder isn't, unless its drive is written
    let mut open = koil_core::Koil::default();
    open.open(temp.path()).unwrap();
    let file = open.current_dir().join("file.rs");
    fs::write(&file, "").unwrap();
    let shown = koil_core::with_slashes(&file).display().to_string();
    let nowhere = shown.split_once(':').unwrap().1;
    assert!(nowhere.starts_with('/'), "{nowhere}");
    assert_eq!(file_at(&open, nowhere), None);
    assert_eq!(file_at(&open, &format!("/{shown}")), Some(file));
    let updated = navigate(&mut koil, "/", &settings, Some(&drive));
    assert!(updated.ok);
    assert_eq!(koil.current_dir(), root);
}

#[test]
fn test_quoted_path() {
    let (temp, mut koil) = koil();
    fs::create_dir(temp.path().join("my dir")).unwrap();
    fs::write(temp.path().join("my dir/a.rs"), "").unwrap();
    let settings = koil.settings().clone();
    let dir = show_path(koil.current_dir());
    let mut paths = vec![
        format!(r#""{dir}/my dir""#),
        format!("'{dir}/my dir'"),
        format!(r#"{dir}/"my dir""#),
    ];
    if cfg!(not(windows)) {
        paths.push(format!(r"{dir}/my\ dir"));
    }
    for path in paths {
        let mut koil = koil.clone();
        // a path as a terminal writes it opens, and is then shown as it is
        let rendered = render(&koil);
        let (text, hidden) = (&rendered.text, &rendered.hidden);
        let updated = update(&mut koil, &path, text, hidden, &settings, None);
        assert!(updated.ok && updated.moved, "{path}: {updated:?}");
        assert_eq!(render(&koil).path, format!("{dir}/my dir"), "{path}");
    }
    // also with a pattern after it
    let path = format!(r#""{dir}/my dir"/*.rs"#);
    let rendered = render(&koil);
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    let updated = update(&mut koil, &path, text, hidden, &settings, None);
    assert!(updated.ok && updated.moved, "{updated:?}");
    assert_eq!(render(&koil).path, format!("{dir}/my dir/*.rs"));
    assert_eq!(render(&koil).names, ["a.rs"]);
}

#[test]
fn test_quoted_path_syntax() {
    let (temp, koil) = koil();
    fs::create_dir(temp.path().join("my dir")).unwrap();
    let dir = show_path(koil.current_dir());
    let pattern = |line: &str| -> Vec<String> {
        let utf16: Vec<u16> = line.encode_utf16().collect();
        let spans = path_syntax(&koil, line, true).into_iter();
        let text = |s: &Span| String::from_utf16(&utf16[s.start..s.start + s.length]).unwrap();
        spans
            .filter(|s| s.kind == "pattern")
            .map(|s| text(&s))
            .collect()
    };
    // a quoted name isn't a regex, even with a `.` in it, and if it isn't
    // there
    assert_eq!(pattern(&format!(r#"{dir}/"my.dir"/.+"#)), [".+"]);
    assert_eq!(pattern(&format!("{dir}/my.dir/.+")), ["my.dir/.+"]);
    assert_eq!(pattern(&format!(r#"{dir}/"my dir"/.+"#)), [".+"]);
    assert_eq!(pattern(r#""my dir"/.+"#), [".+"]);
    assert_eq!(pattern(r#""my dir/x"/.+"#), [".+"]);
    assert_eq!(pattern(r#""my dir"/"x"."#), [r#""x"."#]);
    assert_eq!(pattern(r#""my dir""#), Vec::<String>::new());
    // after the home dir, which isn't a regex either
    if std::env::home_dir().is_some() {
        assert_eq!(pattern("~/.+"), [".+"]);
        assert_eq!(pattern(r#""~"/.+"#), [".+"]);
    }
    if cfg!(not(windows)) {
        assert_eq!(pattern(&format!(r"{dir}/my\ dir/.+")), [".+"]);
        assert_eq!(pattern(r"my\.dir/.+"), [".+"]);
    }
}

/// `words` found in the open dir as they're typed, as [`find`] gives them.
fn found(koil: &Koil, words: &str, settings: &Settings) -> Found {
    let dir = show_path(koil.current_dir());
    let found = find(koil, None, &dir, words, settings.clone(), Arc::default()).unwrap();
    // the same from a walk made before
    let index = koil
        .find_index(&dir, settings.clone(), Arc::default())
        .unwrap();
    let indexed = find(
        koil,
        Some(&index),
        &dir,
        words,
        settings.clone(),
        Arc::default(),
    );
    assert_eq!(indexed.unwrap(), found);
    found
}

#[test]
fn test_find() {
    let files = ["a/bob.rs", "b/kabob", "b/target/bob", "c"];
    let (_temp, mut koil) = koil_with(&["a", "b/target"], &files);
    let dir = show_path(koil.current_dir());
    let settings = koil.settings().clone();
    // before it's opened, it's as the listing then has it
    let typed = found(&koil, "bob -target", &settings);
    assert_eq!((typed.count, typed.message.as_str()), (2, ""));
    assert_eq!(koil.pattern(), None);
    let words = "bob -target";
    let updated = navigate_finding(&mut koil, &dir, words, &settings);
    assert!(updated.ok && updated.moved, "{updated:?}");
    let rendered = render(&koil);
    assert_eq!(rendered.names, ["a/bob.rs", "b/kabob"]);
    // what's open is the dir, as the path field has it apart
    assert_eq!(rendered.path, dir);
    assert_eq!((typed.text, typed.colors), (rendered.text, rendered.colors));
    // where, and what, for the path field
    let finds = Finds {
        dir: dir.clone(),
        words: "bob -target".to_string(),
    };
    assert_eq!(rendered.finds, Some(finds));
    // sorted by itself, with what that's by after the lines
    let by_date = Settings {
        find_sort: Sort {
            by: SortBy::Modified,
            ..Sort::default()
        },
        regex: true,
        ..settings.clone()
    };
    let updated = navigate_finding(&mut koil, &dir, words, &by_date);
    // the same words, whatever a path is read as
    assert!(updated.ok && !updated.moved, "{updated:?}");
    // the field's path alone is the dir again
    let path = render(&koil).path;
    assert!(navigate(&mut koil.clone(), &path, &by_date, None).moved);
    let rendered = render(&koil);
    assert_eq!(rendered.notes.infos.len(), 2);
    // up is where it looked, on what the entry is in
    let up = up(&koil, &rendered.text, &rendered.hidden, 0, 1);
    assert_eq!(up.open, ".");
    assert!(navigate(&mut koil, &dir, &by_date, Some(&up.open)).ok);
    let rendered = render(&koil);
    assert_eq!((rendered.path, rendered.finds), (dir, None));
    assert!(rendered.notes.infos.is_empty());
}

#[test]
fn test_find_many_or_none() {
    let files: Vec<String> = (0..MOST_FOUND + 5).map(|i| format!("f{i:03}")).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let (_temp, koil) = koil_with(&[], &files);
    let settings = koil.settings().clone();
    let many = found(&koil, "f", &settings);
    assert_eq!(many.count, MOST_FOUND + 5);
    assert_eq!(many.text.lines().count(), MOST_FOUND);
    assert_eq!(many.nothing, "");
    let none = Found {
        nothing: "Nothing found".to_string(),
        ..Found::default()
    };
    assert_eq!(found(&koil, "g", &settings), none);
    // names never found
    let skips = Settings {
        find_skip: names_between_commas("f00*, ,f1*"),
        ..settings.clone()
    };
    assert_eq!(skips.find_skip, ["f00*", "f1*"]);
    assert_eq!(found(&koil, "f", &skips).count, MOST_FOUND + 5 - 110);
    // a dir that's gone, and nobody waiting for it
    let gone = find(&koil, None, "gone", "f", settings.clone(), Arc::default()).unwrap();
    assert!(gone.message.contains("doesn't exist"), "{}", gone.message);
    let stop = Arc::new(AtomicBool::new(true));
    assert_eq!(find(&koil, None, ".", "f", settings, stop), None);
}

#[test]
fn test_found_marks() {
    let names = [
        "koil/src/listing.rs".to_string(),
        "é/kÉb".to_string(),
        String::new(),
    ];
    assert_eq!(
        found_marks("koil éb", &names),
        [vec![[0, 4]], vec![[3, 5]], vec![]]
    );
}

#[test]
fn test_find_syntax() {
    let parts = |words: &str, expected: &[(&str, &str)]| {
        let utf16: Vec<u16> = words.encode_utf16().collect();
        let text = |s: &Span| String::from_utf16(&utf16[s.start..s.start + s.length]).unwrap();
        let mut spans = find_syntax(words).into_iter();
        // all of them, then their parts
        if !words.is_empty() {
            let all = spans.next().map(|s| (text(&s), s.kind));
            assert_eq!(all, Some((words.to_string(), "pattern")));
        }
        let spans: Vec<(String, &str)> = spans.map(|s| (text(&s), s.kind)).collect();
        let expected: Vec<(String, &str)> = (expected.iter())
            .map(|&(text, kind)| (text.to_string(), kind))
            .collect();
        assert_eq!(spans, expected, "{words}");
    };
    parts("", &[]);
    parts("a-b c/", &[]);
    parts("é *.rs -t*t x", &[("*", "anchor"), ("-t*t", "class")]);
    parts(
        r#""a -b" -"c d" -e"#,
        &[
            (r#""a -b""#, "quantifier"),
            (r#"-"c d""#, "class"),
            ("-e", "class"),
        ],
    );
    // as it's typed
    parts(r#"a "b *"#, &[(r#""b *"#, "quantifier")]);
    parts(r#"-"b *"#, &[(r#"-"b *"#, "class")]);
}

#[test]
fn test_home_path() {
    let (_temp, mut koil) = koil();
    if std::env::home_dir().is_none() {
        return;
    }
    let settings = koil.settings().clone();
    // `~` opens the home dir, also in quotes, like a pasted path
    for path in ["~", r#""~""#, "'~/'"] {
        let mut koil = koil.clone();
        let rendered = render(&koil);
        let (text, hidden) = (&rendered.text, &rendered.hidden);
        let updated = update(&mut koil, path, text, hidden, &settings, None);
        assert!(updated.ok && updated.moved, "{path}: {updated:?}");
        assert_eq!(render(&koil).path, "~", "{path}");
    }
    // but not after the start, where it's a name
    let rendered = render(&koil);
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    let updated = update(&mut koil, "dir/~", text, hidden, &settings, None);
    assert!(!updated.ok);
    assert!(
        updated.message.ends_with("/dir/~` doesn't exist"),
        "{updated:?}"
    );
}

/// What Tab completes in the path field `line`, at its end, in a temp dir
/// with `src/`, `src-old/`, `Abc/`, `aBd/`, `my_tests/`, `my_tools/`,
/// `🍄/sub/` and the file `script`: where the options start, what it fills
/// in, and the options.
fn completed(line: &str) -> (usize, String, Vec<String>) {
    completed_as(line, false)
}

/// As `completed`, with the files too if `files` (`:e`'s path).
fn completed_as(line: &str, files: bool) -> (usize, String, Vec<String>) {
    let dirs = [
        "src", "src-old", "Abc", "aBd", "my_tests", "my_tools", "🍄/sub",
    ];
    let (_temp, koil) = koil_with(&dirs, &["script"]);
    let cursor = utf16_len(line);
    let c = complete(&koil, line, cursor, &Settings::default(), files);
    for option in &c.options {
        assert!(option.icon.chars().all(is_private_use), "{}", option.icon);
    }
    let names = c.options.into_iter().map(|o| o.name).collect();
    (c.start, c.fill, names)
}

#[test]
fn test_complete() {
    let fill = |line| completed(line).1;
    // the only option, or what all of them start with
    assert_eq!(fill("src-"), "src-old/");
    assert_eq!(fill("s"), "src");
    // else nothing, and Tab shows them
    assert_eq!(
        completed("src"),
        (0, String::new(), vec!["src/".into(), "src-old/".into()])
    );
    // case is ignored unless what's written has an uppercase letter, and
    // what they share is read with case, so it can be less than that
    assert_eq!(
        completed("a"),
        (0, String::new(), vec!["Abc/".into(), "aBd/".into()])
    );
    assert_eq!(
        completed("ab"),
        (0, String::new(), vec!["Abc/".into(), "aBd/".into()])
    );
    assert_eq!(fill("abc"), "Abc/");
    assert_eq!(fill("A"), "Abc/");
    assert_eq!(completed("AB"), (0, String::new(), vec![]));
    // with no dir starting with it, the ones with its characters in order,
    // and what they all start with only if it keeps them
    let tools = || vec!["my_tests/".to_string(), "my_tools/".into()];
    assert_eq!(fill("myto"), "my_tools/");
    assert_eq!(completed("myt"), (0, "my_t".into(), tools()));
    assert_eq!(completed("ts"), (0, String::new(), tools()));
    // after the spaces before the path, and in UTF-16
    assert_eq!(
        completed("  src-"),
        (2, "src-old/".into(), vec!["src-old/".into()])
    );
    assert_eq!(completed("🍄/"), (3, "sub/".into(), vec!["sub/".into()]));
    assert_eq!(completed("script/"), (0, String::new(), vec![]));
}

#[test]
fn test_complete_files() {
    // the files too, without a `/`, for `:e`
    assert_eq!(
        completed_as("s", true),
        (
            0,
            String::new(),
            vec!["script".into(), "src/".into(), "src-old/".into()]
        )
    );
    assert_eq!(completed_as("scr", true).1, "script");
    assert_eq!(completed("scr").2, Vec::<String>::new());
}

#[test]
fn test_complete_for_shell() {
    let (temp, mut koil) = koil();
    let dir = temp.path().join("odd");
    // names a line can't have as they are
    for name in ["shot\u{a0}1.png", "shot\u{a0}2.png", " lead", "end "] {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(name), "").unwrap();
    }
    // Windows has no names with a line break, nor that end with a space
    if cfg!(unix) {
        std::fs::write(dir.join("line\nbreak"), "").unwrap();
        std::fs::create_dir(dir.join("in\u{a0}dir")).unwrap();
        std::fs::write(dir.join("in\u{a0}dir/file"), "").unwrap();
    }
    koil.open(&dir).unwrap();
    let completed = |word: &str| {
        let c = complete_for_shell(&koil, word, &Settings::default());
        let options = c.options.into_iter().map(|o| (o.name, o.label));
        (c.start, c.fill, options.collect::<Vec<_>>())
    };
    let option = |name: &str, label: &str| (name.to_string(), label.to_string());
    // with the names as they are, and shown as in the listing
    let shots = vec![
        option("shot\u{a0}1.png", "shot␣1.png"),
        option("shot\u{a0}2.png", "shot␣2.png"),
    ];
    assert_eq!(completed("sh"), (0, "shot\u{a0}".into(), shots.clone()));
    // also from what's completed so far
    assert_eq!(completed("shot\u{a0}"), (0, String::new(), shots));
    assert_eq!(completed("shot\u{a0}2").1, "shot\u{a0}2.png");
    assert_eq!(completed(" l").1, " lead");
    if cfg!(unix) {
        assert_eq!(completed("li").1, "line\nbreak");
        assert_eq!(completed("line\nb").1, "line\nbreak");
        assert_eq!(completed("en").1, "end ");
        assert_eq!(completed("in").1, "in\u{a0}dir/");
        assert_eq!(
            completed("in\u{a0}dir/f"),
            (7, "file".into(), vec![option("file", "")])
        );
    }
}

#[test]
fn test_complete_at_cursor() {
    let (_temp, koil) = koil();
    // only what's before the cursor
    let c = complete(&koil, "di/x", 2, &Settings::default(), false);
    assert_eq!((c.start, c.fill.as_str()), (0, "dir/"));
    // and past the line's end, all of it (not a letter alone, which on
    // Windows is also a drive's)
    let c = complete(&koil, "di", 5, &Settings::default(), false);
    assert_eq!(c.fill, "dir/");
}

#[test]
fn test_shared_start() {
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(shared_start(&names(&[])), "");
    assert_eq!(shared_start(&names(&["src/"])), "src/");
    assert_eq!(shared_start(&names(&["src/", "src-old/", "srv/"])), "sr");
    assert_eq!(shared_start(&names(&["ab/", "a/"])), "a");
    assert_eq!(shared_start(&names(&["🍄a/", "🍄b/"])), "🍄");
}

/// `text` (with `hidden`) after `edits`, as vim makes them: an icon an edit
/// touches loses its hidden text.
fn merged(text: &str, hidden: &[Hidden], edits: &[TextEdit]) -> (String, Vec<Hidden>) {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    let mut hidden = hidden.to_vec();
    for edit in edits.iter().rev() {
        let new: Vec<u16> = edit.text.encode_utf16().collect();
        let (removed, added) = (edit.end - edit.start, new.len());
        units.splice(edit.start..edit.end, new);
        hidden.retain(|h| h.at + utf16_len(&h.icon) <= edit.start || h.at >= edit.end);
        for h in hidden.iter_mut().filter(|h| h.at >= edit.end) {
            h.at = h.at + added - removed;
        }
        let at = |h: &Hidden| Hidden {
            at: h.at + edit.start,
            ..h.clone()
        };
        hidden.extend(edit.hidden.iter().map(at));
        hidden.sort_by_key(|h| h.at);
    }
    (String::from_utf16(&units).unwrap(), hidden)
}

/// Syncs the listing `text` (with `hidden`), and returns it with what
/// changed on disk.
fn synced_text(koil: &mut Koil, text: &str, hidden: &[Hidden]) -> (Synced, String, Vec<Hidden>) {
    let synced = sync(koil, text, hidden);
    let (text, hidden) = merged(text, hidden, &synced.merge.edits);
    (synced, text, hidden)
}

/// What a sync takes out of the listing isn't one of its files any more, or the
/// watcher takes it for one that's listed: on Windows, a file whose attributes
/// hid it never came back once they showed it again.
#[test]
fn test_sync_files_listed() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    // as Koil has the dir's path: the temp dir's own may go through a
    // symlink (macOS), or be a short name (`RUNNER~1`, CI's Windows)
    let root = koil.current_dir().to_path_buf();
    let (notes, hidden) = (root.join("notes"), root.join(".notes"));
    assert!(rendered.looks.files.contains_key(&notes));
    fs::rename(&notes, &hidden).unwrap();
    let synced = sync(&mut koil, &rendered.text, &rendered.hidden);
    let mut listed: Vec<_> = synced.looks.files.into_keys().collect();
    listed.sort();
    let mut again: Vec<_> = render(&koil).looks.files.into_keys().collect();
    again.sort();
    assert_eq!(listed, again);
    assert!(!listed.contains(&hidden));
}

#[test]
fn test_sync_unchanged_listing() {
    let (temp, mut koil) = koil();
    let rendered = render(&koil);
    let root = temp.path();
    fs::write(root.join("alpha"), "").unwrap();
    fs::create_dir(root.join("zdir")).unwrap();
    fs::remove_file(root.join("notes")).unwrap();
    fs::rename(root.join("file.rs"), root.join("main.rs")).unwrap();
    let (synced, text, hidden) = synced_text(&mut koil, &rendered.text, &rendered.hidden);
    assert!(synced.questions.is_empty());
    assert!(!synced.moved);
    // as if it was read again, as nothing was edited
    let again = render(&koil);
    assert_eq!(names(&text), again.names);
    assert_eq!((text, hidden), (again.text, again.hidden));
    // only the changed lines are edited (the ones after `dir/`, as one)
    assert_eq!(synced.merge.edits.len(), 1);
    let first = rendered.text.split('\n').next().unwrap();
    assert_eq!(synced.merge.edits[0].start, utf16_len(first) + 1);
    assert!(koil.compute_actions().is_empty());
}

/// The names in the listing `text`.
fn names(text: &str) -> Vec<String> {
    let parsed = parse(text, &[]);
    parsed.entries.iter().map(entry_name).collect()
}

#[test]
fn test_sync_keeps_edits() {
    let (temp, mut koil) = koil();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => Some(line.replace("notes", "todo")),
        "file.rs" => None,
        _ => Some(line.to_string()),
    });
    fs::write(temp.path().join("alpha"), "").unwrap();
    let (synced, text, hidden) = synced_text(&mut koil, &text, &hidden);
    assert!(synced.questions.is_empty());
    assert_eq!(names(&text), ["dir/", "alpha", "todo"]);
    let updated = update_listing(&mut koil, &text, &hidden);
    assert!(updated.ok, "{updated:?}");
    let mut actions = action_texts(&koil);
    actions.sort();
    assert_eq!(actions, ["DELETE file.rs", "MOVE   notes -> todo"]);
}

#[test]
fn test_sync_asks() {
    let (temp, mut koil) = koil();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => None,
        "file.rs" => Some(line.replace("file.rs", "lib.rs")),
        _ => Some(line.to_string()),
    });
    let root = temp.path();
    fs::rename(root.join("notes"), root.join("notes.md")).unwrap();
    fs::rename(root.join("file.rs"), root.join("main.rs")).unwrap();
    let (synced, text, hidden) = synced_text(&mut koil, &text, &hidden);
    // what the user deleted is kept, until they say otherwise
    assert_eq!(names(&text), ["dir/", "lib.rs", "notes.md"]);
    let questions: Vec<&str> = synced.questions.iter().map(|q| q.text.as_str()).collect();
    assert_eq!(
        questions,
        [
            "`notes` was renamed to `notes.md` on disk, but you deleted it. Delete it anyway?",
            "`file.rs` was renamed to `main.rs` on disk, but you renamed it to `lib.rs`. \
             Keep `main.rs` instead?",
        ]
    );
    // yes to both
    let mut text = text;
    let mut hidden = hidden;
    for question in &synced.questions {
        let merge = resolve(
            &mut koil,
            &DirSizes::new(),
            &text,
            &hidden,
            &question.conflicts,
        );
        (text, hidden) = merged(&text, &hidden, &merge.edits);
    }
    assert_eq!(names(&text), ["dir/", "main.rs"]);
    let updated = update_listing(&mut koil, &text, &hidden);
    assert!(updated.ok, "{updated:?}");
    assert_eq!(action_texts(&koil), ["DELETE notes.md"]);
}

#[test]
fn test_sync_edits_at_the_ends() {
    let (temp, mut koil) = koil();
    let root = temp.path();
    let rendered = render(&koil);
    // the last line goes with the line break before it
    fs::remove_file(root.join("notes")).unwrap();
    let (synced, text, hidden) = synced_text(&mut koil, &rendered.text, &rendered.hidden);
    assert_eq!(names(&text), ["dir/", "file.rs"]);
    assert!(!text.ends_with('\n'));
    assert_eq!(synced.merge.edits[0].text, "");
    // all of them
    fs::remove_file(root.join("file.rs")).unwrap();
    fs::remove_dir(root.join("dir")).unwrap();
    let (_, text, hidden) = synced_text(&mut koil, &text, &hidden);
    assert_eq!((text.as_str(), hidden.len()), ("", 0));
    // into an empty listing, and after the last line
    fs::write(root.join("b"), "").unwrap();
    let (_, text, hidden) = synced_text(&mut koil, &text, &hidden);
    assert_eq!(names(&text), ["b"]);
    fs::write(root.join("c"), "").unwrap();
    let (_, text, hidden) = synced_text(&mut koil, &text, &hidden);
    assert_eq!(names(&text), ["b", "c"]);
    // a new entry the user wrote stays last, and one on disk goes before it
    let text = format!("{text}\nnew");
    fs::write(root.join("d"), "").unwrap();
    let (_, text, _) = synced_text(&mut koil, &text, &hidden);
    assert_eq!(names(&text), ["b", "c", "d", "new"]);
}

#[test]
fn test_sync_open_dir_gone() {
    let (temp, mut koil) = koil();
    koil.open("dir").unwrap();
    fs::remove_dir(temp.path().join("dir")).unwrap();
    let synced = sync(&mut koil, "", &[]);
    assert!(synced.moved);
    assert!(
        synced.message.contains("isn't a directory, opened"),
        "{}",
        synced.message
    );
    assert_eq!(names(&render(&koil).text), ["file.rs", "notes"]);
}

#[test]
fn test_sync_lines_out_of_order() {
    let (temp, mut koil) = koil();
    let rendered = render(&koil);
    // the user moved `notes` up
    let lines: Vec<&str> = rendered.text.split('\n').collect();
    let text = [lines[0], lines[2], lines[1]].join("\n");
    let hidden = parse(&rendered.text, &rendered.hidden);
    let at = |line: usize| {
        utf16_len(
            &lines[..line]
                .iter()
                .map(|l| format!("{l}\n"))
                .collect::<String>(),
        )
    };
    let ids: Vec<String> = hidden
        .entries
        .iter()
        .map(|e| e.id.unwrap().0.to_string())
        .collect();
    let icon = |line: usize| {
        rendered
            .hidden
            .iter()
            .find(|h| h.at == at(line))
            .unwrap()
            .icon
            .clone()
    };
    let hidden = vec![
        Hidden {
            at: 0,
            icon: icon(0),
            text: ids[0].clone(),
        },
        Hidden {
            at: utf16_len(lines[0]) + 1,
            icon: icon(2),
            text: ids[2].clone(),
        },
        Hidden {
            at: utf16_len(lines[0]) + utf16_len(lines[2]) + 2,
            icon: icon(1),
            text: ids[1].clone(),
        },
    ];
    assert_eq!(names(&text), ["dir/", "notes", "file.rs"]);
    fs::write(temp.path().join("m"), "").unwrap();
    let (_, text, _) = synced_text(&mut koil, &text, &hidden);
    assert_eq!(names(&text), ["dir/", "m", "notes", "file.rs"]);
}

// Enter on a new file creates it (with its new dir) before the other
// changes, which stay, and the listing then shows it on disk.
#[test]
fn test_create_now() {
    let (temp, mut koil) = koil();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => Some("new/file.txt\nother".to_string()),
        _ => Some(line.to_string()),
    });
    let settings = koil.settings().clone();
    let updated = update(&mut koil, &rendered.path, &text, &hidden, &settings, None);
    assert!(updated.ok, "{updated:?}");
    let path = [koil.current_dir().join("new/file.txt")];
    assert_eq!(
        create_steps(&koil, &path),
        Ok(vec![
            "ADD    new/".to_string(),
            "ADD    new/file.txt".to_string()
        ])
    );
    assert_eq!(
        create_now(&mut koil, &path),
        Ok("`new/file.txt` created".to_string())
    );
    assert!(temp.path().join("new/file.txt").is_file());
    assert_eq!(
        action_texts(&koil),
        ["DELETE notes", "ADD    other"].map(String::from)
    );
    // `new/` has an ID now, so it isn't pending
    let rendered = render(&koil);
    let line = rendered.names.iter().position(|n| n == "new/").unwrap();
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    assert!(!pending(&koil, text, hidden).contains(&line));
    // a file that's there until it's moved away can't be
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "file.rs" => Some(format!("{}\nfile.rs", line.replace("file.rs", "main.rs"))),
        _ => Some(line.to_string()),
    });
    let updated = update(&mut koil, &rendered.path, &text, &hidden, &settings, None);
    assert!(updated.ok, "{updated:?}");
    assert_eq!(
        create_steps(&koil, &[koil.current_dir().join("file.rs")]),
        Err(format!(
            "`file.rs` can't be created before the other changes are applied ({})",
            key("Space Space")
        ))
    );
}

// Enter on a copy makes it before the other changes, which stay, as for a
// new file, and opening the file it copies makes the copies first.
#[test]
fn test_copy_now() {
    let (temp, mut koil) = koil();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => Some(format!(
            "{line}\n{}\n{}\nother",
            line.replace("notes", "notes 2"),
            line.replace("notes", "new/notes")
        )),
        _ => Some(line.to_string()),
    });
    let settings = koil.settings().clone();
    let updated = update(&mut koil, &rendered.path, &text, &hidden, &settings, None);
    assert!(updated.ok, "{updated:?}");
    let notes = koil.current_dir().join("notes");
    let copies = [path_in(&koil, "new/notes"), path_in(&koil, "notes 2")];
    assert_eq!(
        copies_of(&koil, Some(&notes), None),
        Ok(Copies {
            paths: copies.to_vec(),
            steps: [
                "COPY   notes -> notes 2",
                "ADD    new/",
                "COPY   notes -> new/notes"
            ]
            .map(String::from)
            .to_vec()
        })
    );
    assert_eq!(
        copies_of(&koil, Some(&koil.current_dir().join("file.rs")), None),
        Ok(Copies::default())
    );
    let copy = [koil.current_dir().join("notes 2")];
    assert_eq!(
        create_steps(&koil, &copy),
        Ok(vec!["COPY   notes -> notes 2".to_string()])
    );
    fs::write(&notes, "kept").unwrap();
    assert_eq!(
        create_now(&mut koil, &copy),
        Ok("`notes 2` copied".to_string())
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("notes 2")).unwrap(),
        "kept"
    );
    assert_eq!(
        action_texts(&koil),
        ["ADD    other", "ADD    new/", "COPY   notes -> new/notes"].map(String::from)
    );
    // its own entry now, not pending
    let rendered = render(&koil);
    let line = rendered.names.iter().position(|n| n == "notes 2").unwrap();
    let (text, hidden) = (&rendered.text, &rendered.hidden);
    assert!(!pending(&koil, text, hidden).contains(&line));
    let made: Vec<PathBuf> = copies.iter().map(PathBuf::from).collect();
    assert_eq!(
        create_now(&mut koil, &made[..1]),
        Ok("`new/notes` copied".to_string())
    );
    assert_eq!(action_texts(&koil), ["ADD    other"].map(String::from));
}

// Several are made at once, and the status line says what they are.
#[test]
fn test_create_now_several() {
    let (temp, mut koil) = koil();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => Some(format!(
            "{line}\n{}\n{}\n{}\nother",
            line.replace("notes", "1"),
            line.replace("notes", "2"),
            line.replace("notes", "3")
        )),
        _ => Some(line.to_string()),
    });
    let settings = koil.settings().clone();
    let updated = update(&mut koil, &rendered.path, &text, &hidden, &settings, None);
    assert!(updated.ok, "{updated:?}");
    let paths = |names: &[&str]| -> Vec<PathBuf> {
        names
            .iter()
            .map(|name| koil.current_dir().join(name))
            .collect()
    };
    let (copies, mixed) = (paths(&["1", "2"]), paths(&["3", "other"]));
    assert_eq!(
        create_now(&mut koil, &copies),
        Ok("2 copies made".to_string())
    );
    assert_eq!(create_now(&mut koil, &mixed), Ok("2 made".to_string()));
    for name in ["1", "2", "3", "other"] {
        assert!(temp.path().join(name).is_file(), "{name}");
    }
    assert!(action_texts(&koil).is_empty());
}

/// What Space d deletes for good, and says: at once, whatever else is
/// pending, but not what a change still has to copy. What's gone leaves the
/// listing at the next sync, without a question, also a line that renamed
/// it.
#[test]
fn test_delete_now() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => Some(format!("{line}\n{}", line.replace("notes", "copy"))),
        "file.rs" => Some(line.replace("file.rs", "main.rs")),
        _ => Some(line.to_string()),
    });
    let settings = koil.settings().clone();
    let updated = update(&mut koil, &rendered.path, &text, &hidden, &settings, None);
    assert!(updated.ok, "{updated:?}");
    let root = koil.current_dir().to_path_buf();
    let paths = |names: &[&str]| -> Vec<PathBuf> { names.iter().map(|n| root.join(n)).collect() };
    let refused = Err(format!(
        "`copy notes -> copy` has to be applied first ({})",
        key("Space Space")
    ));
    assert_eq!(delete_steps(&koil, &paths(&["dir", "notes"])), refused);
    let both = paths(&["dir", "file.rs"]);
    assert_eq!(
        delete_steps(&koil, &both),
        Ok(vec![
            "DELETE dir/".to_string(),
            "DELETE file.rs".to_string()
        ])
    );
    assert_eq!(
        delete_now(&mut koil, &both),
        Ok("2 permanently deleted".to_string())
    );
    assert!(!both[0].exists() && !both[1].exists());
    assert_eq!(action_texts(&koil), ["COPY   notes -> copy".to_string()]);
    let (synced, text, _) = synced_text(&mut koil, &text, &hidden);
    assert!(synced.questions.is_empty(), "{:?}", synced.questions);
    assert_eq!(names(&text), ["notes", "copy"]);

    koil.apply().unwrap();
    fs::create_dir(root.join("new")).unwrap();
    assert_eq!(
        delete_now(&mut koil, &paths(&["new"])),
        Ok("`new/` permanently deleted".to_string())
    );
    let gone = delete_now(&mut koil, &paths(&["new"])).unwrap_err();
    assert!(
        gone.starts_with("Failed to delete new, nothing was deleted: "),
        "{gone}"
    );
}

/// What's gone once deleting for good is stopped, or fails.
#[test]
fn test_describe_delete() {
    let (_temp, koil) = koil();
    let dir = koil.current_dir().join("dir");
    let done = |n: usize| vec![Action::DeleteFile(dir.join("x")); n];
    let stopped = |n: usize, partly: Option<&PathBuf>| {
        let error = KoilError::ApplyStopped {
            done: done(n),
            total: 3,
            partly: partly.cloned(),
        };
        describe_delete(&koil, &error)
    };
    assert_eq!(stopped(0, None), "Stopped, nothing was deleted");
    assert_eq!(stopped(2, None), "Stopped, 2 of 3 were permanently deleted");
    assert_eq!(
        stopped(0, Some(&dir)),
        "Stopped, but a part of `dir/` was permanently deleted"
    );
    assert_eq!(
        stopped(1, Some(&dir)),
        "Stopped, 1 of 3 were permanently deleted, and a part of `dir/`"
    );
    let error = KoilError::ApplyFailed {
        action: Action::DeleteDir(dir.clone()),
        done: 0,
        total: 1,
        partly: true,
        source: std::io::Error::other("why"),
    };
    assert_eq!(
        describe_delete(&koil, &error),
        "Failed to delete dir/, but a part of it was permanently deleted: why"
    );
}

// What a shell command could change: every copy, also of other files, as
// the listing has them before an update reads it.
#[test]
fn test_copies_of_listing() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    let notes = koil.current_dir().join("notes");
    let copy = |line: &str| format!("{line}\n{}", line.replace("notes", "notes 2"));
    // written, not read yet
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "notes" => Some(copy(line)),
        _ => Some(line.to_string()),
    });
    let listing = Some((text.as_str(), hidden.as_slice()));
    let paths = vec![path_in(&koil, "notes 2")];
    let steps = vec!["COPY   notes -> notes 2".to_string()];
    let made = Copies { paths, steps };
    assert_eq!(copies_of(&koil, Some(&notes), None), Ok(Copies::default()));
    assert_eq!(copies_of(&koil, Some(&notes), listing), Ok(made.clone()));
    assert_eq!(copies_of(&koil, None, listing), Ok(made.clone()));
    // read, then taken out of the listing again
    let settings = koil.settings().clone();
    let updated = update(&mut koil, &rendered.path, &text, &hidden, &settings, None);
    assert!(updated.ok, "{updated:?}");
    assert_eq!(copies_of(&koil, None, None), Ok(made));
    let listing = Some((rendered.text.as_str(), rendered.hidden.as_slice()));
    assert_eq!(copies_of(&koil, None, listing), Ok(Copies::default()));
}

#[test]
fn test_copies_of_needs_changes() {
    let (_temp, mut koil) = koil();
    let rendered = render(&koil);
    // notes copied to where file.rs is, which is renamed away
    let (text, hidden) = edited(&rendered, |line, name| match name {
        "file.rs" => Some(line.replace("file.rs", "main.rs")),
        "notes" => Some(format!("{line}\n{}", line.replace("notes", "file.rs"))),
        _ => Some(line.to_string()),
    });
    let settings = koil.settings().clone();
    let updated = update(&mut koil, &rendered.path, &text, &hidden, &settings, None);
    assert!(updated.ok, "{updated:?}");
    assert_eq!(
        copies_of(&koil, Some(&koil.current_dir().join("notes")), None),
        Err(format!(
            "`file.rs` would copy what changes in `notes`, and can't be made before the other \
             changes are applied ({})",
            key("Space Space")
        ))
    );
}

/// Renames `from` (in the open dir) to `to`, and applies it.
fn apply_rename(koil: &mut Koil, from: &str, to: &str) {
    let entries: Vec<Entry> = (koil.listing().into_iter())
        .map(|entry| match entry.name == Path::new(from) {
            true => Entry {
                name: to.into(),
                ..entry
            },
            false => entry,
        })
        .collect();
    koil.update(&entries).unwrap();
    koil.apply().unwrap();
}

#[test]
fn test_history() {
    let (temp, mut koil) = koil();
    apply_rename(&mut koil, "notes", "notes2");
    apply_rename(&mut koil, "notes2", "notes3");
    apply_rename(&mut koil, "file.rs", "main.rs");
    let list = history(&koil).unwrap();
    // newest first, each a heading with when it was applied
    assert_eq!(list.applies.len(), 3);
    let time = |i: usize| show_time(list.applied[i].time);
    assert!((0..3).all(|i| list.applies[i].text == time(i)));
    assert!((0..3).all(|i| list.applies[i].time == time(i)));
    assert!(list.applies.iter().all(|apply| apply.age == "today"));
    assert!(list.applies.iter().all(|apply| apply.open));
    let mut keys: Vec<&str> = list.applies.iter().map(|a| a.key.as_str()).collect();
    keys.dedup();
    assert_eq!(keys.len(), 3);
    // and under each what undoing it does, a line to pick a step
    let texts: Vec<&str> = list.steps.iter().map(|step| step.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "MOVE    main.rs -> file.rs",
            "MOVE    notes3 -> notes2",
            "MOVE    notes2 -> notes"
        ]
    );
    let at: Vec<(usize, usize)> = (list.steps.iter())
        .map(|step| (step.group, step.step))
        .collect();
    assert_eq!(at, [(0, 0), (1, 0), (2, 0)]);
    // the first rename can't be undone without the second one
    let needs: Vec<&[usize]> = list.steps.iter().map(|s| s.needs.as_slice()).collect();
    assert_eq!(needs, [&[][..], &[], &[1]]);
    assert!(list.steps.iter().all(|step| step.blocked.is_none()));
    assert!(list.applies.iter().all(|apply| apply.blocked.is_none()));

    // what's gone on disk can't be put back
    fs::remove_file(temp.path().join("main.rs")).unwrap();
    let list = history(&koil).unwrap();
    assert_eq!(list.steps[0].blocked.as_deref(), Some("`main.rs` is gone"));
    assert_eq!(
        list.applies[0].blocked.as_deref(),
        Some("`main.rs` is gone")
    );
    assert_eq!(
        list.steps[0].text.lines().last(),
        Some("Can't be undone: `main.rs` is gone")
    );
    assert!(list.steps[1].blocked.is_none());
    let stuck: Vec<bool> = list.steps.iter().map(|step| step.stuck).collect();
    assert_eq!(stuck, [true, false, false]);

    // and where it was applied, from another dir
    let dir = show_path(koil.current_dir());
    koil.open(temp.path().join("dir")).unwrap();
    let list = history(&koil).unwrap();
    let header = format!("{}  {dir}", show_time(list.applied[1].time));
    assert_eq!(list.applies[1].text, header);
    // its steps are relative to that dir, but as `u` lists them, to the
    // open one
    assert_eq!(list.steps[1].text, "MOVE    notes3 -> notes2");
    assert_eq!(
        list.applies[1].steps,
        [format!("MOVE    {dir}/notes3 -> {dir}/notes2")]
    );
}

/// A step that can't be undone only for another it needs isn't stuck: it
/// can be, once that one is forgotten.
#[test]
fn test_history_stuck() {
    let (temp, mut koil) = koil();
    let root = koil.current_dir().to_path_buf();
    apply_rename(&mut koil, "dir", "dir2");
    let new = Entry {
        id: None,
        name: "dir2/new".into(),
        is_dir: false,
    };
    let entries = [koil.listing(), vec![new]].concat();
    koil.update(&entries).unwrap();
    koil.apply().unwrap();
    fs::remove_file(temp.path().join("dir2/new")).unwrap();
    let list = history(&koil).unwrap();
    let steps: Vec<(bool, bool)> = (list.steps.iter())
        .map(|step| (step.blocked.is_some(), step.stuck))
        .collect();
    assert_eq!(steps, [(true, true), (true, false)]);

    let kept = koil.history()[..1].to_vec();
    koil.set_history(kept);
    let list = history(&koil).unwrap();
    assert_eq!(list.steps[0].text, "MOVE    dir2/ -> dir");
    assert!(list.steps[0].blocked.is_none() && !list.steps[0].stuck);
    koil.undo().unwrap();
    assert!(root.join("dir").is_dir());
}

/// What an apply deleted for good, where there was no trash, is a RESTORE
/// that can never be undone, but the apply's other steps can; and the
/// lines asked about before deleting for good are as the lists have them.
#[test]
fn test_deleted_for_good() {
    let (_temp, mut koil) = koil();
    let dir = koil.current_dir().to_path_buf();
    let lost = dir.join("gone.txt");
    koil.set_history(vec![Applied {
        time: SystemTime::now(),
        dir: dir.clone(),
        steps: vec![
            Undo::Lost(lost.clone()),
            Undo::Rename(dir.join("notes"), dir.join("old notes")),
        ],
    }]);
    let list = history(&koil).unwrap();
    let why = &koil_core::apply::Blocked::DeletedForGood(lost).message(|_| "gone.txt".to_string());
    assert_eq!(
        list.steps[0].text,
        format!("RESTORE gone.txt\nCan't be undone: {why}")
    );
    assert_eq!(list.steps[0].blocked.as_ref(), Some(why));
    assert_eq!(list.applies[0].blocked.as_ref(), Some(why));
    assert_eq!(list.steps[1].text, "MOVE    notes -> old notes");
    assert!(list.steps[1].blocked.is_none());
    assert_eq!(
        undo_lines(&dir, &[Undo::Trash(dir.join("dir"))]),
        ["TRASH   dir/"]
    );
    let deletes = [
        Action::DeleteFile(dir.join("notes")),
        Action::DeleteDir(dir.join("dir")),
    ];
    assert_eq!(
        action_lines(&koil, &deletes),
        ["DELETE notes", "DELETE dir/"]
    );
    let error = KoilError::NoTrash(dir.join("notes"));
    let said = describe_apply(&koil, &error);
    assert!(said.starts_with("`notes` can't go to the trash"), "{said}");
    // What failed is named as the list to apply named it, and why follows.
    let error = KoilError::ApplyFailed {
        action: Action::Copy(dir.join("notes"), dir.join("dir/new")),
        done: 0,
        total: 2,
        partly: false,
        source: std::io::Error::other("the disk is full"),
    };
    assert_eq!(
        describe_apply(&koil, &error),
        "Failed to copy notes -> dir/new, 0 of 2 changes were applied: the disk is full"
    );
}

/// An apply's steps are lines of their own, each with what it needs, and
/// one with many shows them only once it's opened.
#[test]
fn test_history_steps() {
    let (temp, mut koil) = koil();
    for i in 0..12 {
        fs::write(temp.path().join(format!("many{i:02}")), "").unwrap();
    }
    koil.open(temp.path()).unwrap();
    // one apply renames them all, and another one two files
    let entries: Vec<Entry> = (koil.listing().into_iter())
        .map(
            |entry| match entry.name.to_string_lossy().strip_prefix("many") {
                Some(n) => Entry {
                    name: format!("more{n}").into(),
                    ..entry
                },
                None => entry,
            },
        )
        .collect();
    koil.update(&entries).unwrap();
    koil.apply().unwrap();
    let entries: Vec<Entry> = (koil.listing().into_iter())
        .map(|entry| match entry.name.to_str() {
            Some("notes") => Entry {
                name: "notes2".into(),
                ..entry
            },
            Some("more00") => Entry {
                name: "last".into(),
                ..entry
            },
            _ => entry,
        })
        .collect();
    koil.update(&entries).unwrap();
    koil.apply().unwrap();

    let list = history(&koil).unwrap();
    let opens: Vec<bool> = list.applies.iter().map(|apply| apply.open).collect();
    assert_eq!(opens, [true, false]);
    assert_eq!(list.steps.len(), 14);
    let groups: Vec<usize> = list.steps.iter().map(|step| step.group).collect();
    assert_eq!(groups[..3], [0, 0, 1]);
    // `many00` back needs `last` back to `more00` first, a step of the
    // newer apply, and nothing else does
    let line = |text: &str| list.steps.iter().position(|s| s.text == text).unwrap();
    let (newer, older) = (
        line("MOVE    last -> more00"),
        line("MOVE    more00 -> many00"),
    );
    assert_eq!(list.steps[older].needs, [newer]);
    let others = (0..14).filter(|&i| i != older);
    assert!(others.clone().all(|i| list.steps[i].needs.is_empty()));
}

/// What was open is opened again after an apply took it away and was
/// undone, or it says that it can't be.
#[test]
fn test_place() {
    let (temp, mut koil) = koil_with(&["dir"], &["dir/a.rs", "b"]);
    let dir = temp.path().join("dir");
    // A dir, a pattern and words in one.
    type Open = fn(&mut Koil, &Path);
    let ways: [Open; 3] = [
        |koil, dir| koil.open(dir).unwrap(),
        // With `/`, as a pattern takes `\` for an escape, also on Windows.
        |koil, dir| {
            koil.open(format!("{}/*.rs", with_slashes(dir).display()))
                .unwrap()
        },
        |koil, dir| koil.find(dir, "a").unwrap(),
    ];
    for open in ways {
        open(&mut koil, &dir);
        let (place, listed) = (Place::of(&koil), koil.listing());
        assert_eq!(1, listed.len());
        assert!(place.open_in(&mut koil));
        fs::rename(&dir, temp.path().join("moved")).unwrap();
        koil.refresh().unwrap();
        assert_ne!(place, Place::of(&koil));
        assert!(!place.open_in(&mut koil));
        fs::rename(temp.path().join("moved"), &dir).unwrap();
        // Kept as text by QML.
        let kept: Place = serde_json::from_str(&serde_json::to_string(&place).unwrap()).unwrap();
        assert!(kept.open_in(&mut koil));
        assert_eq!((place, listed), (Place::of(&koil), koil.listing()));
    }
}
