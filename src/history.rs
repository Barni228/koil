//! Koil's undo history (`koil_core::Koil::history`), kept in a file so it
//! lasts across sessions, and shared by every Koil running at once.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, TryLockError};
use std::io::{self, Read as _, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use koil_core::{Applied, Koil, Ran};
use serde_json::Value;

use crate::web;

/// The history's file, in Koil's data dir. A new format has a name of its
/// own (`history.2.json`), which Koil makes of this one: see
/// docs/formats.md, before changing what's in it.
const FILE: &str = "history.json";

/// How many applies are kept, the newest.
pub const KEPT: usize = 100;

/// How long a history that couldn't be read is kept, once it's set aside
/// (see `set_aside`): someone may get back what's in it by hand.
const KEPT_BROKEN: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// The file the history is kept in, and the history as it was the last
/// time Koil's and the file's were merged.
pub struct History {
    /// None if there's nowhere to keep it (no home dir).
    path: Option<PathBuf>,
    last: Vec<Applied>,
    /// The file as it was then (see `version`), if it's there.
    written: Option<(SystemTime, u64)>,
    /// What an apply or an undo that runs did so far (see `start`).
    running: Option<Arc<Running>>,
}

impl Default for History {
    fn default() -> Self {
        History::at(data_dir().map(|dir| dir.join(FILE)))
    }
}

impl History {
    /// The history kept at `path`.
    pub fn at(path: Option<PathBuf>) -> History {
        History {
            path,
            last: Vec::new(),
            written: None,
            running: None,
        }
    }

    /// Where an apply or an undo that starts now keeps what it did as it
    /// goes, for a Koil that's killed meanwhile: the next one to `merge`
    /// has it then. This one's `merge` after it takes it away.
    pub fn start(&mut self) -> Option<Arc<Running>> {
        let dir = self.path.as_ref()?.parent()?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!("{RUNNING}{}-{nanos}.jsonl", std::process::id());
        let running = Arc::new(Running {
            path: dir.join(name),
            file: Mutex::new(None),
        });
        // An earlier one is only here still if the history wasn't written.
        self.running = Some(running.clone());
        Some(running)
    }

    /// Brings `koil`'s history and the file's together, both ways: what
    /// another Koil added or undid since the last merge, also one that was
    /// killed halfway (see `start`), and what this one did, keeping the
    /// newest `KEPT`. While another merges for long (big histories, a busy
    /// computer) it does nothing, and the next one brings it all together;
    /// if this Koil quits before that, the one after has it by `start`.
    pub fn merge(&mut self, koil: &mut Koil) {
        let Some(path) = &self.path else {
            return;
        };
        // One at a time, or what another writes in between would be lost,
        // and then taken for undone by the other too.
        let _lock = match lock(path) {
            Lock::Held(file) => Some(file),
            Lock::Busy => return,
            Lock::Unknown => None,
        };
        let read = read(path);
        // One that can't be read is as it was at the last merge: taken for empty, every
        // apply in it would be one another Koil undid, and go.
        let (saved, others) = match &read {
            Read::Applies(saved, others) => (saved.clone(), others.clone()),
            Read::Broken | Read::Failed => (self.last.clone(), Vec::new()),
        };
        let stopped = stopped(path);
        let known = (stopped.iter()).fold(saved.clone(), |history, (_, ran)| {
            Ran::recover(history, ran.clone())
        });
        let merged = merge(&known, koil.history(), &self.last);
        if merged != koil.history() {
            koil.set_history(merged.clone());
        }
        let written = match &read {
            // Not over what's there, which may be fine.
            Read::Failed => false,
            Read::Applies(..) if merged == saved => true,
            // Kept in memory anyway, and written with the next one: Windows
            // refuses it while another program has the file open.
            Read::Applies(..) => write(path, &merged, &others).is_ok(),
            // What's in it isn't gone: someone may get it back from there.
            Read::Broken => {
                merged == saved || {
                    set_aside(path);
                    write(path, &merged, &others).is_ok()
                }
            }
        };
        if written {
            for (path, _) in &stopped {
                let _ = fs::remove_file(path);
            }
            if let Some(running) = self.running.take() {
                running.done();
            }
        }
        // Only what the file has, or what couldn't be written would be taken
        // for undone by another Koil the next time.
        self.last = match read {
            _ if written => merged,
            Read::Applies(saved, _) => saved,
            Read::Broken => Vec::new(),
            Read::Failed => return,
        };
        self.written = self.path.as_deref().and_then(version);
    }

    /// `merge`, if another Koil wrote the file since the last one: before a
    /// sync, which would take what that one applied for renamed by another
    /// program, and have the steps of the applies before it follow it.
    pub fn merge_new(&mut self, koil: &mut Koil) {
        let written = self.path.as_deref().and_then(version);
        if written.is_some() && written != self.written {
            self.merge(koil);
        }
    }

    /// `merge`, if `koil`'s history changed since the last one: a sync can
    /// change it, as the steps follow what's renamed on disk.
    pub fn merge_changed(&mut self, koil: &mut Koil) {
        if koil.history() != self.last {
            self.merge(koil);
        }
    }

    /// Forgets steps of applies, for other Koils too, as if this one undid
    /// them: `picked` has applies (told apart by their time, as a sync may
    /// have changed their steps' paths since), each with the indexes of
    /// its steps to forget. An apply keeps the others, and goes once it has
    /// none. Not those of an apply that has other steps now than it had
    /// (some were undone since), whose indexes are other steps'.
    pub fn forget(&mut self, koil: &mut Koil, picked: &[(Applied, Vec<usize>)]) {
        self.merge(koil);
        let picked: HashMap<SystemTime, (usize, HashSet<usize>)> = (picked.iter())
            .map(|(applied, steps)| {
                let steps = steps.iter().copied().collect();
                (applied.time, (applied.steps.len(), steps))
            })
            .collect();
        let kept = (koil.history().iter())
            .filter_map(|applied| match picked.get(&applied.time) {
                Some((count, steps)) if *count == applied.steps.len() => {
                    let left: Vec<_> = (applied.steps.iter().enumerate())
                        .filter(|(k, _)| !steps.contains(k))
                        .map(|(_, step)| step.clone())
                        .collect();
                    (!left.is_empty()).then(|| Applied {
                        steps: left,
                        ..applied.clone()
                    })
                }
                _ => Some(applied.clone()),
            })
            .collect();
        koil.set_history(kept);
        self.merge(koil);
    }
}

/// When the file `path` was written, and how long it is: each write makes
/// it anew.
fn version(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// The history `saved` in the file and `ours` (Koil's) together, given
/// `last`, what both were at the last merge (applies are told apart by
/// their time). One that only one of them has is new there if `last`
/// doesn't have it, else the other undid it. One that both have is
/// `ours`, unless only the file's changed since.
pub fn merge(saved: &[Applied], ours: &[Applied], last: &[Applied]) -> Vec<Applied> {
    let by_time = |list: &[Applied]| -> HashMap<SystemTime, Applied> {
        list.iter().map(|a| (a.time, a.clone())).collect()
    };
    let (ours_now, before) = (by_time(ours), by_time(last));
    let saved_times: HashSet<SystemTime> = saved.iter().map(|a| a.time).collect();
    let mut merged: Vec<Applied> = Vec::new();
    for applied in saved {
        match ours_now.get(&applied.time) {
            Some(our) if before.get(&applied.time) == Some(our) => merged.push(applied.clone()),
            Some(our) => merged.push(our.clone()),
            None if !before.contains_key(&applied.time) => merged.push(applied.clone()),
            None => {}
        }
    }
    let new = ours
        .iter()
        .filter(|a| !saved_times.contains(&a.time) && !before.contains_key(&a.time));
    merged.extend(new.cloned());
    merged.sort_by_key(|a| a.time);
    let old = merged.len().saturating_sub(KEPT);
    merged.drain(..old);
    merged
}

/// What `path` has, see `read`.
#[derive(Debug, PartialEq)]
enum Read {
    /// The applies in it, and those this Koil can't read: a newer one can
    /// have others (it ran once, or an installed one runs beside a debug
    /// build), and they're written back as they are.
    Applies(Vec<Applied>, Vec<Value>),
    /// Not a list of applies at all.
    Broken,
    /// It couldn't be read.
    Failed,
}

/// Reads the history at `path`: no applies if it isn't there.
fn read(path: &Path) -> Read {
    let text = match fs::read(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Read::Applies(Vec::new(), Vec::new());
        }
        Err(_) => return Read::Failed,
    };
    if let Ok(applies) = serde_json::from_slice(&text) {
        return Read::Applies(applies, Vec::new());
    }
    let Ok(all) = serde_json::from_slice::<Vec<Value>>(&text) else {
        return Read::Broken;
    };
    let (mut applies, mut others) = (Vec::new(), Vec::new());
    for one in all {
        match serde_json::from_value(one.clone()) {
            Ok(applied) => applies.push(applied),
            Err(_) => others.push(one),
        }
    }
    Read::Applies(applies, others)
}

/// Writes `history` to `path`, after the applies this Koil can't read
/// (`others`), all at once (through a file next to it, this Koil's own, as
/// two writing one could put the other's half written in place), so another
/// Koil never reads it half written.
fn write(path: &Path, history: &[Applied], others: &[Value]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = if others.is_empty() {
        serde_json::to_vec(history)?
    } else {
        let ours: Result<Vec<Value>, _> = history.iter().map(serde_json::to_value).collect();
        serde_json::to_vec(&[others, &ours?].concat())?
    };
    let temp = path.with_extension(format!("json.{}.new", std::process::id()));
    let mut file = File::create(&temp)?;
    file.write_all(&text)?;
    // On disk before it's in place, or losing power could leave it empty.
    file.sync_all()?;
    drop(file);
    fs::rename(&temp, path)
}

/// Where the history at `path` goes if it can't be read.
fn broken(path: &Path) -> PathBuf {
    path.with_extension("json.broken")
}

/// Keeps the history at `path`, which can't be read, in a file next to it,
/// in place of one kept before, for `KEPT_BROKEN` from now.
fn set_aside(path: &Path) {
    let broken = broken(path);
    if fs::rename(path, &broken).is_ok() {
        // Its time is when it was written, which can be long ago.
        let file = File::options().write(true).open(&broken);
        let _ = file.and_then(|file| file.set_modified(SystemTime::now()));
    }
}

/// Takes away the history that couldn't be read, if there's one, once it's
/// been kept for `KEPT_BROKEN`. For Koil's start.
pub fn take_old_broken() {
    let Some(path) = data_dir().map(|dir| dir.join(FILE)) else {
        return;
    };
    // The web has no threads, and there no other Koil merges, which this
    // would wait for.
    if cfg!(target_os = "emscripten") {
        take_old_broken_of(&path);
    } else {
        std::thread::spawn(move || take_old_broken_of(&path));
    }
}

/// `take_old_broken`, for the history at `path`.
fn take_old_broken_of(path: &Path) {
    let broken = broken(path);
    let is_old = || {
        let written = fs::metadata(&broken).and_then(|meta| meta.modified());
        // None for a time to come, by a clock that was wrong.
        let age = written.ok().and_then(|time| time.elapsed().ok());
        age.is_some_and(|age| age > KEPT_BROKEN)
    };
    if !is_old() {
        return;
    }
    // Another Koil could set one aside just now: looked at again once none
    // can.
    let lock = lock(path);
    if !matches!(lock, Lock::Busy) && is_old() && fs::remove_file(&broken).is_ok() {
        web::disk_changed();
    }
}

/// See [`lock`].
enum Lock {
    /// It's held off as long as this is kept.
    Held(File),
    /// Another Koil merges.
    Busy,
    /// That can't be told (a disk that has no locks): it's as if there were
    /// no other, as it's rare that two merge at once.
    Unknown,
}

/// Holds off other Koils from merging what's at `path` (a lock on a file next
/// to it), after waiting for one that does for a second at most, as one that
/// hangs mustn't hang this one.
fn lock(path: &Path) -> Lock {
    let open = || {
        fs::create_dir_all(path.parent()?).ok()?;
        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))
            .ok()
    };
    let Some(file) = open() else {
        return Lock::Unknown;
    };
    for _ in 0..100 {
        match file.try_lock() {
            Ok(()) => return Lock::Held(file),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
            Err(TryLockError::Error(_)) => return Lock::Unknown,
        }
    }
    Lock::Busy
}

/// How the names of the files next to the history start that have what an
/// apply or an undo did so far, a line each step (see [`History::start`]).
const RUNNING: &str = "running-";

/// What an apply or an undo that runs did so far, in a file of its own,
/// which is locked as long as its Koil runs.
pub struct Running {
    path: PathBuf,
    /// Made with the first step.
    file: Mutex<Option<File>>,
}

impl Running {
    /// Adds what was just done, or is about to be (see
    /// [`Koil::recording`]), at once: it's there even if Koil is killed
    /// right after.
    pub fn add(&self, ran: &Ran) {
        let Ok(mut file) = self.file.lock() else {
            return;
        };
        if file.is_none() {
            *file = self.make().ok();
        }
        if let (Some(file), Ok(mut line)) = (file.as_mut(), serde_json::to_vec(ran)) {
            line.push(b'\n');
            // As far as it can: what's done is done.
            let _ = file.write_all(&line);
        }
    }

    fn make(&self) -> io::Result<File> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let file = File::options()
            .create_new(true)
            .write(true)
            .open(&self.path)?;
        // One that can't be locked would be taken for a killed Koil's.
        file.try_lock().map_err(|error| {
            let _ = fs::remove_file(&self.path);
            io::Error::from(error)
        })?;
        Ok(file)
    }

    /// Takes the file away, as the history has it all.
    fn done(&self) {
        let made = self.file.lock().ok().and_then(|mut file| file.take());
        if made.is_some() {
            drop(made);
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// What Koils that were killed while an apply or an undo ran had done, by
/// the files they kept it in next to the history at `path`: those whose
/// Koil doesn't have them locked anymore.
fn stopped(path: &Path) -> Vec<(PathBuf, Vec<Ran>)> {
    let items = path.parent().and_then(|dir| fs::read_dir(dir).ok());
    (items.into_iter().flatten().flatten())
        .filter(|item| {
            let name = item.file_name();
            let name = name.to_string_lossy();
            name.starts_with(RUNNING) && name.ends_with(".jsonl")
        })
        .filter_map(|item| {
            let mut file = File::open(item.path()).ok()?;
            file.try_lock().ok()?;
            // Through this one, as Windows lets no other read it now.
            let mut text = String::new();
            file.read_to_string(&mut text).ok()?;
            // The last line can be cut short.
            let ran = text
                .lines()
                .map_while(|line| serde_json::from_str(line).ok());
            Some((item.path(), ran.collect()))
        })
        .collect()
}

/// Where Koil keeps its data: `~/Library/Application Support/Koil` on
/// macOS, `%APPDATA%\Koil` on Windows, else `$XDG_DATA_HOME/koil` or
/// `~/.local/share/koil`.
pub fn data_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        let home = std::env::home_dir()?;
        Some(home.join("Library/Application Support/Koil"))
    } else if cfg!(windows) {
        let app_data = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(app_data).join("Koil"))
    } else {
        let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        let data = match xdg.filter(|dir| dir.is_absolute()) {
            Some(dir) => dir,
            None => std::env::home_dir()?.join(".local/share"),
        };
        Some(data.join("koil"))
    }
}

#[cfg(test)]
mod tests;
