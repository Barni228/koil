//! Koil as a library: `main.rs` runs it on desktop, and the web build's
//! crate (`web/`, a static library) in the browser.

#[cfg(windows)]
mod allocated;
mod archive;
mod args;
mod cli;
mod cloud;
mod convert;
mod document;
#[cfg(any(windows, test))]
mod explorer;
mod ffi;
mod history;
#[cfg(any(windows, test))]
mod hotkey;
mod index;
mod info;
#[cfg(target_os = "macos")]
mod install;
#[cfg(not(target_os = "emscripten"))]
mod instance;
mod koil;
mod link;
mod listing;
mod names;
mod pasted;
mod preview;
#[cfg(test)]
mod qml_words;
mod recent;
mod remote;
mod save;
#[cfg(test)]
mod saved_settings;
mod shell;
mod sizes;
mod skips;
mod spell;
mod stored;
mod syntax;
mod system;
mod temp;
#[cfg(windows)]
mod watch;
#[cfg_attr(not(target_os = "emscripten"), allow(dead_code))]
mod web;
mod work;

use cxx_qt_lib::{QByteArray, QGuiApplication, QQmlApplicationEngine, QString, QUrl};

/// JetBrains Mono NL from Nerd Fonts, so the listing's icons always show.
/// Every character is one column wide, but the icons are drawn bigger, over
/// the space after them (not the "Mono" variant, which shrinks them to one
/// column). It has no ligatures, which would draw several characters, like
/// the `=` line, as one. It's the editor's default font.
const NERD_FONT: &[u8] = include_bytes!("../fonts/JetBrainsMonoNLNerdFont-Regular.ttf");

/// The app's icon (see `scripts/make-icons.sh`). The exe has it on Windows
/// and the bundle on macOS, but not a bare binary (Linux, `cargo run`).
#[cfg(not(windows))]
const WINDOW_ICON: &[u8] = include_bytes!("../packaging/window-icon.png");

/// Koil's window, which `run` opens, and File > New Window another of.
const MAIN_QML: &str = "qrc:/qt/qml/Koil/qml/main.qml";

/// Starts Koil: reads the command line, then opens the window and runs
/// until it closes (on the web, returns once it's open).
pub fn run() {
    // Before the app, so --help doesn't show it in the Dock, and a window
    // doesn't open for a command line Koil can't read.
    let mut args = cli::parse(args::given()).unwrap_or_else(|err| {
        cli::attach_console();
        err.exit()
    });
    cli::read_stdin(&mut args);
    // Opened by the Koil running, or one started apart (see instance.rs).
    #[cfg(not(target_os = "emscripten"))]
    let place = match instance::hand_over(&args) {
        instance::Role::Done => return,
        instance::Role::Koil(place) => place,
    };
    #[cfg(not(target_os = "emscripten"))]
    args.leave_dir();
    let serve = args.serve;
    // Emscripten starts in `/`, which Koil would take for the dir it started
    // in: the open dir, as the welcome file opens, that `:e name` and
    // `:sav name` read from, in memory alone (see docs/files.md, Web files).
    #[cfg(target_os = "emscripten")]
    if let Some(home) = std::env::home_dir() {
        let _ = std::env::set_current_dir(home);
    }
    // The web's first visit opens the welcome file, as if it were on the
    // command line, which the web has none of.
    #[cfg(target_os = "emscripten")]
    if args.path.is_none()
        && let Some(welcome) = std::env::home_dir().and_then(|home| web::first_visit(&home))
    {
        args.path = Some(welcome.to_string_lossy().into_owned());
    }
    *cli::ARGS.lock().unwrap() = args;
    temp::take_leftovers();
    history::take_old_broken();

    // Qt's caches (QML's compiled code, the graphics pipeline's) in memory,
    // not in the home dir that the browser keeps (see web/pre.js).
    #[cfg(target_os = "emscripten")]
    // SAFETY: the web has one thread.
    unsafe {
        std::env::set_var("XDG_CACHE_HOME", "/tmp/cache")
    };

    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from("Koil"));
        app.as_mut().set_organization_name(&QString::from("Koil"));
        // macOS keeps the settings by it and the app's name, as
        // `io.github.barni228.Koil`: the bundle ID, so they're the app's
        // own defaults (a name that differed only in case would be the
        // same file under two names).
        app.as_mut()
            .set_organization_domain(&QString::from("barni228.github.io"));
        // About Koil shows it (`Qt.application.version`).
        app.set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
    }
    ffi::use_settings_menu_title();
    ffi::use_nerd_font(&QByteArray::from(NERD_FONT));
    ffi::use_line_delete_key();
    ffi::drop_ctrl_alt_letters();
    ffi::keep_popup_clicks();
    ffi::ask_before_session_ends();
    #[cfg(target_os = "emscripten")]
    ffi::use_web_page();
    // In a bundle, macOS draws the Dock's icon from the bundle's, as Finder
    // does; a window icon would replace it.
    #[cfg(not(windows))]
    if !in_bundle() {
        ffi::use_window_icon(&QByteArray::from(WINDOW_ICON));
    }

    // Qt Quick's default Windows style has no dark theme. Fusion follows the
    // system's light or dark mode, title bar and menus included (FluentWinUI3
    // left those light), and looks the same on the web. Setting
    // QT_QUICK_CONTROLS_STYLE from here doesn't work: Qt reads the C
    // runtime's copy of the environment, made at startup.
    #[cfg(any(windows, target_os = "emscripten"))]
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        ffi::set_controls_style(&QString::from("Fusion"));
    }

    let mut engine = QQmlApplicationEngine::new();
    // Before any window, whose preview pane shows them.
    #[cfg(not(target_os = "emscripten"))]
    if let Some(engine) = engine.as_mut() {
        ffi::use_thumbnails(engine);
    }
    // Before the window, which would take requests (koil -e) as it opens.
    #[cfg(not(target_os = "emscripten"))]
    if place.is_some()
        && let Some(engine) = engine.as_mut()
    {
        let name = QString::from(instance::name());
        ffi::listen_for_requests(engine, &name, &QString::from(MAIN_QML), serve);
    }
    // Started apart for a request, it waits for it to open a window.
    if !serve && let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(MAIN_QML));
    }

    // On the web, exec() throws to give the browser its loop back (Qt's
    // runs in it), which Rust's frames would take for a panic: return
    // instead, and keep the app and the engine, which run on.
    #[cfg(target_os = "emscripten")]
    {
        std::mem::forget(engine);
        std::mem::forget(app);
    }
    #[cfg(not(target_os = "emscripten"))]
    if let Some(app) = app.as_mut() {
        app.exec();
        // It listens no more, so another Koil can, also if this one takes
        // long to end (a share that doesn't answer).
        drop(place);
        // An app of its own, which would stay, with none to close it by
        // Koil's keys. Here, as the windows' QML may be gone by aboutToQuit.
        #[cfg(windows)]
        system::close_quicklook();
    }
}

/// Whether Koil runs from a macOS app bundle (`Koil.app/Contents/MacOS`).
#[cfg(not(windows))]
fn in_bundle() -> bool {
    std::env::current_exe().is_ok_and(|exe| {
        exe.parent()
            .is_some_and(|dir| dir.ends_with("Contents/MacOS"))
    })
}
