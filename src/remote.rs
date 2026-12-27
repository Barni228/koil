//! Folders on another computer: an SMB or NFS share the system mounted.
//! Koil reads and changes them as it does any folder, through the system,
//! but reading one can take long (minutes, once its server is gone), so it
//! does it on a thread of its own (see work.rs); its changes are watched
//! another way on macOS (see `DirWatch`); and a share written as a URL
//! (`smb://host/share`) is mounted first (see `share_path`).

use std::path::{Path, PathBuf};

/// Whether `path` (absolute) is on another computer: on a share the system
/// mounted (macOS's and Linux's network filesystems, Windows' `\\host\share`
/// and network drives). Never asks the server: a share whose server doesn't
/// answer has even `statfs` wait (a `readdir` 2 minutes), so it asks only
/// what the system knows of its mounts (see `mounts`), by where they're
/// mounted, as written (a link to a share isn't followed).
pub fn is_network(path: &Path) -> bool {
    share_of(path).is_some()
}

/// Whether one of `paths` is on another computer (see [`is_network`]).
pub fn any_network<'a>(paths: impl IntoIterator<Item = &'a Path>) -> bool {
    #[cfg(unix)]
    {
        // Asked once, as there can be a path for each dir with changes.
        let mounts = mounts();
        (paths.into_iter()).any(|path| mount_of_path(&mounts, path).is_some_and(|m| m.network))
    }
    #[cfg(not(unix))]
    {
        // Each drive once, as thousands can be of one.
        let roots = paths.into_iter().filter_map(|path| path.ancestors().last());
        let roots: std::collections::BTreeSet<&Path> = roots.collect();
        roots.into_iter().any(is_network)
    }
}

/// The mount `path` is under: the longest it starts with.
#[cfg(unix)]
fn mount_of_path<'m>(mounts: &'m [Mount], path: &Path) -> Option<&'m Mount> {
    (mounts.iter())
        .filter(|mount| path.starts_with(&mount.on))
        .max_by_key(|mount| mount.on.as_os_str().len())
}

/// The share `path` is on (see [`is_network`]), as where it's mounted, or on
/// Windows its drive or `\\host\share`: what tells apart those whose
/// servers may not answer.
#[cfg(unix)]
pub fn share_of(path: &Path) -> Option<PathBuf> {
    mount_of_path(&mounts(), path)
        .filter(|mount| mount.network)
        .map(|mount| mount.on.clone())
}

/// A `\\host\share` path, or a drive that's a network one (`net use`),
/// which Windows tells without asking the server.
#[cfg(windows)]
pub fn share_of(path: &Path) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Component, Prefix};
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_REMOTE: u32 = 4;
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return None;
    };
    let network = match prefix.kind() {
        Prefix::UNC(..) | Prefix::VerbatimUNC(..) => true,
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            let root = format!("{}:\\", char::from(letter));
            let wide: Vec<u16> = std::ffi::OsStr::new(&root)
                .encode_wide()
                .chain([0])
                .collect();
            // SAFETY: `wide` ends with a 0.
            (unsafe { GetDriveTypeW(wide.as_ptr()) }) == DRIVE_REMOTE
        }
        _ => false,
    };
    network.then(|| PathBuf::from(prefix.as_os_str()))
}

/// Elsewhere (the web's disk is the browser's), nothing is.
#[cfg(not(any(unix, windows)))]
pub fn share_of(_path: &Path) -> Option<PathBuf> {
    None
}

/// A filesystem the system mounted.
#[cfg(unix)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct Mount {
    /// Its type, like `smbfs`, where it comes from, like
    /// `//user@host/share`, and where it's mounted.
    kind: String,
    from: String,
    on: PathBuf,
    /// Whether it's another computer's.
    network: bool,
}

/// What's mounted, as macOS knows it without asking a server
/// (`getfsstat`'s `MNT_NOWAIT`).
#[cfg(target_os = "macos")]
fn mounts() -> Vec<Mount> {
    use std::ffi::CStr;
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: with no buffer, getfsstat only counts the mounts.
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    let Ok(count) = usize::try_from(count) else {
        return Vec::new();
    };
    // Room for some mounted meanwhile.
    let mut stats: Vec<libc::statfs> = Vec::with_capacity(count + 4);
    let size = stats.capacity() * std::mem::size_of::<libc::statfs>();
    // SAFETY: getfsstat fills in at most `size` bytes of `stats`, and says
    // how many it did.
    let filled = unsafe {
        libc::getfsstat(
            stats.as_mut_ptr(),
            i32::try_from(size).unwrap_or(i32::MAX),
            libc::MNT_NOWAIT,
        )
    };
    // SAFETY: getfsstat filled in that many.
    unsafe { stats.set_len(usize::try_from(filled).unwrap_or(0)) };
    (stats.iter())
        .map(|stats| {
            // SAFETY: statfs's names are C strings.
            let (kind, from, on) = unsafe {
                (
                    CStr::from_ptr(stats.f_fstypename.as_ptr()),
                    CStr::from_ptr(stats.f_mntfromname.as_ptr()),
                    CStr::from_ptr(stats.f_mntonname.as_ptr()),
                )
            };
            Mount {
                kind: kind.to_string_lossy().into_owned(),
                from: from.to_string_lossy().into_owned(),
                on: PathBuf::from(std::ffi::OsStr::from_bytes(on.to_bytes())),
                network: stats.f_flags & libc::MNT_LOCAL as u32 == 0,
            }
        })
        .collect()
}

/// What's mounted, as Linux lists it (`/proc/self/mounts`), which tells a
/// network filesystem by its type.
#[cfg(all(unix, not(target_os = "macos")))]
fn mounts() -> Vec<Mount> {
    const NETWORK: [&str; 12] = [
        "nfs",
        "nfs4",
        "cifs",
        "smb3",
        "smbfs",
        "ceph",
        "9p",
        "afs",
        "coda",
        "ncpfs",
        "fuse.sshfs",
        "fuse.rclone",
    ];
    let Ok(table) = std::fs::read_to_string("/proc/self/mounts") else {
        return Vec::new();
    };
    // A space in a name is `\040`, and so on.
    let unescaped = |field: &str| {
        field
            .replace("\\040", " ")
            .replace("\\011", "\t")
            .replace("\\012", "\n")
            .replace("\\134", "\\")
    };
    (table.lines())
        .filter_map(|line| {
            let mut fields = line.split(' ');
            let (from, on, kind) = (fields.next()?, fields.next()?, fields.next()?);
            Some(Mount {
                kind: kind.to_string(),
                from: unescaped(from),
                on: PathBuf::from(unescaped(on)),
                network: NETWORK.contains(&kind),
            })
        })
        .collect()
}

/// A share written as a URL: `smb://[user@]host[:port]/share/path`.
#[derive(Debug, PartialEq, Eq)]
struct ShareUrl {
    /// As written: `[user@]host[:port]`.
    server: String,
    /// The share and the path in it, each name decoded (`%20` is a space).
    share: String,
    path: Vec<String>,
}

impl ShareUrl {
    /// `location`, if it's an SMB URL: it starts with `smb://` (in any
    /// case), and has a host.
    fn parse(location: &str) -> Option<ShareUrl> {
        let scheme = location.get(..6)?;
        if !scheme.eq_ignore_ascii_case("smb://") {
            return None;
        }
        let mut parts = location[6..].split('/').filter(|part| !part.is_empty());
        let server = parts.next()?.to_string();
        let share = parts.next().map(decode).unwrap_or_default();
        Some(ShareUrl {
            server,
            share,
            path: parts.map(decode).collect(),
        })
    }

    /// The host, and its port if given: what's after the user.
    fn host(&self) -> &str {
        self.server.rsplit('@').next().unwrap_or_default()
    }

    /// The URL of the share alone, to mount it, encoded: a name may have a
    /// space.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn share_url(&self) -> String {
        match self.share.is_empty() {
            true => format!("smb://{}", self.server),
            false => format!("smb://{}/{}", self.server, encode(&self.share)),
        }
    }

    /// The share as written: `host/share`, without the user.
    #[cfg_attr(windows, allow(dead_code))]
    fn shown(&self) -> String {
        format!("{}/{}", self.host(), self.share)
    }
}

/// `text` with each `%` and the two hex digits after it as the byte they
/// stand for (`%20` a space), and what isn't UTF-8 then as `�`.
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|hex| {
            let hex = std::str::from_utf8(hex).ok()?;
            u8::from_str_radix(hex, 16).ok()
        });
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                i += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// `name` as a URL's path has it: every byte but letters, digits and
/// `-._~` as `%` and two hex digits.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn encode(name: &str) -> String {
    let mut encoded = String::new();
    for &byte in name.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(char::from(byte));
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// Whether `location` is a share written as a URL (see `share_path`).
pub fn is_share(location: &str) -> bool {
    ShareUrl::parse(location).is_some()
}

/// Where the share `location` (`smb://host/share/path`) is on this
/// computer, if it's one: None if it isn't an SMB URL. On macOS it's
/// mounted (in /Volumes) if it isn't, as Finder's Connect to Server does,
/// asking for a name and password if the server wants them, which takes as
/// long as the server takes to answer: call it on a thread of its own (see
/// work.rs). On Windows it's the path the system reaches it by
/// (`\\host\share\path`), which asks for nothing: a share that wants a
/// password is mapped first (Explorer's Map Network Drive). Elsewhere it's
/// an error: the share is mounted first.
pub fn share_path(location: &str) -> Option<Result<PathBuf, String>> {
    let url = ShareUrl::parse(location)?;
    Some(mounted(&url).map(|mount| url.path.iter().fold(mount, |path, name| path.join(name))))
}

/// Where the share of `url` is mounted, mounting it if it isn't.
#[cfg(target_os = "macos")]
fn mounted(url: &ShareUrl) -> Result<PathBuf, String> {
    use cxx_qt_lib::QString;
    let mut mount = QString::default();
    let error = crate::ffi::mount_share(&QString::from(url.share_url().as_str()), &mut mount);
    let shown = url.shown();
    match error {
        0 => Ok(PathBuf::from(mount.to_string())),
        // NetFS doesn't say where.
        libc::EEXIST => mount_of(url).ok_or_else(|| {
            format!("`{shown}` is mounted, but Koil can't tell where: open it there")
        }),
        // userCanceledErr, from the dialog.
        libc::ECANCELED | -128 => Err(format!("Not connected to `{shown}`")),
        libc::ENOENT => Err(format!("`{shown}` isn't there")),
        // One of NetFS's own (`kNetAuthError…`).
        error if error < 0 => Err(format!("Can't connect to `{shown}` (error {error})")),
        error => {
            let message = std::io::Error::from_raw_os_error(error).to_string();
            let message = message.split(" (os error").next().unwrap_or_default();
            Err(format!("Can't connect to `{shown}`: {message}"))
        }
    }
}

/// `\\host\share`, which the system reaches by itself. Its port can't be
/// given.
#[cfg(windows)]
fn mounted(url: &ShareUrl) -> Result<PathBuf, String> {
    let host = url.host();
    if host.contains(':') {
        return Err(format!(
            "Windows connects to `{host}` only on SMB's port: leave it out"
        ));
    }
    if url.share.is_empty() {
        return Err(format!(
            "Which share of `{host}`? Like `smb://{host}/share`"
        ));
    }
    Ok(PathBuf::from(format!(r"\\{host}\{}\", url.share)))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn mounted(url: &ShareUrl) -> Result<PathBuf, String> {
    Err(format!(
        "Koil opens `smb://` only on macOS and Windows: mount `{}`, and open where it's mounted",
        url.shown()
    ))
}

/// Where the SMB share of `url` is mounted, if it is: the mount whose
/// source (`//user@host:port/share`) has the same host and share.
#[cfg(target_os = "macos")]
fn mount_of(url: &ShareUrl) -> Option<PathBuf> {
    (mounts().into_iter())
        .find(|mount| mount.kind == "smbfs" && same_share(url, &mount.from))
        .map(|mount| mount.on)
}

/// Whether the mount's source `from` (`//user@host:port/share`) is the
/// share of `url`: the same host (and port) and share, in any case.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn same_share(url: &ShareUrl, from: &str) -> bool {
    let Some(source) = ShareUrl::parse(&format!("smb:{from}")) else {
        return false;
    };
    source.host().eq_ignore_ascii_case(url.host())
        && source.share.to_lowercase() == url.share.to_lowercase()
}

/// Watches dirs on a share on macOS, where FSEvents tells only what this
/// Mac changed there: kqueue tells what changed on the server too (the
/// system asks it to tell, SMB's change notify), as soon as it does, and has
/// the system read the dir again then (it shows what it read a while ago
/// otherwise). It watches each dir alone, not what's inside its dirs: a
/// vnode each, which tells only that something in it changed. Its thread
/// opens the dirs, as one on a share whose server is gone may take long.
#[cfg(target_os = "macos")]
pub struct DirWatch {
    queue: std::sync::Arc<std::os::fd::OwnedFd>,
    /// The dirs to watch, and whether to stop, which the thread reads once
    /// the queue wakes it.
    wanted: std::sync::Arc<std::sync::Mutex<(Vec<PathBuf>, bool)>>,
}

#[cfg(target_os = "macos")]
impl DirWatch {
    /// Watches no dir yet (see `set`), and calls `changed` with each that
    /// changed, on a thread of its own.
    pub fn new(changed: impl Fn(&Path) + Send + 'static) -> std::io::Result<DirWatch> {
        use std::os::fd::FromRawFd;
        // SAFETY: makes a queue, which nothing else owns.
        let queue = unsafe { libc::kqueue() };
        if queue < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: the queue was just made, and is owned only here.
        let queue = std::sync::Arc::new(unsafe { std::os::fd::OwnedFd::from_raw_fd(queue) });
        let wanted = std::sync::Arc::default();
        let watch = DirWatch {
            queue: queue.clone(),
            wanted: std::sync::Arc::clone(&wanted),
        };
        // The thread's wake-up call.
        kevent(&queue, &[user_event(libc::EV_ADD | libc::EV_CLEAR, 0)])?;
        std::thread::spawn(move || watch_dirs(&queue, &wanted, changed));
        Ok(watch)
    }

    /// Watches `dirs`, instead of those it did.
    pub fn set(&self, dirs: Vec<PathBuf>) {
        self.wanted.lock().unwrap().0 = dirs;
        let _ = kevent(&self.queue, &[user_event(0, libc::NOTE_TRIGGER)]);
    }
}

#[cfg(target_os = "macos")]
impl Drop for DirWatch {
    fn drop(&mut self) {
        self.wanted.lock().unwrap().1 = true;
        let _ = kevent(&self.queue, &[user_event(0, libc::NOTE_TRIGGER)]);
    }
}

/// DirWatch's own event, which wakes its thread.
#[cfg(target_os = "macos")]
fn user_event(flags: u16, fflags: u32) -> libc::kevent {
    libc::kevent {
        ident: 0,
        filter: libc::EVFILT_USER,
        flags,
        fflags,
        data: 0,
        udata: std::ptr::null_mut(),
    }
}

/// Adds `changes` to `queue`.
#[cfg(target_os = "macos")]
fn kevent(queue: &std::os::fd::OwnedFd, changes: &[libc::kevent]) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let count = i32::try_from(changes.len()).unwrap_or(i32::MAX);
    // SAFETY: `changes` has `count` events, and none is asked back.
    let added = unsafe {
        libc::kevent(
            queue.as_raw_fd(),
            changes.as_ptr(),
            count,
            std::ptr::null_mut(),
            0,
            std::ptr::null(),
        )
    };
    match added {
        -1 => Err(std::io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// DirWatch's thread: has a vnode of each dir wanted in `queue` (one that
/// can't be opened is tried again at the next wake-up), and calls
/// `changed` with each dir whose vnode tells a change, till it's told to
/// stop.
#[cfg(target_os = "macos")]
fn watch_dirs(
    queue: &std::os::fd::OwnedFd,
    wanted: &std::sync::Mutex<(Vec<PathBuf>, bool)>,
    changed: impl Fn(&Path),
) {
    use std::collections::HashMap;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    // The dirs watched, by their file descriptor, which the vnode's event
    // has; closing it takes the event out of the queue.
    let mut watched: HashMap<i32, (PathBuf, OwnedFd)> = HashMap::new();
    let mut events = [user_event(0, 0); 16];
    loop {
        let (dirs, stop) = wanted.lock().unwrap().clone();
        if stop {
            return;
        }
        watched.retain(|_, (dir, _)| dirs.contains(dir));
        for dir in dirs {
            if watched.values().any(|(watched, _)| *watched == dir) {
                continue;
            }
            let Ok(c_dir) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
                continue;
            };
            // SAFETY: `c_dir` is a C string; O_EVTONLY opens it only to
            // watch it, which doesn't keep its volume from being
            // unmounted.
            let fd = unsafe { libc::open(c_dir.as_ptr(), libc::O_EVTONLY | libc::O_DIRECTORY) };
            if fd < 0 {
                continue;
            }
            // SAFETY: just opened, and owned only here.
            let owned = unsafe { OwnedFd::from_raw_fd(fd) };
            let vnode = libc::kevent {
                ident: fd as usize,
                filter: libc::EVFILT_VNODE,
                flags: libc::EV_ADD | libc::EV_CLEAR,
                fflags: libc::NOTE_WRITE
                    | libc::NOTE_DELETE
                    | libc::NOTE_RENAME
                    | libc::NOTE_EXTEND
                    | libc::NOTE_ATTRIB
                    | libc::NOTE_LINK
                    | libc::NOTE_REVOKE,
                data: 0,
                udata: std::ptr::null_mut(),
            };
            if kevent(queue, &[vnode]).is_ok() {
                watched.insert(fd, (dir, owned));
            }
        }
        // SAFETY: `events` has room for as many as it says, and there's no
        // change to add; it waits till there's one.
        let count = unsafe {
            libc::kevent(
                queue.as_raw_fd(),
                std::ptr::null(),
                0,
                events.as_mut_ptr(),
                events.len() as i32,
                std::ptr::null(),
            )
        };
        if count < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return;
        }
        for event in &events[..usize::try_from(count).unwrap_or(0)] {
            if event.filter != libc::EVFILT_VNODE {
                continue;
            }
            let fd = event.ident as i32;
            let Some((dir, _)) = watched.get(&fd) else {
                continue;
            };
            changed(dir);
            // Gone from there (or the volume): it's opened again where it
            // is wanted, if it's there.
            let gone = libc::NOTE_DELETE | libc::NOTE_RENAME | libc::NOTE_REVOKE;
            if event.fflags & gone != 0 {
                watched.remove(&fd);
            }
        }
    }
}

#[cfg(test)]
mod tests;
