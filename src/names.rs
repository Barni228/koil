//! Names Windows can't have, or reads as another: it takes `nul` for a
//! device, writes `a:b` in a hidden stream of `a`, and drops the dots and
//! spaces at a name's end, so `x.` opens `x`. Files can be called so all the
//! same (WSL, Git and zips make them), and are reached by a verbatim path
//! (`\\?\C:\dir\x.`). Without Qt.

use std::borrow::Cow;
use std::ffi::OsStr;
use std::path::{Component, MAIN_SEPARATOR_STR, Path, PathBuf, Prefix};

use crate::link;

#[cfg(test)]
mod tests;

/// Why what [`can_be`] says no to can't be saved or unpacked.
pub const NO_NAME: &str = "no file here can have its name";

/// The longest a name can be, as its system counts it.
const LONGEST: usize = 255;

/// Whether `name`, one part of a path, can be a file's on this system.
pub fn can_be(name: &str) -> bool {
    let length = match cfg!(windows) {
        true => name.encode_utf16().count(),
        false => name.len(),
    };
    !matches!(name, "" | "." | "..")
        && !name.contains('\0')
        && length <= LONGEST
        && (!cfg!(windows) || on_windows(name))
}

/// Whether Windows can have a file called `name`, and reads it as that.
fn on_windows(name: &str) -> bool {
    let reserved = |c: char| c.is_control() || "<>:\"|?*\\".contains(c);
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_ascii_uppercase();
    let numbered = stem.strip_prefix("COM").or(stem.strip_prefix("LPT"));
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || numbered.is_some_and(|n| matches!(n.as_bytes(), [b'0'..=b'9']));
    !name.contains(reserved) && !name.ends_with(['.', ' ']) && !device
}

/// Whether Windows takes `path` for another, or a device, unless it's
/// verbatim: one of its names can't be one there (see [`can_be`]). Never
/// anywhere else.
pub fn misread(path: &Path) -> bool {
    let odd = |part: Component| match part {
        Component::Normal(name) => name.to_str().is_some_and(|name| !can_be(name)),
        _ => false,
    };
    cfg!(windows) && path.components().any(odd)
}

/// `path` as Windows takes it for the file that's called so, not for
/// another, or a device: verbatim if it'd be (see [`misread`]). As it is
/// anywhere else, or if it isn't whole (`a.txt`).
pub fn exact(path: &Path) -> Cow<'_, Path> {
    if !path.has_root() || !misread(path) {
        return Cow::Borrowed(path);
    }
    let whole = link::normalized(path);
    let mut parts = whole.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Cow::Borrowed(path);
    };
    let mut verbatim = PathBuf::from(match prefix.kind() {
        Prefix::Disk(letter) => format!(r"\\?\{}:\", char::from(letter)),
        Prefix::UNC(server, share) => {
            let (server, share) = (server.to_string_lossy(), share.to_string_lossy());
            format!(r"\\?\UNC\{server}\{share}\")
        }
        // Verbatim already, or a device's.
        _ => return Cow::Borrowed(path),
    });
    for part in parts {
        if let Component::Normal(name) = part {
            push(&mut verbatim, name);
        }
    }
    Cow::Owned(verbatim)
}

/// Adds `name` to `path` as its next part, also one like `C:a`, which
/// `PathBuf::push` takes for a path of its own, on another drive, and puts
/// in place of all of `path`.
pub fn push(path: &mut PathBuf, name: &OsStr) {
    if !matches!(
        Path::new(name).components().next(),
        Some(Component::Prefix(_))
    ) {
        path.push(name);
        return;
    }
    let separated = matches!(
        path.as_os_str().as_encoded_bytes().last(),
        Some(b'/' | b'\\')
    );
    let text = path.as_mut_os_string();
    if !separated {
        text.push(MAIN_SEPARATOR_STR);
    }
    text.push(name);
}

/// Whether a file can be written at `path`: it has a name one can have, or
/// there's one called so already.
pub fn can_save(path: &Path) -> bool {
    if !cfg!(windows) {
        return true;
    }
    let device =
        |part| matches!(part, Component::Prefix(p) if matches!(p.kind(), Prefix::DeviceNS(_)));
    let named = path
        .file_name()
        .is_some_and(|name| name.to_str().is_none_or(can_be));
    !path.components().next().is_some_and(device)
        && (named || exact(path).symlink_metadata().is_ok())
}
