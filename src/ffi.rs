//! The C++ helpers in `cpp/native.cpp`: what Qt offers only to C++.

pub use bridge::*;

use crate::document::{file_opened, folder_requested, web_files_picked};
use crate::syntax;
use crate::work::Work;

#[cxx_qt::bridge]
mod bridge {
    /// What a part of a file's line is (see `syntax::Kind`), in the order
    /// of the colors `setTextColors` takes.
    enum SyntaxKind {
        String,
        Escape,
        Number,
        Comment,
        Path,
        Url,
    }

    /// A part of a line to color, from `start`, `length` UTF-16 units long.
    struct SyntaxSpan {
        start: i32,
        length: i32,
        kind: SyntaxKind,
    }

    extern "Rust" {
        /// Emits `fileOpened(path)` on `document`, a Document (see
        /// `watch_file_opens`).
        #[cxx_name = "fileOpened"]
        unsafe fn file_opened(document: *mut QObject, path: &QString);

        /// Emits `folderRequested(path, file)` on `document`, a Document
        /// (see `watch_finder_service`).
        #[cxx_name = "folderRequested"]
        unsafe fn folder_requested(document: *mut QObject, path: &QString, file: bool);

        /// Brings what the browser's picker gave into the dir `document`
        /// (a Document) asked for (see `Document::import_files`); `error`
        /// is why it couldn't be read, if it couldn't. Web only.
        #[cxx_name = "webFilesPicked"]
        unsafe fn web_files_picked(document: *mut QObject, error: &QString);

        /// Puts the parts of a file's `line` to color in `spans` (see
        /// `syntax::spans`), apart (`syntax::apart`), for a line that
        /// starts in `state`, and gives the state it ends in
        /// (QSyntaxHighlighter's block states).
        #[cxx_name = "syntaxSpans"]
        fn syntax_spans(line: &[u16], state: i32, spans: &mut Vec<SyntaxSpan>) -> i32;

        /// What the first line of the file at `path` starts in (see
        /// `syntax::State::first`).
        #[cxx_name = "syntaxStart"]
        fn syntax_start(path: &QString) -> i32;

        /// Work on a thread of its own, which `waitForWork` waits for (see
        /// work.rs).
        type Work;

        /// Whether the work is done, or its thread ended.
        fn done(self: &Work) -> bool;

        /// Esc, while it's waited for (see `work::OnEsc`). Whether to stop
        /// waiting.
        fn stop(self: &Work) -> bool;
    }

    unsafe extern "C++" {
        include!(<QtCore/QObject>);
        type QObject = cxx_qt::QObject;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        include!("cxx-qt-lib/qqmlapplicationengine.h");
        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;

        include!("native.h");
        #[cfg(target_os = "emscripten")]
        include!("web.h");

        /// Gives the page Koil's colors, as they change (see web.h). Web
        /// only.
        #[cxx_name = "useWebPage"]
        #[cfg(target_os = "emscripten")]
        fn use_web_page();

        /// Saves the home dir to the browser's storage a moment from now
        /// (see web.h). Web only.
        #[cxx_name = "saveWebDisk"]
        #[cfg(target_os = "emscripten")]
        fn save_web_disk();

        /// Whether the browser asks before it closes the tab or loads the
        /// page again (see web.h). Web only.
        #[cxx_name = "setWebUnsaved"]
        #[cfg(target_os = "emscripten")]
        fn set_web_unsaved(unsaved: bool);

        /// Opens the browser's picker of files (or of a folder, with
        /// `folder`), which puts what's picked in `staging`, then calls
        /// `web_files_picked` with `document` (see web.h). Web only.
        #[cxx_name = "pickWebFiles"]
        #[cfg(target_os = "emscripten")]
        unsafe fn pick_web_files(document: *mut QObject, staging: &QString, folder: bool);

        /// Has the browser download the file `path` as `name`, deleting it
        /// once it's read if `remove` (see web.h). Web only.
        #[cxx_name = "downloadWebFile"]
        #[cfg(target_os = "emscripten")]
        fn download_web_file(path: &QString, name: &QString, remove: bool);

        /// Has the browser read its clipboard, then emits `clipboardRead`
        /// on `system`, a System (see web.h). Web only.
        #[cxx_name = "readWebClipboard"]
        #[cfg(target_os = "emscripten")]
        unsafe fn read_web_clipboard(system: *mut QObject);

        /// Emits `storageFailed` on `system`, a System, when Koil's files
        /// can't be kept in the browser's storage (see web.h). Web only.
        #[cxx_name = "watchWebStorage"]
        #[cfg(target_os = "emscripten")]
        unsafe fn watch_web_storage(system: *mut QObject);

        /// Has the page take what's dropped on it into `staging`, and emit
        /// `filesDropped` and `webDragChanged` on `document`, a Document
        /// (see web.h). Web only.
        #[cxx_name = "watchWebDrops"]
        #[cfg(target_os = "emscripten")]
        unsafe fn watch_web_drops(document: *mut QObject, staging: &QString);

        /// Whether the browser runs on a Mac (see web.h). Web only.
        #[cxx_name = "webOnMac"]
        #[cfg(target_os = "emscripten")]
        fn web_on_mac() -> bool;

        /// While `on`, has Qt's color scheme follow the browser's light or
        /// dark mode (see web.h). Web only.
        #[cxx_name = "followBrowserColorScheme"]
        #[cfg(target_os = "emscripten")]
        fn follow_browser_color_scheme(on: bool);

        /// Titles the macOS app-menu PreferencesRole item "Settings…".
        #[cxx_name = "useSettingsMenuTitle"]
        fn use_settings_menu_title();

        /// Adds the Nerd Font Koil ships (`data`, the font file) and makes it
        /// the fallback for the listing's icons.
        #[cxx_name = "useNerdFont"]
        fn use_nerd_font(data: &QByteArray);

        /// Sets the windows' icon from a PNG file (`png`).
        #[cxx_name = "useWindowIcon"]
        #[allow(dead_code)] // not used on Windows
        fn use_window_icon(png: &QByteArray);

        /// Has Cmd+Backspace in every text field delete back to its start, as
        /// on macOS (see native.h). Nothing elsewhere.
        #[cxx_name = "useLineDeleteKey"]
        fn use_line_delete_key();

        /// Keeps Ctrl+Alt and a letter or digit from typing in a text field
        /// on Windows (see native.h). Nothing elsewhere.
        #[cxx_name = "dropCtrlAltLetters"]
        fn drop_ctrl_alt_letters();

        /// Keeps a click on a popup window (a `Popup.Window`, like Settings'
        /// shell list) from the items under it in its window, which Qt 6.10
        /// gives it to on Windows too (see native.h).
        #[cxx_name = "keepPopupClicks"]
        fn keep_popup_clicks();

        /// Has Windows wait with shutting down or signing out while there
        /// are unsaved changes, and asks about them (see native.h).
        #[cxx_name = "askBeforeSessionEnds"]
        fn ask_before_session_ends();

        /// Opens another of Koil's windows, `url` (main.qml), beside
        /// `window`, one of them, showing `start` (see native.h).
        #[cxx_name = "openWindow"]
        unsafe fn open_window(window: *mut QObject, url: &QString, start: &QString);

        /// Listens on the local socket `name` for the command line's
        /// requests, which `engine` opens in windows of `url` (main.qml);
        /// with `serve`, quits if none comes (see native.h). False if it
        /// can't. Not on the web.
        #[cfg(not(target_os = "emscripten"))]
        #[cxx_name = "listenForRequests"]
        fn listen_for_requests(
            engine: Pin<&mut QQmlApplicationEngine>,
            name: &QString,
            url: &QString,
            serve: bool,
        ) -> bool;

        /// Gives `engine` the preview pane's thumbnails, as the image
        /// provider `thumbnail` (see native.h). Not on the web.
        #[cfg(not(target_os = "emscripten"))]
        #[cxx_name = "useThumbnails"]
        fn use_thumbnails(engine: Pin<&mut QQmlApplicationEngine>);

        /// What the system knows of the file at `path`, for the preview
        /// pane: a `preview::Properties` as JSON, or empty (see native.h).
        /// Can take a moment: call it on a thread of its own.
        #[cxx_name = "fileProperties"]
        fn file_properties(path: &QString) -> QString;

        /// Shows `path` in Quick Look's panel, opening it (see native.h).
        /// False where there's none: only macOS has it.
        #[cxx_name = "quickLook"]
        fn quick_look(path: &QString) -> bool;

        /// Closes Quick Look's panel, if it shows what Koil gave it.
        #[cxx_name = "closeQuickLook"]
        fn close_quick_look();

        /// Whether Quick Look's panel is open, showing what Koil gave it.
        #[cxx_name = "quickLookShown"]
        fn quick_look_shown() -> bool;

        /// Has `window`, one of Koil's, take the requests for the window
        /// used last (see native.h).
        #[cxx_name = "takeRequests"]
        unsafe fn take_requests(window: *mut QObject);

        /// Answers the request `id` with `reply` (see native.h).
        #[cxx_name = "answerRequest"]
        fn answer_request(id: i32, reply: &QString);

        /// Deletes `window`, one of Koil's, once it's closed (see
        /// native.h).
        #[cxx_name = "deleteWhenClosed"]
        unsafe fn delete_when_closed(window: *mut QObject);

        /// Marks a window as having unsaved changes or not (see native.h).
        #[cxx_name = "setUnsaved"]
        unsafe fn set_unsaved(window: *mut QObject, unsaved: bool);

        /// Calls `method(argument)` on Koil's other windows (see native.h).
        #[cxx_name = "callWindows"]
        unsafe fn call_windows(window: *mut QObject, method: &QString, argument: &QString);

        /// Has `document`, a Document, emit `fileOpened(path)` for each file
        /// the system asks the app to open (macOS's Open With; see
        /// native.h), rather than the one before.
        #[cxx_name = "watchFileOpens"]
        unsafe fn watch_file_opens(document: *mut QObject);

        /// Has `document`, a Document, emit `folderRequested` for each
        /// request of the macOS service "Open in Koil", rather than the one
        /// before (see native.h).
        #[cxx_name = "watchFinderService"]
        unsafe fn watch_finder_service(document: *mut QObject);

        /// The macOS service's shortcut as macOS shows it, or empty (see
        /// native.h).
        #[cxx_name = "finderServiceShortcut"]
        fn finder_service_shortcut() -> QString;

        /// What's available on the volume `path` is on as Finder counts
        /// it, with what macOS deletes when it needs the room; -1 if it
        /// can't say (see native.h). Only macOS calls it.
        #[cxx_name = "importantCapacity"]
        #[cfg(target_os = "macos")]
        fn important_capacity(path: &QString) -> i64;

        /// Waits for `work` in an event loop of its own, the user's input
        /// dropped, but Esc, which it tells the work (see native.h). True
        /// if it waited till the work was done.
        #[cxx_name = "waitForWork"]
        fn wait_for_work(work: &Work) -> bool;

        /// Mounts the SMB share `url` (`smb://host/share`), as Finder's
        /// Connect to Server does, asking for a name and password if it
        /// needs them, and puts where in `mounted` (see native.h). Returns
        /// 0, or an errno, like EEXIST if it's mounted already. Only macOS
        /// calls it.
        #[cxx_name = "mountShare"]
        #[cfg(target_os = "macos")]
        fn mount_share(url: &QString, mounted: &mut QString) -> i32;

        /// The apps the system's Open With lists for `path`, as JSON, or
        /// empty where it can't tell (see native.h).
        #[cxx_name = "appsToOpen"]
        fn apps_to_open(path: &QString) -> QString;

        /// Opens `path` with the app at `app`, as Explorer's Open With
        /// does; why it failed, or empty (see native.h). Only Windows calls
        /// it.
        #[cxx_name = "openWithApp"]
        #[cfg(windows)]
        fn open_with_app(path: &QString, app: &QString) -> QString;

        /// The family of the font `use_nerd_font` added.
        #[cxx_name = "nerdFontFamily"]
        fn nerd_font_family() -> QString;

        /// Sets the Qt Quick Controls style; call it before loading QML.
        #[cxx_name = "setControlsStyle"]
        #[allow(dead_code)] // used on Windows only
        fn set_controls_style(style: &QString);

        /// Reads the system clipboard (vim's "+ and "* registers).
        #[cxx_name = "clipboardText"]
        fn clipboard_text() -> QString;

        /// Reads the Koil-only data stored with the clipboard text.
        #[cxx_name = "clipboardData"]
        fn clipboard_data() -> QString;

        /// The paths of the files copied to the system clipboard, if any,
        /// "" for one that can't be read.
        #[cxx_name = "clipboardFiles"]
        fn clipboard_files() -> QStringList;

        /// Whether those files were cut there (in Explorer), to be moved.
        #[cxx_name = "clipboardCut"]
        fn clipboard_cut() -> bool;

        /// Whether Shift is down now, also if no key event said so.
        #[cxx_name = "shiftHeld"]
        fn shift_held() -> bool;

        /// Empties the system clipboard.
        #[cxx_name = "clearClipboard"]
        fn clear_clipboard();

        /// Writes the system clipboard, with Koil-only `data` if not empty.
        #[cxx_name = "setClipboardText"]
        fn set_clipboard_text(text: &QString, data: &QString);

        /// Colors Koil's listing in a QQuickTextDocument (see native.h).
        #[cxx_name = "setListingColors"]
        unsafe fn set_listing_colors(
            text_document: *mut QObject,
            icon_colors: &QStringList,
            pending_icon_color: &QString,
            executable_color: &QString,
            directory_color: &QString,
        );

        /// The listing's lines whose entries are pending, and those of
        /// files that can be run (see native.h).
        #[cxx_name = "setEntryLines"]
        unsafe fn set_entry_lines(
            text_document: *mut QObject,
            pending_lines: &QStringList,
            executable_lines: &QStringList,
        );

        /// Colors the path field's QQuickTextDocument (see native.h).
        #[cxx_name = "setPathColors"]
        unsafe fn set_path_colors(
            text_document: *mut QObject,
            directory_color: &QString,
            spans: &QStringList,
        );

        /// Colors spans of the lines of a QQuickTextDocument (see
        /// native.h).
        #[cxx_name = "setSpanColors"]
        unsafe fn set_span_colors(text_document: *mut QObject, spans: &QStringList);

        /// Colors a shell command's output in a QQuickTextDocument (see
        /// native.h).
        #[cxx_name = "setOutputColors"]
        unsafe fn set_output_colors(
            text_document: *mut QObject,
            palette: &QStringList,
            drop: i32,
            from: i32,
            spans: &QStringList,
        );

        /// Colors a file's QQuickTextDocument (see native.h).
        #[cxx_name = "setTextColors"]
        unsafe fn set_text_colors(
            text_document: *mut QObject,
            colors: &QStringList,
            icon_colors: &QStringList,
            directory_color: &QString,
            executable_color: &QString,
            file: &QString,
        );

        /// Which lines of a file's QQuickTextDocument have an entry, and
        /// which a file that can be run (see native.h).
        #[cxx_name = "setTextEntryLines"]
        unsafe fn set_text_entry_lines(
            text_document: *mut QObject,
            entry_lines: &QStringList,
            executable_lines: &QStringList,
        );

        /// The installed monospaced font families.
        #[cxx_name = "monospaceFamilies"]
        fn monospace_families() -> QStringList;

        /// Lays out a TextEdit's document as Koil does, on a grid of rows
        /// (see native.h).
        #[cxx_name = "setLineFormat"]
        unsafe fn set_line_format(
            text_edit: *mut QObject,
            line_height: f64,
            baseline: f64,
            right_margin: f64,
            listing: bool,
            long_length: i32,
        );

        /// How wide the widest line setLineFormat lays out is (see
        /// native.h).
        #[cxx_name = "layoutWidth"]
        unsafe fn layout_width(text_document: *mut QObject) -> f64;

        /// Sets a TextEdit's text as one edit (see native.h).
        #[cxx_name = "setText"]
        unsafe fn set_text(text_edit: *mut QObject, text: &QString);

        /// Has a TextEdit build only the lines in view while its text is
        /// long, after an edit too (see native.h).
        #[cxx_name = "followTextLength"]
        unsafe fn follow_text_length(text_edit: *mut QObject);

        /// Replaces part of a TextEdit's text, as one edit (see native.h).
        #[cxx_name = "replaceText"]
        unsafe fn replace_text(text_edit: *mut QObject, start: i32, end: i32, text: &QString);

        /// Has a TextEdit build the lines in view from scratch, around a Qt
        /// bug; call it before setting its text (see native.h).
        #[cxx_name = "redrawText"]
        unsafe fn redraw_text(text_edit: *mut QObject);

        /// The longest hidden line's length, or 0 (see native.h).
        #[cxx_name = "longestLine"]
        unsafe fn longest_line(text_document: *mut QObject) -> i32;

        /// What a line starts in, a comment or not (see native.h).
        #[cxx_name = "lineState"]
        unsafe fn line_state(text_document: *mut QObject, position: i32) -> i32;

        /// The row and column of a position in a hidden line (see
        /// native.h).
        #[cxx_name = "longLineSpot"]
        unsafe fn long_line_spot(text_document: *mut QObject, position: i32) -> QString;

        /// The position at a row and column of a hidden line, or -1 (see
        /// native.h).
        #[cxx_name = "longLinePosition"]
        unsafe fn long_line_position(text_document: *mut QObject, row: i32, column: f64) -> i32;

        /// What to draw of the hidden lines in view, as JSON (see
        /// native.h).
        #[cxx_name = "longLineRuns"]
        unsafe fn long_line_runs(
            text_document: *mut QObject,
            first_row: i32,
            last_row: i32,
            first_column: i32,
            last_column: i32,
        ) -> QString;

        /// Where a row's characters are drawn, as JSON runs (see
        /// native.h).
        #[cxx_name = "visualRuns"]
        unsafe fn visual_runs(text_document: *mut QObject, start: i32, end: i32) -> QString;

        /// Keeps what changes in a QQuickTextDocument's text (see
        /// native.h).
        #[cxx_name = "watchTextChanges"]
        unsafe fn watch_text_changes(text_document: *mut QObject);

        /// What changed in the text since it was last asked, as from,
        /// removed and text, or nothing (see native.h).
        #[cxx_name = "takeTextChange"]
        unsafe fn take_text_change(text_document: *mut QObject, with_text: bool) -> QStringList;

        /// All of the text, with its no-break spaces (see native.h).
        #[cxx_name = "wholeText"]
        unsafe fn whole_text(text_edit: *mut QObject) -> QString;

        /// Has a TextArea's QML scroll to its cursor rather than Qt (see
        /// native.h).
        #[cxx_name = "scrollToCursorInQml"]
        unsafe fn scroll_to_cursor_in_qml(text_area: *mut QObject);

        /// Has a TextArea get an emoji from Windows' emoji panel as a key
        /// (see native.h).
        #[cxx_name = "typePairsAsKeys"]
        unsafe fn type_pairs_as_keys(text_area: *mut QObject);

        /// Why `pattern` isn't a regular expression (PCRE2's), or empty
        /// (see native.h).
        #[cxx_name = "regexError"]
        fn regex_error(pattern: &QString, flags: &QString) -> QString;

        /// The matches of `pattern` in `text`, as 32-bit numbers (see
        /// native.h).
        #[cxx_name = "regexMatches"]
        fn regex_matches(
            text: &QString,
            pattern: &QString,
            flags: &QString,
            from: i32,
            to: i32,
            limit: i32,
        ) -> QByteArray;

        /// Where the last match of `pattern` before `at` starts, and the
        /// last of all (see native.h).
        #[cxx_name = "regexBefore"]
        fn regex_before(text: &QString, pattern: &QString, flags: &QString, at: i32) -> QList_i32;

        /// The names of `pattern`'s groups (see native.h).
        #[cxx_name = "regexGroupNames"]
        fn regex_group_names(pattern: &QString, flags: &QString) -> QStringList;
    }
}

fn syntax_start(path: &QString) -> i32 {
    syntax::State::first(&path.to_string()).number()
}

fn syntax_spans(line: &[u16], state: i32, spans: &mut Vec<SyntaxSpan>) -> i32 {
    let (found, state) = syntax::spans(line, syntax::State::from_number(state));
    spans.extend(syntax::apart(&found).iter().map(|span| SyntaxSpan {
        // A line is at most syntax::MAX_LENGTH long.
        start: span.start as i32,
        length: (span.end - span.start) as i32,
        kind: match span.kind {
            syntax::Kind::String => SyntaxKind::String,
            syntax::Kind::Escape => SyntaxKind::Escape,
            syntax::Kind::Number => SyntaxKind::Number,
            syntax::Kind::Comment => SyntaxKind::Comment,
            syntax::Kind::Path => SyntaxKind::Path,
            syntax::Kind::Url => SyntaxKind::Url,
        },
    }));
    state.number()
}

#[cfg(test)]
mod tests;
