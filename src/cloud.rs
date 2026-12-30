//! What iCloud Drive, Google Drive or OneDrive keeps online only: the disk
//! has its name, size and times, and the system downloads it once something
//! reads it, a file's data or what a folder has. So what Koil reads only as
//! the cursor is on it (the preview pane, `K`), or to count a folder's
//! size, mustn't be one of them. Without Qt.

use std::fs::Metadata;
use std::io;

/// Whether what has `meta` (which is read without downloading anything)
/// isn't downloaded, so reading it would download it: a file, or a folder
/// whose entries aren't there yet.
pub fn not_downloaded(meta: &Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        is_dataless(meta.st_flags())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        (meta.is_file() || meta.is_dir()) && is_recalled(meta.file_attributes(), meta.is_dir())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = meta;
        false
    }
}

/// Whether macOS has nothing of a file but its metadata, by its flags.
#[cfg(target_os = "macos")]
fn is_dataless(flags: u32) -> bool {
    const SF_DATALESS: u32 = 0x4000_0000;
    flags & SF_DATALESS != 0
}

/// Whether Windows gets a file from elsewhere once it's read, or opened, by
/// its attributes, or for a folder (`is_dir`), its entries: some clouds have
/// those only once they're asked for. OneDrive has them all here, so its
/// folders have none of these, but for the one that says a file is offline,
/// which says nothing of a folder's entries.
#[cfg(windows)]
fn is_recalled(attributes: u32, is_dir: bool) -> bool {
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    };
    let offline = match is_dir {
        true => 0,
        false => FILE_ATTRIBUTE_OFFLINE,
    };
    let recalled = FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | offline;
    attributes & recalled != 0
}

/// Has nothing this thread reads from now on be downloaded: reading what
/// isn't fails instead (on macOS, with `EDEADLK`; no other system can be
/// told so). Apps are allowed to download by reading (`getiopolicy_np` says
/// so of one launched from Finder, though its man page says otherwise), so a
/// thread that reads what nobody asked to open calls this, also where it
/// asks `not_downloaded` first, as that can change in between. Not for the
/// threads it starts, nor for the system's frameworks, which have their own.
pub fn never_download() {
    // SAFETY: it takes three numbers, and changes only this thread.
    #[cfg(target_os = "macos")]
    unsafe {
        setiopolicy_np(MATERIALIZE_DATALESS_FILES, THREAD, OFF);
    }
}

/// Runs `read`, with nothing it reads on this thread downloaded (see
/// [`never_download`]), then has the thread download again if it did: for
/// what's read on the thread Koil itself runs on.
pub fn without_download<T>(read: impl FnOnce() -> T) -> T {
    #[cfg(target_os = "macos")]
    let _as_it_was = {
        // SAFETY: it takes two numbers, and changes nothing.
        let policy = unsafe { getiopolicy_np(MATERIALIZE_DATALESS_FILES, THREAD) };
        never_download();
        AsItWas(policy)
    };
    read()
}

/// Has the thread download as this policy says, once dropped, so also if
/// what it was changed for panics.
#[cfg(target_os = "macos")]
struct AsItWas(libc::c_int);

#[cfg(target_os = "macos")]
impl Drop for AsItWas {
    fn drop(&mut self) {
        // SAFETY: it takes three numbers, and changes only this thread. 0 is
        // the default, if the policy couldn't be read (-1).
        unsafe {
            setiopolicy_np(MATERIALIZE_DATALESS_FILES, THREAD, self.0.max(0));
        }
    }
}

/// Whether reading failed with `error` as it would have downloaded what's
/// read (see [`never_download`]).
pub fn refused(error: &io::Error) -> bool {
    cfg!(target_os = "macos") && error.kind() == io::ErrorKind::Deadlock
}

/// `sys/resource.h`'s `IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES`,
/// `IOPOL_SCOPE_THREAD` and `IOPOL_MATERIALIZE_DATALESS_FILES_OFF`, which
/// the libc crate doesn't have.
#[cfg(target_os = "macos")]
const MATERIALIZE_DATALESS_FILES: libc::c_int = 3;
#[cfg(target_os = "macos")]
const THREAD: libc::c_int = 1;
#[cfg(target_os = "macos")]
const OFF: libc::c_int = 1;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn setiopolicy_np(iotype: libc::c_int, scope: libc::c_int, policy: libc::c_int) -> libc::c_int;
    fn getiopolicy_np(iotype: libc::c_int, scope: libc::c_int) -> libc::c_int;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No file here can be made one that isn't downloaded, which only the
    /// system can, so their flags are told apart alone.
    #[test]
    fn told_by_flags() {
        let here = std::fs::metadata(env!("CARGO_MANIFEST_DIR")).unwrap();
        assert!(!not_downloaded(&here));
        #[cfg(target_os = "macos")]
        {
            // An iCloud file's, and one that's only compressed and hidden.
            assert!(is_dataless(0x4000_0020));
            assert!(!is_dataless(0x0000_8020));
        }
        #[cfg(windows)]
        {
            // OneDrive's online-only files, and one always on the device.
            assert!(is_recalled(0x0050_0020, false));
            assert!(is_recalled(0x1000, false));
            assert!(!is_recalled(0x0008_0020, false));
            // A folder whose entries come once they're asked for, and
            // OneDrive's, as they are.
            assert!(is_recalled(0x0040_0010, true));
            for folder in [0x10, 0x411, 0x430, 0x431, 0x1010] {
                assert!(!is_recalled(folder, true), "{folder:x}");
            }
        }
    }

    /// What the system says when it doesn't download is told from any other
    /// error.
    #[cfg(target_os = "macos")]
    #[test]
    fn refusals() {
        assert!(refused(&io::Error::from_raw_os_error(libc::EDEADLK)));
        assert!(!refused(&io::Error::from_raw_os_error(libc::EACCES)));
    }

    /// The thread that says so downloads nothing, as the system has it, and
    /// the others are as they were.
    #[cfg(target_os = "macos")]
    #[test]
    fn only_this_thread() {
        // SAFETY: it takes two numbers, and changes nothing.
        let policy = || unsafe { getiopolicy_np(MATERIALIZE_DATALESS_FILES, THREAD) };
        let before = policy();
        let there = std::thread::spawn(move || {
            never_download();
            // It still reads what's here.
            let read = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
            (policy(), read.is_ok())
        });
        assert_eq!(there.join().unwrap(), (OFF, true));
        assert_ne!(before, OFF);
        assert_eq!(policy(), before);
        // Or only while something is read, also if that panics.
        assert_eq!(without_download(policy), OFF);
        assert_eq!(policy(), before);
        assert!(std::panic::catch_unwind(|| without_download(|| panic!("in a test"))).is_err());
        assert_eq!(policy(), before);
        // A thread that never does stays so.
        let there = std::thread::spawn(move || {
            never_download();
            without_download(|| ());
            policy()
        });
        assert_eq!(there.join().unwrap(), OFF);
    }
}
