use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    // Every .qml and .js file in qml/ is part of the QML module.
    let mut qml_files: Vec<String> = std::fs::read_dir("qml")
        .expect("qml/ should exist")
        .map(|entry| entry.expect("qml/ should be readable").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext == "qml" || ext == "js")
        })
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect();
    qml_files.sort();
    // Rebuild when a file is added or removed, not only when one changes.
    println!("cargo::rerun-if-changed=qml");
    forget_types();

    let builder = CxxQtBuilder::new_qml_module(QmlModule::new("Koil").qml_files(qml_files));
    // MSVC reads a source file in the system's code page unless told it's
    // UTF-8, which garbled qmlcachegen's string literals (the drop label's
    // “%1”).
    // SAFETY: only adds a flag, which cxx-qt-build sets nothing against.
    let builder = unsafe {
        builder.cc_builder(|cc| {
            if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
                cc.flag("/utf-8");
            }
        })
    };
    let builder = builder
        .qt_module("Gui")
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .files([
            "src/document.rs",
            "src/ffi.rs",
            "src/koil.rs",
            "src/system.rs",
        ])
        .cpp_file("cpp/native.cpp")
        // Where the headers are. Unless it's told, cxx-qt-build has cargo
        // watch the whole repo for them, `target/` too, which each build
        // writes in, so every build compiled Koil again.
        .crate_include_root(Some("cpp".into()));
    // The command line's requests, on a local socket (see instance.rs),
    // which the web has none of. Qt Qml links it anyway, so the bundles
    // have it already.
    let builder = if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("emscripten") {
        builder
    } else {
        builder.qt_module("Network")
    };
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        // The "Open in Koil" service, the apps of Open With, mounting a
        // share, the preview pane's thumbnails, what it says of a sound or
        // an app, and Quick Look's panel on macOS (Objective-C++, for
        // AppKit, NetFS, AVFoundation and AudioToolbox, and Quick Look's,
        // which Quartz has the panel of).
        Ok("macos") => {
            builder.cpp_file("cpp/finder_mac.mm").build();
            for framework in [
                "AppKit",
                "AudioToolbox",
                "AVFoundation",
                "CoreMedia",
                "NetFS",
                "QuickLookThumbnailing",
                "Quartz",
                "UniformTypeIdentifiers",
            ] {
                println!("cargo::rustc-link-lib=framework={framework}");
            }
        }
        // The apps of Explorer's Open With and the preview pane's
        // thumbnails, through the shell's COM interfaces (uuid has their
        // IDs, as BHID_DataObject), its details (propsys), GDI for the
        // thumbnail's bitmap, and the registry for an app's `Applications`
        // key.
        Ok("windows") => {
            builder.cpp_file("cpp/apps_win.cpp").build();
            for lib in [
                "shell32", "shlwapi", "ole32", "uuid", "propsys", "gdi32", "user32", "advapi32",
            ] {
                println!("cargo::rustc-link-lib={lib}");
            }
        }
        // What only the browser's JavaScript can do. The web build's crate
        // (`web/`) gets Koil's C++ and QML module from what `export` hands
        // on (by the links key, in Cargo.toml).
        Ok("emscripten") => builder.cpp_file("cpp/web.cpp").build().export(),
        _ => {
            builder.build();
        }
    }

    // The exe's icon on Windows (nothing elsewhere), Koil's and the `koil`
    // command's (`rustc-link-arg-bins` links it into both).
    println!("cargo::rerun-if-changed=packaging/windows/koil.ico");
    println!("cargo::rerun-if-changed=packaging/windows/koil.rc");
    embed_resource::compile("packaging/windows/koil.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("koil.rc should compile");
}

/// Takes away what the last build in the same dir said of Koil's types
/// (`System`, `Document` and `Koil`: their `plugin.qmltypes`). cxx-qt-build
/// (0.10) compiles the QML before it writes that, so a build that changed
/// them compiled it by the old ones, whose methods it calls by number: once
/// one was added, Koil called another, and crashed as it started, until the
/// next build. Without it, as in a new dir, those calls are left to Qt to
/// find by name as Koil runs.
fn forget_types() {
    let out = std::env::var("OUT_DIR").expect("cargo should set OUT_DIR");
    let types = format!("{out}/qt-build-utils/qml_modules/Koil/plugin.qmltypes");
    if let Err(err) = std::fs::remove_file(&types) {
        // None, in a new dir.
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound, "{types}: {err}");
    }
}
