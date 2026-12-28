//! What's pasted in a listing that no listing showed, without Qt. Entries
//! yanked in a zip (see Zips in docs/files.md): unpacked in Koil's temp
//! dir, and given IDs there, so koil copies them from there as it does any
//! entry pasted from another dir. And files copied in Finder or Explorer
//! (see [`as_on_disk`]), which koil copies from where they are.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use koil_core::{Action, Id, Koil};

use crate::archive::{self, Zips};
use crate::document::Stamp;
use crate::listing::{self, Hidden, IN_ZIP, Problem};
use crate::temp::TempDir;

#[cfg(test)]
mod tests;

/// What was unpacked so far, by the hidden text of the entry (`zip:` and
/// where it is), so one pasted twice, or read again, is unpacked once.
type Known = HashMap<String, Unpacked>;

/// An entry of a zip, unpacked.
#[derive(Clone)]
struct Unpacked {
    /// The zip, as it was then: changed since, it may have another there.
    zip: PathBuf,
    stamp: Option<Stamp>,
    /// Where it is now, and its ID there.
    path: PathBuf,
    id: Id,
}

impl Unpacked {
    /// Whether it's still what the zip has, or what it had last, if the
    /// zip is gone.
    fn holds(&self) -> bool {
        let now = Stamp::of(&self.zip);
        (now.is_none() || now == self.stamp) && self.path.symlink_metadata().is_ok()
    }
}

/// What was unpacked of zips, kept as long as the window, as koil can copy
/// it until then: a change undone, or a line pasted again; and what was for
/// shell commands.
#[derive(Default)]
pub struct Pasted {
    temp: TempDir,
    /// How many times something was unpacked, which names each one's dir.
    times: usize,
    known: Known,
}

impl Pasted {
    /// What gives the entries pasted in a listing IDs, on a thread of its
    /// own, as a zip can have a big file; [`Pasted::keep`] takes it back.
    pub fn unpacking(&mut self) -> io::Result<Unpacking> {
        self.times += 1;
        Ok(Unpacking {
            into: self.temp.path()?.join(format!("paste-{}", self.times)),
            known: self.known.clone(),
            stop: Arc::default(),
        })
    }

    /// A dir of its own, not made yet, to unpack what a shell command runs on
    /// in (see `archive::unpack`): a new one each time, as a command before
    /// may have changed what it was given, or an app it opened still has it.
    pub fn for_command(&mut self) -> io::Result<PathBuf> {
        self.times += 1;
        Ok(self.temp.path()?.join(format!("command-{}", self.times)))
    }

    /// Keeps what `unpacking` unpacked, unless it was stopped.
    pub fn keep(&mut self, unpacking: Unpacking) {
        self.known = unpacking.known;
    }
}

/// See [`Pasted::unpacking`].
pub struct Unpacking {
    /// A dir of its own, not made yet.
    into: PathBuf,
    known: Known,
    /// Once set, it stops, and leaves nothing (see `archive::unpack`).
    pub stop: Arc<AtomicBool>,
}

impl Unpacking {
    /// Has the icons of the entries of zips in the listing `text` hide IDs
    /// of `koil`, rather than where they are in their zips, unpacking those
    /// that aren't yet; or why one can't be, on its line, and then it
    /// changes nothing.
    pub fn give_ids(
        &mut self,
        koil: &mut Koil,
        text: &str,
        hidden: &mut [Hidden],
    ) -> Result<(), Problem> {
        let parsed = listing::parse(text, hidden);
        // Each once, where it's first.
        let mut missing: BTreeMap<&str, usize> = BTreeMap::new();
        for zipped in &parsed.zipped {
            let known = self.known.get(&format!("{IN_ZIP}{}", zipped.place));
            if !known.is_some_and(Unpacked::holds) {
                missing.entry(&zipped.place).or_insert(zipped.entry);
            }
        }
        // In order, so those of one zip come together (see `archive::Zips`).
        let (mut zips, mut made) = (Zips::default(), Vec::new());
        for (i, (&shown, &entry)) in missing.iter().enumerate() {
            let dir = self.into.join(i.to_string());
            match self.unpack(&mut zips, shown, dir) {
                Ok(unpacked) => made.push((shown, unpacked)),
                Err(why) => {
                    let _ = fs::remove_dir_all(&self.into);
                    return Err(listing::error_on(&parsed, entry, why));
                }
            }
        }
        let paths = made.iter().map(|(_, (_, _, path))| path.clone()).collect();
        for (id, (shown, (zip, stamp, path))) in koil.ids_for(paths).into_iter().zip(made) {
            archive::set_came_from(&path, shown);
            let unpacked = Unpacked {
                zip,
                stamp,
                path,
                id,
            };
            self.known.insert(format!("{IN_ZIP}{shown}"), unpacked);
        }
        for h in hidden.iter_mut().filter(|h| h.text.starts_with(IN_ZIP)) {
            if let Some(unpacked) = self.known.get(&h.text) {
                h.text = unpacked.id.0.to_string();
            }
        }
        Ok(())
    }

    /// Unpacks the entry `shown` (as its icon hides it, after `IN_ZIP`)
    /// into the new dir `dir`: its zip, as it was before, and where it is.
    fn unpack(
        &self,
        zips: &mut Zips,
        shown: &str,
        dir: PathBuf,
    ) -> Result<(PathBuf, Option<Stamp>, PathBuf), String> {
        let (zip, place) = archive::place_of(shown).ok_or_else(|| {
            let shown = archive::visible(shown);
            format!("Can't copy `{shown}`: its zip isn't there any more")
        })?;
        // Before it's read: a change after it is one.
        let stamp = Stamp::of(&zip);
        fs::create_dir_all(&dir)
            .map_err(|why| format!("Can't make a dir to unpack it in: {why}"))?;
        let path = archive::unpack_entry(zips, &zip, place, &dir, &self.stop)?;
        Ok((zip, stamp, path))
    }
}

/// The files at `paths`, which another app copied to the clipboard, as koil
/// has paths, so one it lists too is that entry (through no symlink but the
/// file itself, and spelled as on disk), each with whether it's a dir. Not
/// a whole disk, which has no name to paste.
pub fn as_on_disk(koil: &Koil, paths: &[PathBuf]) -> Vec<(PathBuf, bool)> {
    let mut dirs: HashMap<&Path, (PathBuf, Option<Names>)> = HashMap::new();
    let mut found = Vec::new();
    for path in paths {
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            continue;
        };
        let (dir, names) =
            (dirs.entry(dir)).or_insert_with(|| (koil.read_location(dir, false).dir, None));
        let mut path = dir.join(name);
        // Qt gives an accent as one character with its letter, where the
        // name can have it as one of its own.
        if cfg!(target_os = "macos") && !name.is_ascii() {
            let names = names.get_or_insert_with(|| Names::of(dir));
            if let Some(name) = names.on_disk(&path) {
                path = dir.join(name);
            }
        }
        let is_dir = path.is_dir();
        found.push((path, is_dir));
    }
    found
}

/// Whether `actions`, which ran, moved every one of `files` away (their
/// paths, as another app cut them to the clipboard), so there's nothing
/// left there to paste. The disk is asked only if their names say so: they
/// can be on a share that doesn't answer.
pub fn all_moved(koil: &Koil, files: &[PathBuf], actions: &[Action]) -> bool {
    let moved: HashSet<&Path> = (actions.iter())
        .filter_map(|action| match action {
            Action::Rename(from, _) => Some(from.as_path()),
            _ => None,
        })
        .collect();
    let names: HashSet<&OsStr> = moved.iter().filter_map(|path| path.file_name()).collect();
    let is_named = |file: &PathBuf| file.file_name().is_some_and(|name| names.contains(name));
    !files.is_empty()
        && files.iter().all(is_named)
        && (as_on_disk(koil, files).iter()).all(|(path, _)| moved.contains(path.as_path()))
}

/// The names in a dir, by the number of the file each is of.
#[cfg(unix)]
#[derive(Default)]
struct Names(HashMap<u64, Vec<OsString>>);

/// Only macOS' names are looked for.
#[cfg(not(unix))]
struct Names;

impl Names {
    #[cfg(unix)]
    fn of(dir: &Path) -> Names {
        use std::os::unix::fs::DirEntryExt;
        let mut names = Names::default();
        for item in fs::read_dir(dir).into_iter().flatten().flatten() {
            names
                .0
                .entry(item.ino())
                .or_default()
                .push(item.file_name());
        }
        names
    }

    #[cfg(not(unix))]
    fn of(_dir: &Path) -> Names {
        Names
    }

    /// The name of the file at `path`, as its dir has it: its own, if
    /// there's one written so (a hard link has several).
    #[cfg(unix)]
    fn on_disk(&self, path: &Path) -> Option<&OsString> {
        use std::os::unix::fs::MetadataExt;
        let names = self.0.get(&path.symlink_metadata().ok()?.ino())?;
        let own = names
            .iter()
            .find(|name| Some(name.as_os_str()) == path.file_name());
        own.or(names.first())
    }

    #[cfg(not(unix))]
    fn on_disk(&self, _path: &Path) -> Option<&OsString> {
        None
    }
}
