//! Watches dirs for changes on Windows, in place of `notify`'s watcher,
//! which has each dir open: Windows renames no dir while one in it is open,
//! so nothing, Koil neither, could rename a folder that a window of Koil's
//! was in one of the folders of. Here only a drive's root and the dirs in it
//! are opened, which are in no dir that could be renamed, each with
//! everything in it, and what isn't asked for is left out. Nor does `notify`
//! say when more changed than there was room for, and all of that was lost.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::{io, ptr, slice};

use notify::event::{CreateKind, Flag, ModifyKind, RemoveKind, RenameMode};
use notify::{Event, EventKind};
use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_REMOVED, FILE_ACTION_RENAMED_NEW_NAME,
    FILE_ACTION_RENAMED_OLD_NAME, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED,
    FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_CREATION,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SECURITY, FILE_NOTIFY_CHANGE_SIZE, FILE_NOTIFY_INFORMATION,
    GetVolumePathNameW, ReadDirectoryChangesW,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};

use crate::remote;

/// What's told of each change, on a thread of the watcher's: also that some
/// may have been missed (`Event::need_rescan`) in its paths, and all in them.
type Handler = dyn Fn(notify::Result<Event>) + Send + Sync;

/// The dirs asked for, and whether what's inside their dirs too.
type Dirs = BTreeMap<PathBuf, bool>;

/// `Dirs`, each as Windows has it.
type Wanted = Vec<(Vec<u16>, bool)>;

const SEPARATOR: u16 = b'\\' as u16;

/// Watches the dirs it's given (see `set`).
pub struct DirWatch {
    handler: Arc<Handler>,
    /// Which changes the threads tell.
    wanted: Arc<Mutex<Wanted>>,
    /// The dirs that are open, and whether all that's in each is watched.
    open: BTreeMap<PathBuf, (bool, Watched)>,
}

impl DirWatch {
    pub fn new(handler: impl Fn(notify::Result<Event>) + Send + Sync + 'static) -> DirWatch {
        DirWatch {
            handler: Arc::new(handler),
            wanted: Arc::default(),
            open: BTreeMap::new(),
        }
    }

    /// Watches `dirs`, instead of what it did: tells what changes in them,
    /// and that one of them, or a dir it's in, is renamed, deleted or made.
    /// Returns those it can't watch.
    pub fn set(&mut self, dirs: &Dirs) -> BTreeSet<PathBuf> {
        let wanted = dirs.iter().map(|(dir, &all)| (wide(dir).collect(), all));
        *self.wanted.lock().unwrap() = wanted.collect();
        self.open.retain(|_, (_, watched)| !watched.is_over());
        let mut kept = BTreeSet::new();
        let mut failed = BTreeSet::new();
        // Those with everything in them first, as others may be in them.
        let mut in_order: Vec<(&PathBuf, bool)> = dirs.iter().map(|(d, &all)| (d, all)).collect();
        in_order.sort_by_key(|&(_, all)| !all);
        for (dir, all) in in_order {
            let mut places = places(dir, all);
            // One that can't be read, though what's in it can.
            let opened = places.iter().all(|(at, all)| self.watch(at, *all, &kept));
            if !opened {
                places = vec![(dir.clone(), all)];
                if !self.watch(dir, all, &kept) {
                    failed.insert(dir.clone());
                    continue;
                }
            }
            let covered = |at: &Path| self.covered(at.ancestors().skip(1), &kept);
            places.retain(|(at, _)| !covered(at));
            kept.extend(places.into_iter().map(|(at, _)| at));
        }
        self.open.retain(|at, _| kept.contains(at));
        failed
    }

    /// Whether something it watched is gone, so `set` has to look for it
    /// again.
    pub fn is_broken(&self) -> bool {
        self.open.values().any(|(_, watched)| watched.is_over())
    }

    /// Whether one of `dirs` is in `kept`, and watched with everything in it.
    fn covered<'a>(
        &self,
        mut dirs: impl Iterator<Item = &'a Path>,
        kept: &BTreeSet<PathBuf>,
    ) -> bool {
        dirs.any(|dir| kept.contains(dir) && self.open.get(dir).is_some_and(|open| open.0))
    }

    /// Watches the dir `at`, and with `all` everything in it, unless it's
    /// watched already, itself or by one of `kept` it's in. False if it
    /// can't be opened.
    fn watch(&mut self, at: &Path, all: bool, kept: &BTreeSet<PathBuf>) -> bool {
        let open = self.open.get(at).is_some_and(|open| open.0 || !all);
        if open || self.covered(at.ancestors(), kept) {
            return true;
        }
        let watched = Watched::start(at, all, self.handler.clone(), self.wanted.clone());
        match watched {
            Ok(watched) => {
                self.open.insert(at.to_path_buf(), (all, watched));
                true
            }
            Err(_) => false,
        }
    }
}

/// The dirs to open to watch `dir` (with `all`, everything in it), and
/// whether all that's in each: its drive's root, for a rename of the dir in
/// that which `dir` is in, and that dir, with everything in it. On a share
/// it's `dir` itself, as others may write all over it.
fn places(dir: &Path, all: bool) -> Vec<(PathBuf, bool)> {
    let itself = vec![(dir.to_path_buf(), all)];
    if remote::is_network(dir) {
        return itself;
    }
    let root = volume_root(dir);
    let Some(top) = dir.strip_prefix(&root).ok().and_then(|p| p.iter().next()) else {
        return itself;
    };
    let top = root.join(top);
    let inside = all || top != dir;
    vec![(root, false), (top, inside)]
}

/// The root of the volume `dir` is on: its drive's, or the dir the volume is
/// mounted in, as a watch of what it's in doesn't tell what changes there.
fn volume_root(dir: &Path) -> PathBuf {
    let path: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let mut root = vec![0u16; path.len() + 1];
    // SAFETY: `path` ends with a 0, and `root` is as long as is said.
    let found =
        unsafe { GetVolumePathNameW(path.as_ptr(), root.as_mut_ptr(), root.len() as u32) } != 0;
    let len = root.iter().position(|&c| c == 0).unwrap_or(0);
    match found && len > 0 {
        true => OsString::from_wide(&root[..len]).into(),
        false => dir.ancestors().last().unwrap_or(dir).to_path_buf(),
    }
}

/// `path` as Windows tells it, with `\` alone, but not at its end (where a
/// drive's root has one).
fn wide(path: &Path) -> impl Iterator<Item = u16> {
    let ends =
        (path.as_os_str().as_encoded_bytes().last()).is_some_and(|&b| b == b'\\' || b == b'/');
    let len = path.as_os_str().encode_wide().count() - usize::from(ends);
    let chars = path.as_os_str().encode_wide().take(len);
    chars.map(|c| match c == u16::from(b'/') {
        true => SEPARATOR,
        false => c,
    })
}

/// Whether a change of `name`, in the dir `at` (which ends with a `\`), or
/// only of what it has if it `modified` that (a dir's time, once a file is
/// made in it), is one that `wanted` asks for. Without a path made of it, as
/// most aren't: all that's written in a home dir is told.
fn wants(wanted: &Wanted, at: &[u16], name: &[u16], modified: bool) -> bool {
    // What's left of `path` in `dir`: nothing if it's that.
    let inside = |path: &[u16], dir: &[u16]| -> Option<usize> {
        let rest = path.strip_prefix(dir)?;
        (rest.is_empty() || rest[0] == SEPARATOR).then(|| path.len() - rest.len())
    };
    wanted.iter().any(|(dir, all)| {
        // Where the change is in `dir`, as the parts of its path from there.
        let parts = |path: &[u16]| path.iter().filter(|&&c| c == SEPARATOR).count();
        if let Some(rest) = at.strip_prefix(dir.as_slice())
            && rest[0] == SEPARATOR
        {
            return *all || parts(rest) + parts(name) == 1;
        }
        let Some(dir) = dir.strip_prefix(at) else {
            return false;
        };
        match inside(name, dir) {
            Some(start) => match parts(&name[start..]) {
                0 => !modified,
                1 => true,
                _ => *all,
            },
            // One that `dir` is in
            None => !modified && inside(dir, name).is_some(),
        }
    })
}

/// A dir that's watched, on a thread of its own, until this is dropped. It
/// isn't waited for then: a server that's gone could keep it.
struct Watched {
    stop: Arc<Signal>,
    thread: JoinHandle<()>,
}

impl Watched {
    fn start(
        dir: &Path,
        all: bool,
        handler: Arc<Handler>,
        wanted: Arc<Mutex<Wanted>>,
    ) -> io::Result<Watched> {
        let file = open(dir)?;
        let (stop, ready) = (Arc::new(Signal::new()?), Signal::new()?);
        let mut reader = Reader {
            dir: dir.to_path_buf(),
            all,
            ready,
            stop: stop.clone(),
            buffer: vec![0; ROOM / size_of::<u32>()],
        };
        // Once it's asked for what changes, so nothing after this is missed.
        let (starts, started) = mpsc::channel();
        let watches = move || {
            let tell = |event| handler(Ok(event));
            let mut gone = reader.run(file, &wanted, tell, |asked| drop(starts.send(asked)));
            // A share's server that's off, or out of reach for a moment, takes
            // the watch with it.
            while gone && remote::is_network(&reader.dir) {
                let Some(file) = reader.found_again() else {
                    return;
                };
                let dir = reader.dir.clone();
                gone = reader.run(file, &wanted, tell, |asked| {
                    if asked.is_ok() {
                        tell(missed(&dir));
                    }
                });
            }
        };
        let thread = (thread::Builder::new().name("watch".into())).spawn(watches)?;
        if let Err(why) = started.recv().map_err(io::Error::other).flatten() {
            stop.set();
            return Err(why);
        }
        Ok(Watched { stop, thread })
    }

    /// Whether it ended by itself, as its dir is gone. One on a share doesn't:
    /// it's looked for until it's back (see `Reader::found_again`).
    fn is_over(&self) -> bool {
        self.thread.is_finished()
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.stop.set();
    }
}

/// An event of Windows', which a thread can wait for, and which stays set
/// until it's waited for.
struct Signal(OwnedHandle);

impl Signal {
    fn new() -> io::Result<Signal> {
        // SAFETY: nothing is given, and what it returns is this one's alone.
        let event = unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) };
        match event.is_null() {
            true => Err(io::Error::last_os_error()),
            // SAFETY: as above.
            false => Ok(Signal(unsafe { OwnedHandle::from_raw_handle(event) })),
        }
    }

    fn set(&self) {
        // SAFETY: the handle is open while this is.
        unsafe { SetEvent(self.0.as_raw_handle()) };
    }

    /// Waits for it, `ms` at most: whether it was set.
    fn waited(&self, ms: u32) -> bool {
        // SAFETY: the handle is open while this is.
        (unsafe { WaitForSingleObject(self.0.as_raw_handle(), ms) }) == WAIT_OBJECT_0
    }
}

/// Opens `dir` to read what changes in it.
fn open(dir: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED)
        .open(dir)
}

/// What's told once what changed in `dir` may have been missed: all that's in
/// it.
fn missed(dir: &Path) -> Event {
    let event = Event::new(EventKind::Other).add_path(dir.to_path_buf());
    event.set_flag(Flag::Rescan)
}

/// How many bytes of changes there's room for while those before are told:
/// some 1,500, as an unzip or a build makes at once. A share takes no more
/// than 64 KB.
const ROOM: usize = 256 * 1024;
const ROOM_ON_SHARE: usize = 64 * 1024;

/// How long it waits after it told some changes, in ms, for more to be told
/// at once: woken for each took half as long again (see docs/apply.md).
const REST: u32 = 30;

/// How long it waits before it looks again for a dir on a share that's gone,
/// in ms: each look can take Windows some 6 s more.
const LOOKS_AGAIN: u32 = if cfg!(test) { 100 } else { 5000 };

/// Reads what changes in a dir.
struct Reader {
    dir: PathBuf,
    all: bool,
    /// Set once something changed.
    ready: Signal,
    stop: Arc<Signal>,
    /// Of `u32`s, as each change starts at a multiple of 4.
    buffer: Vec<u32>,
}

impl Reader {
    fn overlapped(&self) -> OVERLAPPED {
        // SAFETY: all zeros is a valid `OVERLAPPED`.
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = self.ready.0.as_raw_handle();
        overlapped
    }

    /// The dir, open again once it's there, or None once it's stopped.
    fn found_again(&self) -> Option<File> {
        loop {
            if self.stop.waited(LOOKS_AGAIN) {
                return None;
            }
            if let Ok(file) = open(&self.dir) {
                return (!self.stop.waited(0)).then_some(file);
            }
        }
    }

    /// Asks Windows for what changes next in the dir `file`, which it writes in
    /// `buffer`, then sets `ready`: both, and `overlapped`, stay where they are
    /// until then (`run` waits for it, also once it's stopped).
    fn ask(&mut self, file: &File, overlapped: &mut OVERLAPPED) -> io::Result<()> {
        const CHANGES: u32 = FILE_NOTIFY_CHANGE_FILE_NAME
            | FILE_NOTIFY_CHANGE_DIR_NAME
            | FILE_NOTIFY_CHANGE_ATTRIBUTES
            | FILE_NOTIFY_CHANGE_SIZE
            | FILE_NOTIFY_CHANGE_LAST_WRITE
            | FILE_NOTIFY_CHANGE_CREATION
            | FILE_NOTIFY_CHANGE_SECURITY;
        let room = match remote::is_network(&self.dir) {
            true => ROOM_ON_SHARE,
            false => ROOM,
        };
        // SAFETY: the handle is open while `file` is, and `buffer` has `room`
        // bytes; what's written stays valid until it's done, as said above.
        let asked = unsafe {
            ReadDirectoryChangesW(
                file.as_raw_handle(),
                self.buffer.as_mut_ptr().cast(),
                room as u32,
                i32::from(self.all),
                CHANGES,
                ptr::null_mut(),
                overlapped,
                None,
            )
        };
        match asked {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }

    /// Tells what changes in the dir `file`, until it's stopped or the dir is
    /// gone, once it told `starts` whether it can. True if it's gone. All on
    /// one thread, as Windows takes what one asked for back when it ends.
    fn run(
        &mut self,
        file: File,
        wanted: &Mutex<Wanted>,
        tell: impl Fn(Event),
        starts: impl FnOnce(io::Result<()>),
    ) -> bool {
        let at: Vec<u16> = wide(&self.dir).chain([SEPARATOR]).collect();
        let mut overlapped = self.overlapped();
        let overlapped = &mut overlapped;
        let asked = self.ask(&file, overlapped);
        let failed = asked.is_err();
        starts(asked);
        if failed {
            return true;
        }
        let gone = |dir: &Path| {
            tell(missed(dir));
            true
        };
        loop {
            let handles = [self.stop.0.as_raw_handle(), self.ready.0.as_raw_handle()];
            // SAFETY: both handles are open while `self` is.
            let set = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) };
            let handle = file.as_raw_handle();
            let stopped = set == WAIT_OBJECT_0;
            let mut read = 0;
            // SAFETY: `overlapped` is of what was asked for last, which is
            // waited for if it's stopped, so nothing is written any more.
            let done = unsafe {
                if stopped {
                    CancelIoEx(handle, overlapped);
                }
                GetOverlappedResult(handle, overlapped, &mut read, i32::from(stopped)) != 0
            };
            if stopped {
                return false;
            }
            // Asked for again once these are told: Windows keeps what
            // changes meanwhile, as far as there's room.
            match done {
                true if read > 0 => {
                    // Not while they're told: `set` waits for this.
                    let events = self.events(&at, &wanted.lock().unwrap());
                    events.into_iter().for_each(&tell);
                }
                // More changed than there was room for.
                true => tell(missed(&self.dir)),
                false if io::Error::last_os_error().raw_os_error() == Some(NOT_ALL) => {
                    tell(missed(&self.dir));
                }
                false => return gone(&self.dir),
            }
            if self.stop.waited(REST) {
                return false;
            }
            *overlapped = self.overlapped();
            if self.ask(&file, overlapped).is_err() {
                return gone(&self.dir);
            }
        }
    }

    /// The changes in `buffer` that are `wanted`, told as `notify` does.
    /// `at_dir` is the dir's path (see `wants`).
    fn events(&self, at_dir: &[u16], wanted: &Wanted) -> Vec<Event> {
        let mut events = Vec::new();
        let mut at = 0;
        loop {
            // SAFETY: Windows wrote a change at `at`, with all of its name.
            let (action, name, next) = unsafe {
                let change = self.buffer.as_ptr().byte_add(at);
                let change = change.cast::<FILE_NOTIFY_INFORMATION>();
                let len = (*change).FileNameLength as usize / 2;
                let name = slice::from_raw_parts((&raw const (*change).FileName).cast(), len);
                ((*change).Action, name, (*change).NextEntryOffset as usize)
            };
            let kind = match action {
                FILE_ACTION_ADDED => Some(EventKind::Create(CreateKind::Any)),
                FILE_ACTION_REMOVED => Some(EventKind::Remove(RemoveKind::Any)),
                FILE_ACTION_MODIFIED => Some(EventKind::Modify(ModifyKind::Any)),
                FILE_ACTION_RENAMED_OLD_NAME => {
                    Some(EventKind::Modify(ModifyKind::Name(RenameMode::From)))
                }
                FILE_ACTION_RENAMED_NEW_NAME => {
                    Some(EventKind::Modify(ModifyKind::Name(RenameMode::To)))
                }
                _ => None,
            };
            let modified = action == FILE_ACTION_MODIFIED;
            if let Some(kind) = kind.filter(|_| wants(wanted, at_dir, name, modified)) {
                let path = self.dir.join(OsString::from_wide(name));
                events.push(Event::new(kind).add_path(path));
            }
            if next == 0 {
                return events;
            }
            at += next;
        }
    }
}

/// `ERROR_NOTIFY_ENUM_DIR`: more changed than there was room for.
const NOT_ALL: i32 = 1022;

#[cfg(test)]
mod tests;
