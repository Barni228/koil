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
/// the first installed.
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
    let install_one = "Space P shows files with PowerToys' Peek or QuickLook: install one";
    assert_eq!(previewer(&places, new), Err(install_one.into()));
    assert_eq!(previewer(&Places::default(), new), Err(install_one.into()));
    let install = |dir: &Path, path: &str| {
        let program = dir.join(path);
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "").unwrap();
        program
    };
    // Scoop's QuickLook, then its Peek
    let quick_look = install(scoop.path(), "apps/quicklook/current/QuickLook.exe");
    assert_eq!(previewer(&places, new), Ok(quick_look));
    let scoops_peek = install(
        scoop.path(),
        "apps/powertoys/current/WinUI3Apps/PowerToys.Peek.UI.exe",
    );
    assert_eq!(previewer(&places, new), Ok(scoops_peek));
    // where the installer was told to put it
    let installed = install(
        elsewhere.path(),
        "PowerToys/WinUI3Apps/PowerToys.Peek.UI.exe",
    );
    assert_eq!(previewer(&places, new), Ok(installed));
    let peek = install(
        programs.path(),
        "PowerToys/WinUI3Apps/PowerToys.Peek.UI.exe",
    );
    assert_eq!(previewer(&places, new), Ok(peek.clone()));
    // One that can't be read is tried.
    assert_eq!(previewer(&places, |_| None), Ok(peek.clone()));
    // A Peek before 0.96 doesn't show a path it's given.
    let old = |program: &Path| match program.ends_with("PowerToys.Peek.UI.exe") {
        true => Some((0, 93)),
        false => Some((4, 6)),
    };
    let update = "Space P needs PowerToys 0.96 or later, whose Peek shows a file it's \
                  given (this is 0.93): update it, or install QuickLook";
    // only for all, where there's only Peek
    let peeks_only = Places {
        programs: Some(programs.path().into()),
        ..Places::default()
    };
    assert_eq!(previewer(&peeks_only, old), Err(update.into()));
    assert_eq!(previewer(&places, |_| Some((1, 0))), Ok(peek));
    let quick_look = install(programs.path(), "QuickLook/QuickLook.exe");
    assert_eq!(previewer(&places, old), Ok(quick_look));
    let users_peek = install(local.path(), "PowerToys/WinUI3Apps/PowerToys.Peek.UI.exe");
    assert_eq!(previewer(&places, new), Ok(users_peek));
    // Only where it's looked for.
    assert_eq!(
        previewer(&peeks_only, new).unwrap().parent(),
        Some(programs.path().join("PowerToys/WinUI3Apps").as_path())
    );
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

/// What QuickLook is sent on its pipe, as its own QuickLook.exe sends it.
#[test]
fn quicklook_told() {
    assert_eq!(
        quicklook_message(r"C:\a b\naïve.txt"),
        "QuickLook.App.PipeMessages.Toggle|C:\\a b\\naïve.txt\n"
    );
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
