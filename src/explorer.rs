//! Explorer's shortcut on Windows (see docs/launch.md, Explorer's
//! shortcut), as Koil's Settings window turns it on and off, and changes
//! it: the program that waits for it (src/bin/koil-shortcut.rs), started
//! now and by Windows as the user signs in, with the shortcut as its
//! command line. That's in the registry, which is all that says whether
//! it's on, so nothing else has to agree with it.

use std::path::Path;

use crate::hotkey::Hotkey;

/// What Windows runs as the user signs in: `program`, waiting for `hotkey`.
fn command_line(program: &Path, hotkey: Hotkey) -> String {
    format!("\"{}\" {hotkey}", program.display())
}

/// The shortcut `program` waits for in `command`, a `command_line`; none if
/// it runs another, as another copy of Koil's does.
fn hotkey_in(command: &str, program: &Path) -> Option<Hotkey> {
    let (path, keys) = command.strip_prefix('"')?.split_once("\" ")?;
    let same = path.to_lowercase() == program.to_string_lossy().to_lowercase();
    Hotkey::parse(keys).filter(|_| same)
}

/// Why `keys` can't be the shortcut, whatever other programs have, or the
/// shortcut they are.
fn read(keys: &str) -> Result<Hotkey, String> {
    let Some(hotkey) = Hotkey::parse(keys) else {
        return Err(
            "It needs `Ctrl` or `Alt`, with a letter, a digit or a function key (but `F12`)."
                .into(),
        );
    };
    if hotkey.is_explorers() {
        return Err(format!("Explorer uses `{hotkey}` itself."));
    }
    Ok(hotkey)
}

#[cfg(windows)]
pub use on_windows::{change, key_of, problem, shortcut};

#[cfg(windows)]
mod on_windows {
    use std::io;
    use std::path::PathBuf;
    use std::ptr::null_mut;
    use std::thread;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RegDeleteKeyValueW, RegGetValueW,
        RegSetKeyValueW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        MAPVK_VSC_TO_VK, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MapVirtualKeyW, RegisterHotKey,
        UnregisterHotKey,
    };

    use super::{command_line, hotkey_in, read};
    use crate::hotkey::{self, Hotkey, running};
    use crate::system::registry_string;
    use crate::{cli, instance};

    /// The program that waits for the shortcut, beside Koil's.
    const PROGRAM: &str = "koil-shortcut.exe";
    /// What Windows starts as the user signs in, a value each, of the user's
    /// own key.
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Which of those the user turned off in Task Manager, or Settings'
    /// Startup apps: a value of the same name, whose first byte is odd.
    const APPROVED: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    /// The value's name (the installer's too). A debug build has its own, as
    /// its socket is.
    const NAME: &str = if cfg!(debug_assertions) {
        "Koil shortcut (dev)"
    } else {
        "Koil shortcut"
    };
    /// How long the program has to start: a virus scanner may read it first.
    const STARTING: Duration = Duration::from_secs(10);

    /// The shortcut, if it's on: the program waits for it now, and will the
    /// next time the user signs in.
    pub fn shortcut() -> Option<Hotkey> {
        let hotkey = hotkey_in(&string(RUN, NAME)?, &program().ok()?)?;
        (running::is_running() && !turned_off(APPROVED, NAME)).then_some(hotkey)
    }

    /// Why `keys` can't be the shortcut, or none if they can.
    pub fn problem(keys: &str) -> Option<String> {
        match read(keys) {
            Err(why) => Some(why),
            Ok(hotkey) => taken(hotkey).then(|| format!("Another program has `{hotkey}` already.")),
        }
    }

    /// Turns the shortcut on, as `keys`, in place of the one it was, or with
    /// "" off. Or says why it can't, which leaves it as it was, but if the
    /// program doesn't start, off.
    pub fn change(keys: &str) -> Result<(), String> {
        if keys.is_empty() {
            stop()?;
            return forget().map_err(|err| format!("Can't turn it off: {err}"));
        }
        let hotkey = read(keys)?;
        // Its own keys are free while Explorer isn't in front, but it may
        // be, if this took long.
        if shortcut() != Some(hotkey)
            && let Some(why) = problem(keys)
        {
            return Err(why);
        }
        let on = || -> io::Result<()> {
            let program = program()?;
            start(&program, hotkey)?;
            set_string(RUN, NAME, &command_line(&program, hotkey))?;
            delete(APPROVED, NAME)
        };
        stop()?;
        on().map_err(|err| {
            running::end();
            let _ = forget();
            format!("Can't turn it on: {err}")
        })
    }

    /// The key at `scan_code`, as a shortcut has it, whatever the layout
    /// types with it: a Cyrillic one's Л is K, and Shift and 1 are 1.
    pub fn key_of(scan_code: u32) -> Option<String> {
        // SAFETY: it only looks it up.
        hotkey::key_name(unsafe { MapVirtualKeyW(scan_code, MAPVK_VSC_TO_VK) })
    }

    /// Whether another program has `hotkey`: Windows gives one to only one.
    /// A program that reads every key instead (as AutoHotkey does for some)
    /// can't be told.
    fn taken(hotkey: Hotkey) -> bool {
        const ID: i32 = 1;
        let mut held = 0;
        for (on, key) in [
            (hotkey.ctrl, MOD_CONTROL),
            (hotkey.alt, MOD_ALT),
            (hotkey.shift, MOD_SHIFT),
        ] {
            held |= if on { key } else { 0 };
        }
        // SAFETY: it's this thread's, which gives it back at once.
        unsafe {
            let got = RegisterHotKey(null_mut(), ID, held, hotkey.key.into()) != 0;
            if got {
                UnregisterHotKey(null_mut(), ID);
            }
            !got
        }
    }

    /// The program, beside Koil's.
    fn program() -> io::Result<PathBuf> {
        let program = std::env::current_exe()?.with_file_name(PROGRAM);
        match program.is_file() {
            true => Ok(program),
            false => Err(io::Error::other(format!("{PROGRAM} isn't beside Koil"))),
        }
    }

    /// Starts `program`, and waits until it waits for `hotkey`.
    fn start(program: &std::path::Path, hotkey: Hotkey) -> io::Result<()> {
        let mut apart = instance::spawn_apart(program, &hotkey.to_string(), &cli::away())?;
        let started = Instant::now();
        while !running::is_running() {
            if apart.try_wait()?.is_some() {
                return Err(io::Error::other(format!("{PROGRAM} stopped as it started")));
            }
            if started.elapsed() > STARTING {
                return Err(io::Error::other(format!("{PROGRAM} doesn't start")));
            }
            thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    /// Ends the program, if it runs.
    fn stop() -> Result<(), String> {
        running::end();
        match running::is_running() {
            true => Err(format!(
                "{PROGRAM} can't be stopped: end it in Task Manager, or sign out."
            )),
            false => Ok(()),
        }
    }

    /// Has Windows not start it any more.
    fn forget() -> io::Result<()> {
        delete(RUN, NAME)?;
        delete(APPROVED, NAME)
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// The string `name` in the user's key `key`, if there's one.
    fn string(key: &str, name: &str) -> Option<String> {
        registry_string(HKEY_CURRENT_USER, &wide(key), name)
    }

    fn set_string(key: &str, name: &str, value: &str) -> io::Result<()> {
        let (key, name, value) = (wide(key), wide(name), wide(value));
        // SAFETY: the texts end with a NUL, and `value` is as long as said.
        done(unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                size_of_val(&value[..]) as u32,
            )
        })
    }

    /// Deletes the value `name` of the user's key `key`, if it's there.
    fn delete(key: &str, name: &str) -> io::Result<()> {
        let (key, name) = (wide(key), wide(name));
        // SAFETY: the texts end with a NUL.
        match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            error => done(error),
        }
    }

    /// What a registry function returned.
    fn done(error: u32) -> io::Result<()> {
        match error {
            0 => Ok(()),
            error => Err(io::Error::from_raw_os_error(error as i32)),
        }
    }

    /// Whether the value `name` of the user's key `key` (see `APPROVED`)
    /// says that the user turned it off.
    fn turned_off(key: &str, name: &str) -> bool {
        let (key, name) = (wide(key), wide(name));
        // 12 bytes: more would be something else.
        let mut data = [0u8; 16];
        let mut size = data.len() as u32;
        // SAFETY: the texts end with a NUL, and `data` is as long as said.
        let error = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_BINARY,
                null_mut(),
                data.as_mut_ptr().cast(),
                &mut size,
            )
        };
        error == 0 && data[0] % 2 == 1
    }

    #[cfg(test)]
    mod tests {
        use windows_sys::Win32::System::Registry::{REG_BINARY, RegDeleteTreeW};

        use super::*;

        /// The registry's values, in a key of the test's own.
        #[test]
        fn test_values() {
            let key = format!(r"Software\Koil-test-{}", std::process::id());
            assert_eq!(string(&key, NAME), None);
            delete(&key, NAME).unwrap();
            set_string(&key, NAME, r#""C:\Kö il\a.exe" Ctrl+K"#).unwrap();
            assert_eq!(
                string(&key, NAME).as_deref(),
                Some(r#""C:\Kö il\a.exe" Ctrl+K"#)
            );
            assert!(!turned_off(&key, NAME), "a string");
            for (first, off) in [(2u8, false), (3, true), (6, false), (7, true)] {
                let data = [first, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                // SAFETY: the texts end with a NUL, and `data` is 12 long.
                let set = unsafe {
                    RegSetKeyValueW(
                        HKEY_CURRENT_USER,
                        wide(&key).as_ptr(),
                        wide(NAME).as_ptr(),
                        REG_BINARY,
                        data.as_ptr().cast(),
                        12,
                    )
                };
                assert_eq!(set, 0);
                assert_eq!(turned_off(&key, NAME), off, "{first}");
            }
            delete(&key, NAME).unwrap();
            assert!(!turned_off(&key, NAME));
            // SAFETY: the text ends with a NUL.
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&key).as_ptr()) };
        }

        /// A shortcut another program has (here another thread, which Windows
        /// takes as one) can't be Koil's.
        #[test]
        fn test_taken() {
            let keys = "Ctrl+Alt+Shift+F23";
            assert_eq!(problem(keys), None);
            // SAFETY: this thread's, which gives it back.
            unsafe {
                let held = MOD_CONTROL | MOD_ALT | MOD_SHIFT;
                assert_ne!(RegisterHotKey(null_mut(), 7, held, 0x70 + 22), 0);
            }
            let other = thread::spawn(move || problem(keys)).join().unwrap();
            // SAFETY: as above.
            unsafe { UnregisterHotKey(null_mut(), 7) };
            assert_eq!(
                other.as_deref(),
                Some("Another program has `Ctrl+Alt+Shift+F23` already.")
            );
            assert_eq!(problem(keys), None);
        }

        #[test]
        fn test_key_of() {
            // F5 and F12, where every layout has them
            assert_eq!(key_of(0x3f).as_deref(), Some("F5"));
            assert_eq!(key_of(0x58), None);
            assert_eq!(key_of(0), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_line() {
        let program = Path::new(r"C:\Program Files\Koil\koil-shortcut.exe");
        let hotkey = Hotkey::parse("Ctrl+Shift+K").unwrap();
        let command = command_line(program, hotkey);
        assert_eq!(
            command,
            r#""C:\Program Files\Koil\koil-shortcut.exe" Ctrl+Shift+K"#
        );
        assert_eq!(hotkey_in(&command, program), Some(hotkey));
        // as Windows takes paths, in any case
        assert_eq!(hotkey_in(&command.to_lowercase(), program), Some(hotkey));
        // another copy's, and what isn't one
        for other in [
            r#""D:\Koil\koil-shortcut.exe" Ctrl+Shift+K"#,
            r#""C:\Program Files\Koil\koil-shortcut.exe" "#,
            r#""C:\Program Files\Koil\koil-shortcut.exe""#,
            r"C:\Koil\koil-shortcut.exe Ctrl+Shift+K",
            "",
        ] {
            assert_eq!(hotkey_in(other, program), None, "{other}");
        }
    }

    #[test]
    fn test_read() {
        assert!(read("Ctrl+Shift+K").is_ok());
        assert_eq!(
            read("ctrl+c").unwrap_err(),
            "Explorer uses `Ctrl+C` itself."
        );
        assert!(read("Shift+K").unwrap_err().starts_with("It needs `Ctrl`"));
    }
}
