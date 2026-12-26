//! Writing a user's file so that a write that fails (the disk is full) leaves
//! it as it was, rather than empty or cut short (see Saving in
//! docs/files.md). Without Qt.

use std::fs::{self, File};
use std::io::{self, Seek, Write};
use std::path::Path;
#[cfg(any(target_os = "macos", windows))]
use std::path::PathBuf;
#[cfg(any(target_os = "macos", windows))]
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{names, stored};

#[cfg(test)]
mod tests;

/// Writes `bytes` to the file at `path` (or that it links to), as
/// `fs::write` does, but if that fails, the file is as it was, or not there
/// if it wasn't. Not to a pipe, which would keep Koil waiting for a reader,
/// nor to what no file can be called, which Windows takes for something else
/// (see names.rs), so what's saved would be nowhere.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if !names::can_save(path) {
        return Err(io::Error::other(names::NO_NAME));
    }
    let path = &*names::exact(path);
    if path.is_dir() {
        return Err(io::Error::other(stored::FOLDER));
    }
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
    // In place there's the room it has.
    #[cfg(windows)]
    if replace(path, &fill).is_ok() {
        return Ok(());
    }
    in_place(path, fill)
}

/// The new file `replace` writes, taken away unless it was put in place.
#[cfg(any(target_os = "macos", windows))]
struct New(PathBuf);

#[cfg(any(target_os = "macos", windows))]
impl New {
    /// One for the file at `path`, next to it. Not named after it, as its
    /// name can be as long as one may be.
    fn at(path: &Path) -> New {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        New(path.with_file_name(format!("{NEW}{}-{nanos}", std::process::id())))
    }
}

#[cfg(any(target_os = "macos", windows))]
impl Drop for New {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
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

    // What a link links to, or the link would be replaced.
    let path = path.canonicalize()?;
    let was = fs::metadata(&path)?;
    if !was.is_file() || was.nlink() > 1 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let writable = |path: &Path| File::options().write(true).open(path);
    writable(&path)?;

    let new = New::at(&path);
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

/// Writes a new file next to the one at `path`, and puts it in its place
/// once it's all written, so there's always a whole one there, even if Koil
/// is killed halfway. Windows' `ReplaceFileW` gives it all that's kept with
/// the old one (its permissions, attributes, creation date, streams), as
/// other editors have it do. It fails, and changes nothing, where that
/// wouldn't be the same as writing in place: there's no file yet, it isn't
/// one, it has other hard links (which would keep the old text), it's kept
/// elsewhere (OneDrive's), it can't be written, another program has it open
/// and doesn't let it be replaced, or its dir takes no new file.
#[cfg(windows)]
fn replace(path: &Path, fill: impl Fn(&mut File) -> io::Result<()>) -> io::Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::MetadataExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
        FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_REPARSE_POINT, GetFileInformationByHandle,
        ReplaceFileW,
    };
    const ELSEWHERE: u32 = FILE_ATTRIBUTE_OFFLINE
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
        | FILE_ATTRIBUTE_RECALL_ON_OPEN
        | FILE_ATTRIBUTE_REPARSE_POINT;

    // What a link links to, or the link would be replaced.
    let path = path.canonicalize()?;
    let was = fs::metadata(&path)?;
    let writable = File::options().write(true).open(&path)?;
    // SAFETY: all zeros is valid (numbers), and the handle is open.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let told = unsafe { GetFileInformationByHandle(writable.as_raw_handle(), &mut info) } != 0;
    drop(writable);
    if !was.is_file() || was.file_attributes() & ELSEWHERE != 0 || !told || info.nNumberOfLinks > 1
    {
        return Err(io::ErrorKind::Unsupported.into());
    }

    let new = New::at(&path);
    if let Some(dir) = path.parent() {
        take_leftovers(dir);
    }
    let mut file = File::create_new(&new.0)?;
    // Before there's any text in it, which others mustn't be able to read
    // meanwhile if they can't read the file.
    copy_permissions(&path, &new.0)?;
    fill(&mut file)?;
    // On disk before it's in place, or losing power could leave it empty.
    file.sync_all()?;
    drop(file);
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (old, new) = (wide(&path), wide(&new.0));
    // SAFETY: both paths end with a 0, and it can do without the others.
    let done = unsafe {
        use std::ptr::null;
        ReplaceFileW(old.as_ptr(), new.as_ptr(), null(), 0, null(), null())
    };
    match done {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// Gives the file at `to` the permissions of the one at `from`. A disk that
/// keeps none (exFAT) has none to give.
#[cfg(windows)]
fn copy_permissions(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{
        GetNamedSecurityInfoW, SE_FILE_OBJECT, SetNamedSecurityInfoW,
    };
    use windows_sys::Win32::Security::{
        ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorControl,
        PROTECTED_DACL_SECURITY_INFORMATION, SE_DACL_PROTECTED,
        UNPROTECTED_DACL_SECURITY_INFORMATION,
    };
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (from, to) = (wide(from), wide(to));
    let mut list: *mut ACL = null_mut();
    let mut descriptor = null_mut();
    let what = DACL_SECURITY_INFORMATION;
    // SAFETY: the path ends with a 0, and only the permissions are asked for,
    // which `list` points to in `descriptor`, freed below.
    let failed = unsafe {
        GetNamedSecurityInfoW(
            from.as_ptr(),
            SE_FILE_OBJECT,
            what,
            null_mut(),
            null_mut(),
            &mut list,
            null_mut(),
            &mut descriptor,
        )
    };
    if failed != 0 {
        return Err(io::Error::from_raw_os_error(failed as i32));
    }
    let (mut control, mut revision) = (0, 0);
    // SAFETY: `descriptor` is valid, and `list` with it, until it's freed.
    let failed = unsafe {
        GetSecurityDescriptorControl(descriptor, &mut control, &mut revision);
        let how = match control & SE_DACL_PROTECTED {
            0 => UNPROTECTED_DACL_SECURITY_INFORMATION,
            _ => PROTECTED_DACL_SECURITY_INFORMATION,
        };
        let failed = match list.is_null() {
            true => 0,
            false => SetNamedSecurityInfoW(
                to.as_ptr(),
                SE_FILE_OBJECT,
                what | how,
                null_mut(),
                null_mut(),
                list,
                std::ptr::null(),
            ),
        };
        LocalFree(descriptor);
        failed
    };
    match failed {
        0 => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

/// How the names of the new files `replace` writes start, then the pid of
/// their Koil, a `-` and a number.
#[cfg(any(target_os = "macos", windows))]
const NEW: &str = ".koil-";

/// Takes away the new files that Koils killed while they saved left in
/// `dir`, which can be big, and Koil and macOS hide: nothing else would. Not in a dir
/// with too many files to go through for each save.
#[cfg(any(target_os = "macos", windows))]
fn take_leftovers(dir: &Path) {
    const MOST: usize = 10_000;
    let secs = |time: SystemTime| {
        time.duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    };
    let now = secs(SystemTime::now());
    // When it last changed: on macOS that isn't what it was given as such
    // (it's a copy).
    #[cfg(target_os = "macos")]
    let changed = |meta: &fs::Metadata| std::os::unix::fs::MetadataExt::ctime(meta);
    #[cfg(windows)]
    let changed = |meta: &fs::Metadata| meta.modified().map_or(now, secs);
    for item in fs::read_dir(dir).into_iter().flatten().flatten().take(MOST) {
        let name = item.file_name();
        if !name.as_encoded_bytes().starts_with(NEW.as_bytes()) {
            continue;
        }
        let Ok(meta) = item.metadata() else {
            continue;
        };
        if meta.is_file() && is_leftover(&name.to_string_lossy(), now - changed(&meta), runs) {
            let _ = fs::remove_file(item.path());
        }
    }
}

/// Whether a program with this pid runs.
#[cfg(target_os = "macos")]
fn runs(pid: u32) -> bool {
    // SAFETY: signal 0 is only a check, which nothing is sent for.
    let sent = unsafe { libc::kill(pid as i32, 0) } == 0;
    sent || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// Whether a program with this pid runs.
#[cfg(windows)]
fn runs(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: the handle is closed, and nothing is done with it.
    unsafe {
        let program = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if program.is_null() {
            // What it says when there's none, not one it may not open.
            return io::Error::last_os_error().raw_os_error()
                != Some(ERROR_INVALID_PARAMETER as i32);
        }
        CloseHandle(program);
    }
    true
}

/// Whether the file `name`, last changed `age` seconds ago, is one a Koil
/// that was killed left: one of `replace`'s, whose Koil doesn't run. On a
/// share it can be another computer's, which `runs` doesn't know of, but
/// none writes a file for an hour.
#[cfg(any(target_os = "macos", windows))]
fn is_leftover(name: &str, age: i64, runs: impl Fn(u32) -> bool) -> bool {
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
/// for which there's room, as there was before. If what it has can't be
/// read, to put it back, it isn't written.
fn in_place(path: &Path, fill: impl Fn(&mut File) -> io::Result<()>) -> io::Result<()> {
    let is_new = path.symlink_metadata().is_err();
    // Only a file's: a device has no end.
    let was = match path.is_file() {
        true => Some(fs::read(path)?),
        false => None,
    };
    let written = write_over(opened(path)?, fill);
    if written.is_err() {
        // As far as it can: that it failed is what's told.
        let _ = match was {
            Some(was) => opened(path).and_then(|f| write_over(f, |file| file.write_all(&was))),
            None if is_new => fs::remove_file(path),
            None => Ok(()),
        };
    }
    written
}

/// The file at `path`, made if there's none, for [`write_over`]. On Windows
/// it isn't emptied yet: a program can have locked what it has, which keeps
/// it from being written, but not from being emptied, and then its text
/// couldn't be put back.
fn opened(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.write(true).create(true).truncate(!cfg!(windows));
    options.open(path)
}

/// Has `fill` write `file` (see [`opened`]) in place of what it has, and cuts
/// it where that ends.
fn write_over(mut file: File, fill: impl Fn(&mut File) -> io::Result<()>) -> io::Result<()> {
    fill(&mut file)?;
    if cfg!(windows) {
        let end = file.stream_position()?;
        file.set_len(end)?;
    }
    Ok(())
}
