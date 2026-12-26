//! A drive letter for a dir Windows can't run a command in (see `Drive`).

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::{Mutex, PoisonError};

use windows_sys::Win32::Storage::FileSystem::{
    DDD_EXACT_MATCH_ON_REMOVE, DDD_NO_BROADCAST_SYSTEM, DDD_RAW_TARGET_PATH, DDD_REMOVE_DEFINITION,
    DefineDosDeviceW, GetLogicalDrives, QueryDosDeviceW,
};

use crate::names;

/// A drive letter that stands for a dir, as `subst` makes one, until it's
/// dropped. cmd.exe can't be in a share, nor in a `\\?\` path, as a dir
/// called `x.` has: it says so and goes to `C:\Windows`, and the shell it
/// starts with it (see `in_utf8_console`), where `:!del *.log` then ran.
#[derive(Debug)]
pub struct Drive {
    /// `Z:`, ending with a NUL, as what it stands for does.
    name: Vec<u16>,
    target: Vec<u16>,
}

/// Held while a letter is taken, so two commands don't take the same.
static TAKING: Mutex<()> = Mutex::new(());

impl Drive {
    /// The last letter that's free, for `target` (as `stand_in` has it).
    fn new(target: &OsStr) -> io::Result<(char, Drive)> {
        let _taking = TAKING.lock().unwrap_or_else(PoisonError::into_inner);
        let wide = |text: &OsStr| -> Vec<u16> { text.encode_wide().chain([0]).collect() };
        // SAFETY: it only says which letters there are.
        let used = unsafe { GetLogicalDrives() };
        let free = |letter: &char| used & (1 << (*letter as u32 - 'A' as u32)) == 0;
        for letter in ('D'..='Z').rev().filter(free) {
            let drive = Drive {
                name: wide(OsStr::new(&format!("{letter}:"))),
                target: wide(target),
            };
            if !drive.define(0) {
                let err = io::Error::last_os_error();
                // It isn't there to remove.
                std::mem::forget(drive);
                return Err(err);
            }
            // Else another program took it meanwhile, and gets it back.
            if drive.is_alone() {
                return Ok((letter, drive));
            }
        }
        Err(io::Error::other(
            "it needs a drive letter, and none is free",
        ))
    }

    /// Whether the letter stands for nothing else: Windows keeps what it
    /// stood for before under what it does now, and says all of them.
    fn is_alone(&self) -> bool {
        let mut all = vec![0u16; 4096];
        // SAFETY: the name ends with a NUL, and `all` is as long as said.
        let length =
            unsafe { QueryDosDeviceW(self.name.as_ptr(), all.as_mut_ptr(), all.len() as u32) };
        // Each ends with a NUL, and the last with another.
        all[..length as usize]
            .split(|&c| c == 0)
            .filter(|target| !target.is_empty())
            .count()
            == 1
    }

    /// Defines it, or with more `flags`, removes it, without telling
    /// Explorer, which would show it.
    fn define(&self, flags: u32) -> bool {
        let flags = flags | DDD_RAW_TARGET_PATH | DDD_NO_BROADCAST_SYSTEM;
        // SAFETY: both texts end with a NUL, and are there until it returns.
        unsafe { DefineDosDeviceW(flags, self.name.as_ptr(), self.target.as_ptr()) != 0 }
    }
}

impl Drop for Drive {
    fn drop(&mut self) {
        self.define(DDD_REMOVE_DEFINITION | DDD_EXACT_MATCH_ON_REMOVE);
    }
}

/// Where a command that's to run in `dir` runs: there, or if it can't, on a
/// drive that stands for it, to keep until the command is done.
pub fn place(dir: &Path) -> io::Result<(PathBuf, Option<Drive>)> {
    let Some((target, rest)) = stand_in(dir) else {
        return Ok((dir.to_path_buf(), None));
    };
    let (letter, drive) = Drive::new(&target)?;
    let mut place = PathBuf::from(format!("{letter}:\\"));
    place.push(rest);
    Ok((place, Some(drive)))
}

/// What a drive stands for so a command can run in `dir`, as Windows itself
/// has it, and where `dir` is on it; None if it can run in `dir`. It's no
/// more than it must be, so `..` works: a share, or the dir up to a name
/// that programs would read as another (`x.`).
fn stand_in(dir: &Path) -> Option<(OsString, PathBuf)> {
    let mut parts = dir.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return None;
    };
    let mut target = OsString::from(r"\??\");
    let share = match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            target.push(format!("{}:", char::from(letter)));
            false
        }
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            for part in [OsStr::new("UNC"), server, share] {
                if part != "UNC" {
                    target.push(r"\");
                }
                target.push(part);
            }
            true
        }
        _ => return None,
    };
    let names: Vec<&OsStr> = (parts)
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect();
    let odd = |name: &&OsStr| name.to_str().is_some_and(|name| !names::can_be(name));
    let kept = names.iter().rposition(odd).map_or(0, |last| last + 1);
    if !share && kept == 0 {
        return None;
    }
    for name in &names[..kept] {
        target.push(r"\");
        target.push(name);
    }
    Some((target, names[kept..].iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stand_in() {
        let on = |dir: &str| {
            stand_in(Path::new(dir)).map(|(target, rest)| {
                let rest = rest.to_string_lossy().into_owned();
                (target.to_string_lossy().into_owned(), rest)
            })
        };
        let some = |target: &str, rest: &str| Some((target.to_string(), rest.to_string()));
        assert_eq!(on(r"C:\a b\c"), None);
        assert_eq!(on("C:/a"), None);
        assert_eq!(on(r"C:\"), None);
        // a share, however it's written
        let share = some(r"\??\UNC\host\share", r"a\b");
        assert_eq!(on(r"\\host\share\a\b"), share);
        assert_eq!(on("//host/share/a/b"), share);
        assert_eq!(on(r"\\?\UNC\host\share\a\b"), share);
        assert_eq!(on(r"\\host\share"), some(r"\??\UNC\host\share", ""));
        // a name that would be another's
        assert_eq!(on(r"\\?\C:\a\x."), some(r"\??\C:\a\x.", ""));
        assert_eq!(on(r"\\?\C:\x.\aux\b"), some(r"\??\C:\x.\aux", "b"));
        assert_eq!(
            on(r"\\host\share\x \b"),
            some(r"\??\UNC\host\share\x ", "b")
        );
    }

    #[test]
    fn test_drive() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("f"), "").unwrap();
        let mut target = OsString::from(r"\??\");
        target.push(temp.path());
        let (letter, drive) = Drive::new(&target).unwrap();
        let file = format!(r"{letter}:\f");
        assert!(Path::new(&file).is_file());
        // another's is another letter, and one that's taken meanwhile isn't
        let (other, _other) = Drive::new(&target).unwrap();
        assert_ne!(letter, other);
        let again = Drive {
            name: drive.name.clone(),
            target: OsStr::new(r"\??\C:\Windows")
                .encode_wide()
                .chain([0])
                .collect(),
        };
        assert!(drive.is_alone() && again.define(0) && !again.is_alone());
        drop(again);
        assert!(drive.is_alone() && Path::new(&file).is_file());
        drop(drive);
        assert!(!Path::new(&file).exists());
        // the dir is as it was
        assert!(temp.path().join("f").is_file());
    }
}
