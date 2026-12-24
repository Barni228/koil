//! Writing a user's file so that a write that fails (the disk is full) leaves
//! it as it was, rather than empty or cut short (see Saving in
//! docs/files.md). Without Qt.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

#[cfg(test)]
mod tests;

/// Writes `bytes` to the file at `path` (or that it links to), as
/// `fs::write` does, but if that fails, the file is as it was, or not there
/// if it wasn't. Not to a pipe, which would keep Koil waiting for a reader.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if fs::metadata(path).is_ok_and(|meta| meta.file_type().is_fifo()) {
            return Err(io::Error::other("it's a pipe, not a file"));
        }
    }
    write_with(path, |file| file.write_all(bytes))
}

/// See [`write`]: `fill` writes the file.
fn write_with(path: &Path, fill: impl Fn(&mut File) -> io::Result<()>) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    match replace(path, &fill) {
        // There's no more room in place.
        Err(err) if !is_full(&err) => {}
        done => return done,
    }
    in_place(path, fill)
}

/// Writes a new file next to the one at `path`, and puts it in its place
/// once it's all written, so there's always a whole one there, even if Koil
/// is killed halfway. The new one starts as a copy of it, which on macOS has
/// all that's kept with a file (its permissions, tags, creation date), and
/// on APFS takes no room. It fails, and changes nothing, where that wouldn't
/// be the same as writing in place: there's no file yet, it isn't one (a
/// pipe), it has other hard links (which would keep the old text), it can't
/// be written, its owner can't be kept, or its dir takes no new file.
#[cfg(target_os = "macos")]
fn replace(path: &Path, fill: impl Fn(&mut File) -> io::Result<()>) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, chown};
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// The new file, taken away unless it was put in place.
    struct New(PathBuf);
    impl Drop for New {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    // What a link links to, or the link would be replaced.
    let path = path.canonicalize()?;
    let was = fs::metadata(&path)?;
    if !was.is_file() || was.nlink() > 1 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let writable = |path: &Path| File::options().write(true).open(path);
    writable(&path)?;

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    // Not named after the file, whose name can be as long as one may be.
    let name = format!("{NEW}{}-{nanos}", std::process::id());
    let new = New(path.with_file_name(name));
    if let Some(dir) = path.parent() {
        take_leftovers(dir);
    }
    fs::copy(&path, &new.0)?;
    let mut file = writable(&new.0)?;
    file.set_len(0)?;
    fill(&mut file)?;
    // On disk before it's in place, or losing power could leave it empty.
    file.sync_all()?;
    // A new file's group is its dir's.
    let now = file.metadata()?;
    if (now.uid(), now.gid()) != (was.uid(), was.gid()) {
        chown(&new.0, Some(was.uid()), Some(was.gid()))?;
    }
    fs::rename(&new.0, &path)
}

/// How the names of the new files `replace` writes start, then the pid of
/// their Koil, a `-` and a number.
#[cfg(target_os = "macos")]
const NEW: &str = ".koil-";

/// Takes away the new files that Koils killed while they saved left in
/// `dir`, which can be big, and are hidden: nothing else would. Not in a dir
/// with too many files to go through for each save.
#[cfg(target_os = "macos")]
fn take_leftovers(dir: &Path) {
    use std::os::unix::fs::MetadataExt;
    use std::time::{SystemTime, UNIX_EPOCH};
    const MOST: usize = 10_000;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let runs = |pid: i32| {
        // SAFETY: signal 0 is only a check, which nothing is sent for.
        let sent = unsafe { libc::kill(pid, 0) } == 0;
        sent || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
    };
    for item in fs::read_dir(dir).into_iter().flatten().flatten().take(MOST) {
        let name = item.file_name();
        if !name.as_encoded_bytes().starts_with(NEW.as_bytes()) {
            continue;
        }
        let Ok(meta) = item.metadata() else {
            continue;
        };
        if meta.is_file() && is_leftover(&name.to_string_lossy(), now - meta.ctime(), runs) {
            let _ = fs::remove_file(item.path());
        }
    }
}

/// Whether the file `name`, last changed `age` seconds ago, is one a Koil
/// that was killed left: one of `replace`'s, whose Koil doesn't run. On a
/// share it can be another computer's, which `runs` doesn't know of, but
/// none writes a file for an hour.
#[cfg(target_os = "macos")]
fn is_leftover(name: &str, age: i64, runs: impl Fn(i32) -> bool) -> bool {
    const LONGEST: i64 = 60 * 60;
    let rest = name.strip_prefix(NEW).and_then(|rest| rest.split_once('-'));
    let Some((pid, number)) = rest else {
        return false;
    };
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    digits(pid)
        && digits(number)
        && age > LONGEST
        && pid.parse().is_ok_and(|pid| pid > 0 && !runs(pid))
}

/// Whether writing failed as there's no room for it.
#[cfg(target_os = "macos")]
fn is_full(err: &io::Error) -> bool {
    use io::ErrorKind::{FileTooLarge, QuotaExceeded, StorageFull};
    matches!(err.kind(), StorageFull | QuotaExceeded | FileTooLarge)
}

/// Writes the file at `path` itself, and if that fails, what it had again,
/// for which there's room, as there was before.
fn in_place(path: &Path, fill: impl Fn(&mut File) -> io::Result<()>) -> io::Result<()> {
    let is_new = path.symlink_metadata().is_err();
    // Only a file's: a device has no end.
    let was = path.is_file().then(|| fs::read(path).ok()).flatten();
    let mut file = File::create(path)?;
    let written = fill(&mut file);
    drop(file);
    if written.is_err() {
        // As far as it can: that it failed is what's told.
        let _ = match was {
            Some(was) => fs::write(path, was),
            None if is_new => fs::remove_file(path),
            None => Ok(()),
        };
    }
    written
}
