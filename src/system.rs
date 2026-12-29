use std::borrow::Cow;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::{Command, Stdio};
use std::sync::MutexGuard;
#[cfg(windows)]
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use cxx_qt::Threading;
#[cfg(target_os = "emscripten")]
use cxx_qt::casting::Upcast;
use cxx_qt_lib::{QByteArray, QList, QString, QStringList};
use koil_core::with_slashes;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::convert::{path_string, paths, to_json};
use crate::ffi;
use crate::link;
use crate::listing;
#[cfg(windows)]
use crate::names;
use crate::shell;
use crate::spell::{self, Change};
use crate::stored;
use crate::syntax::State;

#[cfg(test)]
mod tests;

/// What the QML needs from the system, mostly through Qt's C++ side: the
/// clipboard, the installed fonts and the one Koil ships, the editor's line
/// height and the listing's and path field's colors, showing a path in
/// Finder (or Explorer) or opening it in its default app (or another that
/// can open it, as Open With does), the links gf,
/// gx and a click with Cmd open (see link.rs), and running shell commands
/// (see shell.rs).
#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type System = super::SystemRust;

        /// Whether Shift is down now, whichever window had the keys as it
        /// was pressed or let go (a question's Y and D, see
        /// ConfirmDialog.qml).
        #[qinvokable]
        fn shift_held(self: &System) -> bool;

        #[qinvokable]
        fn clipboard_text(self: &System) -> QString;

        #[qinvokable]
        fn clipboard_data(self: &System) -> QString;

        /// The paths of the files another app (Finder, Explorer) copied to
        /// the clipboard, if any, "" for one that can't be read.
        #[qinvokable]
        fn clipboard_files(self: &System) -> QStringList;

        /// Whether those files were cut there, so pasting them moves them:
        /// in Explorer, as Finder has no cut (see native.h).
        #[qinvokable]
        fn clipboard_cut(self: &System) -> bool;

        #[qinvokable]
        fn set_clipboard_text(self: &System, text: &QString, data: &QString);

        /// On the web, has the browser read its clipboard (it may ask the
        /// user first), then emits `clipboard_read`: Qt there learns of
        /// the clipboard only from the browser's paste (Cmd+V). Nothing
        /// elsewhere, where Qt has the clipboard as it is.
        #[qinvokable]
        fn read_web_clipboard(self: Pin<&mut System>);

        /// What `read_web_clipboard` read: the text, or why it couldn't
        /// ("" and the error).
        #[qsignal]
        fn clipboard_read(self: Pin<&mut System>, text: QString, error: QString);

        /// On the web, emits `storage_failed` from now on when Koil's files
        /// can't be kept in the browser's storage (see web/pre.js). Nothing
        /// elsewhere.
        #[qinvokable]
        fn watch_web_storage(self: Pin<&mut System>);

        /// Why Koil's files can't be kept in the browser's storage: a save
        /// failed, or they couldn't be read as Koil started, and then
        /// nothing is saved.
        #[qsignal]
        fn storage_failed(self: Pin<&mut System>, why: QString);

        /// The installed monospaced font families (the fonts the editor offers).
        #[qinvokable]
        fn monospace_families(self: &System) -> QStringList;

        /// The family of the Nerd Font Koil ships, the editor's default font.
        #[qinvokable]
        fn nerd_font_family(self: &System) -> QString;

        /// Shows `path` in Finder (Explorer on Windows), selected in the dir
        /// it's in (elsewhere, opens that dir), for Space r. Returns why it
        /// can't, or "".
        #[qinvokable]
        fn reveal(self: &System, path: &QString) -> QString;

        /// Space P: shows `path` in full, as Finder's Space does: in Quick
        /// Look's panel on macOS, opening it if it's closed (see native.h),
        /// and on Windows in PowerToys' Peek or QuickLook, which are other
        /// apps, trying first the one `previewer`, the setting, says (see
        /// `peek_first`). Returns why it can't, or "".
        #[qinvokable]
        fn quick_look(self: &System, path: &QString, previewer: &QString) -> QString;

        /// Closes Quick Look's panel (on Windows, QuickLook's window), if it
        /// shows what Koil gave it.
        #[qinvokable]
        fn close_quick_look(self: &System);

        /// Whether Quick Look's panel (on Windows, QuickLook's window) is
        /// open, showing what Koil gave it, which its own button and keys can
        /// close, so it's asked. Then `quick_look` shows another file in it.
        #[qinvokable]
        fn quick_look_shown(self: &System) -> bool;

        /// Opens `path` as a double-click in Finder or Explorer does (a
        /// file in its default app, a dir in the file manager, an app
        /// launched), for Space o, without waiting for it. Returns why it
        /// can't, or "", and emits `open_failed` if it fails after.
        #[qinvokable]
        fn open_in_app(self: Pin<&mut System>, path: &QString) -> QString;

        /// The apps that can open `path`, as Finder's (Explorer's) Open
        /// With lists them, for Space O: `{ apps, message }`, each app
        /// `{ name, path, default, place }` (see `sorted_apps`), or with
        /// `name`, only those it names, or that name alone, for an app
        /// the system looks for (see `named`); `message` says why there's
        /// none.
        #[qinvokable]
        fn apps_to_open(self: &System, path: &QString, name: &QString) -> QString;

        /// Opens `path` with the app at `app` (one `apps_to_open` gave,
        /// `name` what it's called; or an app's name or path, which the
        /// system looks for), for Space O, without waiting for it.
        /// Returns why it can't, or "", and emits `open_failed` if it fails
        /// after.
        #[qinvokable]
        fn open_with(
            self: Pin<&mut System>,
            path: &QString,
            app: &QString,
            name: &QString,
        ) -> QString;

        /// Emitted when `open_in_app` or `open_with` failed after it
        /// returned, with why.
        #[qsignal]
        fn open_failed(self: Pin<&mut System>, message: QString);

        /// The link with the character at `column` (a UTF-16 index) in
        /// `line`, as `{ start, end }`, or `null` (see `link::link_at`:
        /// `names` takes a file name too, for gf and gx).
        #[qinvokable]
        fn link_at(self: &System, line: &QString, column: i32, names: bool) -> QString;

        /// What the link `text` opens, a relative path looked for in each
        /// of `dirs` in turn (see `link::target`): `{ url }`, `{ path }` or
        /// `{ error }`.
        #[qinvokable]
        fn link_target(self: &System, text: &QString, dirs: &QStringList) -> QString;

        /// The shell commands run in when the setting names none (see
        /// `shell::default_shell`).
        #[qinvokable]
        fn default_shell(self: &System) -> QString;

        /// The shells installed, for the Settings window to offer, as a
        /// list of `shell::Found` (`{ name, path }`).
        #[qinvokable]
        fn shells(self: &System) -> QString;

        /// Reads the environment commands run in from the user's shell, on
        /// another thread (see `shell::load_environment`).
        #[qinvokable]
        fn load_shell_environment(self: &System);

        /// Starts the shell command `request` (a `shell::Request`, as JSON)
        /// on another thread, and emits `shell_done` once it's done. Returns
        /// `{ line, error }`: the command line as it runs, or else why it
        /// can't.
        #[qinvokable]
        fn run_shell(self: Pin<&mut System>, request: &QString) -> QString;

        /// What the last shell command but a filter wrote, for vim's "!
        /// register (see `shell::Written`), as JSON: `{ text }`, `{ tooLong:
        /// true }`, `{ binary: true }`, or `{}` before any ran.
        #[qinvokable]
        fn last_output(self: &System) -> QString;

        /// Ends the shell command running, if any (see `Running::stop`).
        #[qinvokable]
        fn stop_shell(self: &System);

        /// Emitted when the command `run_shell` started is done, with what
        /// it did (a `shell::Ran`, as JSON).
        #[qsignal]
        fn shell_done(self: Pin<&mut System>, result: QString);

        /// Emitted while that command runs, with what it wrote since, as
        /// shown (a `shell::Output`, as JSON), and all of it before
        /// `shell_done`.
        #[qsignal]
        fn shell_output(self: Pin<&mut System>, output: QString);

        /// Opens another of Koil's windows (main.qml) beside `window`, one
        /// of them, as big, with `start` (JSON) as its `startWith`: what it
        /// shows (see native.h).
        #[qinvokable]
        unsafe fn open_window(self: &System, window: *mut QObject, start: &QString);

        /// Has `window`, one of Koil's, take the command line's requests
        /// for the window used last (`koil -e`, see native.h).
        #[qinvokable]
        unsafe fn take_requests(self: &System, window: *mut QObject);

        /// Answers the command line's request `id`, which waits for a
        /// window to close, with `reply`, JSON (see native.h).
        #[qinvokable]
        fn answer_request(self: &System, id: i32, reply: &QString);

        /// Deletes `window`, one of Koil's, once it's closed (see
        /// native.h).
        #[qinvokable]
        unsafe fn delete_when_closed(self: &System, window: *mut QObject);

        /// Marks `window` as having unsaved changes or not: macOS shows a
        /// dot in its close button (see native.h), and a browser asks
        /// before it closes the tab or loads the page again (see web.h).
        #[qinvokable]
        unsafe fn set_unsaved(self: &System, window: *mut QObject, unsaved: bool);

        /// Calls `method(argument)` on each of Koil's windows but `window`
        /// (see native.h).
        #[qinvokable]
        unsafe fn call_windows(
            self: &System,
            window: *mut QObject,
            method: &QString,
            argument: &QString,
        );

        /// Lays out a TextEdit's text as Koil does: every line's rows
        /// `line_height` tall, its baseline `baseline` down a row, clear of
        /// the `right_margin`, broken after spaces or at a word's edge (not
        /// in a `listing` line's prefix), and lines longer than
        /// `long_length` hidden from Qt (see native.h).
        #[qinvokable]
        unsafe fn set_line_format(
            self: &System,
            text_edit: *mut QObject,
            line_height: f64,
            baseline: f64,
            right_margin: f64,
            listing: bool,
            long_length: i32,
        );

        /// How wide the widest line `set_line_format` lays out is,
        /// unwrapped, which the TextEdit is made as wide as while lines
        /// don't wrap (see native.h).
        #[qinvokable]
        unsafe fn layout_width(self: &System, text_document: *mut QObject) -> f64;

        /// Sets a TextEdit's text as one edit (see native.h).
        #[qinvokable]
        unsafe fn set_text(self: &System, text_edit: *mut QObject, text: &QString);

        /// Call after each change to a TextEdit's text: has it build only
        /// the lines in view while the text is long (see native.h).
        #[qinvokable]
        unsafe fn follow_text_length(self: &System, text_edit: *mut QObject);

        /// Call before setting a TextEdit's text: works around a Qt bug that
        /// can leave it blank (see native.h).
        #[qinvokable]
        unsafe fn redraw_text(self: &System, text_edit: *mut QObject);

        /// Replaces [start, end) of a TextEdit's text with `text`, as its
        /// remove and insert would, but as one edit (see native.h).
        #[qinvokable]
        unsafe fn replace_text(
            self: &System,
            text_edit: *mut QObject,
            start: i32,
            end: i32,
            text: &QString,
        );

        /// Whether `a` and `b` are the same string, not only the same text:
        /// the same QString's, as QML gives a string it keeps. In O(1),
        /// where QML's `===` hashes all of two strings that are long (a
        /// second for a gigabyte), unless they're the same one.
        #[qinvokable]
        fn same_string(self: &System, a: &QString, b: &QString) -> bool;

        /// Whether `a` and `b` are the same text, going through them only
        /// as far as they're the same, rather than hashing both, as QML's
        /// `===` does.
        #[qinvokable]
        fn same_text(self: &System, a: &QString, b: &QString) -> bool;

        /// Why `pattern` isn't a regular expression, or empty if it is
        /// one: PCRE2's, which the search, :s, the find bar and the help's
        /// search look for (see text.js's `regExp`). `flags` has an `i` to
        /// ignore case.
        #[qinvokable]
        fn regex_error(self: &System, pattern: &QString, flags: &QString) -> QString;

        /// Whether Koil runs in a browser (the web version, see
        /// docs/platform.md, Web).
        #[qinvokable]
        fn web(self: &System) -> bool;

        /// Whether the web version runs on a Mac, where it acts as the Mac
        /// app does (Qt hands Cmd as Ctrl there too). False on desktop.
        #[qinvokable]
        fn web_on_mac(self: &System) -> bool;

        /// On the web, while `on`, has the color scheme follow the
        /// browser's light or dark mode, which Qt doesn't read there, and
        /// returns `on`. False on desktop, which does nothing.
        #[qinvokable]
        fn follow_browser_color_scheme(self: &System, on: bool) -> bool;

        /// The matches of `pattern` in `text` that start from `from` up to
        /// `to` (UTF-16 indexes), at most `limit`, and with an `l` in
        /// `flags` only the first that starts on each line: how many
        /// numbers a match takes, then for each where it and each of its
        /// groups start and end (-1 for a group that took no part), as
        /// the bytes of an `Int32Array` (QML's `ArrayBuffer`). Empty if
        /// `pattern` isn't valid.
        #[qinvokable]
        fn regex_matches(
            self: &System,
            text: &QString,
            pattern: &QString,
            flags: &QString,
            from: i32,
            to: i32,
            limit: i32,
        ) -> QByteArray;

        /// Where the last match of `pattern` in `text` that starts before
        /// `at` starts, then where the last of all does (looked for only
        /// without the first), -1 for none.
        #[qinvokable]
        fn regex_before(
            self: &System,
            text: &QString,
            pattern: &QString,
            flags: &QString,
            at: i32,
        ) -> QList_i32;

        /// The name of each group of `pattern`, the whole match (empty)
        /// first; empty for one without a name.
        #[qinvokable]
        fn regex_group_names(self: &System, pattern: &QString, flags: &QString) -> QStringList;

        /// Where the lines of `text` from the one that starts at `from` to
        /// the one `to` is in have misspelled words (see spell.rs), a
        /// start and an end each. `state` is what the first of them starts
        /// in (see `line_state`), `how` what the text is (a `spell::Text`:
        /// "prose", "markdown", "code", "comments" or "names"), and
        /// `names` whether file names are checked.
        #[qinvokable]
        fn misspelled(
            self: &System,
            text: &QString,
            from: i32,
            to: i32,
            state: i32,
            how: &QString,
            names: bool,
        ) -> QList_i32;

        /// Where the first misspelled word after `at` starts, or with
        /// `back` the last before it, going on from the text's other end,
        /// or -1 for none. `state` is what the text's first line starts
        /// in (see `line_state`).
        #[qinvokable]
        fn next_misspelled(
            self: &System,
            text: &QString,
            at: i32,
            back: bool,
            state: i32,
            how: &QString,
            names: bool,
        ) -> i32;

        /// What a QTextDocument's line that starts at `position` starts
        /// in, a comment or not (see native.h).
        #[qinvokable]
        unsafe fn line_state(self: &System, text_document: *mut QObject, position: i32) -> i32;

        /// What the misspelled `word` could be, the likeliest first (see
        /// `spell::suggestions`); `name` if it's a part of a name.
        #[qinvokable]
        fn spelling_suggestions(self: &System, word: &QString, name: bool) -> QStringList;

        /// The word, or the part of a name, with the character at `column`
        /// in `line`, as a start and an end, or nothing.
        #[qinvokable]
        fn word_at(self: &System, line: &QString, column: i32) -> QList_i32;

        /// Saves `word` (or a `/regular expression/`) among the user's
        /// words, as "right" or "wrong" (`how`), or takes it away
        /// ("forget"): `{ did, error }`, where `did` is "saved", "takenBack"
        /// (also of one right without it) or "" if it was so already.
        #[qinvokable]
        fn change_words(self: &System, word: &QString, how: &QString) -> QString;

        /// The file of the user's words, made if it isn't there yet, or
        /// empty if there's nowhere for it.
        #[qinvokable]
        fn words_file(self: &System) -> QString;

        /// Why a regular expression of the user's words is left out, or
        /// empty.
        #[qinvokable]
        fn words_error(self: &System) -> QString;

        /// The length of the longest hidden line, or 0 for none.
        #[qinvokable]
        unsafe fn longest_line(self: &System, text_document: *mut QObject) -> i32;

        /// The row and the column in it of `position`, as "row column", if
        /// it's in a hidden line, else "".
        #[qinvokable]
        unsafe fn long_line_spot(
            self: &System,
            text_document: *mut QObject,
            position: i32,
        ) -> QString;

        /// The position closest to `column` in row `row`, if the row is a
        /// hidden line's, else -1.
        #[qinvokable]
        unsafe fn long_line_position(
            self: &System,
            text_document: *mut QObject,
            row: i32,
            column: f64,
        ) -> i32;

        /// What to draw of the hidden lines in rows `first_row` to
        /// `last_row`, columns `first_column` up to `last_column`, as JSON
        /// runs `{ row, column, text, color, underline }`.
        #[qinvokable]
        unsafe fn long_line_runs(
            self: &System,
            text_document: *mut QObject,
            first_row: i32,
            last_row: i32,
            first_column: i32,
            last_column: i32,
        ) -> QString;

        /// Where the characters from `start` to `end`, of one row, are
        /// drawn, as JSON runs `{ start, end, left, right }` in the text's
        /// order: more than one where the text goes to the left (Hebrew,
        /// Arabic) and back (see native.h).
        #[qinvokable]
        unsafe fn visual_runs(
            self: &System,
            text_document: *mut QObject,
            start: i32,
            end: i32,
        ) -> QString;

        /// Keeps what changes in a TextEdit's `textDocument`, for
        /// `take_text_change`.
        #[qinvokable]
        unsafe fn watch_text_changes(self: &System, text_document: *mut QObject);

        /// What changed in the text of `textDocument` since this was last
        /// called, as from, removed and text: the text from `from`,
        /// `removed` long, became `text`. Empty if nothing did, or if not
        /// `with_text` (a change whose text is known).
        #[qinvokable]
        unsafe fn take_text_change(
            self: &System,
            text_document: *mut QObject,
            with_text: bool,
        ) -> QStringList;

        /// All of a TextEdit's text, as the changes above are of it: as its
        /// `text`, but with its no-break spaces, which that gives as
        /// spaces.
        #[qinvokable]
        unsafe fn whole_text(self: &System, text_edit: *mut QObject) -> QString;

        /// Whether a TextEdit's text is `text` as it is once it's put in:
        /// Qt makes a `\r` a line break, and gives the separators it keeps
        /// as `\n`s (see takeTextChange in native.h), and a no-break space
        /// is only one where it's kept (`nbsp`, see Editor.keepsNbsp).
        #[qinvokable]
        fn kept_as_is(self: &System, text: &QString, nbsp: bool) -> bool;

        /// Has a TextArea in a ScrollView leave scrolling to its cursor to
        /// its QML (see native.h).
        #[qinvokable]
        unsafe fn scroll_to_cursor_in_qml(self: &System, text_area: *mut QObject);

        /// Has a TextArea get an emoji from Windows' emoji panel as a key,
        /// as other characters come (see native.h).
        #[qinvokable]
        unsafe fn type_pairs_as_keys(self: &System, text_area: *mut QObject);

        /// Colors Koil's listing in a TextEdit's `textDocument`: each icon in
        /// `icon_colors` (icons and colors, alternating), or a pending
        /// entry's in `pending_icon_color`, the names of files that can be
        /// run in `executable_color`, and dirs in `directory_color`. No
        /// `directory_color` takes the colors away.
        #[qinvokable]
        unsafe fn set_listing_colors(
            self: &System,
            text_document: *mut QObject,
            icon_colors: &QStringList,
            pending_icon_color: &QString,
            executable_color: &QString,
            directory_color: &QString,
        );

        /// The lines of the listing in `textDocument` (numbers, from 0) whose
        /// entries applying would change, whose icons get the pending color,
        /// and those of files that can be run, whose names get theirs.
        #[qinvokable]
        unsafe fn set_entry_lines(
            self: &System,
            text_document: *mut QObject,
            pending_lines: &QStringList,
            executable_lines: &QStringList,
        );

        /// Colors the path field's `textDocument`: all of it in
        /// `directory_color`, and parts of it (a pattern's) over that: `spans`
        /// holds a start, a length and a color for each part.
        #[qinvokable]
        unsafe fn set_path_colors(
            self: &System,
            text_document: *mut QObject,
            directory_color: &QString,
            spans: &QStringList,
        );

        /// Colors spans of the lines of `textDocument`: `spans` holds a
        /// line (from 0), a start and a length in it (in UTF-16) and a
        /// color for each span, in that order. None takes the colors away.
        #[qinvokable]
        unsafe fn set_span_colors(self: &System, text_document: *mut QObject, spans: &QStringList);

        /// Colors a shell command's output in `textDocument`, as it's
        /// added to (see HelpPanel's addOutput): the first `drop` lines'
        /// colors go, then those from line `from` (-1 for none) are
        /// `spans`'s: for each, a line (from 0), a start and a length in
        /// it (in UTF-16), a color and a background (`""`, one of
        /// `palette`'s 16 by number, or `#rrggbb`) and a look (see
        /// `shell::Style`). `palette` has the 16 colors, then the text's
        /// and the background's.
        #[qinvokable]
        unsafe fn set_output_colors(
            self: &System,
            text_document: *mut QObject,
            palette: &QStringList,
            drop: i32,
            from: i32,
            spans: &QStringList,
        );

        /// Colors a file's `textDocument` (see syntax.rs): `colors` has a
        /// color for each kind of part, in the order of `SyntaxKind`.
        /// `icon_colors` (the scratchpad's), `directory_color` and
        /// `executable_color`
        /// are the listing's, as `set_listing_colors` takes them, for the
        /// lines that start with an icon. Neither colors nor icons take
        /// them away. `file` is its path, which says whether it can have
        /// block comments (see `syntax::State::first`).
        #[qinvokable]
        unsafe fn set_text_colors(
            self: &System,
            text_document: *mut QObject,
            colors: &QStringList,
            icon_colors: &QStringList,
            directory_color: &QString,
            executable_color: &QString,
            file: &QString,
        );

        /// Tells `set_text_colors` which lines (numbers, from 0) have an
        /// entry pasted with its ID, colored as the listing's, and which of
        /// those a file that can be run, whose name is green.
        #[qinvokable]
        unsafe fn set_text_entry_lines(
            self: &System,
            text_document: *mut QObject,
            entry_lines: &QStringList,
            executable_lines: &QStringList,
        );
    }

    impl cxx_qt::Threading for System {}
}

/// Names the signals web.cpp emits by name (`QMetaObject::invokeMethod`),
/// which nothing in Rust emits, so they aren't taken for dead code.
#[allow(dead_code)]
fn emitted_by_web_cpp(mut system: Pin<&mut qobject::System>) {
    system
        .as_mut()
        .clipboard_read(QString::default(), QString::default());
    system.storage_failed(QString::default());
}

#[derive(Default)]
pub struct SystemRust {
    /// The shell command running, if any.
    running: shell::Running,
    /// What the last one (but a filter) wrote, which vim's "! register
    /// holds (see `last_output`).
    written: std::cell::RefCell<Option<shell::Written>>,
}

/// A command still running as Koil quits ends with it.
impl Drop for SystemRust {
    fn drop(&mut self) {
        self.running.hang_up();
    }
}

/// Methods that hand a QML item (or its `textDocument`) to the C++ helper of
/// the same name in native.h.
macro_rules! forward {
    ($($name:ident($object:ident $(, $arg:ident: $type:ty)*) $(-> $result:ty)?;)*) => {$(
        #[doc = concat!(
            "# Safety\n\n`", stringify!($object), "` must be null or point to a live QObject."
        )]
        unsafe fn $name(&self, $object: *mut qobject::QObject $(, $arg: $type)*) $(-> $result)? {
            unsafe { ffi::$name($object.cast() $(, $arg)*) }
        }
    )*};
}

impl qobject::System {
    fn clipboard_text(&self) -> QString {
        ffi::clipboard_text()
    }

    fn clipboard_data(&self) -> QString {
        ffi::clipboard_data()
    }

    fn clipboard_files(&self) -> QStringList {
        ffi::clipboard_files()
    }

    fn shift_held(&self) -> bool {
        ffi::shift_held()
    }

    fn clipboard_cut(&self) -> bool {
        ffi::clipboard_cut()
    }

    fn set_clipboard_text(&self, text: &QString, data: &QString) {
        // Without what only stands for a character in the editor.
        match stored::unheld(&text.to_string()) {
            Cow::Borrowed(_) => ffi::set_clipboard_text(text, data),
            Cow::Owned(text) => ffi::set_clipboard_text(&QString::from(&text), data),
        }
    }

    fn read_web_clipboard(self: Pin<&mut Self>) {
        // SAFETY: the pointer is to this System, a live QObject, which
        // clipboardRead is emitted on (it's in its meta-object).
        #[cfg(target_os = "emscripten")]
        unsafe {
            ffi::read_web_clipboard(self.object())
        };
        #[cfg(not(target_os = "emscripten"))]
        let _ = self;
    }

    fn watch_web_storage(self: Pin<&mut Self>) {
        // SAFETY: as in read_web_clipboard, for storageFailed.
        #[cfg(target_os = "emscripten")]
        unsafe {
            ffi::watch_web_storage(self.object())
        };
        #[cfg(not(target_os = "emscripten"))]
        let _ = self;
    }

    /// This System as the QObject web.cpp emits its signals on.
    #[cfg(target_os = "emscripten")]
    fn object(self: Pin<&mut Self>) -> &mut cxx_qt::QObject {
        // SAFETY: the QObject is only used where it is.
        unsafe { Pin::into_inner_unchecked(self.upcast_pin()) }
    }

    fn monospace_families(&self) -> QStringList {
        ffi::monospace_families()
    }

    fn quick_look(&self, path: &QString, previewer: &QString) -> QString {
        let file = PathBuf::from(path.to_string());
        if let Some(why) = gone(&file) {
            return QString::from(why.as_str());
        }
        let shown = listing::show_path(&file);
        let looked = if cfg!(target_os = "macos") {
            match ffi::quick_look(path) {
                true => Ok(()),
                false => Err(format!("Quick Look can't show “{shown}”")),
            }
        } else {
            peek(&file, &previewer.to_string())
        };
        QString::from(looked.err().unwrap_or_default().as_str())
    }

    fn close_quick_look(&self) {
        #[cfg(windows)]
        close_quicklook();
        // Nothing but on macOS, as the next one.
        ffi::close_quick_look();
    }

    fn quick_look_shown(&self) -> bool {
        #[cfg(windows)]
        if quicklook_shown() {
            return true;
        }
        ffi::quick_look_shown()
    }

    fn nerd_font_family(&self) -> QString {
        ffi::nerd_font_family()
    }

    fn reveal(&self, path: &QString) -> QString {
        if cfg!(target_os = "emscripten") {
            return QString::from(NOT_ON_THE_WEB);
        }
        let path = PathBuf::from(path.to_string());
        let why = match gone(&path) {
            Some(why) => why,
            None => match reveal(&path) {
                Ok(()) => String::new(),
                Err(e) => format!("Can't show “{}”: {e}", listing::show_path(&path)),
            },
        };
        QString::from(why.as_str())
    }

    fn open_in_app(self: Pin<&mut Self>, path: &QString) -> QString {
        if cfg!(target_os = "emscripten") {
            return QString::from(NOT_ON_THE_WEB);
        }
        let path = PathBuf::from(path.to_string());
        if let Some(why) = gone(&path) {
            return QString::from(why.as_str());
        }
        let thread = self.qt_thread();
        thread::spawn(move || {
            if let Err(why) = open_in_app(&path) {
                let _ = thread.queue(move |system| system.open_failed(QString::from(&why)));
            }
        });
        QString::default()
    }

    fn apps_to_open(&self, path: &QString, name: &QString) -> QString {
        if cfg!(target_os = "emscripten") {
            return to_json(&json!({ "apps": [], "message": NOT_ON_THE_WEB }));
        }
        let path = PathBuf::from(path.to_string());
        let shown = listing::show_path(&path);
        let name = name.to_string();
        let name = name.trim();
        let found = match gone(&path) {
            Some(why) => Err(why),
            None => apps_to_open(&path).and_then(|apps| {
                if !name.is_empty() {
                    Ok(named(&apps, name))
                } else if apps.is_empty() {
                    Err(format!("No app opens “{shown}”"))
                } else {
                    Ok(apps)
                }
            }),
        };
        let (apps, message) = match found {
            Ok(apps) => (apps, String::new()),
            Err(why) => (Vec::new(), why),
        };
        to_json(&json!({ "apps": apps, "message": message }))
    }

    fn open_with(self: Pin<&mut Self>, path: &QString, app: &QString, name: &QString) -> QString {
        let path = PathBuf::from(path.to_string());
        if let Some(why) = gone(&path) {
            return QString::from(why.as_str());
        }
        let shown = listing::show_path(&path);
        let name = name.to_string();
        let failed = move |why: String| format!("Can't open “{shown}” with {name}: {why}");
        // `open -a` takes an app's path, as the list gives, or its name,
        // which Launch Services looks for, whatever it claims.
        #[cfg(target_os = "macos")]
        {
            let app = PathBuf::from(app.to_string());
            // which `open` would say with the whole NSError
            if app.is_absolute() && app.symlink_metadata().is_err() {
                return QString::from(failed("it isn't on disk any more".to_string()).as_str());
            }
            let thread = self.qt_thread();
            thread::spawn(move || {
                let opened = run_open(Command::new("open").arg("-a").arg(app).arg(&path));
                if let Err(why) = opened {
                    let why = failed(if why.starts_with("Unable to find application named") {
                        NO_APP.to_string()
                    } else {
                        why
                    });
                    let _ = thread.queue(move |system| system.open_failed(QString::from(&why)));
                }
            });
            QString::default()
        }
        // The shell's handler runs the app's own command, and doesn't wait
        // for it.
        #[cfg(windows)]
        {
            let _ = self;
            let why = ffi::open_with_app(&QString::from(path.to_string_lossy().as_ref()), app);
            if why.is_empty() {
                why
            } else {
                QString::from(failed(why.to_string()).as_str())
            }
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let _ = (self, app, failed);
            QString::from("Koil can't open a file with another app here")
        }
    }

    fn link_at(&self, line: &QString, column: i32, names: bool) -> QString {
        let found = usize::try_from(column)
            .ok()
            .and_then(|at| link::link_at(line.as_slice(), at, names));
        to_json(&found.map(|r| json!({ "start": r.start, "end": r.end })))
    }

    fn link_target(&self, text: &QString, dirs: &QStringList) -> QString {
        to_json(&link::target(&text.to_string(), &paths(dirs)))
    }

    fn default_shell(&self) -> QString {
        QString::from(shell::default_shell().as_str())
    }

    fn shells(&self) -> QString {
        to_json(&shell::shells())
    }

    fn load_shell_environment(&self) {
        shell::load_environment();
    }

    fn run_shell(self: Pin<&mut Self>, request: &QString) -> QString {
        if cfg!(target_os = "emscripten") {
            return to_json(&json!({ "line": "", "error": NOT_ON_THE_WEB }));
        }
        let started = serde_json::from_str::<shell::Request>(&request.to_string())
            .map_err(|e| e.to_string())
            .and_then(|request| shell::start(&request, &self.running));
        let (line, error) = match started {
            Ok((line, started)) => {
                let thread = self.qt_thread();
                let running = self.running.clone();
                let pace = started.pace.clone();
                thread::spawn(move || {
                    let mut ran = started.finish(&running, |output| {
                        pace.told();
                        let pace = pace.clone();
                        let _ = thread.queue(move |system| {
                            system.shell_output(to_json(&output));
                            pace.shown();
                        });
                    });
                    // Before Koil hears it's done, as `_` in the box reads it.
                    let written = ran.written.take();
                    let _ = thread.queue(move |system| {
                        if written.is_some() {
                            system.written.replace(written);
                        }
                        system.shell_done(to_json(&ran));
                    });
                });
                (line, String::new())
            }
            Err(error) => (String::new(), error),
        };
        to_json(&json!({ "line": line, "error": error }))
    }

    fn stop_shell(&self) {
        self.running.stop();
    }

    fn last_output(&self) -> QString {
        to_json(&match &*self.written.borrow() {
            Some(shell::Written::Text(text)) => json!({ "text": text }),
            Some(shell::Written::TooLong) => json!({ "tooLong": true }),
            Some(shell::Written::Binary) => json!({ "binary": true }),
            None => json!({}),
        })
    }

    fn same_string(&self, a: &QString, b: &QString) -> bool {
        let (a, b) = (a.as_slice(), b.as_slice());
        a.len() == b.len() && a.as_ptr() == b.as_ptr()
    }

    fn web(&self) -> bool {
        cfg!(target_os = "emscripten")
    }

    fn web_on_mac(&self) -> bool {
        #[cfg(target_os = "emscripten")]
        return ffi::web_on_mac();
        #[cfg(not(target_os = "emscripten"))]
        false
    }

    fn follow_browser_color_scheme(&self, on: bool) -> bool {
        #[cfg(target_os = "emscripten")]
        {
            ffi::follow_browser_color_scheme(on);
            on
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            let _ = on;
            false
        }
    }

    fn same_text(&self, a: &QString, b: &QString) -> bool {
        self.same_string(a, b) || a.as_slice() == b.as_slice()
    }

    fn regex_error(&self, pattern: &QString, flags: &QString) -> QString {
        ffi::regex_error(pattern, flags)
    }

    fn regex_matches(
        &self,
        text: &QString,
        pattern: &QString,
        flags: &QString,
        from: i32,
        to: i32,
        limit: i32,
    ) -> QByteArray {
        ffi::regex_matches(text, pattern, flags, from, to, limit)
    }

    fn regex_before(
        &self,
        text: &QString,
        pattern: &QString,
        flags: &QString,
        at: i32,
    ) -> QList<i32> {
        ffi::regex_before(text, pattern, flags, at)
    }

    fn regex_group_names(&self, pattern: &QString, flags: &QString) -> QStringList {
        ffi::regex_group_names(pattern, flags)
    }

    fn misspelled(
        &self,
        text: &QString,
        from: i32,
        to: i32,
        state: i32,
        how: &QString,
        names: bool,
    ) -> QList<i32> {
        let mut found = QList::default();
        let Some(how) = spelled(how, names) else {
            return found;
        };
        let text = text.as_slice();
        let from = usize::try_from(from).unwrap_or(0).min(text.len());
        let to = usize::try_from(to).unwrap_or(0);
        let state = State::from_number(state);
        let words = spell_words();
        for word in spell::misspelled(text, from, to, state, how, &words, &pattern_matches) {
            found.append(word.start as i32);
            found.append(word.end as i32);
        }
        found
    }

    fn next_misspelled(
        &self,
        text: &QString,
        at: i32,
        back: bool,
        state: i32,
        how: &QString,
        names: bool,
    ) -> i32 {
        let at = usize::try_from(at).unwrap_or(0);
        let state = State::from_number(state);
        spelled(how, names)
            .and_then(|how| {
                let words = spell_words();
                spell::next_misspelled(
                    text.as_slice(),
                    at,
                    back,
                    state,
                    how,
                    &words,
                    &pattern_matches,
                )
            })
            .map_or(-1, |word| word.start as i32)
    }

    fn spelling_suggestions(&self, word: &QString, name: bool) -> QStringList {
        let found = spell::suggestions(&word.to_string(), name, &spell_words());
        let mut list = QStringList::default();
        for word in found {
            list.append(QString::from(word.as_str()));
        }
        list
    }

    fn word_at(&self, line: &QString, column: i32) -> QList<i32> {
        let mut found = QList::default();
        let at = usize::try_from(column).ok();
        if let Some(word) = at.and_then(|at| spell::word_at(line.as_slice(), at, &spell_words())) {
            found.append(word.start as i32);
            found.append(word.end as i32);
        }
        found
    }

    fn change_words(&self, word: &QString, how: &QString) -> QString {
        let (word, how) = (word.to_string(), how.to_string());
        let word = word.strip_suffix(spell::WRONG).unwrap_or(&word);
        let why = match (spell::pattern(word), how.as_str()) {
            (Some(_), "wrong") => Some("can't be wrong: only words can".to_string()),
            (Some(pattern), "right") => why_no_pattern(pattern),
            _ => None,
        };
        if let Some(why) = why {
            return to_json(&json!({ "did": "", "error": format!("{word} {why}") }));
        }
        let mut words = spell_words();
        let done = match how.as_str() {
            "forget" => words.remove(word),
            "wrong" => words.add(&format!("{word}{}", spell::WRONG)),
            _ => words.add(word),
        };
        words.check_patterns(why_no_pattern);
        let did = match done {
            Ok(Change::Saved) => "saved",
            Ok(Change::TakenBack) => "takenBack",
            Ok(Change::Nothing) => "",
            Err(why) => {
                let error = format!("Can't save your words: {why}");
                return to_json(&json!({ "did": "", "error": error }));
            }
        };
        to_json(&json!({ "did": did, "error": "" }))
    }

    fn words_file(&self) -> QString {
        let file = spell_words().file();
        // As QML has the file shown, to tell it's this one.
        file.map(|path| path_string(&with_slashes(&path)))
            .unwrap_or_default()
    }

    fn words_error(&self) -> QString {
        QString::from(spell_words().error())
    }

    fn kept_as_is(&self, text: &QString, nbsp: bool) -> bool {
        // \r, a no-break space, the line and paragraph separators (U+2028
        // and U+2029) and the frame's start and end (U+FDD0 and U+FDD1). A
        // chunk at a time, each gone through whole, which the compiler does
        // many characters at once: a character at a time, a gigabyte took a
        // second.
        !text.as_slice().chunks(1 << 16).any(|chunk| {
            chunk.iter().fold(0u16, |found, &c| {
                found
                    | u16::from(c == 0x0d)
                    | u16::from(c == 0xa0 && !nbsp)
                    | u16::from((c | 1) == 0x2029)
                    | u16::from((c | 1) == 0xfdd1)
            }) != 0
        })
    }

    forward! {
        set_line_format(
            text_edit, line_height: f64, baseline: f64, right_margin: f64, listing: bool,
            long_length: i32
        );
        layout_width(text_document) -> f64;
        set_text(text_edit, text: &QString);
        follow_text_length(text_edit);
        redraw_text(text_edit);
        replace_text(text_edit, start: i32, end: i32, text: &QString);
        line_state(text_document, position: i32) -> i32;
        longest_line(text_document) -> i32;
        long_line_spot(text_document, position: i32) -> QString;
        long_line_position(text_document, row: i32, column: f64) -> i32;
        long_line_runs(
            text_document, first_row: i32, last_row: i32, first_column: i32, last_column: i32
        ) -> QString;
        visual_runs(text_document, start: i32, end: i32) -> QString;
        watch_text_changes(text_document);
        take_text_change(text_document, with_text: bool) -> QStringList;
        whole_text(text_edit) -> QString;
        scroll_to_cursor_in_qml(text_area);
        type_pairs_as_keys(text_area);
        set_listing_colors(
            text_document, icon_colors: &QStringList, pending_icon_color: &QString,
            executable_color: &QString, directory_color: &QString
        );
        set_entry_lines(
            text_document, pending_lines: &QStringList, executable_lines: &QStringList
        );
        set_path_colors(text_document, directory_color: &QString, spans: &QStringList);
        set_span_colors(text_document, spans: &QStringList);
        set_output_colors(
            text_document, palette: &QStringList, drop: i32, from: i32, spans: &QStringList
        );
        set_text_colors(
            text_document, colors: &QStringList, icon_colors: &QStringList,
            directory_color: &QString, executable_color: &QString, file: &QString
        );
        set_text_entry_lines(
            text_document, entry_lines: &QStringList, executable_lines: &QStringList
        );
        delete_when_closed(window);
        call_windows(window, method: &QString, argument: &QString);
        take_requests(window);
    }

    /// # Safety
    ///
    /// `window` must be null or point to a live QObject.
    unsafe fn set_unsaved(&self, window: *mut qobject::QObject, unsaved: bool) {
        #[cfg(target_os = "emscripten")]
        ffi::set_web_unsaved(unsaved);
        unsafe { ffi::set_unsaved(window.cast(), unsaved) }
    }

    /// # Safety
    ///
    /// `window` must be null or point to a live QObject.
    unsafe fn open_window(&self, window: *mut qobject::QObject, start: &QString) {
        unsafe { ffi::open_window(window.cast(), &QString::from(crate::MAIN_QML), start) }
    }

    fn answer_request(&self, id: i32, reply: &QString) {
        ffi::answer_request(id, reply);
    }
}

/// How QML's `how` and `names` have a text checked (see
/// `System::misspelled`), or None for not at all.
fn spelled(how: &QString, names: bool) -> Option<spell::How> {
    let text = spell::Text::named(&how.to_string())?;
    Some(spell::How { text, names })
}

/// The user's words, as their file has them now, without the regular
/// expressions there's something wrong with.
fn spell_words() -> MutexGuard<'static, spell::Words> {
    let mut words = spell::words();
    words.check_patterns(why_no_pattern);
    words
}

/// Where `pattern` matches `line`, for spell.rs, which has no Qt. A match
/// of nothing is none.
fn pattern_matches(pattern: &str, line: &[u16]) -> Vec<Range<usize>> {
    // Half a surrogate pair becomes one unit too, so the places stay.
    let line = QString::from(&String::from_utf16_lossy(line));
    let pattern = QString::from(pattern);
    let found = ffi::regex_matches(&line, &pattern, &QString::default(), 0, i32::MAX, i32::MAX);
    let (numbers, _) = found.as_slice().as_chunks::<4>();
    let numbers: Vec<i32> = numbers.iter().map(|&n| i32::from_ne_bytes(n)).collect();
    // How many numbers each match takes, then its start, its end and its
    // groups'.
    let Some((&width, matches)) = numbers.split_first() else {
        return Vec::new();
    };
    (matches.chunks_exact(width.max(2) as usize))
        .map(|m| m[0] as usize..m[1] as usize)
        .filter(|range| !range.is_empty())
        .collect()
}

/// What's wrong with `pattern`, a regular expression for words Koil
/// shouldn't check: it isn't one, or it matches all there is, which would
/// quietly turn the checking off.
fn why_no_pattern(pattern: &str) -> Option<String> {
    let error = ffi::regex_error(&QString::from(pattern), &QString::default()).to_string();
    if !error.is_empty() {
        return Some(format!("isn't a regular expression: {error}"));
    }
    let plain: Vec<u16> = "Every word here is an ordinary one"
        .encode_utf16()
        .collect();
    let found = pattern_matches(pattern, &plain);
    let all = (plain.iter().enumerate())
        .all(|(i, &u)| u == u16::from(b' ') || found.iter().any(|r| r.contains(&i)));
    all.then(|| {
        let off = listing::key(":set nospell");
        format!("matches every word ({off} turns the checking off)")
    })
}

/// Why `path` can't be shown or opened, if it's gone from disk.
fn gone(path: &Path) -> Option<String> {
    let shown = listing::show_path(path);
    (path.symlink_metadata().is_err()).then(|| format!("“{shown}” isn't on disk any more"))
}

/// The dirs PowerToys' Peek and QuickLook may be installed in (see
/// `previewers`).
#[derive(Debug, Default)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Places {
    /// `%LOCALAPPDATA%`, a per-user install's (PowerToys' from the Store
    /// too, whose installer it is).
    local: Option<PathBuf>,
    /// `%ProgramFiles%`, a machine-wide install's.
    programs: Option<PathBuf>,
    /// Where PowerToys' installer put it, as the list of installed programs
    /// says (see `powertoys_locations`): elsewhere, if it was told to.
    powertoys: Vec<PathBuf>,
    /// Scoop's dir, whose `apps\<app>\current` has what it installed
    /// (see `scoop_dir`).
    scoop: Option<PathBuf>,
}

/// Where PowerToys' Peek and QuickLook (QL-Win) are installed, which show a
/// file in full on Windows, as Quick Look does on macOS, in the order
/// they're tried: Peek for the user, for all, where PowerToys' installer
/// put it and from Scoop, and QuickLook for the user, for all and from
/// Scoop (see `Places`), Peek's before QuickLook's if `peek_first`, else
/// after them.
#[cfg_attr(not(windows), allow(dead_code))]
fn previewers(places: &Places, peek_first: bool) -> Vec<PathBuf> {
    // A part at a time, with the system's separators (`\` on Windows).
    let at = |dir: &Path, parts: &[&str]| {
        parts
            .iter()
            .fold(dir.to_path_buf(), |path, part| path.join(part))
    };
    let (local, programs, scoop) = (&places.local, &places.programs, &places.scoop);
    let peek = ["WinUI3Apps", PEEK];
    let installed = [local, programs]
        .into_iter()
        .flatten()
        .map(|dir| dir.join("PowerToys"));
    let scoops = scoop
        .iter()
        .map(|dir| at(dir, &["apps", "powertoys", "current"]));
    let dirs = installed
        .chain(places.powertoys.iter().cloned())
        .chain(scoops);
    let peeks = dirs.map(|dir| at(&dir, &peek));
    let quick_looks = [
        (local, &["Programs", "QuickLook", "QuickLook.exe"][..]),
        (programs, &["QuickLook", "QuickLook.exe"]),
        (scoop, &["apps", "quicklook", "current", "QuickLook.exe"]),
    ]
    .into_iter()
    .filter_map(|(dir, parts)| dir.as_ref().map(|dir| at(dir, parts)));
    match peek_first {
        true => peeks.chain(quick_looks).collect(),
        false => quick_looks.chain(peeks).collect(),
    }
}

/// Whether Space P tries Peek before QuickLook, as the previewer setting
/// (`chosen`) says: "peek", "quicklook", or else ("auto") as the user
/// seems to use them: QuickLook if it's running, as it's installed for this
/// alone and follows the cursor, else Peek if it's on (`peek_on`), else
/// QuickLook. Whichever is first, the other one is used if it's the only
/// one installed.
#[cfg_attr(not(windows), allow(dead_code))]
fn peek_first(
    chosen: &str,
    quicklook_runs: impl FnOnce() -> bool,
    peek_on: impl FnOnce() -> bool,
) -> bool {
    match chosen {
        "peek" => true,
        "quicklook" => false,
        _ => !quicklook_runs() && peek_on(),
    }
}

/// Whether the user has Peek on: PowerToys is running, and Peek is enabled
/// in its settings (the user's, in `local`, `%LOCALAPPDATA%`, wherever
/// PowerToys is installed). Ones that can't be read don't say it's off.
#[cfg(windows)]
fn peek_on(local: Option<&Path>) -> bool {
    let settings = local.map(|dir| dir.join(r"Microsoft\PowerToys\settings.json"));
    let settings = settings.and_then(|file| std::fs::read_to_string(file).ok());
    powertoys_running() && settings.is_none_or(|settings| peek_enabled(&settings))
}

/// Whether PowerToys' `settings` (its settings.json) have Peek enabled, as
/// it is unless it's turned off in its window.
#[cfg_attr(not(windows), allow(dead_code))]
fn peek_enabled(settings: &str) -> bool {
    let settings = serde_json::from_str::<serde_json::Value>(settings).unwrap_or_default();
    settings["enabled"]["Peek"] != false
}

/// Whether PowerToys runs in the user's session, by the mutex it holds so
/// that only one does (`POWERTOYS_MSI_MUTEX_NAME`, in its source).
#[cfg(windows)]
fn powertoys_running() -> bool {
    mutex_held(r"Local\PowerToys_Runner_MSI_InstanceMutex")
}

/// Whether there's a mutex called `name`, which is gone once the programs
/// that have it close.
#[cfg(windows)]
fn mutex_held(name: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED};
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: `name` ends with a NUL.
    let mutex = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
    if mutex.is_null() {
        // One of a program run as admin is there, but not Koil's to open.
        let why = io::Error::last_os_error().raw_os_error();
        return why == Some(ERROR_ACCESS_DENIED as i32);
    }
    // SAFETY: opened above.
    unsafe { CloseHandle(mutex) };
    true
}

/// The places to look in for this user (see `Places`).
#[cfg(windows)]
fn places() -> Places {
    let dir = |name: &str| std::env::var_os(name).map(PathBuf::from);
    Places {
        local: dir("LOCALAPPDATA"),
        programs: dir("ProgramFiles"),
        powertoys: powertoys_locations(),
        scoop: scoop_dir(dir("SCOOP"), dir("USERPROFILE")),
    }
}

/// Scoop's dir: `%SCOOP%` (`scoop`), where it was installed if not in the
/// user's profile (`profile`), else `scoop` there, its default; if it's
/// there.
#[cfg_attr(not(windows), allow(dead_code))]
fn scoop_dir(scoop: Option<PathBuf>, profile: Option<PathBuf>) -> Option<PathBuf> {
    (scoop.or_else(|| profile.map(|dir| dir.join("scoop")))).filter(|dir| dir.is_dir())
}

/// The name PowerToys has in the list of installed programs: the
/// bundle's, `PowerToys (Preview)`, and the MSI's, with `x64` after it.
#[cfg_attr(not(windows), allow(dead_code))]
const POWERTOYS_NAME: &str = "PowerToys";

/// Where PowerToys' installer put it, as the list of installed programs
/// (the Uninstall key's, for the user and for all) says: its
/// `InstallLocation`, which its `InstallFolder=` can make anywhere. Not
/// another user's (see `own_install`), which the machine's list may have.
#[cfg(windows)]
fn powertoys_locations() -> Vec<PathBuf> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RegCloseKey, RegEnumKeyExW,
        RegOpenKeyExW,
    };
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let uninstall = wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall");
    let profile = std::env::var("USERPROFILE").unwrap_or_default();
    let mut found: Vec<PathBuf> = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: `uninstall` ends with a NUL; `key` is closed below.
        if unsafe { RegOpenKeyExW(root, uninstall.as_ptr(), 0, KEY_READ, &mut key) } != 0 {
            continue;
        }
        for index in 0.. {
            // A key's name has 255 characters at most.
            let mut name = [0u16; 256];
            let mut length = name.len() as u32;
            use std::ptr::{null, null_mut};
            // SAFETY: `name` is `length` long; it's NUL-terminated after.
            let enumerated = unsafe {
                RegEnumKeyExW(
                    key,
                    index,
                    name.as_mut_ptr(),
                    &mut length,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            if enumerated != 0 {
                break;
            }
            let value = |value: &str| registry_string(key, &name, value);
            let named = value("DisplayName").is_some_and(|name| name.starts_with(POWERTOYS_NAME));
            let location = value("InstallLocation").filter(|_| named);
            if let Some(location) = location.filter(|dir| own_install(dir, &profile)) {
                let location = PathBuf::from(location);
                if !found.contains(&location) {
                    found.push(location);
                }
            }
        }
        // SAFETY: opened above.
        unsafe { RegCloseKey(key) };
    }
    found
}

/// The string `value` of `key`'s subkey `subkey` (NUL-terminated), if it
/// has one.
#[cfg(windows)]
pub fn registry_string(
    key: windows_sys::Win32::System::Registry::HKEY,
    subkey: &[u16],
    value: &str,
) -> Option<String> {
    use windows_sys::Win32::System::Registry::{RRF_RT_REG_SZ, RegGetValueW};
    let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let mut size = 0u32;
    use std::ptr::null_mut;
    // SAFETY: `subkey` and `value` end with a NUL; with no buffer, it says
    // how many bytes the string takes.
    let asked = unsafe {
        RegGetValueW(
            key,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut size,
        )
    };
    if asked != 0 || size == 0 {
        return None;
    }
    let mut data = vec![0u16; (size as usize).div_ceil(2)];
    // SAFETY: `data` has `size` bytes.
    let read = unsafe {
        RegGetValueW(
            key,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if read != 0 {
        return None;
    }
    let length = data
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(data.len());
    Some(String::from_utf16_lossy(&data[..length]))
}

/// Whether the install in `location` isn't another user's, in a profile
/// next to `profile` (this user's): a per-user install, which can be in
/// the machine's list too. Without a `profile`, it is.
#[cfg_attr(not(windows), allow(dead_code))]
fn own_install(location: &str, profile: &str) -> bool {
    // Lowercase, with `\` after, so `C:\Users\a` isn't in `C:\Users\ab`.
    let dir = |path: &str| {
        path.to_lowercase()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_string()
            + "\\"
    };
    let Some((users, _)) = profile
        .trim_end_matches(['\\', '/'])
        .rsplit_once(['\\', '/'])
    else {
        return true;
    };
    let location = dir(location);
    !location.starts_with(&dir(users)) || location.starts_with(&dir(profile))
}

/// PowerToys' Peek, the program (see `previewers`).
#[cfg_attr(not(windows), allow(dead_code))]
const PEEK: &str = "PowerToys.Peek.UI.exe";

/// The first PowerToys whose Peek shows a file it's given on its command
/// line (0.96, PowerToys' #38754): an older one takes the path for nothing
/// and runs on without a window, waiting for its shortcut.
#[cfg_attr(not(windows), allow(dead_code))]
const PEEK_SHOWS_PATHS: (u16, u16) = (0, 96);

/// The first of `previewers` that's installed and shows a path it's
/// given: not a Peek older than `PEEK_SHOWS_PATHS` (by `version`, a
/// program's major and minor version, as its file says; one it can't
/// read is tried), or else why there's none.
#[cfg_attr(not(windows), allow(dead_code))]
fn previewer(
    places: &Places,
    peek_first: bool,
    version: impl Fn(&Path) -> Option<(u16, u16)>,
) -> Result<PathBuf, String> {
    let mut old_peek = None;
    for program in previewers(places, peek_first) {
        if !program.is_file() {
            continue;
        }
        let name = program.file_name().unwrap_or_default();
        let peek = name.eq_ignore_ascii_case(PEEK);
        match version(&program) {
            Some(old) if peek && old < PEEK_SHOWS_PATHS => old_peek = old_peek.or(Some(old)),
            _ => return Ok(program),
        }
    }
    Err(match old_peek {
        Some((major, minor)) => {
            let (needed, needed_minor) = PEEK_SHOWS_PATHS;
            format!(
                "{} needs PowerToys {needed}.{needed_minor} or later, whose Peek shows a \
                 file it's given (this is {major}.{minor}): update it, or install QuickLook",
                listing::key("Space P")
            )
        }
        None => format!(
            "{} shows files with PowerToys' Peek or QuickLook: install one",
            listing::key("Space P")
        ),
    })
}

/// `program`'s major and minor version, as its file's version resource
/// says (Explorer's Properties > Details), if it has one.
#[cfg(windows)]
fn file_version(program: &Path) -> Option<(u16, u16)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
    };

    let name: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `name` ends with a NUL.
    let size = unsafe { GetFileVersionInfoSizeW(name.as_ptr(), std::ptr::null_mut()) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    // SAFETY: `data` is as long as said.
    if unsafe { GetFileVersionInfoW(name.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let root = [u16::from(b'\\'), 0];
    let mut fixed: *mut std::ffi::c_void = std::ptr::null_mut();
    let mut length = 0u32;
    // SAFETY: `data` is what GetFileVersionInfoW filled, and `root` ends
    // with a NUL; what `fixed` points to is in `data`.
    let found =
        unsafe { VerQueryValueW(data.as_ptr().cast(), root.as_ptr(), &mut fixed, &mut length) };
    if found == 0 || fixed.is_null() || (length as usize) < size_of::<VS_FIXEDFILEINFO>() {
        return None;
    }
    // SAFETY: checked above to be a whole VS_FIXEDFILEINFO, in `data`.
    let ms = unsafe { (*fixed.cast::<VS_FIXEDFILEINFO>()).dwFileVersionMS };
    Some(((ms >> 16) as u16, (ms & 0xffff) as u16))
}

/// QuickLook's package from the Microsoft Store (its family name), which
/// has no command of its own (no alias on the PATH), so it's started by
/// its app's ID (see `start_quicklook`).
#[cfg_attr(not(windows), allow(dead_code))]
const QUICKLOOK_PACKAGE: &str = "21090PaddyXu.QuickLook_egxr34yet59cg";

/// What QuickLook (running) is sent on its pipe to show `path`, opening its
/// window, or in the one it has open; or without one, to close it. Not
/// its `Switch`, which does nothing until the window is open, and takes the
/// place of an `Invoke` that just came before it.
#[cfg_attr(not(windows), allow(dead_code))]
fn quicklook_message(path: Option<&str>) -> String {
    match path {
        Some(path) => format!("QuickLook.App.PipeMessages.Invoke|{path}\n"),
        None => "QuickLook.App.PipeMessages.Close|\n".into(),
    }
}

/// QuickLook's window as Koil has it open: one for every window of
/// Koil's, as Quick Look's panel on macOS.
#[derive(Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
struct QuickLookApp {
    /// What Koil has it show, or none if Koil doesn't have it open.
    path: Option<String>,
    /// Its process, which the window is found by.
    process: u32,
    /// When it was last asked to show something.
    asked: Option<Instant>,
    /// Whether its window showed since it was opened (see
    /// `await_quicklook_window`).
    seen: bool,
    /// Whether it was started and doesn't listen yet (see
    /// `start_quicklook`), and is told what to show once it does.
    starting: bool,
}

/// How long QuickLook's window can take to open, when it's running.
#[cfg_attr(not(windows), allow(dead_code))]
const QUICKLOOK_OPENS: Duration = Duration::from_secs(5);

#[cfg_attr(not(windows), allow(dead_code))]
impl QuickLookApp {
    const fn new() -> Self {
        QuickLookApp {
            path: None,
            process: 0,
            asked: None,
            seen: false,
            starting: false,
        }
    }

    /// It's asked to show `path`, opening it if it isn't open.
    fn show(&mut self, path: &str, now: Instant) {
        if self.path.replace(path.into()).is_none() {
            self.seen = false;
        }
        self.asked = Some(now);
    }

    /// Whether it's open, by whether its process has its window showing
    /// (`visible`), which its own button and keys can close. Also while
    /// it opens, until `QUICKLOOK_OPENS` (it may not show a file at all,
    /// by its settings).
    fn is_open(&mut self, visible: impl FnOnce(u32) -> bool, now: Instant) -> bool {
        if self.path.is_none() || self.starting {
            return self.path.is_some();
        }
        if visible(self.process) {
            self.seen = true;
            return true;
        }
        let asked = |asked| now.saturating_duration_since(asked) < QUICKLOOK_OPENS;
        let opening = !self.seen && self.asked.is_some_and(asked);
        if !opening {
            self.path = None;
        }
        opening
    }
}

/// QuickLook, as Koil has it open.
#[cfg(windows)]
static QUICKLOOK: Mutex<QuickLookApp> = Mutex::new(QuickLookApp::new());

#[cfg(windows)]
fn quicklook() -> MutexGuard<'static, QuickLookApp> {
    QUICKLOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The pipe QuickLook listens on, whichever way it was installed: one for
/// each user, by their SID, as another user's may run too.
#[cfg(windows)]
fn quicklook_pipe() -> Option<String> {
    Some(format!(r"\\.\pipe\QuickLook.App.Pipe.{}", user_sid()?))
}

/// How long QuickLook can take to read a message, which it does at once
/// unless it hangs: Koil's window waits for it.
#[cfg(windows)]
const QUICKLOOK_READS: Duration = Duration::from_secs(1);

/// Sends QuickLook `message` (see `quicklook_message`) on its pipe, as
/// UTF-8, if it's running, and gives its process. NotFound if it isn't
/// running, or doesn't listen yet, and TimedOut if it doesn't read it.
#[cfg(windows)]
fn tell_quicklook(message: &str) -> io::Result<u32> {
    let pipe = quicklook_pipe().ok_or(io::ErrorKind::NotFound)?;
    tell(&pipe, message, QUICKLOOK_READS)
}

/// Writes `message` in `pipe`, and gives the process that has it, once
/// that read all of it: a pipe without a buffer, as QuickLook's, takes
/// nothing before, so a plain write waited until QuickLook ended. TimedOut
/// if it isn't read within `wait`.
#[cfg(windows)]
fn tell(pipe: &str, message: &str, wait: Duration) -> io::Result<u32> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{
        ERROR_IO_PENDING, ERROR_PIPE_BUSY, GetLastError, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, WriteFile};
    use windows_sys::Win32::System::IO::{
        CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
    };
    use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
    let deadline = Instant::now() + wait;
    let late = || io::Error::new(io::ErrorKind::TimedOut, "it doesn't answer");
    // Busy while it reads another's message, a moment, or for good if it
    // hangs since then.
    let file = loop {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).custom_flags(FILE_FLAG_OVERLAPPED);
        match options.open(pipe) {
            Err(why) if why.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                if Instant::now() > deadline {
                    return Err(late());
                }
                thread::sleep(Duration::from_millis(25));
            }
            opened => break opened?,
        }
    };
    let handle = file.as_raw_handle();
    let mut process = 0u32;
    // SAFETY: `file` is a pipe's open client end.
    unsafe { GetNamedPipeServerProcessId(handle, &mut process) };
    let mut rest = message.as_bytes();
    while !rest.is_empty() {
        let mut written = 0u32;
        // SAFETY: all zeros is one that starts at 0, with no event: the
        // file itself tells when it's done, as it has only this write.
        let mut state: OVERLAPPED = unsafe { std::mem::zeroed() };
        let length = u32::try_from(rest.len()).unwrap_or(u32::MAX);
        // SAFETY: `rest` and `state` live until the write is done, which is
        // waited for below, whatever comes of it.
        let started = unsafe {
            WriteFile(
                handle,
                rest.as_ptr(),
                length,
                std::ptr::null_mut(),
                &mut state,
            ) != 0
                || GetLastError() == ERROR_IO_PENDING
        };
        if !started {
            return Err(io::Error::last_os_error());
        }
        let left = deadline.saturating_duration_since(Instant::now());
        // SAFETY: as above.
        unsafe {
            if GetOverlappedResultEx(handle, &state, &mut written, left.as_millis() as u32, 0) == 0
            {
                let why = GetLastError();
                if why != WAIT_TIMEOUT {
                    return Err(io::Error::from_raw_os_error(why as i32));
                }
                CancelIoEx(handle, &state);
                // It may have been read just now.
                if GetOverlappedResult(handle, &state, &mut written, 1) == 0 {
                    return Err(late());
                }
            }
        }
        rest = &rest[(written as usize).min(rest.len())..];
    }
    Ok(process)
}

/// Whether QuickLook (`process`) has its window showing: its only visible
/// one whose title starts with its name ("QuickLook - file.txt"). One that
/// was pinned there, which stays as another opens, is one too.
#[cfg(windows)]
fn quicklook_visible(process: u32) -> bool {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct Search {
        process: u32,
        found: bool,
    }
    unsafe extern "system" fn check(window: HWND, search: LPARAM) -> i32 {
        // SAFETY: the Search that EnumWindows was given below, which
        // outlives it.
        let search = unsafe { &mut *(search as *mut Search) };
        let mut process = 0u32;
        // SAFETY: `window` is one EnumWindows found.
        unsafe { GetWindowThreadProcessId(window, &mut process) };
        // SAFETY: as above.
        if process == search.process && unsafe { IsWindowVisible(window) } != 0 {
            let mut title = [0u16; 32];
            // SAFETY: `title` is as long as said.
            let length = unsafe { GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) };
            let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
            search.found = title.starts_with("QuickLook");
        }
        // until it's found
        i32::from(!search.found)
    }
    let mut search = Search {
        process,
        found: false,
    };
    // SAFETY: `check` takes a Search, which is there until this returns.
    unsafe { EnumWindows(Some(check), &raw mut search as LPARAM) };
    search.found
}

/// Whether QuickLook is open, as Koil opened it.
#[cfg(windows)]
fn quicklook_shown() -> bool {
    quicklook().is_open(quicklook_visible, Instant::now())
}

/// Closes QuickLook's window, if Koil opened it, also as Koil quits.
#[cfg(windows)]
pub fn close_quicklook() {
    let mut app = quicklook();
    // One that's starting isn't told to show anything then.
    if app.path.take().is_some() && !app.starting {
        let _ = tell_quicklook(&quicklook_message(None));
    }
}

/// Shows `path` in QuickLook, opening its window or in the one that's open,
/// which leaves the keys to Koil: the one running, however it was
/// installed, else `program` or the Microsoft Store's, started first (see
/// `start_quicklook`). Whether there's one, or why it can't.
#[cfg(windows)]
fn show_in_quicklook(path: &str, program: Option<&Path>) -> Result<bool, String> {
    let mut app = quicklook();
    let opens = app.path.is_none();
    app.show(path, Instant::now());
    if app.starting {
        return Ok(true);
    }
    let shown = match tell_quicklook(&quicklook_message(Some(path))) {
        Ok(process) => {
            app.process = process;
            if opens {
                thread::spawn(await_quicklook_window);
            }
            return Ok(true);
        }
        Err(why) if why.kind() == io::ErrorKind::NotFound => {
            start_quicklook(program).map_err(|why| format!("Can't start QuickLook: {why}"))
        }
        Err(why) if why.kind() == io::ErrorKind::TimedOut => {
            Err("QuickLook doesn't answer: end it in Task Manager".to_string())
        }
        Err(why) => Err(format!("Can't show it in QuickLook: {why}")),
    };
    if shown == Ok(true) {
        app.starting = true;
        thread::spawn(await_quicklook);
    } else {
        app.path = None;
    }
    shown
}

/// Whether QuickLook runs in the user's session, whichever way it was
/// installed, by the mutex it holds so that only one does. It may not
/// listen yet.
#[cfg(windows)]
fn quicklook_running() -> bool {
    mutex_held(r"Local\QuickLook.App.Mutex")
}

/// Starts QuickLook, which doesn't listen: `program`, else the Microsoft
/// Store's, by its app's ID, as its Start menu item does
/// (`shell:AppsFolder`, Explorer's). Whether there's one. Not if it runs
/// already, as when it's just starting with Windows: a second one only
/// says that it does, in a box.
#[cfg(windows)]
fn start_quicklook(program: Option<&Path>) -> io::Result<bool> {
    if quicklook_running() {
        return Ok(true);
    }
    let mut command = match program {
        Some(program) => {
            let mut command = Command::new(program);
            // As it starts with Windows: without a notification that it did.
            command.arg("/autorun");
            command
        }
        None if package_installed(QUICKLOOK_PACKAGE) => {
            let mut command = Command::new("explorer");
            command.arg(format!(r"shell:AppsFolder\{QUICKLOOK_PACKAGE}!Main"));
            command
        }
        None => return Ok(false),
    };
    // Windows has no zombies: what it starts needn't be waited for.
    command.stdout(Stdio::null()).spawn()?;
    Ok(true)
}

/// Tells QuickLook what to show once it listens (some 4 s after it's
/// started): what Koil has it show by then, if it wasn't closed. On a
/// thread; not if it doesn't in 20 s.
#[cfg(windows)]
fn await_quicklook() {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        thread::sleep(Duration::from_millis(200));
        // Not held meanwhile: Koil's window asks for it at each key.
        let path = quicklook().path.clone();
        let told = tell_quicklook(&quicklook_message(path.as_deref()));
        let late = Instant::now() > deadline;
        if told.is_err() && !late {
            continue;
        }
        let mut app = quicklook();
        // The cursor moved on, or it was closed, as it was told.
        if told.is_ok() && app.path != path && !late {
            continue;
        }
        app.starting = false;
        match told {
            // Its window opens from now.
            Ok(process) => {
                app.process = process;
                app.asked = Some(Instant::now());
            }
            Err(_) => app.path = None,
        }
        break;
    }
    await_quicklook_window();
}

/// Waits for QuickLook's window, which it's told to open, so it's known
/// that it showed (`seen`): closed there before Koil asked about it, it
/// would count as still opening, and the cursor would open it again. On a
/// thread.
#[cfg(windows)]
fn await_quicklook_window() {
    while quicklook_shown() && !quicklook().seen {
        thread::sleep(Duration::from_millis(50));
    }
}

/// Whether a package of `family` (from the Microsoft Store) is installed
/// for the user.
#[cfg(windows)]
fn package_installed(family: &str) -> bool {
    use windows_sys::Win32::Storage::Packaging::Appx::GetPackagesByPackageFamily;
    let family: Vec<u16> = family.encode_utf16().chain([0]).collect();
    let (mut count, mut length) = (0u32, 0u32);
    let (names, buffer) = (std::ptr::null_mut(), std::ptr::null_mut());
    // SAFETY: `family` ends with a NUL; with no buffers, it only counts.
    unsafe { GetPackagesByPackageFamily(family.as_ptr(), &mut count, names, &mut length, buffer) };
    count > 0
}

/// The SID of the user Koil runs as (`S-1-5-21-…`).
#[cfg(windows)]
fn user_sid() -> Option<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: GetCurrentProcess's handle needn't be closed; `token` is.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let mut length = 0u32;
    // SAFETY: with no buffer, it says how long one must be.
    unsafe { GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut length) };
    // u64s, so it's aligned for the TOKEN_USER at its start.
    let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
    // SAFETY: `buffer` has `length` bytes.
    let read = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            length,
            &mut length,
        )
    };
    // SAFETY: `token` was opened above.
    unsafe { CloseHandle(token) };
    if read == 0 || (length as usize) < size_of::<TOKEN_USER>() {
        return None;
    }
    let mut text = std::ptr::null_mut();
    // SAFETY: GetTokenInformation filled `buffer` with a TOKEN_USER, whose
    // SID is in it too; the SID's text is freed with LocalFree.
    unsafe {
        let user = buffer.as_ptr().cast::<TOKEN_USER>();
        if ConvertSidToStringSidW((*user).User.Sid, &mut text) == 0 || text.is_null() {
            return None;
        }
        let length = (0..).take_while(|&at| *text.add(at) != 0).count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Some(sid)
    }
}

/// Space P away from macOS: `path` in PowerToys' Peek or QuickLook (see
/// `previewer`), the one the previewer setting (`chosen`) says first (see
/// `peek_first`), or in QuickLook if Koil has it open, as it follows the
/// cursor (see `show_in_quicklook`). Peek can't: it's started with the path,
/// without waiting for it, takes the keys, which close it (Esc), and can't
/// be told to show another. Why it can't, if it can't.
fn peek(path: &Path, chosen: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let path = path.to_string_lossy().replace('/', "\\");
        if quicklook_shown() {
            return show_in_quicklook(&path, None).map(drop);
        }
        let places = places();
        let peek_on = || peek_on(places.local.as_deref());
        let peek_first = peek_first(chosen, quicklook_running, peek_on);
        let found = previewer(&places, peek_first, file_version);
        let peek = (found.as_ref()).is_ok_and(|program| program.ends_with(PEEK));
        // A Peek that isn't first is only for when there's no QuickLook, also
        // not one running from elsewhere, nor the Store's.
        if !(peek && peek_first) {
            let program = found.as_deref().ok().filter(|_| !peek);
            if show_in_quicklook(&path, program)? {
                return Ok(());
            }
        }
        let program = found?;
        // Windows has no zombies: what it starts needn't be waited for.
        Command::new(&program)
            .arg(path)
            .stdout(Stdio::null())
            .spawn()
            .map(drop)
            .map_err(|why| format!("Can't start {}: {why}", program.display()))
    }
    #[cfg(not(windows))]
    {
        let _ = (path, chosen);
        Err("Koil can't show a file in full here".into())
    }
}

/// Shows `path` selected in the dir it's in, in Finder or Explorer, or
/// elsewhere opens that dir, without waiting for it.
fn reveal(path: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        command.arg("-R").arg(path);
        command
    };
    #[cfg(windows)]
    if !names::misread(path) && !explorer_reads(path) {
        return shell_select(path);
    }
    #[cfg(not(target_os = "macos"))]
    let mut command = file_manager(path, true);
    // Koil's stdout is the scratchpad's text with -p (see cli.rs).
    let mut child = command.stdout(Stdio::null()).spawn()?;
    // waited for, so it doesn't stay a zombie once it's done
    thread::spawn(move || child.wait());
    Ok(())
}

/// Opens `path` as a double-click in Finder or Explorer does, and waits for
/// the command (not for the app), so it's for a thread. The error is why it
/// failed, to show.
fn open_in_app(path: &Path) -> Result<(), String> {
    let shown = listing::show_path(path);
    #[cfg(target_os = "macos")]
    {
        run_open(Command::new("open").arg(path)).map_err(|why| {
            // which `open` says with the URL and the whole NSError
            if why.contains("kLSApplicationNotFoundErr") {
                format!("No app opens “{shown}”")
            } else {
                format!("Can't open “{shown}”: {why}")
            }
        })
    }
    // Explorer shows some folder instead of a file it can't be given.
    #[cfg(windows)]
    if names::misread(path) || !explorer_reads(path) {
        return shell_open(path).map_err(|why| format!("Can't open “{shown}”: {why}"));
    }
    // Explorer exits with 1 whatever happened (and asks which app itself),
    // and xdg-open's app can keep its output open, so only starting it is
    // checked.
    #[cfg(not(target_os = "macos"))]
    {
        // Not Koil's stdout, which is the scratchpad's text with -p: the
        // app would write in it, and keep a pipe reading it from ending.
        let mut child = file_manager(path, false)
            .stdout(Stdio::null())
            .spawn()
            .map_err(|e| format!("Can't open “{shown}”: {e}"))?;
        // so it doesn't stay a zombie once it's done
        let _ = child.wait();
        Ok(())
    }
}

/// Runs `command`, macOS's `open`, and waits for it (not for the app it
/// launches), so it's for a thread. The error is why it failed: the first
/// line of what it wrote, or else how it exited.
#[cfg(target_os = "macos")]
fn run_open(command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    match stderr.lines().next().map(str::trim) {
        Some(why) if !why.is_empty() => Err(why.to_string()),
        _ => Err(output.status.to_string()),
    }
}

/// Why the web version can't run a shell command, open a file in another
/// app (or list those that can), or show it in a file manager: a browser
/// runs no programs.
const NOT_ON_THE_WEB: &str = "The browser can't run other programs";

/// Why an app named but not listed can't open a file: the system found
/// none of that name (see `named`), as native.h's `openWithApp` says too.
#[cfg(target_os = "macos")]
const NO_APP: &str = "there's no app of that name";

/// An app that can open a file, as Finder's (Explorer's) Open With lists
/// it (see native.h's `appsToOpen`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct App {
    /// What the system calls it (Finder's name, without `.app`).
    pub name: String,
    /// Where it is, which opens the file with it (see `System::open_with`),
    /// or for one that isn't listed, as typed (see `named`).
    pub path: String,
    /// Whether it's the file's default app.
    #[serde(default)]
    pub default: bool,
    /// Where it is, as shown, if another app in the list has its name (two
    /// versions of one), to tell them apart; else "".
    #[serde(default)]
    pub place: String,
}

/// The apps that can open `path`, as `sorted_apps` puts them, or why Koil
/// can't tell.
fn apps_to_open(path: &Path) -> Result<Vec<App>, String> {
    let json = ffi::apps_to_open(&QString::from(path.to_string_lossy().as_ref())).to_string();
    if json.is_empty() {
        return Err("Koil can't tell which apps open a file here".to_string());
    }
    let apps = serde_json::from_str::<Vec<App>>(&json).map_err(|e| e.to_string())?;
    Ok(sorted_apps(apps))
}

/// `apps` as the list shows them: the default first, then by name (case
/// left out), each once (by its path), with where it is if another has its
/// name.
pub fn sorted_apps(apps: Vec<App>) -> Vec<App> {
    let mut kept: Vec<App> = Vec::new();
    for app in apps {
        match kept.iter_mut().find(|k| k.path == app.path) {
            Some(same) => same.default |= app.default,
            None => kept.push(app),
        }
    }
    kept.sort_by_cached_key(|app| (!app.default, app.name.to_lowercase(), app.path.clone()));
    let names: Vec<String> = kept.iter().map(|app| app.name.to_lowercase()).collect();
    for (i, app) in kept.iter_mut().enumerate() {
        let twin = names
            .iter()
            .enumerate()
            .any(|(j, n)| j != i && *n == names[i]);
        app.place = if twin {
            listing::show_path(Path::new(&app.path))
        } else {
            String::new()
        };
    }
    kept
}

/// The apps of `apps` that `name` names (case left out): those it's the
/// name or the path of, or else those whose names start with it, or else
/// those whose names have it. If none does, an app `name` is the name or
/// path of, which the system looks for as it opens the file (`open -a`,
/// ShellExecute; see `System::open_with`), as an app can open a file of a
/// type it doesn't claim.
pub fn named(apps: &[App], name: &str) -> Vec<App> {
    let typed = name;
    let name = name.to_lowercase();
    let tests: [&dyn Fn(&App) -> bool; 3] = [
        &|app| app.name.to_lowercase() == name || app.path.to_lowercase() == name,
        &|app| app.name.to_lowercase().starts_with(&name),
        &|app| app.name.to_lowercase().contains(&name),
    ];
    tests
        .iter()
        .map(|test| {
            apps.iter()
                .filter(|app| test(app))
                .cloned()
                .collect::<Vec<_>>()
        })
        .find(|found| !found.is_empty())
        .unwrap_or_else(|| {
            vec![App {
                name: typed.to_string(),
                path: typed.to_string(),
                default: false,
                place: String::new(),
            }]
        })
}

/// `path` as Explorer takes one: with `\` only, and not verbatim (`\\?\`),
/// as koil-core has one of 260 characters or more, for which Explorer
/// showed the Desktop. But one that Windows would read as another without it
/// (`x.`, see names.rs) stays so.
#[cfg(windows)]
fn for_explorer(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    if names::misread(path) {
        return text;
    }
    match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    }
}

/// Whether Explorer shows and opens the file at `path` when it's given it:
/// not one of 260 characters or more, for which it selects the folder it's
/// in, or shows that.
#[cfg(windows)]
fn explorer_reads(path: &Path) -> bool {
    const MAX_PATH: usize = 260;
    for_explorer(path).encode_utf16().count() < MAX_PATH
}

/// Runs `run` with COM on this thread, as the shell's functions need it.
#[cfg(windows)]
fn with_com<T>(run: impl FnOnce() -> T) -> T {
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
    };
    // SAFETY: left below, on the same thread, if it was entered.
    let entered = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    let result = run();
    if entered >= 0 {
        // SAFETY: as above.
        unsafe { CoUninitialize() };
    }
    result
}

/// Opens `path` in its default app by the shell itself, for one that
/// Explorer doesn't open (see [`explorer_reads`]), or whose name Windows
/// reads as another. For a thread, as it can take a while.
#[cfg(windows)]
fn shell_open(path: &Path) -> io::Result<()> {
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let file: Vec<u16> = for_explorer(path).encode_utf16().chain([0]).collect();
    // SAFETY: all zeros is one that asks for nothing yet.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    // No dialog if it fails, and all of it done on this thread, which ends.
    info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.lpFile = file.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    // SAFETY: `file` ends with a 0, and lives through the call.
    with_com(|| match unsafe { ShellExecuteExW(&mut info) } {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    })
}

/// Shows `path` selected in Explorer by the shell itself, for one that
/// Explorer doesn't take (see [`explorer_reads`]). On a thread, waited for
/// a moment (it takes some 300 ms), so an Explorer that hangs doesn't keep
/// Koil's window.
#[cfg(windows)]
fn shell_select(path: &Path) -> io::Result<()> {
    use windows_sys::Win32::UI::Shell::{ILFree, SHOpenFolderAndSelectItems, SHParseDisplayName};
    let file: Vec<u16> = for_explorer(path).encode_utf16().chain([0]).collect();
    let select = move || {
        let mut item = std::ptr::null_mut();
        let none = std::ptr::null_mut();
        // SAFETY: `file` ends with a 0; `item` is freed once it's shown.
        let result = unsafe {
            match SHParseDisplayName(file.as_ptr(), none, &mut item, 0, std::ptr::null_mut()) {
                0 => {
                    let shown = SHOpenFolderAndSelectItems(item, 0, std::ptr::null(), 0);
                    ILFree(item);
                    shown
                }
                why => why,
            }
        };
        match result {
            0.. => Ok(()),
            why => Err(io::Error::from_raw_os_error(why)),
        }
    };
    let (done, wait) = std::sync::mpsc::channel();
    thread::spawn(move || done.send(with_com(select)));
    wait.recv_timeout(Duration::from_secs(2)).unwrap_or(Ok(()))
}

/// Explorer (or elsewhere xdg-open) opening `path`, or with `select`,
/// showing it selected in the dir it's in (xdg-open opens that dir).
#[cfg(not(target_os = "macos"))]
fn file_manager(path: &Path, select: bool) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer reads its command line itself: the path quoted (after
        // the comma: Command would quote all of it).
        let path = for_explorer(path);
        let mut command = Command::new("explorer");
        command.raw_arg(format!(
            "{}\"{path}\"",
            if select { "/select," } else { "" }
        ));
        command
    }
    #[cfg(not(windows))]
    {
        let mut command = Command::new("xdg-open");
        command.arg(if select {
            path.parent().unwrap_or(path)
        } else {
            path
        });
        command
    }
}
