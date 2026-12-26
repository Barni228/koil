use super::*;

fn app(name: &str, path: &str, default: bool) -> App {
    App {
        name: name.to_string(),
        path: path.to_string(),
        default,
        place: String::new(),
    }
}

fn names(apps: &[App]) -> Vec<&str> {
    apps.iter().map(|app| app.name.as_str()).collect()
}

/// The default first, then by name, case left out, each once.
#[test]
fn apps_sorted() {
    let apps = sorted_apps(vec![
        app("Xcode", "/Applications/Xcode.app", false),
        app("TextEdit", "/System/Applications/TextEdit.app", true),
        app("code", "/Applications/code.app", false),
        app("BBEdit", "/Applications/BBEdit.app", false),
        app("TextEdit", "/System/Applications/TextEdit.app", false),
    ]);
    assert_eq!(names(&apps), ["TextEdit", "BBEdit", "code", "Xcode"]);
    assert!(apps[0].default);
    assert!(apps.iter().skip(1).all(|app| !app.default));
    assert!(apps.iter().all(|app| app.place.is_empty()));
    // A path listed again keeps that it's the default.
    let apps = sorted_apps(vec![
        app("Zed", "/Applications/Zed.app", false),
        app("Zed", "/Applications/Zed.app", true),
        app("Atom", "/Applications/Atom.app", false),
    ]);
    assert_eq!(names(&apps), ["Zed", "Atom"]);
    assert!(apps[0].default);
}

/// Two apps of one name (two versions of one, or two that show one name)
/// show where each is.
#[test]
fn apps_of_one_name() {
    let apps = sorted_apps(vec![
        app("Xcode", "/Volumes/Old/Xcode.app", false),
        app("Pages", "/Applications/Pages Creator Studio.app", false),
        app("Xcode", "/Applications/Xcode.app", false),
        app("Pages", "/Applications/Pages.app", false),
        app("Preview", "/System/Applications/Preview.app", true),
    ]);
    assert_eq!(
        names(&apps),
        ["Preview", "Pages", "Pages", "Xcode", "Xcode"]
    );
    let places: Vec<&str> = apps.iter().map(|app| app.place.as_str()).collect();
    assert_eq!(
        places,
        [
            "",
            "/Applications/Pages Creator Studio.app",
            "/Applications/Pages.app",
            "/Applications/Xcode.app",
            "/Volumes/Old/Xcode.app"
        ]
    );
}

/// A name, then the start of one, then a part of one, case left out.
#[test]
fn apps_named() {
    let apps = sorted_apps(vec![
        app("TextEdit", "/System/Applications/TextEdit.app", true),
        app(
            "Visual Studio Code",
            "/Applications/Visual Studio Code.app",
            false,
        ),
        app("Text", "/Applications/Text.app", false),
        app("Xcode", "/Applications/Xcode.app", false),
    ]);
    assert_eq!(names(&named(&apps, "text")), ["Text"]);
    assert_eq!(names(&named(&apps, "TEXTE")), ["TextEdit"]);
    assert_eq!(names(&named(&apps, "te")), ["TextEdit", "Text"]);
    assert_eq!(
        names(&named(&apps, "code")),
        ["Visual Studio Code", "Xcode"]
    );
    assert_eq!(names(&named(&apps, "studio")), ["Visual Studio Code"]);
    assert_eq!(names(&named(&apps, "/applications/xcode.app")), ["Xcode"]);
}

/// A name no app listed has is an app the system looks for, as typed.
#[test]
fn apps_not_listed() {
    let apps = sorted_apps(vec![app(
        "TextEdit",
        "/System/Applications/TextEdit.app",
        true,
    )]);
    assert_eq!(named(&apps, "Preview"), [app("Preview", "Preview", false)]);
    assert_eq!(
        named(&apps, "/Applications/Foo.app"),
        [app("/Applications/Foo.app", "/Applications/Foo.app", false)]
    );
    assert_eq!(named(&[], "Preview"), [app("Preview", "Preview", false)]);
}

/// Space P on Windows: PowerToys' Peek for the user, then for all, then
/// where its installer put it, then from Scoop, then QuickLook likewise,
/// the first installed; or QuickLook, then Peek.
#[test]
fn previewer_found() {
    let local = tempfile::tempdir().unwrap();
    let programs = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let scoop = tempfile::tempdir().unwrap();
    let places = Places {
        local: Some(local.path().into()),
        programs: Some(programs.path().into()),
        powertoys: vec![elsewhere.path().join("PowerToys")],
        scoop: Some(scoop.path().into()),
    };
    let new = |_: &Path| Some((0, 99));
    let install_one =
        "\u{e}Space P\u{f} shows files with PowerToys' Peek or QuickLook: install one";
    assert_eq!(previewer(&places, true, new), Err(install_one.into()));
    assert_eq!(
        previewer(&Places::default(), true, new),
        Err(install_one.into())
    );
    let install = |dir: &Path, path: &str| {
        let program = dir.join(path);
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "").unwrap();
        program
    };
    // Scoop's QuickLook, then its Peek
    let quick_look = install(scoop.path(), "apps/quicklook/current/QuickLook.exe");
    assert_eq!(previewer(&places, true, new), Ok(quick_look));
    let scoops_peek = install(
        scoop.path(),
        "apps/powertoys/current/WinUI3Apps/PowerToys.Peek.UI.exe",
    );
    assert_eq!(previewer(&places, true, new), Ok(scoops_peek));
    // where the installer was told to put it
    let installed = install(
        elsewhere.path(),
        "PowerToys/WinUI3Apps/PowerToys.Peek.UI.exe",
    );
    assert_eq!(previewer(&places, true, new), Ok(installed));
    let peek = install(
        programs.path(),
        "PowerToys/WinUI3Apps/PowerToys.Peek.UI.exe",
    );
    assert_eq!(previewer(&places, true, new), Ok(peek.clone()));
    // One that can't be read is tried.
    assert_eq!(previewer(&places, true, |_| None), Ok(peek.clone()));
    // A Peek before 0.96 doesn't show a path it's given.
    let old = |program: &Path| match program.ends_with("PowerToys.Peek.UI.exe") {
        true => Some((0, 93)),
        false => Some((4, 6)),
    };
    let update = "\u{e}Space P\u{f} needs PowerToys 0.96 or later, whose Peek shows a file it's \
                  given (this is 0.93): update it, or install QuickLook";
    // only for all, where there's only Peek
    let peeks_only = Places {
        programs: Some(programs.path().into()),
        ..Places::default()
    };
    assert_eq!(previewer(&peeks_only, true, old), Err(update.into()));
    assert_eq!(previewer(&places, true, |_| Some((1, 0))), Ok(peek));
    let quick_look = install(programs.path(), "QuickLook/QuickLook.exe");
    assert_eq!(previewer(&places, true, old), Ok(quick_look));
    let users_peek = install(local.path(), "PowerToys/WinUI3Apps/PowerToys.Peek.UI.exe");
    assert_eq!(previewer(&places, true, new), Ok(users_peek));
    // QuickLook first: the user's before Peek, wherever Peek is, and Peek
    // where there's no QuickLook.
    let quick_look = programs.path().join("QuickLook/QuickLook.exe");
    assert_eq!(previewer(&places, false, new), Ok(quick_look.clone()));
    std::fs::remove_file(quick_look).unwrap();
    let scoops = scoop.path().join("apps/quicklook/current/QuickLook.exe");
    assert_eq!(previewer(&places, false, new), Ok(scoops));
    assert_eq!(
        previewer(&peeks_only, false, new),
        previewer(&peeks_only, true, new)
    );
    // Only where it's looked for.
    assert_eq!(
        previewer(&peeks_only, true, new).unwrap().parent(),
        Some(programs.path().join("PowerToys/WinUI3Apps").as_path())
    );
}

/// The previewer setting says which goes first, and on its default,
/// QuickLook does if it's running, else Peek if it's on.
#[test]
fn peek_first_chosen() {
    for (runs, on) in [(true, true), (true, false), (false, true), (false, false)] {
        let first = |chosen| peek_first(chosen, || runs, || on);
        assert!(first("peek"));
        assert!(!first("quicklook"));
        assert_eq!(first("auto"), !runs && on);
        // edited by hand
        assert_eq!(first(""), !runs && on);
    }
}

/// Peek is on unless PowerToys' settings say it's off, as they're written.
#[test]
fn peek_enabled_read() {
    let settings = |peek: &str| {
        format!(
            r#"{{"startup":true,"enabled":{{"Awake":false,{peek}"ZoomIt":false}},"theme":"system"}}"#
        )
    };
    assert!(peek_enabled(&settings(r#""Peek":true,"#)));
    assert!(!peek_enabled(&settings(r#""Peek":false,"#)));
    assert!(peek_enabled(&settings("")));
    assert!(peek_enabled("{}"));
    assert!(peek_enabled("[]"));
    assert!(peek_enabled("{ cut off"));
}

/// A mutex is there while a program has it, as PowerToys' is while it runs.
#[cfg(windows)]
#[test]
fn mutex_found() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::CreateMutexW;
    let name = format!(r"Local\Koil_Test_{}", std::process::id());
    assert!(!mutex_held(&name));
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: `wide` ends with a NUL; the mutex is closed below.
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
    assert!(!mutex.is_null());
    assert!(mutex_held(&name));
    // SAFETY: created above.
    unsafe { CloseHandle(mutex) };
    assert!(!mutex_held(&name));
}

/// Another user's per-user install isn't this one's, though the machine's
/// list of installed programs has it.
#[test]
fn own_install_found() {
    let me = r"C:\Users\me";
    assert!(own_install(r"C:\Program Files\PowerToys\", me));
    assert!(own_install(r"D:\Tools\PowerToys", me));
    assert!(own_install(r"C:\Users\me\AppData\Local\PowerToys\", me));
    assert!(own_install(r"c:\users\ME\AppData\Local\PowerToys", me));
    assert!(!own_install(r"C:\Users\other\AppData\Local\PowerToys\", me));
    assert!(!own_install(r"C:\Users\meow\AppData\Local\PowerToys", me));
    assert!(own_install(r"C:\Users\other\PowerToys", ""));
}

/// Scoop's dir: `%SCOOP%`, else `scoop` in the profile, if it's there.
#[test]
fn scoop_found() {
    let temp = tempfile::tempdir().unwrap();
    let elsewhere = temp.path().join("tools");
    assert_eq!(
        scoop_dir(Some(elsewhere.clone()), Some(temp.path().into())),
        None
    );
    std::fs::create_dir(&elsewhere).unwrap();
    assert_eq!(scoop_dir(Some(elsewhere.clone()), None), Some(elsewhere));
    assert_eq!(scoop_dir(None, Some(temp.path().into())), None);
    std::fs::create_dir(temp.path().join("scoop")).unwrap();
    assert_eq!(
        scoop_dir(None, Some(temp.path().into())),
        Some(temp.path().join("scoop"))
    );
    assert_eq!(scoop_dir(None, None), None);
}

/// PowerToys as the list of installed programs has it, the machine's install
/// here (CI's has none).
#[cfg(windows)]
#[test]
fn powertoys_listed() {
    let locations = powertoys_locations();
    let profile = std::env::var("USERPROFILE").unwrap();
    assert!(
        locations
            .iter()
            .all(|dir| own_install(&dir.to_string_lossy(), &profile))
    );
    let programs = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap();
    if programs
        .join("PowerToys")
        .join("WinUI3Apps")
        .join(PEEK)
        .is_file()
    {
        let machine = |dir: &PathBuf| dir.starts_with(programs.join("PowerToys"));
        assert!(locations.iter().any(machine), "{locations:?}");
    }
}

/// What QuickLook is sent on its pipe, as its own source reads it.
#[test]
fn quicklook_told() {
    assert_eq!(
        quicklook_message(Some(r"C:\a b\naïve.txt")),
        "QuickLook.App.PipeMessages.Invoke|C:\\a b\\naïve.txt\n"
    );
    // The `|` is needed, or it's no message.
    assert_eq!(
        quicklook_message(None),
        "QuickLook.App.PipeMessages.Close|\n"
    );
}

/// QuickLook counts as open while its window shows, and before it does for
/// a while, or as long as it's starting, until Koil or its own keys close it.
#[test]
fn quicklook_open() {
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    let mut app = QuickLookApp::new();
    // Its window may show another app's file.
    assert!(!app.is_open(|_| panic!("asked about a window"), start));
    app.show("a", start);
    app.process = 7;
    assert!(app.is_open(|_| false, after(1)));
    assert!(app.is_open(|process| process == 7, after(2)));
    // Closed by its own button, though just asked to show another.
    app.show("b", after(3));
    assert!(!app.is_open(|_| false, after(3)));
    assert_eq!(app.path, None);
    // A file it doesn't show.
    app.show("c", after(10));
    assert!(app.is_open(|_| false, after(14)));
    assert!(!app.is_open(|_| false, after(15)));
    assert!(!app.is_open(|_| true, after(15)));
    // Starting, it has no window yet.
    app.show("d", after(20));
    app.starting = true;
    assert!(app.is_open(|_| false, after(39)));
    app.path = None;
    assert!(!app.is_open(|_| true, after(39)));
}

/// QuickLook's pipe is the user's, by their SID, as whoami says it.
#[cfg(windows)]
#[test]
fn quicklook_pipe_named() {
    let sid = user_sid().unwrap();
    let whoami = Command::new("whoami")
        .args(["/user", "/fo", "csv", "/nh"])
        .output()
        .unwrap();
    let whoami = String::from_utf8_lossy(&whoami.stdout);
    assert!(
        sid.starts_with("S-1-5-") && whoami.trim_end().ends_with(&format!("\"{sid}\"")),
        "{sid} {whoami}"
    );
    assert_eq!(
        quicklook_pipe(),
        Some(format!(r"\\.\pipe\QuickLook.App.Pipe.{sid}"))
    );
    // A package is looked up by its family name, as QuickLook's.
    assert!(!package_installed("Koil.MadeUp_0123456789abc"));
}

/// Explorer is given a path as it reads one: not verbatim (`\\?\`), as
/// koil-core has one of over 260 characters, unless Windows would read
/// it as another without that.
#[cfg(windows)]
#[test]
fn path_for_explorer() {
    let shown = |path: &str| for_explorer(Path::new(path));
    let deep = format!(r"C:\{}", [r"d".repeat(60).as_str(); 5].join(r"\"));
    assert_eq!(
        shown(&format!(r"\\?\{deep}\a.txt")),
        format!(r"{deep}\a.txt")
    );
    assert_eq!(shown(r"\\?\UNC\nas\my films\a"), r"\\nas\my films\a");
    assert_eq!(shown("C:/my dir/a,b.txt"), r"C:\my dir\a,b.txt");
    assert_eq!(shown(r"C:\"), r"C:\");
    assert!(explorer_reads(Path::new("C:/my dir/a,b.txt")));
    assert!(!explorer_reads(Path::new(&format!(r"\\?\{deep}\a.txt"))));
    for odd in [
        r"\\?\C:\dir\x.",
        r"\\?\C:\dir\aux",
        r"\\?\UNC\nas\films\x \a",
    ] {
        assert_eq!(shown(odd), odd);
    }
}

/// What's written in a pipe without a buffer, as QuickLook's, whose
/// program reads it, and one whose program doesn't, as if it hangs: that
/// isn't waited for, neither once it's open nor while it's busy.
#[cfg(windows)]
#[test]
fn told_through_a_pipe() {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
    use windows_sys::Win32::System::Pipes::CreateNamedPipeW;

    let pipe = |name: &str| {
        let name = format!(r"\\.\pipe\koil-test-{name}-{}", std::process::id());
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: `wide` ends with a 0; the handle is closed as it's dropped.
        let end = unsafe {
            let access = PIPE_ACCESS_INBOUND;
            let end = CreateNamedPipeW(wide.as_ptr(), access, 0, 1, 0, 0, 0, std::ptr::null());
            assert_ne!(end, INVALID_HANDLE_VALUE);
            OwnedHandle::from_raw_handle(end)
        };
        (name, std::fs::File::from(end))
    };

    let (name, mut end) = pipe("reads");
    let reads = thread::spawn(move || {
        let mut text = [0; 64];
        // Nobody's there to read from at first.
        loop {
            match std::io::Read::read(&mut end, &mut text) {
                Ok(length) if length > 0 => return String::from_utf8_lossy(&text[..length]).into(),
                _ => thread::sleep(Duration::from_millis(5)),
            }
        }
    });
    let told = tell(&name, "Invoke|C:\\naïve.txt\n", Duration::from_secs(20));
    assert_eq!(told.unwrap(), std::process::id());
    let read: String = reads.join().unwrap();
    assert_eq!(read, "Invoke|C:\\naïve.txt\n");

    let (name, _end) = pipe("hangs");
    for busy in [false, true] {
        let start = Instant::now();
        let told = tell(&name, "Invoke|x\n", Duration::from_millis(300));
        let why = told.unwrap_err();
        assert_eq!(why.kind(), io::ErrorKind::TimedOut, "busy {busy}: {why}");
        assert!(start.elapsed() < Duration::from_secs(10), "busy {busy}");
    }
    let told = tell(r"\\.\pipe\koil-test-none", "x", Duration::from_secs(20));
    assert_eq!(told.unwrap_err().kind(), io::ErrorKind::NotFound);
}

/// A file's version as its version resource has it: Qt's DLL's is Qt's
/// (6.x), and a file without one has none. Not one of Windows' own files,
/// which a program not made for Windows 10 is told are 6.2.
#[cfg(windows)]
#[test]
fn file_version_read() {
    let file = tempfile::NamedTempFile::new().unwrap();
    assert_eq!(file_version(file.path()), None);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let qt = std::env::split_paths(&path)
        .map(|dir| dir.join("Qt6Core.dll"))
        .find(|dll| dll.is_file())
        .expect("Qt's DLLs are on the PATH, as the tests need them");
    let version = file_version(&qt);
    assert!(version.is_some_and(|(major, _)| major == 6), "{version:?}");
}

/// What spell.rs is given for the user's regular expressions.
#[test]
fn test_pattern_matches() {
    let line: Vec<u16> = "a👻 KOIL-12, AB-3".encode_utf16().collect();
    // In UTF-16, without the groups, nor a match of nothing.
    assert_eq!(
        vec![4..11, 13..17],
        pattern_matches(r"([A-Z]+)-(\d+)", &line)
    );
    assert!(pattern_matches("x*", &line).is_empty());
    assert!(pattern_matches("(", &line).is_empty());
    // Half a surrogate pair doesn't move what's after it.
    assert_eq!(vec![1..2], pattern_matches("b", &[0xd83d, 0x62]).to_vec());
}

#[test]
fn test_why_no_pattern() {
    assert_eq!(None, why_no_pattern(r"[A-Z]+-\d+"));
    assert_eq!(None, why_no_pattern("word"));
    let why = why_no_pattern("(").unwrap();
    assert!(why.starts_with("isn't a regular expression: "), "{why}");
    // What would turn all the checking off.
    for all in [".*", r"\w+", "[a-zA-Z]"] {
        let why = why_no_pattern(all).unwrap();
        assert!(why.starts_with("matches every word"), "{why}");
    }
}
