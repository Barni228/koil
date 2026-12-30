use std::fs;
use std::path::Path;

use koil_core::Settings;
use tempfile::TempDir;

use super::*;
use crate::listing::{actions, as_read, changed_since, render, show_location, sync, update};
use crate::sizes::DirSizes;

/// A listing with vim's undo steps of it, as the GUI has them.
struct Vim {
    temp: TempDir,
    koil: Koil,
    now: State,
    steps: Steps,
}

impl Vim {
    /// The listing of a new dir with the files `files`.
    fn open(files: &[&str]) -> Vim {
        let temp = tempfile::tempdir().unwrap();
        for file in files {
            write(temp.path(), file);
        }
        let mut koil = Koil::default();
        koil.open(temp.path()).unwrap();
        let rendered = render(&koil, &DirSizes::new());
        let now = State {
            text: rendered.text.encode_utf16().collect(),
            hidden: rendered.hidden,
        };
        let steps = Steps::default();
        Vim {
            temp,
            koil,
            now,
            steps,
        }
    }

    /// A change of the user's: the names of the lines are now what `names`
    /// makes of them, each a line, those there with their IDs.
    fn edit(&mut self, names: impl Fn(Vec<String>) -> Vec<String>) {
        let text = String::from_utf16_lossy(&self.now.text);
        let mut at = 0;
        let mut entries = Vec::new();
        for line in text.split('\n').filter(|line| !line.is_empty()) {
            let hidden = self.now.hidden.iter().find(|h| h.at == at).cloned();
            entries.push((line.chars().skip(3).collect::<String>(), hidden));
            at += utf16_len(line) + 1;
        }
        let old: Vec<String> = entries.iter().map(|(name, _)| name.clone()).collect();
        let mut state = State {
            text: Vec::new(),
            hidden: Vec::new(),
        };
        for name in names(old) {
            // `b<-a` is a's line, renamed to b.
            let (name, from) = name.split_once("<-").unwrap_or((&name, &name));
            let from = entries.iter().find(|(name, _)| name == from);
            let hidden = from.and_then(|(_, hidden)| hidden.clone());
            let icon = hidden.as_ref().map_or(" ", |h| &h.icon);
            let start = state.text.len();
            let line = format!("{}{icon}  {name}", if start == 0 { "" } else { "\n" });
            let at = usize::from(start > 0);
            let hidden = hidden.map(|h| Hidden { at, ..h });
            state = state.with(start, start, &line, hidden.as_slice());
        }
        self.steps.undo.extend(step(&self.now, &state, 0));
        self.steps.redo.clear();
        self.now = state;
    }

    fn undo(&mut self) {
        let s = self.steps.undo.pop().unwrap();
        assert!(self.now.has(s.start, &s.inserted));
        let end = s.start + utf16_len(&s.inserted);
        self.now = self.now.with(s.start, end, &s.removed, &s.removed_hidden);
        self.steps.redo.push(s);
    }

    fn redo(&mut self) {
        let s = self.steps.redo.pop().unwrap();
        assert!(self.now.has(s.start, &s.removed));
        let end = s.start + utf16_len(&s.removed);
        self.now = self.now.with(s.start, end, &s.inserted, &s.inserted_hidden);
        self.steps.undo.push(s);
    }

    /// Shows what changed on disk, and says how many questions it asks.
    fn sync(&mut self) -> usize {
        let text = String::from_utf16_lossy(&self.now.text);
        let (sizes, hidden) = (DirSizes::new(), &self.now.hidden);
        let synced = sync(&mut self.koil, &sizes, &text, hidden, &self.steps);
        self.now = self.now.edited(&synced.merge.edits);
        self.steps = synced.steps.unwrap();
        synced.questions.len()
    }

    /// Updates, and opens the dir again, as `:e .` does, or a sort: shows what
    /// koil has then as an edit, after what it found changed on disk.
    fn open_again(&mut self) {
        let before = as_read(&self.koil);
        let text = String::from_utf16_lossy(&self.now.text);
        let (path, settings) = (show_location(&self.koil), Settings::default());
        let hidden = &self.now.hidden;
        let again = Some(path.as_str());
        let updated = update(&mut self.koil, &path, &text, hidden, &settings, again, None);
        assert!(updated.ok && !updated.moved, "{}", updated.message);
        let sizes = DirSizes::new();
        let listing = (text.as_str(), hidden.as_slice());
        let steps = &self.steps;
        if let Some(followed) = changed_since(&self.koil, &sizes, &before, listing, steps, false) {
            self.now = self.now.edited(&followed.merge.edits);
            self.steps = followed.steps.unwrap();
        }
        let rendered = render(&self.koil, &sizes);
        let shown = State {
            text: rendered.text.encode_utf16().collect(),
            hidden: rendered.hidden,
        };
        self.steps.undo.extend(step(&self.now, &shown, 0));
        self.now = shown;
    }

    /// The names on the lines, and what applying would do.
    fn shows(&mut self) -> (Vec<String>, Vec<String>) {
        let text = String::from_utf16_lossy(&self.now.text);
        let (path, settings) = (show_location(&self.koil), Settings::default());
        let hidden = &self.now.hidden;
        let updated = update(&mut self.koil, &path, &text, hidden, &settings, None, None);
        assert!(updated.ok, "{}", updated.message);
        let names = text.split('\n').map(|line| line.chars().skip(3).collect());
        let pending = actions(&self.koil).into_iter().map(|line| line.text);
        (names.collect(), pending.collect())
    }

    fn path(&self, name: &str) -> std::path::PathBuf {
        self.temp.path().join(name)
    }
}

/// Makes the file `name`, with a key of its own (see `own_key`).
fn write(dir: &Path, name: &str) {
    fs::write(dir.join(name), name).unwrap();
    crate::listing::tests::own_key(&dir.join(name));
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

/// `(names, [])`, for a listing with nothing pending.
fn only(shown: &[&str]) -> (Vec<String>, Vec<String>) {
    (names(shown), Vec::new())
}

/// A file that came while all lines were deleted is on a line of its own
/// once that's undone: it was on the first one's.
#[test]
fn test_undo_all_deleted() {
    let mut vim = Vim::open(&["a", "b"]);
    vim.edit(|_| Vec::new());
    write(vim.temp.path(), "n");
    vim.sync();
    vim.undo();
    assert_eq!(vim.shows(), only(&["a", "b", "n"]));
    vim.redo();
    assert_eq!(vim.shows().0, ["n"]);
}

/// One that comes next to a new line leaves the undo steps.
#[test]
fn test_undo_new_line() {
    let mut vim = Vim::open(&["a", "b"]);
    vim.edit(|_| names(&["x<-a", "b"]));
    vim.edit(|_| names(&["x", "b", "new"]));
    write(vim.temp.path(), "z");
    vim.sync();
    assert_eq!(vim.shows().0, ["x", "b", "z", "new"]);
    vim.undo();
    assert_eq!(vim.shows().0, ["x", "b", "z"]);
    vim.undo();
    assert_eq!(vim.shows(), only(&["a", "b", "z"]));
    vim.redo();
    vim.redo();
    assert_eq!(vim.shows().0, ["x", "b", "z", "new"]);
}

/// What was renamed on disk has its name from there once the user's rename
/// or delete of it is undone, or it would be renamed back, or copied.
#[test]
fn test_undo_renamed_on_disk() {
    for edited in [&["x<-a", "b"][..], &["b"]] {
        let mut vim = Vim::open(&["a", "b"]);
        vim.edit(|_| names(edited));
        fs::rename(vim.path("a"), vim.path("c")).unwrap();
        // Kept as it is until the user says.
        assert_eq!(vim.sync(), 1);
        vim.undo();
        let (mut shown, pending) = vim.shows();
        shown.sort();
        assert_eq!((shown, pending), only(&["b", "c"]));
        assert!(vim.steps.undo.is_empty());
    }
}

/// What's gone from disk stays so.
#[test]
fn test_undo_gone_from_disk() {
    let mut vim = Vim::open(&["a", "b", "c"]);
    vim.edit(|_| names(&["a", "b"]));
    vim.edit(|_| names(&["x<-a", "b"]));
    fs::remove_file(vim.path("c")).unwrap();
    fs::remove_file(vim.path("a")).unwrap();
    assert_eq!(vim.sync(), 1);
    // Both steps were about what's gone.
    assert_eq!(vim.steps.undo, []);
    assert_eq!(vim.shows(), only(&["b"]));
}

/// A new entry the user wrote, which came on disk: it's that one, also
/// where it wasn't written yet.
#[test]
fn test_undo_written_and_came() {
    let mut vim = Vim::open(&["a"]);
    vim.edit(|_| names(&["a", "n"]));
    write(vim.temp.path(), "n");
    vim.sync();
    assert_eq!(vim.shows(), only(&["a", "n"]));
    assert_eq!(vim.steps.undo, []);
}

/// What Koil had elsewhere goes with the text it was of, also once the step
/// after which it had it is gone.
#[test]
fn test_undo_keeps_bases() {
    let mut vim = Vim::open(&["a", "b", "c", "d"]);
    for (names_, base) in [
        (&["a", "b", "c", "x<-d"][..], 1),
        (&["a", "b", "x"], 2),
        (&["y<-a", "b", "x"], 3),
    ] {
        vim.edit(|_| names(names_));
        vim.steps.undo.last_mut().unwrap().base = Some(base);
    }
    fs::remove_file(vim.path("c")).unwrap();
    vim.sync();
    let bases = |steps: &[Step]| -> Vec<Option<u32>> { steps.iter().map(|s| s.base).collect() };
    // Deleting `c` is no step now.
    assert_eq!(bases(&vim.steps.undo), [Some(2), Some(3)]);
    assert_eq!(vim.steps.base, None);
    fs::remove_file(vim.path("d")).unwrap();
    vim.sync();
    assert_eq!(bases(&vim.steps.undo), [Some(3)]);
    assert_eq!(vim.steps.base, Some(2));
    // Nor is a step to redo.
    let mut vim = Vim::open(&["a", "b"]);
    for (names_, base) in [(&["x<-a", "b"][..], 1), (&["x", "y<-b"], 2)] {
        vim.edit(|_| names(names_));
        vim.steps.undo.last_mut().unwrap().base = Some(base);
    }
    vim.steps.undo[1].base = None;
    vim.undo();
    vim.undo();
    fs::remove_file(vim.path("a")).unwrap();
    vim.sync();
    assert_eq!(bases(&vim.steps.redo), [Some(1)]);
}

/// The names of two units a character are cut between them, and the
/// cursor stays by what it was.
#[test]
fn test_step() {
    let state = |text: &str| State {
        text: text.encode_utf16().collect(),
        hidden: Vec::new(),
    };
    let made = step(&state("a😀b"), &state("a😁b"), 9).unwrap();
    assert_eq!((made.start, made.cursor), (1, 4));
    assert_eq!(
        (made.removed.as_str(), made.inserted.as_str()),
        ("😀", "😁")
    );
    assert_eq!(step(&state("a"), &state("a"), 0), None);
    let edit = |start, end, text: &str| TextEdit {
        start,
        end,
        text: text.into(),
        hidden: Vec::new(),
    };
    let edits = [edit(0, 0, "zero\n"), edit(9, 14, "THREE!")];
    assert_eq!(
        [0, 7, 9, 13, 14, 20].map(|at| past(at, &edits)),
        [5, 12, 14, 18, 20, 26]
    );
}

/// The open dir is read again for something else before a sync showed what
/// changed there: undoing goes back to texts with that in them, not to ones
/// that take a file that came for one the user deleted.
#[test]
fn test_undo_after_reading_again() {
    let mut vim = Vim::open(&["a", "b", "c"]);
    vim.edit(|_| names(&["a", "b2<-b", "c"]));
    write(vim.temp.path(), "n");
    fs::remove_file(vim.path("c")).unwrap();
    vim.open_again();
    let renamed = names(&["MOVE   b -> b2"]);
    assert_eq!(vim.shows(), (names(&["a", "b2", "n"]), renamed.clone()));
    // Only the rename to undo: the disk's changes are no edit.
    assert_eq!(vim.steps.undo.len(), 1);
    vim.undo();
    assert_eq!(vim.shows(), only(&["a", "b", "n"]));
    vim.redo();
    assert_eq!(vim.shows(), (names(&["a", "b2", "n"]), renamed));

    // With nothing to undo, nor any line, as the dir was empty.
    let mut vim = Vim::open(&[]);
    write(vim.temp.path(), "n");
    vim.open_again();
    assert!(vim.steps.undo.is_empty());
    assert_eq!(vim.shows(), only(&["n"]));
}

/// Nothing changed on disk: what it reads again is an edit as ever.
#[test]
fn test_undo_after_reading_the_same_again() {
    let mut vim = Vim::open(&["a", "b"]);
    vim.edit(|_| names(&["b"]));
    let before = as_read(&vim.koil);
    let text = String::from_utf16_lossy(&vim.now.text);
    let listing = (text.as_str(), vim.now.hidden.as_slice());
    let followed = changed_since(
        &vim.koil,
        &DirSizes::new(),
        &before,
        listing,
        &vim.steps,
        false,
    );
    assert!(followed.is_none());
    vim.open_again();
    vim.undo();
    assert_eq!(vim.shows(), only(&["a", "b"]));
}
