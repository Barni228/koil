//! A dir of Koil's own in the temp dir, for what isn't on disk but must be,
//! and which files and dirs are a Koil's that doesn't run any more. Without
//! Qt.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;

/// How the names of the dirs `TempDir` makes start, then the pid of their
/// Koil, a `-` and a number.
const DIR: &str = "koil-";

/// The dir, made the first time it's asked for (see [`TempDir::path`]), and
/// taken away with all it has as this goes: with the window, whose it is.
#[derive(Default)]
pub struct TempDir(Option<PathBuf>);

impl TempDir {
    /// Where it is, once it's made: a new one, which only the user can
    /// read, so nothing else can be in its place (`/tmp` is everyone's on
    /// Linux).
    pub fn path(&mut self) -> io::Result<PathBuf> {
        if let Some(dir) = &self.0 {
            return Ok(dir.clone());
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let dir = std::env::temp_dir().join(format!("{DIR}{}-{nanos}", std::process::id()));
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&dir)?;
        Ok(self.0.insert(dir).clone())
    }

    /// Where it is, if it was made.
    pub fn made(&self) -> Option<&Path> {
        self.0.as_deref()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Some(dir) = &self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// Takes away the dirs that other Koils left in the temp dir: one that was
/// killed, or a program still had a file of it open as its window closed,
/// which Windows doesn't delete. On a thread, as they can have a lot.
pub fn take_leftovers() {
    // The browser's is in memory, and it has no threads.
    if cfg!(not(target_os = "emscripten")) {
        std::thread::spawn(|| take_leftovers_in(&std::env::temp_dir()));
    }
}

fn take_leftovers_in(dir: &Path) {
    for item in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = item.file_name();
        if !name.as_encoded_bytes().starts_with(DIR.as_bytes()) {
            continue;
        }
        // Of a link itself, which isn't a dir.
        let Ok(meta) = item.metadata() else {
            continue;
        };
        let age = meta.modified().map(|time| time.elapsed());
        let age = age.map_or(0, |age| age.map_or(0, |age| age.as_secs() as i64));
        if meta.is_dir() && is_leftover(DIR, &name.to_string_lossy(), age, runs) {
            // What's still open is left for the next.
            let _ = std::fs::remove_dir_all(item.path());
        }
    }
}

/// Whether `name`, last changed `age` seconds ago, is what a Koil that
/// doesn't run any more left: it's `prefix`, that Koil's pid, a `-` and a
/// number. On a share it can be another computer's, whose programs `runs`
/// doesn't know of, but none takes an hour for a file.
pub fn is_leftover(prefix: &str, name: &str, age: i64, runs: impl Fn(u32) -> bool) -> bool {
    const LONGEST: i64 = 60 * 60;
    let rest = (name.strip_prefix(prefix)).and_then(|rest| rest.split_once('-'));
    let Some((pid, number)) = rest else {
        return false;
    };
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    digits(pid)
        && digits(number)
        && age > LONGEST
        && pid.parse().is_ok_and(|pid| pid > 0 && !runs(pid))
}

/// Whether a program with this pid runs.
#[cfg(unix)]
pub fn runs(pid: u32) -> bool {
    // SAFETY: signal 0 is only a check, which nothing is sent for.
    let sent = unsafe { libc::kill(pid as i32, 0) } == 0;
    sent || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// Whether a program with this pid runs.
#[cfg(windows)]
pub fn runs(pid: u32) -> bool {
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
