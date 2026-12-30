# Platforms and packaging

- **App icon**: macOS draws icons as they are, so `icon.png` is on
  Apple's grid: 1024 pixels, with the rounded square in the middle 824.
  It's Apple's shape too, with continuous corners (UIBezierPath's, radius
  185.4, as in Apple's templates): macOS 26 puts an icon that isn't in a
  gray one (in Finder, Launchpad, the Dock). A new picture must be put on
  the grid first, as `make-icons.sh` only scales it, and crops it for
  Windows, whose icons nearly fill their square (90%). Qt gives windows
  the exe's `IDI_ICON1` on Windows; elsewhere `lib.rs` sets
  `window-icon.png` (the macOS one) as the window icon, for Linux and
  `cargo run` on macOS (its Dock icon), but not in the bundle
  (`in_bundle`), as on macOS it's the Dock's icon too, which then
  wouldn't be the one macOS draws from the bundle's, as Finder does.
- **cxx-qt**: bridges containing a `#[qobject]` declare `QObject` implicitly
  (declaring it again fails); plain bridges like `ffi.rs` must declare it
  themselves. `#[auto_cxx_name]` turns snake_case into camelCase for QML.
  qmlcachegen rejects `native` as a QML property name (hence `System`).
  cxx-qt-build (0.10) runs qmlcachegen before it writes Koil's types
  (`plugin.qmltypes`), so a build in the same dir compiled the QML by the
  last build's: the compiled code calls a method by its number, so after
  one was added to `Document`, the first build called another method as it
  started, and crashed in `QMetaObject::method` (the next build worked,
  and so did `QML_DISK_CACHE=qmlc`, which leaves the compiled code out).
  `build.rs` takes the old types away first (`forget_types`), so every
  build is as one in a new dir, as CI's: qmlcachegen then leaves those
  calls (some 40 functions of main.qml's 237) to Qt, which finds them by
  name. It also has cargo watch the crate's whole folder for headers
  unless it's told where they are (`crate_include_root`, `cpp` here):
  that's `target/` too, which each build writes in, so every `cargo
  build`, `run` and `test` compiled Koil again (52 s), with nothing
  changed. So what else the build reads has a `rerun-if-changed` of its
  own (the icon's `koil.rc`).
- **macOS**: `MACOSX_DEPLOYMENT_TARGET` is set to 13.0 in `bundle-macos.sh`.
  Without it, cc and rustc target the build machine's macOS version.
  `macdeployqt` breaks signatures, so the bundle is re-signed ad hoc. The
  Homebrew-only `macdeployqt` errors about QtSvg are harmless. It copies
  more than Koil loads, which `bundle-macos.sh` deletes (the `.dmg` went
  from 64 MB to 48 MB): every Controls style (macOS's falls back to Fusion,
  then Basic; the others are never loaded), QML modules no import of
  Koil's reaches (Particles, VectorImage, LocalStorage and the QtSql it
  links, …), and the plugins for images, TLS, network information, the
  widgets' style and databases (whose client libraries it can't find in
  CI: its "ERROR: no file at" lines, which it still prints). CI's Qt
  (aqt's) is universal, but Koil is built for the Mac's own arch alone
  (CI's: Apple Silicon), so the other half of every library never ran:
  `bundle-macos.sh` keeps Koil's with `lipo -thin` (the `.app` went from
  119 MB to 66, the `.dmg` from 49 MB to 27), before it signs. Homebrew's
  Qt is one arch already, so locally that changes nothing.
  `package-windows.ps1` does the same with windeployqt's options
  (`--skip-plugin-types`, no translations, no shader compilers: Windows
  has D3D's, and DXC is D3D12's) and deletes, which also take the Windows
  style and NativeStyle, as Fusion is set there, and `Qt.labs.platform`
  with QtWidgets (6 MB), which only it imports there, as only macOS loads
  MacMenuBar (see Menus). That was checked without
  running it: Windows' Qt (`aqt install-qt windows desktop 6.10.3
  win64_msvc2022_64`, which unpacks on macOS too), its `qmldir`s for
  imports of what's deleted, and `objdump -p` for the DLLs Koil's imports,
  `qwindows.dll` and the QML plugins kept import. To check the list, build the bundle with
  CI's Qt (`aqt install-qt mac desktop 6.11.3 clang_64`, its `bin` first
  on `PATH`) and a temporary `Timer` that opens the windows and dialogs,
  run `Contents/MacOS/Koil` with `DYLD_PRINT_LIBRARIES=1`, and compare
  what's loaded from the bundle with and without the deletes. A new
  import (`QtQuick.Particles`), a picture (an `Image`) or a network
  request needs what's deleted for it put back; but not the preview
  pane's pictures, which the system makes (see Preview).
- **Windows**: `lib.rs` sets the Fusion style (`QQuickStyle::setStyle`, unless
  `QT_QUICK_CONTROLS_STYLE` is set; setting that variable from Rust doesn't
  reach Qt, which reads the C runtime's startup copy), because the default
  "Windows" style has no dark theme (FluentWinUI3 left the title bar and menus
  light; Fusion doesn't). Fusion frames a TextArea like a text field, so
  Editor.qml replaces its background with a plain one. `build.rs` compiles
  the C++ with `/utf-8`: MSVC otherwise reads it in the system's code page,
  and qmlcachegen writes QML's strings into it as they are (the drop
  label's “%1” came out garbled). The MSVC CRT DLLs are
  copied app-locally, so no VC++ Redistributable is needed.
  `package-windows.ps1` loads the VS dev shell itself; `ilammy/msvc-dev-cmd`
  was removed because it's stuck on Node 20.
  Settings and the shortcuts' window say that they have a window menu
  (`theme.dialogFlags`): a `Qt.Dialog` whose flags don't gets Windows' own
  icon in its title bar, not Koil's.
  While a `Popup.Window` is open (a `DropList`), Qt has the window it's in
  grab the mouse, so Windows sends that window the clicks, and Qt hands
  each to the popup first, then to the window if the popup didn't take
  it. Qt 6.10's popup windows never take a press (QTBUG-141362, fixed in
  6.11), so an item under a row took it from the row: a click on a shell
  in Settings opened the `:h shortcuts` link under the list. So
  `lib.rs` installs native.cpp's `PopupClickFilter` (`keepPopupClicks`),
  which drops a press a window gets where a popup window of its own
  is, with its moves and release (also a press on a popup's padding,
  which 6.11 still passes on). macOS sends the clicks to the popup's own
  window. QtQuickTest's `mouseClick` sends an event to a window
  directly, past that routing, so it can't show the bug: a C++
  `QTest::mouseClick` on the window under the list goes through it, as
  Windows' clicks do, and with Windows' Qt for macOS (CLAUDE.md's Build
  and test) shows the click reach the item under the row. Tried on
  Windows with a real click on the Font list's row over the Whitespace in
  selection switch: the list closed, and the switch didn't change.
- **Web**: the web version is the same code, built with Qt for
  WebAssembly (single-threaded, the only one cxx-qt supports) into
  `koil.wasm`, which `web/index.html` loads with Qt's `qtloader.js`.
  `scripts/build-web.sh` builds it (CLAUDE.md's Build and test), and
  `scripts/web-smoke.mjs` checks it in headless Chrome (started again,
  once, in a new profile, if it gives no DevTools port in a minute or
  ends, a warning on the run's page then, and what it wrote says why it
  didn't: a CI runner's once gave none in the 10 s it had, which failed
  the run with no reason). What's odd about the build, and why:
  - cxx-qt builds for the web only through CMake (`web/CMakeLists.txt`,
    with cxx-qt-cmake and Corrosion, which runs cargo): cargo alone can't
    link Qt's wasm. CMake links a static library, and Koil is a binary,
    so `web/` is a crate of its own (`koil_web`, a `staticlib`) whose
    `koil_main` calls `koil::run`, and `web/main.cpp` is the page's
    `main`, which calls that. Making Koil's own crate a `staticlib` too
    would have built a 400 MB library on every desktop build. Koil's C++
    and QML module reach `koil_web` by Koil's `links` key: `build.rs`
    exports them (`.export()`) on the web, and `web/build.rs` collects
    them into the initializers CMake links. `web/Cargo.lock` is a copy of
    Koil's, made by the script, so both build the same versions.
  - cxx-qt-build asks the qmake it's given for Qt's paths; the wasm Qt's
    own runs the host's with aqt's `qt.conf`, which only works where aqt
    put the host Qt. The script writes a `qt.conf` of its own, and a
    `qmake` that runs the host's with it.
  - The host's `rcc` compresses with zstd, which the wasm QtCore lacks
    (`qResourceFeatureZstd` is undefined at the link). Qt's own CMake
    passes `--no-zstd` for the web, but cxx-qt-build has no way to, so
    the script's `qt.conf` gives it tools of its own (`host-libexec`):
    the host's, but `rcc`, a script that adds `--no-zstd`.
  - Qt for the web is built with Emscripten's JavaScript exceptions, and
    Rust's std with wasm's own, which refer to a `__cpp_exception` tag
    that nothing defines then. Linking with `-fwasm-exceptions` to get it
    breaks Qt (`__resumeException`), so `web/cpp_exception_tag.S`
    defines the tag, as Emscripten's compiler-rt does. Nothing can throw
    it, so a panic can't unwind: it aborts Koil (the console says
    "_Unwind_RaiseException is not correctly implemented"), and the page
    says Koil stopped. If a Rust or Emscripten update breaks this, the
    way out is nightly Rust with `-Zbuild-std=std,panic_abort
    -Cpanic=abort`, or a Qt built with `-feature-wasm-exceptions`.
  - `app.exec()` throws to give the browser its loop back (Qt's runs in
    it), which Rust's frames take for a panic, so on the web `run`
    forgets the app and the engine and returns.
  - QML's imports are linked statically, those `qmlimportscanner` finds
    in `qml/` (`QT_QML_IMPORT_SCANNER_EXTRA_ROOT_PATHS`, as `qml/` isn't
    under `web/`). Without them, QtQuick's plugin isn't found. But not
    all it finds: `CMakeLists.txt` takes out of the link what the web
    never loads, a quarter of `koil.wasm` (39.9 MB became 30.3, and
    10.9 MB 8.3 with brotli): the Controls styles but Fusion (which lib.rs sets)
    and the Basic it builds on, which `import QtQuick.Controls` makes the
    scanner find all of (its qmldir imports each as an optional import);
    `QtQuick.Dialogs` and `Qt.labs.platform`, with what they import
    (`Qt.labs.folderlistmodel`), which pull in QtWidgets, 4 MB of it;
    and Qt's plugins for pictures and TLS, as the desktop's bundles
    leave those out too. So no file the web loads may import
    `QtQuick.Dialogs` or `Qt.labs.platform` (else main.qml fails to load
    there, which `web-smoke.mjs` catches): a file dialog is a
    `PathDialog`, which makes Qt's (`QtDialogs.qml`) only as it opens,
    which none does on the web (it types `:e `, see its file dialogs
    below), and main.qml makes
    MacMenuBar from its URL, on macOS alone, as a type a loaded file
    names is loaded with it, even in a `Component`. A Controls style
    other than Fusion would have to come off the list too.
  - Qt, Emscripten and the host Qt must be the very versions that go
    together: the host Qt's version is the wasm Qt's, and Emscripten is
    the one Qt names (`QT_EMCC_RECOMMENDED_VERSION`); the script checks
    both. CMake keeps the toolchain and compilers of a build dir's first
    configure, whatever `QT_WASM` and `EMSDK` say later, so the script
    starts `target/web-build` over when they, or the host's `qmake`,
    change (its `inputs` file has them): one set up with a Qt in `/tmp`
    went on with it, and would have failed after a reboot. `uzers` doesn't build for Emscripten, and the web has no users
    anyway, so `K` shows no owner or group there.
  - The web has no threads (`thread::spawn` fails, and unwrapping that
    aborts) and runs no processes. So koil-core walks the listing in one
    thread there; nothing watches the disk (`DiskWatcher`, `FileWatcher`:
    nothing but Koil changes it); dirs' sizes are counted at once, in
    the one thread, and again each time, as nothing tells what changed
    (`Sizes::want`; its disk is in memory, so it's quick); and shell
    commands, Open With and Reveal say the browser can't run other
    programs.
  - The `trash` crate's freedesktop trash needs the system's mount
    points, which it can't find there ("Mount points cannot be
    determined on this operating system"), so a delete, and the undo of
    a create, failed to trash anything. koil-core keeps the home trash
    itself there (`trash::home`, see its CLAUDE.md): the same
    `~/.local/share/Trash`, with its `files` and `info`. The home dir is
    a file system of its own (see Web files), so what's trashed from
    outside it (`/tmp`) is copied in and removed, as a move to another
    disk is. Nothing else empties it, so `:emptytrash` does (see Web
    files).
  - Koil runs in one tab at a time (`index.html`): each tab has its own
    copy of the files, and a save makes the browser's storage that copy,
    deleting what it hasn't, so a tab left open erased what another
    saved (even as it was hidden, which saves). The tab Koil runs in
    holds the Web Lock "koil" while it runs; another says "Koil is open
    in another tab", and starts once that tab lets go: when it closes,
    or when its Use Koil Here posts "take" on the BroadcastChannel
    "koil", which has the first save now (`koilSaveNow`), stop saving
    for good (`koilStopped`) and say it's open elsewhere. That tab can't
    start Koil again where it is (its wasm runs on), so its button loads
    the page again, which asks (sessionStorage's `koil-take`). A tab with
    unsaved changes (`koilUnsaved`, see below) doesn't let go at once: it
    answers "unsaved", which the other tab says, and its button then posts
    "take anyway". A browser without locks starts Koil as it is, and so
    does one that refuses it one (Chrome with the site's cookies blocked,
    which blocks its storage, locks and sessionStorage too: the request's
    promise fails, and Koil stayed at "Loading Koil…"). Its settings are
    then in memory (`index.html` stands in for localStorage), as its files
    are, which it says.
  - Closing the tab, or loading the page again, asks first while a file has
    unsaved text or the listing has changes that aren't applied
    (`System.setUnsaved`, web.cpp's `setWebUnsaved`), or a save is still
    under way: `pre.js`'s `beforeunload`. The browser's own question, in
    its words.
  - Saving goes by which file is at each path (`koilStore` in `pre.js`), as
    Emscripten's `FS.syncfs` (IDBFS) goes by when each was modified alone,
    in milliseconds: an import writes several files in one, and of two of
    those, one renamed to the other's name wasn't saved, so after a reload
    it was the other again. Its number (the inode's, which a rename keeps)
    tells it: what another file was at in the last save is stored too. The
    home dir is gone through right before it's stored, not as the save
    began, so what Koil deletes meanwhile doesn't fail it. Links aren't
    kept, which IDBFS can't store (one that led nowhere stopped all
    saving); nothing in Koil makes one there. And nothing is saved if the
    home dir isn't where it was mounted: koil-core doesn't move it, or a
    dir it's in (`apply::leave_home`), after which the new, empty one at
    its path was saved, and the files were gone.
  - If the files can't be read as Koil starts, nothing is saved
    (`koilReadFailed` in `pre.js`): saving the empty home dir would
    delete them all. That, and a save that fails, show on the status
    line (`System.watchWebStorage`, `storageFailed`, once startup's
    messages are shown). After the first save, `pre.js` asks the browser
    to keep the files (`navigator.storage.persist()`, unless it does
    already): without it, a browser may delete a site's storage when the
    disk runs low, and Safari does after a week without a visit. Firefox
    asks the user then.
  - Qt's file dialogs there are the browser's picker (Qt's
    `QWasmFileDialogHelper`), which gives the picked file as a
    `weblocalfile:` URL only Qt's `QFile` reads, never a path, and
    Open Folder's picks files: so File > Open… and Open Folder… type
    `:e ` (which opens a file or lists a dir on Koil's disk), Save As…
    `:sav `, Settings' Start in has no folder button, and the Shortcuts
    window's Export downloads its file and Import takes the browser's
    picker's (see Shortcuts). Files come in from the computer with File
    > Import, or a drop (see Web files).
  - `"+p` asks the browser for its clipboard (see Clipboard), as Qt
    learns of it only from the browser's paste.
  - The sort menu has no Created there (see Sorting).
  - Signals web.cpp emits on Koil's QObjects are emitted by name
    (`QMetaObject::invokeMethod`), which Rust never calls, so each
    file names them in an `emitted_by_web_cpp` (cxx-qt takes no
    `allow` on a signal).
  - `web-smoke.mjs` checks the trash (an undone create, a delete and
    its undo, `:emptytrash`), a drop, `"+p`, what the browser's storage has
    (a file in another's place, the recent folders), Settings opened twice,
    its graphics lost and back, unsaved text as the page is left, and a
    second tab.
  - stdin isn't read (`cli::read_stdin`): Emscripten would ask for it
    with a prompt.
  - Times are in the browser's time zone: jiff asks it for the zone's
    name (`TimeZone::system`), and as the web has no time zone files,
    looks it up in its own (`tzdb-bundle-platform`, which is for Windows
    too).
  - Quitting would leave a blank page, so there it says the tab's close
    button quits (`quitKoil` in main.qml), and File > Exit is hidden;
    so is the Shell setting, and Koil's own keys in the shortcuts' list
    leave out those that run other programs.
  - WebGL: without it, `index.html` says so rather than load Koil, which
    would show nothing. If the browser takes it away (the graphics driver
    started anew, the computer slept), the page asks for it back
    (`webglcontextlost`'s `preventDefault`), and has every window draw
    (web.cpp's `drawAgain`) both as it goes and as it's back: Qt learns
    that its graphics are gone only by drawing, and then makes all it had
    there anew; without the first it drew on with what was gone, blocks for
    letters. If it isn't back in 10 s, the page says Koil stopped. Qt
    doesn't draw a Shape's curves again by itself (CurveRenderer: the
    icons, the waves under words): `Theme.redrawShapes`, which each window
    calls as its scene graph goes, makes their paths others. That's for any
    system whose graphics can go, as Windows' do with a driver's update.
  - A crash (memory out of bounds, the stack used up) in a key's or a
    timer's handler ends only that call, so the page hears of it by
    `error` events, and says that Koil stopped.
  - Its files are kept in the browser (see Web files): `-lidbfs.js` and
    `web/pre.js` (`--pre-js`, run in the module before `main`).
- **Web, keys**: in a browser on a Mac, Qt hands keys as macOS's Qt does
  (Cmd as Ctrl, Ctrl as Meta), so the web version acts as the Mac app
  there (`isMac`, from `System.webOnMac`, which reads `navigator`): Cmd
  for the menus' keys, `<D-…>` names, Ctrl for vim's. Its menus are
  WindowMenuBar's all the same (see Menus). There Qt gives Ctrl and a
  letter the letter as its text, where macOS gives a control character,
  so the editor would type it: insert mode drops one that the editor has
  no use for (`Vim.insertKey`, `macEditorKeys`: macOS's Ctrl-A, Ctrl-K…
  stay the editor's). Browsers keep some keys from pages, which then
  never reach Koil: Cmd+W, Cmd+T, Cmd+N and Cmd+Q on a Mac (Ctrl+W,
  Ctrl+T, Ctrl+N elsewhere), with Shift too, and Brave on a Mac keeps
  Ctrl+W (vim's `<C-w>`) as well. Koil doesn't fight them. What it does get
  and has no use for goes back to the browser, in insert mode alone (the
  other modes take every key): not Ctrl and a letter on a PC
  (`Vim.inBrowser`, `fieldCtrlKeys`), as Ctrl+R, which vim has there,
  loaded the page again, and Ctrl+U showed its source. F5, and a Mac's
  Cmd+R, still do what they do.
- **Web, windows**: Settings, Shortcuts and the help's window are windows
  of Qt's in the page, whose frames (a title bar with Qt's buttons, which
  moves them) Qt draws in its shadow DOM, light gray in either theme.
  `index.html` adds a style there that draws them in Koil's window color
  (`--window`). Koil gives the page its colors as they change (CSS
  variables and `data-theme` on the page's root, from web.cpp's
  `useWebPage`, at each change of the palette, as Qt's
  `colorSchemeChanged` doesn't come on the web), which the page's own
  colors follow too, the browser's mode until then. Closed, they're only
  hidden there (each one's `onClosing`): Qt takes a closed window's canvas
  from the page and gives it another once it's shown again, but the WebGL
  context of the old one stays, of which a browser keeps 16 for a page
  before it takes the oldest away, the main window's: after Settings had
  been opened 16 times, all of Koil was blank. And from the second time on
  their icons were gone (see WebGL, above).
