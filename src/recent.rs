//! The recent folders (`Space j`, `:z`, File > Open Recent): the dirs the
//! user stopped in (see main.qml's `visits`), ranked as zoxide ranks them,
//! by how often and how lately, kept in a file so they last across
//! sessions, and shared by every Koil (and window) running, which each
//! read it as they change it.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

use koil_core::{Koil, composed, with_slashes};
use serde::{Deserialize, Serialize};

use crate::history::data_dir;
use crate::listing;
use crate::web;

/// What the ranks may add up to: past it, each is cut by the same part,
/// to 90% of it all, and those under 1 go, so the old ones fade (zoxide's
/// `_ZO_MAXAGE`, but smaller: Koil's stops are fewer than a shell's `cd`s).
pub const MAX_TOTAL: f64 = 1000.0;

/// The folders' file, in Koil's data dir. A new format has a name of its
/// own (`recent.2.json`), which Koil makes of this one: see
/// docs/formats.md, before changing `Folder`.
const FILE: &str = "recent.json";

const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;

/// A folder the user stopped in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    /// Absolute, with `/` between its parts, also on Windows
    /// (`with_slashes`), as Koil shows paths.
    pub path: String,
    /// One a visit, less as the ranks fade (see `MAX_TOTAL`).
    pub rank: f64,
    /// When it was visited last, in seconds since the epoch.
    pub last: u64,
}

/// A folder as QML lists it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Shown {
    /// As Koil shows it, with `~` for the home dir.
    pub path: String,
    /// `Folder::path`, which opens it, and tells it apart.
    pub dir: String,
}

/// The file the folders are kept in, and the folders as they were the last
/// time it was read or written.
pub struct Recent {
    /// None if there's nowhere to keep them (no home dir): then they're
    /// only kept here, until Koil quits.
    path: Option<PathBuf>,
    last: Vec<Folder>,
}

impl Default for Recent {
    fn default() -> Self {
        Recent::at(data_dir().map(|dir| dir.join(FILE)))
    }
}

impl Recent {
    /// The folders kept at `path`.
    pub fn at(path: Option<PathBuf>) -> Recent {
        Recent {
            path,
            last: Vec::new(),
        }
    }

    /// The folders as the file has them now, with what other Koils added,
    /// or as they were last, if it can't be read.
    pub fn folders(&mut self) -> Vec<Folder> {
        if let Some(read) = self.path.as_deref().and_then(read) {
            self.last = read;
        }
        self.last.clone()
    }

    /// Adds a visit of the dir `dir` (see `Folder::path`) at `now`.
    pub fn visit(&mut self, dir: &str, now: u64) {
        self.change(|folders| visit(folders, dir, now));
    }

    /// Forgets the folders `dirs` (see `Folder::path`), for other Koils
    /// too, and returns them as they were, for `bring_back`.
    pub fn forget(&mut self, dirs: &[String]) -> Vec<Folder> {
        let mut forgotten = Vec::new();
        self.change(|folders| {
            forgotten = folders.extract_if(.., |f| dirs.contains(&f.path)).collect();
        });
        forgotten
    }

    /// Brings back the folders `forgotten` (what `forget` returned), for
    /// other Koils too (see `bring_back`).
    pub fn bring_back(&mut self, forgotten: Vec<Folder>) {
        self.change(|folders| bring_back(folders, forgotten));
    }

    fn change(&mut self, change: impl FnOnce(&mut Vec<Folder>)) {
        let mut folders = self.folders();
        change(&mut folders);
        if let Some(path) = &self.path {
            // Kept here anyway, and written with the next change.
            let _ = write(path, &folders);
        }
        self.last = folders;
    }
}

/// The dir open in `koil`, as a recent folder: none if that's a pattern,
/// the drives, the home dir (which `~` is quick to type, as zoxide leaves
/// it out), or a path that isn't Unicode (which QML can't hold).
pub fn open_dir(koil: &Koil) -> Option<String> {
    if koil.pattern().is_some() || koil.shows_drives() {
        return None;
    }
    let dir = with_slashes(koil.current_dir()).to_str()?.to_string();
    (listing::with_tilde(&dir) != "~").then_some(dir)
}

/// Now, in seconds since the epoch.
pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs())
}

/// Adds a visit of `dir` at `now` to `folders`: one more to its rank,
/// fading them all if they add up to more than `MAX_TOTAL`.
pub fn visit(folders: &mut Vec<Folder>, dir: &str, now: u64) {
    match folders.iter_mut().find(|f| f.path == dir) {
        Some(folder) => {
            folder.rank += 1.0;
            folder.last = now;
        }
        None => folders.push(Folder {
            path: dir.to_string(),
            rank: 1.0,
            last: now,
        }),
    }
    let total: f64 = folders.iter().map(|f| f.rank).sum();
    if total > MAX_TOTAL {
        let part = 0.9 * MAX_TOTAL / total;
        for folder in folders.iter_mut() {
            folder.rank *= part;
        }
        folders.retain(|f| f.rank >= 1.0);
    }
}

/// Puts the folders `forgotten` back in `folders`, as they were. One
/// visited again since keeps those visits too.
pub fn bring_back(folders: &mut Vec<Folder>, forgotten: Vec<Folder>) {
    for old in forgotten {
        match folders.iter_mut().find(|f| f.path == old.path) {
            Some(folder) => {
                folder.rank += old.rank;
                folder.last = folder.last.max(old.last);
            }
            None => folders.push(old),
        }
    }
}

/// How high `folder` ranks at `now`, as zoxide has it: its rank, times 4
/// if it was visited in the last hour, 2 in the last day, a half in the
/// last week, and else a quarter.
pub fn score(folder: &Folder, now: u64) -> f64 {
    let factor = match now.saturating_sub(folder.last) {
        age if age < HOUR => 4.0,
        age if age < DAY => 2.0,
        age if age < WEEK => 0.5,
        _ => 0.25,
    };
    folder.rank * factor
}

/// `folders` best first (see `score`), and of those that score the same,
/// the one visited last.
pub fn ranked(mut folders: Vec<Folder>, now: u64) -> Vec<Folder> {
    folders.sort_by(|a, b| {
        let by_score = score(b, now).total_cmp(&score(a, now));
        by_score.then(b.last.cmp(&a.last))
    });
    folders
}

/// Whether `path` has `words`, as zoxide's `z` matches them: each, one
/// after the other, and the last one's last part (after its last `/`) in
/// the folder's name, so `:z src` doesn't go to every dir under a `src`.
/// Case is left out unless a word has an uppercase letter (smart case, as
/// search does), and an accent is one however it's written (macOS' apps
/// store it apart from its letter). No words match every path.
pub fn matches(path: &str, words: &[&str]) -> bool {
    let Some(last) = words.last() else {
        return true;
    };
    let smart = !words.iter().any(|w| w.chars().any(char::is_uppercase));
    let fold = |text: &str| match smart {
        true => composed(text).to_lowercase(),
        false => composed(text).into_owned(),
    };
    let path = fold(path);
    let mut rest = path.as_str();
    for word in words {
        let word = fold(word);
        match rest.find(&word) {
            Some(at) => rest = &rest[at + word.len()..],
            None => return false,
        }
    }
    let name = path.rsplit('/').next().unwrap_or_default();
    let last = fold(last);
    name.contains(last.rsplit('/').next().unwrap_or_default())
}

/// The folders to list from `folders` at `now`, best first: those that
/// match `words` (see `matches`), but `open` (the dir open, see
/// `open_dir`), which there's no going to, and at most `most` (all for 0).
pub fn listed(
    folders: Vec<Folder>,
    words: &[&str],
    open: Option<&str>,
    most: usize,
    now: u64,
) -> Vec<Shown> {
    let most = if most == 0 { usize::MAX } else { most };
    (ranked(folders, now).into_iter())
        .filter(|f| Some(f.path.as_str()) != open && matches(&f.path, words))
        .take(most)
        .map(|f| Shown {
            path: listing::show_path(Path::new(&f.path)),
            dir: f.path,
        })
        .collect()
}

/// What `path` has: nothing if it isn't there, None if it can't be read.
fn read(path: &Path) -> Option<Vec<Folder>> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).ok(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    }
}

/// Writes `folders` to `path` all at once (see history.rs's `write`), so
/// another Koil never reads it half written.
fn write(path: &Path, folders: &[Folder]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension(format!("json.{}.new", std::process::id()));
    fs::write(&temp, serde_json::to_string(folders)?)?;
    fs::rename(&temp, path)?;
    web::disk_changed();
    Ok(())
}

#[cfg(test)]
mod tests;
