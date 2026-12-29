//! The shortcut that opens in Koil what's selected in Explorer (see
//! docs/launch.md, Explorer's shortcut): the keys it can be, and how Koil
//! finds and ends the program that waits for it, `koil-shortcut.exe`
//! (src/bin/koil-shortcut.rs). That compiles this file too, on its own, so
//! nothing else of Koil's is used here, nor Qt.

use std::fmt;

/// Keys held (Ctrl or Alt, or both, and maybe Shift) and one pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The one pressed, as Windows numbers keys (a virtual-key code): a
    /// letter's or a digit's is its character, whatever the layout types.
    pub key: u8,
}

/// F1's virtual-key code, which the other function keys' follow.
const F1: u8 = 0x70;

impl Hotkey {
    /// As it's written (and saved): `Ctrl+Shift+K`. None if Windows, or
    /// Koil, takes no such shortcut: it needs Ctrl or Alt, as without them
    /// it would be typing, and a letter, a digit or a function key.
    pub fn parse(text: &str) -> Option<Hotkey> {
        let mut hotkey = Hotkey {
            ctrl: false,
            alt: false,
            shift: false,
            key: 0,
        };
        let mut parts: Vec<&str> = text.split('+').collect();
        hotkey.key = key_code(parts.pop()?)?;
        for part in parts {
            let held = match part.to_ascii_lowercase().as_str() {
                "ctrl" => &mut hotkey.ctrl,
                "alt" => &mut hotkey.alt,
                "shift" => &mut hotkey.shift,
                _ => return None,
            };
            if std::mem::replace(held, true) {
                return None;
            }
        }
        (hotkey.ctrl || hotkey.alt).then_some(hotkey)
    }

    /// Whether Explorer does something with it already, which it couldn't
    /// any more: its own shortcuts, and those of its tabs.
    pub fn is_explorers(&self) -> bool {
        let key = key_name(self.key.into()).unwrap_or_default();
        let taken = match (self.ctrl, self.alt, self.shift) {
            (true, false, false) => {
                "A C D E F L N P R T V W X Y Z 1 2 3 4 5 6 7 8 9 F1 F4".split(' ')
            }
            (true, false, true) => "C E N 1 2 3 4 5 6 7 8".split(' '),
            (false, true, false) => "D P F4".split(' '),
            _ => return false,
        };
        taken.into_iter().any(|name| name == key)
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if held {
                f.write_str(name)?;
            }
        }
        f.write_str(&key_name(self.key.into()).unwrap_or_default())
    }
}

/// The virtual-key code of the key named `name` (see `key_name`), in any
/// case.
fn key_code(name: &str) -> Option<u8> {
    let name = name.to_ascii_uppercase();
    (0..=u8::MAX).find(|&code| key_name(code.into()).is_some_and(|key| key == name))
}

/// How the key with the virtual-key code `code` is written, if a shortcut
/// can have it: a letter, a digit, or a function key, but F12, which
/// Windows keeps for debuggers.
pub fn key_name(code: u32) -> Option<String> {
    let code = u8::try_from(code).ok()?;
    match code {
        b'A'..=b'Z' | b'0'..=b'9' => Some(char::from(code).to_string()),
        F1..=0x87 if code != F1 + 11 => Some(format!("F{}", code - F1 + 1)),
        _ => None,
    }
}

/// The program that waits for the shortcut, as it runs: it has a window
/// nothing shows (a message-only one), which tells that it runs, and which
/// ends it when it's closed.
#[cfg(windows)]
pub mod running {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{HWND, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, HWND_MESSAGE, PostMessageW, WM_CLOSE,
    };

    /// How long it has to end, in milliseconds.
    const ENDING: u32 = 5000;

    /// Its window's class (NUL-terminated). A debug build's has its own, as
    /// Koil's socket does, so it doesn't end the one of the Koil installed.
    pub fn window_class() -> Vec<u16> {
        let name = if cfg!(debug_assertions) {
            "KoilShortcutDev"
        } else {
            "KoilShortcut"
        };
        name.encode_utf16().chain([0]).collect()
    }

    fn window() -> Option<HWND> {
        let class = window_class();
        // SAFETY: `class` ends with a NUL.
        let window =
            unsafe { FindWindowExW(HWND_MESSAGE, std::ptr::null_mut(), class.as_ptr(), null()) };
        (!window.is_null()).then_some(window)
    }

    /// Whether it runs, for this user (in this session).
    pub fn is_running() -> bool {
        window().is_some()
    }

    /// Ends it, and waits until it has, so its file can be replaced and
    /// another can have its keys. Whether one ran, and has ended: it can't
    /// end one an administrator's Koil started.
    pub fn end() -> bool {
        let mut ran = false;
        while let Some(window) = window() {
            let mut id = 0;
            // SAFETY: only the window's ID is used, which can be gone by
            // now; `id` is there to write in, and the handle, if any, is
            // this function's to close.
            let process = unsafe {
                GetWindowThreadProcessId(window, &mut id);
                let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
                PostMessageW(window, WM_CLOSE, 0, 0);
                (!process.is_null()).then(|| OwnedHandle::from_raw_handle(process))
            };
            let ended = match process {
                // SAFETY: the handle is open while `process` is.
                Some(process) => unsafe {
                    WaitForSingleObject(process.as_raw_handle(), ENDING) == WAIT_OBJECT_0
                },
                // It may have ended just now.
                None => !is_running(),
            };
            if !ended {
                return false;
            }
            ran = true;
        }
        ran
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse() {
        let hotkey = Hotkey::parse("Ctrl+Shift+K").unwrap();
        assert_eq!(
            hotkey,
            Hotkey {
                ctrl: true,
                alt: false,
                shift: true,
                key: b'K'
            }
        );
        for text in ["Ctrl+Shift+K", "Ctrl+Alt+Shift+9", "Alt+F5", "Ctrl+F24"] {
            assert_eq!(Hotkey::parse(text).unwrap().to_string(), text);
        }
        // written otherwise, as in the registry by hand
        assert_eq!(
            Hotkey::parse("shift+CTRL+k").unwrap().to_string(),
            "Ctrl+Shift+K"
        );
        // typing, and keys it can't have
        for text in [
            "",
            "K",
            "Shift+K",
            "F5",
            "Ctrl",
            "Ctrl+",
            "Ctrl+F12",
            "Ctrl+F25",
            "Ctrl+Ctrl+K",
            "Win+K",
            "Ctrl+É",
            "Ctrl+KK",
            "Ctrl +K",
        ] {
            assert_eq!(Hotkey::parse(text), None, "{text}");
        }
    }

    #[test]
    fn test_explorers() {
        for text in ["Ctrl+C", "Ctrl+Shift+N", "Alt+F4", "Ctrl+1"] {
            assert!(Hotkey::parse(text).unwrap().is_explorers(), "{text}");
        }
        for text in ["Ctrl+Shift+K", "Ctrl+Alt+C", "Alt+K", "Ctrl+Shift+F4"] {
            assert!(!Hotkey::parse(text).unwrap().is_explorers(), "{text}");
        }
    }
}
