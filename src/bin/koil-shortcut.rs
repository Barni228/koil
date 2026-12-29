//! Waits for the shortcut that opens in Koil what's selected in Explorer
//! (Ctrl+Shift+K at first), on Windows: `koil-shortcut.exe Ctrl+Shift+K`,
//! which Koil's Settings window starts, and has Windows start as the user
//! signs in (see src/explorer.rs, and docs/launch.md, Explorer's
//! shortcut). `--quit` ends the one running, for the installer.
//!
//! It has the shortcut only while Explorer is in front, so other apps keep
//! those keys for themselves, and reads no other keys: it's told as the
//! window in front changes, and asks Windows for the shortcut then, or
//! gives it back.
//!
//! Not Koil's library, whose cxx-qt initializers are linked whole, which
//! would bring Qt, to memory too: only hotkey.rs, compiled here on its own.

// No console window; `cargo test` writes to its own.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

// Koil reads the rest.
#[allow(dead_code)]
#[path = "../hotkey.rs"]
mod hotkey;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    shortcut::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("koil-shortcut waits for Explorer's shortcut, on Windows");
    std::process::exit(2);
}

#[cfg(windows)]
mod shortcut {
    use std::cell::Cell;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, ExitCode};

    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        IDispatch, IServiceProvider,
    };
    use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
        UnregisterHotKey,
    };
    use windows::Win32::UI::Shell::{
        IFolderView2, IShellBrowser, IShellWindows, IWebBrowserApp, SID_STopLevelBrowser,
        SIGDN_FILESYSPATH, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellWindows,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DispatchMessageW,
        EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, FindWindowExW, GetClassNameW,
        GetForegroundWindow, GetMessageW, HWND_MESSAGE, MSG, PostQuitMessage, RegisterClassW,
        WINDOW_EX_STYLE, WINDOW_STYLE, WINEVENT_OUTOFCONTEXT, WM_DESTROY, WM_HOTKEY, WNDCLASSW,
    };
    use windows::core::{Interface, PCWSTR, Result, w};

    use crate::hotkey::{Hotkey, running};

    /// The shortcut's ID, of this program's one.
    const ID: i32 = 1;

    thread_local! {
        /// The shortcut, and whether this program has it now. All of it runs
        /// in one thread.
        static HOTKEY: Cell<Option<Hotkey>> = const { Cell::new(None) };
        static HELD: Cell<bool> = const { Cell::new(false) };
    }

    /// Exits with 0 once it's told to end, or for `--quit`, if one ran (the
    /// installer then starts it again); 1 if it can't wait for the
    /// shortcut, or none ran, and 2 for a command line it can't read.
    pub fn main() -> ExitCode {
        let given: Vec<String> = std::env::args().skip(1).collect();
        match &given[..] {
            [option] if option == "--quit" => ExitCode::from(u8::from(!running::end())),
            [keys] => match Hotkey::parse(keys) {
                Some(hotkey) => ExitCode::from(u8::from(wait(hotkey).is_err())),
                None => ExitCode::from(2),
            },
            _ => ExitCode::from(2),
        }
    }

    /// Opens Koil at each press of `hotkey` in Explorer, until its window
    /// is closed (see `running::end`).
    fn wait(hotkey: Hotkey) -> Result<()> {
        // One at a time: the last one started, which may have other keys.
        running::end();
        HOTKEY.set(Some(hotkey));
        // Koil's folder, not one of the user's, which couldn't be deleted
        // or ejected while this runs.
        if let Some(dir) = koil().parent() {
            let _ = std::env::set_current_dir(dir);
        }
        // SAFETY: the calls' texts and structs are there until they return,
        // and the window's and events' procedures are as Windows calls them,
        // in this thread.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let class = running::window_class();
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                lpszClassName: PCWSTR(class.as_ptr()),
                ..Default::default()
            });
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class.as_ptr()),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )?;
            // A window opened again from the taskbar can come to the front
            // with only the second.
            for event in [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND] {
                SetWinEventHook(
                    event,
                    event,
                    None,
                    Some(front_changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
            }
            follow(GetForegroundWindow());
            let mut message = MSG::default();
            // 0 as it's told to end, and -1 if it fails.
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if message.message == WM_HOTKEY {
                    pressed();
                } else {
                    DispatchMessageW(&message);
                }
            }
        }
        Ok(())
    }

    unsafe extern "system" fn window_proc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_DESTROY {
            // SAFETY: it only has this thread's GetMessageW return 0.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        // SAFETY: what Windows gave this.
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    unsafe extern "system" fn front_changed(
        _hook: HWINEVENTHOOK,
        event: u32,
        window: HWND,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        follow(if event == EVENT_SYSTEM_FOREGROUND {
            window
        } else {
            // SAFETY: it only says which one it is.
            unsafe { GetForegroundWindow() }
        });
    }

    /// Takes the shortcut if `front`, the window in front, is Explorer's, or
    /// else gives it back. If another program has it, it's asked for again
    /// the next time Explorer comes to the front.
    fn follow(front: HWND) {
        let Some(hotkey) = HOTKEY.get() else {
            return;
        };
        let explorer = Explorer::of(front).is_some();
        if explorer == HELD.get() {
            return;
        }
        if explorer {
            let mut held = MOD_NOREPEAT;
            for (on, key) in [
                (hotkey.ctrl, MOD_CONTROL),
                (hotkey.alt, MOD_ALT),
                (hotkey.shift, MOD_SHIFT),
            ] {
                held |= if on { key } else { HOT_KEY_MODIFIERS(0) };
            }
            // SAFETY: with no window, this thread gets its messages.
            let taken = unsafe { RegisterHotKey(None, ID, held, hotkey.key.into()) };
            HELD.set(taken.is_ok());
        } else {
            // SAFETY: this thread's own.
            let _ = unsafe { UnregisterHotKey(None, ID) };
            HELD.set(false);
        }
    }

    /// The shortcut was pressed: opens Koil on what's selected in the
    /// Explorer window in front.
    fn pressed() {
        // SAFETY: it only says which one it is.
        let front = unsafe { GetForegroundWindow() };
        match Explorer::of(front) {
            Some(explorer) => open(explorer.selected().ok().as_deref()),
            // Another came to the front meanwhile, or Windows didn't say.
            None => follow(front),
        }
    }

    /// Opens Koil in a new window: on the folder `path`, or for a file, on
    /// its folder, with the cursor on it, as "Open in Koil" does; or with
    /// none, where it starts, as for This PC, which has no path.
    fn open(path: Option<&Path>) {
        let mut command = Command::new(koil());
        if let Some(path) = path {
            if !path.is_dir() {
                command.arg("-r");
            }
            command.arg(path);
        }
        // What the user's variables are now: this program's are as they were
        // when they signed in, and Koil's shell commands would miss what's on
        // the PATH since.
        if let Some(variables) = environment() {
            command.env_clear().envs(variables);
        }
        // Whoever the shortcut goes to may come to the front, and lets others:
        // Koil's program, and the Koil running, which it asks.
        const ANY: u32 = u32::MAX;
        // SAFETY: it only gives the right this program has.
        let _ = unsafe { AllowSetForegroundWindow(ANY) };
        // Nowhere to say why it couldn't.
        let _ = command.spawn();
    }

    /// Koil's program, beside this one.
    fn koil() -> PathBuf {
        std::env::current_exe()
            .unwrap_or_default()
            .with_file_name("koil.exe")
    }

    /// The user's environment variables, as a program started by Explorer
    /// now would get them.
    fn environment() -> Option<Vec<(OsString, OsString)>> {
        let mut token = HANDLE::default();
        let mut block = std::ptr::null_mut();
        // SAFETY: `token` and `block` are there to write in, and each is
        // freed once, after its last use.
        unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_QUERY | TOKEN_DUPLICATE,
                &mut token,
            )
            .ok()?;
            let made = CreateEnvironmentBlock(&mut block, Some(token), false);
            let _ = CloseHandle(token);
            made.ok()?;
            let variables = variables(block.cast());
            let _ = DestroyEnvironmentBlock(block);
            Some(variables)
        }
    }

    /// The variables in `block`: `NAME=value` each, ended by a NUL, and all
    /// by an empty one. Without those cmd keeps the drives' folders in
    /// (`=C:=C:\`), whose names start with a `=`.
    ///
    /// # Safety
    ///
    /// `block` must point to such a block.
    unsafe fn variables(mut block: *const u16) -> Vec<(OsString, OsString)> {
        let mut variables = Vec::new();
        loop {
            let next = PCWSTR(block);
            // SAFETY: the caller's: there's another text after each but the
            // empty one.
            let text = unsafe { next.as_wide() };
            if text.is_empty() {
                return variables;
            }
            let equals = text.iter().position(|&c| c == u16::from(b'='));
            if let Some(at @ 1..) = equals {
                variables.push((
                    OsString::from_wide(&text[..at]),
                    OsString::from_wide(&text[at + 1..]),
                ));
            }
            // SAFETY: as above.
            block = unsafe { block.add(text.len() + 1) };
        }
    }

    /// What of Explorer's is in front.
    #[derive(Debug, Clone, Copy)]
    pub enum Explorer {
        Window(HWND),
        Desktop,
    }

    impl Explorer {
        /// What `window` is of Explorer's, if it's one of a folder, or the
        /// desktop: not its taskbar, nor another app's dialog to open files.
        pub fn of(window: HWND) -> Option<Explorer> {
            let mut class = [0; 64];
            // SAFETY: `class` is there to write in, as long as it says.
            let length = unsafe { GetClassNameW(window, &mut class) };
            let class = String::from_utf16_lossy(&class[..length.max(0) as usize]);
            match class.as_str() {
                "CabinetWClass" | "ExploreWClass" => Some(Explorer::Window(window)),
                "Progman" | "WorkerW" => Some(Explorer::Desktop),
                _ => None,
            }
        }

        /// The path of what's selected in it, the first if there are
        /// several, or of the folder it shows with nothing selected. An
        /// error if that has no path.
        pub fn selected(self) -> Result<PathBuf> {
            // SAFETY: COM was initialized in this thread, and the name is
            // freed once, after its last use.
            unsafe {
                let view = self.browser()?.QueryActiveShellView()?;
                let item = (view.cast::<IFolderView2>()?)
                    .GetSelection(true)?
                    .GetItemAt(0)?;
                let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = PathBuf::from(OsString::from_wide(name.as_wide()));
                CoTaskMemFree(Some(name.0.cast()));
                Ok(path)
            }
        }

        /// What shows its folder. A window's tabs are each one of
        /// Explorer's windows, all with the same handle: the tab in front
        /// is the first of its children of that class.
        fn browser(self) -> Result<IShellBrowser> {
            // SAFETY: COM was initialized in this thread.
            unsafe {
                let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
                let Explorer::Window(window) = self else {
                    let (none, mut handle) = (VARIANT::default(), 0);
                    let desktop = windows.FindWindowSW(
                        &none,
                        &none,
                        SWC_DESKTOP,
                        &mut handle,
                        SWFO_NEEDDISPATCH,
                    )?;
                    return browser_of(&desktop);
                };
                let tab = FindWindowExW(Some(window), None, w!("ShellTabWindowClass"), None).ok();
                let mut first = None;
                for i in 0..windows.Count()? {
                    // One that's closing gives none.
                    let Ok(shown) = windows.Item(&VARIANT::from(i)) else {
                        continue;
                    };
                    let handle = shown.cast::<IWebBrowserApp>().and_then(|app| app.HWND());
                    if handle.is_ok_and(|handle| handle.0 == window.0 as isize)
                        && let Ok(browser) = browser_of(&shown)
                    {
                        if browser.GetWindow().ok() == tab {
                            return Ok(browser);
                        }
                        first.get_or_insert(browser);
                    }
                }
                // Before Windows 11, there's one for each window.
                first.ok_or_else(windows::core::Error::empty)
            }
        }
    }

    fn browser_of(window: &IDispatch) -> Result<IShellBrowser> {
        // SAFETY: the ID is there until it returns.
        unsafe { (window.cast::<IServiceProvider>()?).QueryService(&SID_STopLevelBrowser) }
    }

    #[cfg(test)]
    mod tests {
        use std::fs;
        use std::thread;
        use std::time::{Duration, Instant};

        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

        use super::*;

        /// Waits up to 20 s for `what` to give something.
        fn until<T>(mut what: impl FnMut() -> Option<T>) -> Option<T> {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(20) {
                if let Some(found) = what() {
                    return Some(found);
                }
                thread::sleep(Duration::from_millis(50));
            }
            None
        }

        /// It runs until another has it end, and one started again ends the
        /// one before. In processes of their own: this test, run by itself
        /// with a variable that has it wait for a shortcut. (It ends one a
        /// debug Koil turned on.)
        #[test]
        fn test_runs_and_ends() {
            const CHILD: &str = "KOIL_TEST_SHORTCUT";
            if let Ok(keys) = std::env::var(CHILD) {
                wait(Hotkey::parse(&keys).unwrap()).unwrap();
                return;
            }
            running::end();
            let start = || {
                Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "shortcut::tests::test_runs_and_ends"])
                    .env(CHILD, "Ctrl+Alt+Shift+F22")
                    .spawn()
                    .unwrap()
            };
            let mut first = start();
            until(|| running::is_running().then_some(())).expect("it runs");
            let mut second = start();
            let ended = until(|| first.try_wait().unwrap()).expect("the first ends");
            assert!(ended.success(), "{ended}");
            until(|| running::is_running().then_some(())).expect("the second runs");
            assert!(running::end());
            assert!(second.wait().unwrap().success());
            assert!(!running::is_running());
            assert!(!running::end());
        }

        #[test]
        fn test_variables() {
            let block: Vec<u16> = "=C:=C:\\\0A=1\0Path=C:\\a=b;D:\\\0Empty=\0\0"
                .encode_utf16()
                .collect();
            // SAFETY: it's such a block.
            let found = unsafe { variables(block.as_ptr()) };
            let expected = [("A", "1"), ("Path", "C:\\a=b;D:\\"), ("Empty", "")];
            assert_eq!(
                found,
                expected.map(|(name, value)| (name.into(), value.into()))
            );
            // the user's own, now
            let own = environment().expect("the user's variables");
            assert!(
                own.iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case("path"))
            );
        }

        /// What's selected in an Explorer window, and with nothing selected,
        /// the folder it shows; and the desktop's folder. By hand, as it
        /// opens a window of Explorer's, and closes it:
        /// `cargo test --bin koil-shortcut -- --ignored`.
        #[test]
        #[ignore = "opens Explorer"]
        fn test_selected() {
            // SAFETY: once in this thread, which uses it.
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
            let dir = std::env::temp_dir().join(format!("koil é {}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let dir = PathBuf::from(explorers(&dir));
            let file = dir.join("a, b.txt");
            fs::write(&file, "").unwrap();
            // The windows that show `path` now.
            let showing = |path: &Path| {
                let mut window = None;
                // SAFETY: only windows there are asked for.
                while let Ok(next) =
                    unsafe { FindWindowExW(None, window, w!("CabinetWClass"), None) }
                {
                    let explorer = Explorer::of(next).expect("a window of Explorer's");
                    if explorer.selected().is_ok_and(|selected| selected == path) {
                        return Some(next);
                    }
                    window = Some(next);
                }
                None
            };
            let mut found = Vec::new();
            for (option, path) in [("/select,", &file), ("/n,", &dir)] {
                use std::os::windows::process::CommandExt;
                let _ = Command::new("explorer.exe")
                    .raw_arg(format!("{option}\"{}\"", path.display()))
                    .status();
                let window = until(|| showing(path));
                if let Some(window) = window {
                    // SAFETY: it only closes the window opened here.
                    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
                found.push((option, window.is_some()));
                until(|| showing(path).is_none().then_some(()));
            }
            let desktop = Explorer::Desktop.selected();
            let _ = fs::remove_dir_all(&dir);
            assert_eq!(found, [("/select,", true), ("/n,", true)]);
            assert!(desktop.is_ok_and(|path| path.is_absolute()));
        }

        /// `path` as Explorer has it: whole, without the `\\?\` Windows puts
        /// before it, nor short names (`RUNNER~1`).
        fn explorers(path: &Path) -> String {
            let whole = fs::canonicalize(path).unwrap();
            let whole = whole.to_string_lossy();
            whole.strip_prefix(r"\\?\").unwrap_or(&whole).to_string()
        }
    }
}
