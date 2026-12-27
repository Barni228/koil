//! The space files take on disk, as the dir they're in has it, on Windows:
//! reading the dir gives it for all of them at once, where asking a file
//! means opening it, which takes some 30 us, and which Windows refuses for
//! its own (`pagefile.sys`). Without Qt.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::slice;

use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_BOTH_DIR_INFO, FILE_LIST_DIRECTORY,
    FileIdBothDirectoryInfo, GetFileInformationByHandleEx,
};

/// The space each file in `dir` takes, by its name; none if it can't be
/// read. Not the dirs in it, of which Windows says 0 there. A file with hard
/// links has here what it took when it was last written by this name, or
/// opened by it, as its size is too.
pub fn allocated_in(dir: &Path) -> HashMap<OsString, u64> {
    let mut allocated = HashMap::new();
    let file = OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(dir);
    let Ok(file) = file else {
        return allocated;
    };
    // Of `u64`s, as what Windows writes there starts at a multiple of 8.
    let mut buffer = vec![0u64; 8 * 1024];
    while read_more(&file, &mut buffer) {
        let mut at = 0;
        loop {
            // SAFETY: Windows wrote an entry at `at`, with all of its name.
            let (name, bytes, next) = unsafe {
                let entry = buffer.as_ptr().byte_add(at);
                let entry = entry.cast::<FILE_ID_BOTH_DIR_INFO>();
                let len = (*entry).FileNameLength as usize / 2;
                let name = slice::from_raw_parts((&raw const (*entry).FileName).cast(), len);
                let next = (*entry).NextEntryOffset as usize;
                (OsString::from_wide(name), (*entry).AllocationSize, next)
            };
            allocated.insert(name, u64::try_from(bytes).unwrap_or(0));
            if next == 0 {
                break;
            }
            at += next;
        }
    }
    allocated
}

/// Fills `buffer` with the next entries of the dir `file`, as many as there's
/// room for. False once there are none.
fn read_more(file: &File, buffer: &mut [u64]) -> bool {
    // SAFETY: the handle is open while `file` is, and `buffer` is as long as
    // is said.
    unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdBothDirectoryInfo,
            buffer.as_mut_ptr().cast(),
            size_of_val(buffer) as u32,
        ) != 0
    }
}
