use std::io;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::time::SystemTime;

use cxx_qt::casting::{Downcast, Upcast};
use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList, QUrl};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::json;

use crate::convert::{Coalesced, path_string, paths, to_json};
#[cfg(target_os = "macos")]
use crate::install;
use crate::temp::TempDir;
use crate::{archive, cli, ffi, listing, remote, save, web};

/// Files the editor opens and saves, and the path on the command line.
#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type Document = super::DocumentRust;

        /// Emitted after a file was read successfully.
        #[qsignal]
        fn loaded(self: Pin<&mut Document>, path: QString, text: QString);

        /// Emitted for each file the system asks Koil to open, once
        /// `watch_file_opens` was called: macOS's Open With, which gives no
        /// path on the command line.
        #[qsignal]
        fn file_opened(self: Pin<&mut Document>, path: QString);

        /// Emitted for each request of "Open in Koil", once
        /// `watch_finder_service` was called: the macOS service, with what's
        /// selected in Finder (the first, if there are several), and with
        /// `file` if it isn't a folder (or is an app, which Finder shows as
        /// a file), whose folder then opens.
        #[qsignal]
        fn folder_requested(self: Pin<&mut Document>, path: QString, file: bool);

        /// On the web, opens the browser's picker of files (or of a folder,
        /// with `folder`), to bring what's picked into the dir `dir` (see
        /// `web::import`), which `imported` says once it's in. Nothing
        /// elsewhere.
        #[qinvokable]
        fn import_files(self: Pin<&mut Document>, dir: &QString, folder: bool);

        /// Emitted once what `import_files` picked is in its dir, with
        /// `{ paths, error }`: the paths made there (none if nothing was
        /// picked), or why it couldn't be.
        #[qsignal]
        fn imported(self: Pin<&mut Document>, result: QString);

        /// On the web, opens the browser's picker of files, for one file
        /// (shortcuts to import): `file_picked` then gives it, where the
        /// picker put it, as browsers give no paths. Nothing elsewhere.
        #[qinvokable]
        fn pick_file(self: Pin<&mut Document>);

        /// Emitted once `pick_file`'s picker closes, with `{ path, error }`:
        /// the file picked ("" if none was), or why it couldn't be read.
        #[qsignal]
        fn file_picked(self: Pin<&mut Document>, result: QString);

        /// On the web, has the page take the files and folders dropped on
        /// it (see web.h), which browsers give Qt no paths of: then
        /// `files_dropped` says they're ready for `import_dropped`, and
        /// `web_drag_changed` says when a drag of files is over the page.
        /// Nothing elsewhere, where Qt's DropArea gets the paths.
        #[qinvokable]
        fn watch_web_drops(self: Pin<&mut Document>);

        /// Emitted as a drag of files comes over the page (`on`) and
        /// leaves it.
        #[qsignal]
        fn web_drag_changed(self: Pin<&mut Document>, on: bool);

        /// Emitted once what was dropped on the page is read, with why it
        /// couldn't be, or "": then `import_dropped` brings it in, or
        /// `forget_dropped` drops it.
        #[qsignal]
        fn files_dropped(self: Pin<&mut Document>, error: QString);

        /// Brings what was dropped into the dir `dir` (see `web::import`),
        /// as `imported` gives an import: `{ paths, error }`.
        #[qinvokable]
        fn import_dropped(self: &Document, dir: &QString) -> QString;

        /// Deletes what was dropped, unbrought.
        #[qinvokable]
        fn forget_dropped(self: &Document);

        /// On the web, downloads `path` (from the dir `dir`, if relative; `~`
        /// is the home dir): a file as it is, a dir as a `.zip` of it (see
        /// `web::export`). Returns why it can't, or "".
        #[qinvokable]
        fn export_path(self: &Document, dir: &QString, path: &QString) -> QString;

        /// What's in the web's trash (see `web::trash_contents`), as
        /// `{ count, size }`: how many items, and the space their files
        /// take, as the listing shows a size.
        #[qinvokable]
        fn trash_contents(self: &Document) -> QString;

        /// Deletes what's in the web's trash for good (see
        /// `web::empty_trash`), and gives why it can't, or "".
        #[qinvokable]
        fn empty_trash(self: &Document) -> QString;

        /// Emitted when writing fails, with why.
        #[qsignal]
        fn failed(self: Pin<&mut Document>, message: QString);

        /// Emitted when the file `watch_file` watches may have changed on
        /// disk (see `file_change`), on the GUI thread, once for a burst of
        /// changes.
        #[qsignal]
        fn file_changed(self: Pin<&mut Document>);

        /// Emitted once `change_command` is done, with why it failed, or
        /// empty (also when the user cancelled macOS's password dialog).
        #[qsignal]
        fn command_changed(self: Pin<&mut Document>, error: QString);

        /// Reads the file `path`, and emits `loaded`; or else returns why it
        /// can't (empty if it could). It must be UTF-8, or UTF-16 after a BOM,
        /// which `save_file` then writes back the same way.
        #[qinvokable]
        fn open_file(self: Pin<&mut Document>, path: &QString) -> QString;

        /// Whether the file `path` is a zip that Koil shows as a folder (see
        /// `open_zip`), rather than one that's a document.
        #[qinvokable]
        fn is_zip(self: &Document, path: &QString) -> bool;

        /// What's at `at` in the zip `path` (see `archive::View`), as JSON,
        /// a folder's entries with `dirs_first` as `:set dirsfirst`; or else
        /// `{ error }`, why it can't be read.
        #[qinvokable]
        fn open_zip(
            self: Pin<&mut Document>,
            path: &QString,
            at: &QString,
            dirs_first: bool,
        ) -> QString;

        /// Has `file_opened` emitted from now on, here rather than by
        /// another window's Document (see main.qml's `onActiveChanged`).
        #[qinvokable]
        fn watch_file_opens(self: Pin<&mut Document>);

        /// Watches the file `path` (none, if it's empty) for `file_changed`.
        #[qinvokable]
        fn watch_file(self: Pin<&mut Document>, path: &QString);

        /// How the file `path` changed on disk since Koil last read or wrote
        /// it, as its size and the time it was modified tell: "changed",
        /// "gone", or "" if it didn't (or Koil read or wrote another one
        /// since), or the user was told of it (see `change_told`). The
        /// scratchpad's file (see `write_scratchpad`) is told apart, so
        /// writing it doesn't hide a change to the file kept under the
        /// scratchpad.
        #[qinvokable]
        fn file_change(self: &Document, path: &QString) -> QString;

        /// The user is told how the file `path` changed on disk (see
        /// `file_change`), which is told once: with `kept`, they keep their
        /// text over what's there now, so `save_file` may write over it.
        #[qinvokable]
        fn change_told(self: Pin<&mut Document>, path: &QString, kept: bool);

        /// Has `folder_requested` emitted from now on, here rather than by
        /// another window's Document; call it before the app runs, so the
        /// request that launched it comes. macOS only.
        #[qinvokable]
        fn watch_finder_service(self: Pin<&mut Document>);

        /// The shortcut of "Open in Koil" (see `folder_requested`), as
        /// macOS shows it (⌃⇧K). Empty if it has none or is off, outside an
        /// app bundle, or not on macOS.
        #[qinvokable]
        fn finder_service_shortcut(self: &Document) -> QString;

        /// What's where the `koil` command goes (see install.rs):
        /// "missing", "installed" (this Koil's), "otherKoil" (one moved, or
        /// another copy) or "other" (another program). Empty if not on
        /// macOS.
        #[qinvokable]
        fn command_status(self: &Document) -> QString;

        /// Installs the `koil` command for this Koil, or with `remove`,
        /// removes it, on another thread (macOS may ask for a password),
        /// then emits `command_changed`. macOS only.
        #[qinvokable]
        fn change_command(self: Pin<&mut Document>, remove: bool);

        /// Writes `text` to the file `path`, stored as the file opened last
        /// was, and returns "saved"; or "failed", once `failed` is emitted;
        /// or without `force`, "changed", writing nothing, if something else
        /// changed it on disk since Koil last read or wrote it (as
        /// `file_change` tells, whether or not the user was told), which
        /// would be lost. One that's gone is made again.
        #[qinvokable]
        fn save_file(
            self: Pin<&mut Document>,
            path: &QString,
            text: &QString,
            force: bool,
        ) -> QString;

        /// With `keep`, what Koil knows of the file shown, `path` (how it's
        /// stored, and how it was on disk), is kept while another one is
        /// shown over it, to go back to; else it's the file shown again.
        /// Meanwhile `save_file`, `file_change` and `change_told` still take
        /// it.
        #[qinvokable]
        fn keep_file(self: Pin<&mut Document>, path: &QString, keep: bool);

        /// Forgets the files kept (see `keep_file`) but for `files`.
        #[qinvokable]
        fn keep_only(self: Pin<&mut Document>, files: &QStringList);

        /// Writes `text`, which wasn't read from a file (the scratchpad's),
        /// to the file `path` as UTF-8; or else emits `failed`.
        #[qinvokable]
        fn save_new_file(self: Pin<&mut Document>, path: &QString, text: &QString) -> bool;

        /// The text of the small file `path` (shortcuts to import, see
        /// `SMALL`), as JSON `{ text }`, or `{ error }`: why it can't be
        /// read. It has nothing to do with the file shown.
        #[qinvokable]
        fn read_text(self: &Document, path: &QString) -> QString;

        /// Writes `text` to the file `path` as UTF-8 (shortcuts exported),
        /// and gives why it can't, or "". It has nothing to do with the
        /// file shown.
        #[qinvokable]
        fn write_text(self: &Document, path: &QString, text: &QString) -> QString;

        /// Writes `text` (the scratchpad's) to the scratchpad's own file, as
        /// UTF-8, for `%` in a shell command run there, and returns its
        /// path: `scratchpad.txt` in a dir of this Koil's in the temp dir,
        /// which goes when it quits. Or else emits `failed`, and returns
        /// "". A line break ends its last line, as vim writes one, so
        /// `echo hi >> %` writes a line of its own.
        #[qinvokable]
        fn write_scratchpad(self: Pin<&mut Document>, text: &QString) -> QString;

        /// The text in the scratchpad's file (see `write_scratchpad`), as a
        /// command left it, with what isn't text as `�`, like text piped in,
        /// and without the line break at its end if the scratchpad had
        /// none.
        #[qinvokable]
        fn read_scratchpad(self: &Document) -> QString;

        /// What the first window shows (see `cli::Start`), as the command
        /// line says, as JSON, with the scratchpad's text from stdin, which
        /// only the first call gets.
        #[qinvokable]
        fn startup(self: &Document) -> QString;

        /// Prints `text`, the scratchpad's as Koil quits (or its first
        /// window closes), if `-p` on the command line asked for it (see
        /// `cli::print_scratchpad`), once: not again after.
        #[qinvokable]
        fn print_scratchpad(self: &Document, text: &QString);

        /// The dir (or pattern) Koil lists when no path is given, as the
        /// Settings window's "Start in" `setting` has it: read from the home
        /// dir if it's relative (and doesn't start with `~`). Empty if the
        /// setting is, for the home dir.
        #[qinvokable]
        fn start_dir(self: &Document, setting: &QString) -> QString;

        /// `path` as the path field shows it, with `~` for the home dir.
        #[qinvokable]
        fn shown_path(self: &Document, path: &QString) -> QString;

        /// Whether `path` is a file (or a link to one), rather than a dir or
        /// nothing.
        #[qinvokable]
        fn is_file(self: &Document, path: &QString) -> bool;

        /// Whether `path` is a dir (or a link to one), which the listing
        /// shows with a `/` after its name.
        #[qinvokable]
        fn is_dir(self: &Document, path: &QString) -> bool;

        /// Whether the listing leaves out what's at `path` unless hidden
        /// entries are shown (see `listing::hidden`).
        #[qinvokable]
        fn is_hidden(self: &Document, path: &QString) -> bool;

        /// The dir `path` is in, as an absolute path.
        #[qinvokable]
        fn dir_of(self: &Document, path: &QString) -> QString;

        /// The home dir, which Koil lists when no path is given (and the
        /// Settings window doesn't say otherwise).
        #[qinvokable]
        fn home_dir(self: &Document) -> QString;

        #[qinvokable]
        fn url_to_path(self: &Document, url: &QUrl) -> QString;
    }

    impl cxx_qt::Threading for Document {}
}

#[derive(Default)]
pub struct DocumentRust {
    /// How the file opened last was stored.
    encoding: Encoding,
    /// The file Koil read or wrote last, which `file_change` tells changes
    /// of, and the scratchpad's file.
    known: Known,
    scratch_known: Known,
    /// The files kept under the one shown, to go back to (see `keep_file`).
    kept: Vec<Kept>,
    /// Watches the file shown, for `file_changed`.
    watcher: Option<FileWatcher>,
    /// For the scratchpad's file.
    temp_dir: TempDir,
    /// Whether the line break at the end of the scratchpad's file was added.
    scratch_break: bool,
    /// What the browser's picker is open for, while it is.
    picking: Option<Picking>,
}

/// A file kept under another one shown: what `DocumentRust` has of it.
struct Kept {
    path: PathBuf,
    encoding: Encoding,
    known: Known,
}

/// What the browser's picker was opened for.
#[cfg_attr(not(target_os = "emscripten"), allow(dead_code))]
enum Picking {
    /// Bringing what's picked into this dir (see `import_files`).
    Import(PathBuf),
    /// One file, for `file_picked` (see `pick_file`).
    File,
}

impl DocumentRust {
    /// Keeps what's known of the file shown, `path`, while another is.
    fn keep(&mut self, path: PathBuf) {
        let (encoding, known) = (self.encoding, std::mem::take(&mut self.known));
        self.kept.retain(|kept| kept.path != path);
        self.kept.push(Kept {
            path,
            encoding,
            known,
        });
    }

    /// The file `path`, if it was kept, is the one shown again.
    fn take_back(&mut self, path: &Path) {
        if let Some(at) = self.kept.iter().position(|kept| kept.path == path) {
            let kept = self.kept.remove(at);
            (self.encoding, self.known) = (kept.encoding, kept.known);
        }
    }

    /// How the file `path` is stored, and what Koil knows of it: the one
    /// shown, or one that's kept.
    fn of(&mut self, path: &Path) -> (Encoding, &mut Known) {
        let shown = (self.known.file.as_ref()).is_some_and(|(file, _)| file == path);
        match self.kept.iter_mut().find(|kept| kept.path == path) {
            Some(kept) if !shown => (kept.encoding, &mut kept.known),
            _ => (self.encoding, &mut self.known),
        }
    }

    /// The scratchpad's file (see `Document::write_scratchpad`).
    fn scratchpad_file(&mut self) -> io::Result<PathBuf> {
        Ok(self.temp_dir.path()?.join(SCRATCHPAD))
    }
}

/// A file as Koil read or wrote it last, which tells when something else
/// changed it on disk since.
#[derive(Debug, Default)]
struct Known {
    /// Which it is, and how it was then (None if it wasn't there), or how it
    /// was when the user chose to keep their text over it. None before any.
    file: Option<(PathBuf, Option<Stamp>)>,
    /// How it was when the user was told that it changed, if they were (see
    /// [`Known::tell`]).
    told: Option<Option<Stamp>>,
}

impl Known {
    /// Koil read or wrote the file `path`, which is as `stamp` says.
    fn set(&mut self, path: PathBuf, stamp: Option<Stamp>) {
        self.file = Some((path, stamp));
        self.told = None;
    }

    /// How the file `path` is on disk now (None if it's gone), if that isn't
    /// how Koil knows it. None for another file.
    fn changed(&self, path: &Path) -> Option<Option<Stamp>> {
        let (file, was) = self.file.as_ref()?;
        let now = (file == path).then(|| Stamp::of(path))?;
        (now != *was).then_some(now)
    }

    /// [`Known::changed`], if the user wasn't told of that yet.
    fn news(&self, path: &Path) -> Option<Option<Stamp>> {
        (self.changed(path)).filter(|now| self.told.as_ref() != Some(now))
    }

    /// The user is told how the file `path` changed, and with `kept`, they
    /// keep their text over what's there now.
    fn tell(&mut self, path: &Path, kept: bool) {
        match self.changed(path) {
            Some(now) if kept => self.set(path.to_path_buf(), now),
            Some(now) => self.told = Some(now),
            None => {}
        }
    }

    /// Writes `bytes` to the file `path` (see save.rs), unless something
    /// else changed it since, which would be lost: then false, and nothing
    /// is written, but with `force` it is.
    fn save(&mut self, path: &Path, bytes: &[u8], force: bool) -> io::Result<bool> {
        let changed = self.changed(path);
        // Gone, there's nothing to lose.
        if !force && changed.flatten().is_some() {
            return Ok(false);
        }
        let saved = save::write(path, bytes);
        // One that fails may have written what was there back (see save.rs),
        // which is no change of another's.
        let same = self.file.as_ref().is_some_and(|(file, _)| file == path) && changed.is_none();
        if saved.is_ok() || same {
            self.set(path.to_path_buf(), Stamp::of(path));
        }
        saved.map(|()| true)
    }
}

/// The name of the scratchpad's file.
const SCRATCHPAD: &str = "scratchpad.txt";

/// What tells that a file changed on disk: its size, and when it was
/// modified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    /// The file `path`'s, or None if it isn't there.
    pub fn of(path: &Path) -> Option<Stamp> {
        let metadata = std::fs::metadata(path).ok()?;
        Some(Stamp {
            len: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
}

/// Watches a file for changes on disk, through the dir it's in, as an app
/// may save it by writing another file and renaming that over it.
struct FileWatcher {
    path: PathBuf,
    _watcher: RecommendedWatcher,
}

impl FileWatcher {
    /// Watches `path`, emitting `file_changed` once for each burst of
    /// changes to it. None if it can't.
    fn new(path: PathBuf, thread: CxxQtThread<qobject::Document>) -> Option<FileWatcher> {
        // The web has no threads to watch on, and nothing but Koil changes
        // its disk.
        if cfg!(target_os = "emscripten") {
            return None;
        }
        // Links followed, as the changes name it.
        let target = std::fs::canonicalize(&path).ok()?;
        let dir = target.parent()?.to_path_buf();
        let changed = Coalesced::new(thread);
        let handler = move |event: notify::Result<notify::Event>| {
            let matters = match &event {
                Ok(event) => {
                    !matches!(event.kind, EventKind::Access(_))
                        && (event.need_rescan() || event.paths.contains(&target))
                }
                // Changes may have been missed.
                Err(_) => true,
            };
            if matters {
                changed.emit(|document| document.file_changed());
            }
        };
        let mut watcher = notify::recommended_watcher(handler).ok()?;
        watcher.watch(&dir, RecursiveMode::NonRecursive).ok()?;
        Some(FileWatcher {
            path,
            _watcher: watcher,
        })
    }
}

impl qobject::Document {
    fn open_file(mut self: Pin<&mut Self>, path: &QString) -> QString {
        let file = PathBuf::from(path.to_string());
        // Before it's read: a change after it is one.
        let stamp = Stamp::of(&file);
        match read(&path.to_string()) {
            Ok((text, encoding)) => {
                let mut rust = self.as_mut().rust_mut();
                rust.encoding = encoding;
                rust.known.set(file, stamp);
                // Not kept while QML shows it: a long file's is a gigabyte.
                let shown = QString::from(text.as_str());
                drop(text);
                self.loaded(path.clone(), shown);
                QString::default()
            }
            Err(message) => QString::from(message.as_str()),
        }
    }

    fn is_zip(&self, path: &QString) -> bool {
        archive::is_zip_file(Path::new(&path.to_string()))
    }

    fn open_zip(
        mut self: Pin<&mut Self>,
        path: &QString,
        at: &QString,
        dirs_first: bool,
    ) -> QString {
        let file = PathBuf::from(path.to_string());
        // Before it's read: a change after it is one.
        let stamp = Stamp::of(&file);
        match archive::view(&file, &at.to_string(), dirs_first) {
            Ok((view, encoding)) => {
                let mut rust = self.as_mut().rust_mut();
                // Save As writes a file's text as it was stored.
                rust.encoding = encoding;
                rust.known.set(file, stamp);
                to_json(&view)
            }
            Err(error) => to_json(&json!({ "error": error })),
        }
    }

    /// This Document as the QObject native.cpp emits its signals on.
    fn object(self: Pin<&mut Self>) -> &mut cxx_qt::QObject {
        // SAFETY: the QObject is only used where it is.
        unsafe { Pin::into_inner_unchecked(self.upcast_pin()) }
    }

    fn watch_file_opens(self: Pin<&mut Self>) {
        // SAFETY: the pointer is to this Document, a live QObject, which
        // fileOpened is emitted on (it's in its meta-object).
        unsafe { ffi::watch_file_opens(self.object()) };
    }

    fn import_files(self: Pin<&mut Self>, dir: &QString, folder: bool) {
        #[cfg(target_os = "emscripten")]
        {
            let mut this = self;
            // What a picker left, that was never brought in.
            let _ = std::fs::remove_dir_all(web::STAGING);
            this.as_mut().rust_mut().picking =
                Some(Picking::Import(PathBuf::from(dir.to_string())));
            // SAFETY: the pointer is to this Document, a live QObject, which
            // web.cpp hands back to web_files_picked.
            unsafe { ffi::pick_web_files(this.object(), &QString::from(web::STAGING), folder) };
        }
        #[cfg(not(target_os = "emscripten"))]
        let _ = (self, dir, folder);
    }

    fn pick_file(self: Pin<&mut Self>) {
        #[cfg(target_os = "emscripten")]
        {
            let mut this = self;
            let _ = std::fs::remove_dir_all(web::STAGING);
            this.as_mut().rust_mut().picking = Some(Picking::File);
            // SAFETY: as in import_files.
            unsafe { ffi::pick_web_files(this.object(), &QString::from(web::STAGING), false) };
        }
        #[cfg(not(target_os = "emscripten"))]
        let _ = self;
    }

    /// What the browser's picker gave, which `web_files_picked` calls:
    /// brings it in, and emits `imported`, or gives the file `pick_file`
    /// asked for, with `file_picked`.
    fn files_picked(mut self: Pin<&mut Self>, error: &str) {
        match self.as_mut().rust_mut().picking.take() {
            Some(Picking::Import(dir)) => {
                let result = imported(
                    match error {
                        "" => Ok(()),
                        error => Err(format!("Can't read what was picked: {error}")),
                    },
                    web::STAGING,
                    &dir,
                );
                self.imported(result);
            }
            Some(Picking::File) => {
                let picked = web::picked_file(Path::new(web::STAGING));
                let result = match error {
                    "" => json!({ "path": picked.unwrap_or_default(), "error": "" }),
                    error => {
                        json!({ "path": "", "error": format!("Can't read what was picked: {error}") })
                    }
                };
                self.file_picked(to_json(&result));
            }
            None => {}
        }
    }

    fn watch_web_drops(self: Pin<&mut Self>) {
        #[cfg(target_os = "emscripten")]
        {
            // What a drop left, that was never brought in.
            let _ = std::fs::remove_dir_all(web::DROPPED);
            // SAFETY: the pointer is to this Document, a live QObject, which
            // filesDropped and webDragChanged are emitted on.
            unsafe { ffi::watch_web_drops(self.object(), &QString::from(web::DROPPED)) };
        }
        #[cfg(not(target_os = "emscripten"))]
        let _ = self;
    }

    fn import_dropped(&self, dir: &QString) -> QString {
        imported(Ok(()), web::DROPPED, Path::new(&dir.to_string()))
    }

    fn forget_dropped(&self) {
        let _ = std::fs::remove_dir_all(web::DROPPED);
    }

    fn trash_contents(&self) -> QString {
        let (count, bytes) = web::trash_contents(&std::env::home_dir().unwrap_or_default());
        to_json(&json!({ "count": count, "size": listing::show_size(bytes) }))
    }

    fn empty_trash(&self) -> QString {
        let emptied = web::empty_trash(&std::env::home_dir().unwrap_or_default());
        QString::from(&emptied.map_or_else(
            |e| format!("Can't empty the trash: {e}"),
            |()| String::new(),
        ))
    }

    fn export_path(&self, dir: &QString, path: &QString) -> QString {
        let exported = web::export(Path::new(&dir.to_string()), &path.to_string());
        QString::from(exported.err().unwrap_or_default().as_str())
    }

    fn watch_file(self: Pin<&mut Self>, path: &QString) {
        let path = PathBuf::from(path.to_string());
        let thread = self.qt_thread();
        let mut rust = self.rust_mut();
        if rust.watcher.as_ref().is_some_and(|w| w.path == path) {
            return;
        }
        rust.watcher = None;
        if !path.as_os_str().is_empty() {
            rust.watcher = FileWatcher::new(path, thread);
        }
    }

    fn file_change(&self, path: &QString) -> QString {
        let path = PathBuf::from(path.to_string());
        let kept = self.kept.iter().map(|kept| &kept.known);
        let news = [&self.scratch_known, &self.known]
            .into_iter()
            .chain(kept)
            .find_map(|known| known.news(&path));
        QString::from(match news {
            Some(Some(_)) => "changed",
            Some(None) => "gone",
            None => "",
        })
    }

    fn change_told(self: Pin<&mut Self>, path: &QString, kept: bool) {
        let path = PathBuf::from(path.to_string());
        let mut rust = self.rust_mut();
        rust.of(&path).1.tell(&path, kept);
        rust.scratch_known.tell(&path, kept);
    }

    fn watch_finder_service(self: Pin<&mut Self>) {
        // SAFETY: the pointer is to this Document, a live QObject, which
        // folderRequested is emitted on (it's in its meta-object).
        unsafe { ffi::watch_finder_service(self.object()) };
    }

    fn finder_service_shortcut(&self) -> QString {
        ffi::finder_service_shortcut()
    }

    fn command_status(&self) -> QString {
        #[cfg(target_os = "macos")]
        if let Ok(exe) = this_exe() {
            let status = install::status(Path::new(install::COMMAND), &exe);
            return QString::from(status.name());
        }
        QString::default()
    }

    fn change_command(self: Pin<&mut Self>, remove: bool) {
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let error = change_command(remove);
            let _ = thread.queue(move |document| document.command_changed(QString::from(&error)));
        });
    }

    fn keep_file(self: Pin<&mut Self>, path: &QString, keep: bool) {
        let (mut rust, path) = (self.rust_mut(), PathBuf::from(path.to_string()));
        match keep {
            true => rust.keep(path),
            false => rust.take_back(&path),
        }
    }

    fn keep_only(self: Pin<&mut Self>, files: &QStringList) {
        let files = paths(files);
        (self.rust_mut().kept).retain(|kept| files.contains(&kept.path));
    }

    fn save_file(mut self: Pin<&mut Self>, path: &QString, text: &QString, force: bool) -> QString {
        let file = PathBuf::from(path.to_string());
        let encoding = self.as_mut().rust_mut().of(&file).0;
        QString::from(match self.write(path, &text.to_string(), encoding, force) {
            Some(true) => "saved",
            Some(false) => "changed",
            None => "failed",
        })
    }

    fn save_new_file(self: Pin<&mut Self>, path: &QString, text: &QString) -> bool {
        self.write(path, &text.to_string(), Encoding::Utf8, true) == Some(true)
    }

    fn read_text(&self, path: &QString) -> QString {
        to_json(&match read_small(&path.to_string()) {
            Ok(text) => json!({ "text": text }),
            Err(error) => json!({ "error": error }),
        })
    }

    fn write_text(&self, path: &QString, text: &QString) -> QString {
        let path = path.to_string();
        match save::write(Path::new(&path), text.to_string().as_bytes()) {
            Ok(()) => QString::default(),
            Err(err) => QString::from(cannot("save", &path, &err).as_str()),
        }
    }

    fn write_scratchpad(mut self: Pin<&mut Self>, text: &QString) -> QString {
        let mut rust = self.as_mut().rust_mut();
        let mut text = text.to_string();
        rust.scratch_break = !text.is_empty() && !text.ends_with('\n');
        if rust.scratch_break {
            text.push('\n');
        }
        // Not through `write`: the file `known` is may be kept under the
        // scratchpad, to go back to.
        let written = rust
            .scratchpad_file()
            .and_then(|path| std::fs::write(&path, encode(&text, Encoding::Utf8)).map(|()| path));
        match written {
            Ok(path) => {
                rust.scratch_known.set(path.clone(), Stamp::of(&path));
                path_string(&path)
            }
            Err(err) => {
                self.failed(QString::from(cannot("save", SCRATCHPAD, &err).as_str()));
                QString::default()
            }
        }
    }

    fn read_scratchpad(&self) -> QString {
        let file = self.temp_dir.made().map(|dir| dir.join(SCRATCHPAD));
        let bytes = file.and_then(|file| std::fs::read(file).ok());
        let text = decode_lossy(bytes.unwrap_or_default());
        let text = match self.scratch_break {
            true => text.strip_suffix('\n').unwrap_or(&text),
            false => &text,
        };
        QString::from(text)
    }

    /// Writes `text` to the file `path`, stored as `encoding` says, and
    /// returns whether it did (see `Known::save`); or else None, once it
    /// emitted `failed`.
    fn write(
        mut self: Pin<&mut Self>,
        path: &QString,
        text: &str,
        encoding: Encoding,
        force: bool,
    ) -> Option<bool> {
        let path = path.to_string();
        let bytes = encode(text, encoding);
        let file = Path::new(&path);
        let saved = (self.as_mut().rust_mut().of(file).1).save(file, &bytes, force);
        match saved {
            Ok(saved) => {
                if saved {
                    web::disk_changed();
                }
                Some(saved)
            }
            Err(err) => {
                self.failed(QString::from(cannot("save", &path, &err).as_str()));
                None
            }
        }
    }

    fn startup(&self) -> QString {
        let mut args = cli::ARGS.lock().unwrap();
        let start = args.start();
        args.text = None;
        to_json(&start)
    }

    fn print_scratchpad(&self, text: &QString) {
        if std::mem::take(&mut cli::ARGS.lock().unwrap().print) {
            cli::print_scratchpad(&text.to_string());
        }
    }

    fn start_dir(&self, setting: &QString) -> QString {
        QString::from(start_dir(setting.to_string()).as_str())
    }

    fn shown_path(&self, path: &QString) -> QString {
        QString::from(listing::with_tilde(&path.to_string()).as_str())
    }

    fn is_file(&self, path: &QString) -> bool {
        std::path::Path::new(&path.to_string()).is_file()
    }

    fn is_dir(&self, path: &QString) -> bool {
        std::path::Path::new(&path.to_string()).is_dir()
    }

    fn is_hidden(&self, path: &QString) -> bool {
        listing::hidden(std::path::Path::new(&path.to_string()))
    }

    fn dir_of(&self, path: &QString) -> QString {
        let path = std::path::absolute(path.to_string()).unwrap_or_default();
        let dir = path.parent().unwrap_or(&path);
        path_string(dir)
    }

    fn home_dir(&self) -> QString {
        path_string(&std::env::home_dir().unwrap_or_default())
    }

    fn url_to_path(&self, url: &QUrl) -> QString {
        url.to_local_file().unwrap_or_default()
    }
}

/// Installs the `koil` command for this Koil, or removes it, and returns
/// why it can't, or "" (also if the user cancels the password dialog).
fn change_command(remove: bool) -> String {
    #[cfg(target_os = "macos")]
    {
        let command = Path::new(install::COMMAND);
        let changed = if remove {
            install::remove(command)
        } else {
            this_exe().and_then(|exe| install::install(command, &exe))
        };
        let doing = if remove { "remove" } else { "install" };
        match changed {
            Ok(()) => String::new(),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => String::new(),
            Err(err) => format!("Can't {doing} the koil command: {err}"),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = remove;
        "Only Koil for macOS installs the koil command".to_string()
    }
}

/// Koil's own binary, as the `koil` command runs it.
#[cfg(target_os = "macos")]
fn this_exe() -> io::Result<std::path::PathBuf> {
    std::env::current_exe().and_then(std::fs::canonicalize)
}

/// Emits `file_opened(path)` on `document`, if it's a Document: what
/// native.cpp's watchFileOpens calls.
///
/// # Safety
///
/// `document` must point to a live QObject.
pub unsafe fn file_opened(document: *mut cxx_qt::QObject, path: &QString) {
    // SAFETY: the caller's.
    if let Some(document) = unsafe { as_document(document) } {
        document.file_opened(path.clone());
    }
}

/// Emits `folder_requested(path, file)` on `document`, if it's a Document:
/// what the macOS service (finder_mac.mm) calls.
///
/// # Safety
///
/// `document` must point to a live QObject.
pub unsafe fn folder_requested(document: *mut cxx_qt::QObject, path: &QString, file: bool) {
    // SAFETY: the caller's.
    if let Some(document) = unsafe { as_document(document) } {
        document.folder_requested(path.clone(), file);
    }
}

/// Names the signals web.cpp emits by name (`QMetaObject::invokeMethod`),
/// which nothing in Rust emits, so they aren't taken for dead code.
#[allow(dead_code)]
fn emitted_by_web_cpp(mut document: Pin<&mut qobject::Document>) {
    document.as_mut().web_drag_changed(false);
    document.files_dropped(QString::default());
}

/// What an import into `dir` of what's in `staging` (the picker's, or a
/// drop's) gives QML, as JSON `{ paths, error }`: the paths made there (none
/// if nothing came), or why it couldn't be, `read` being whether what came
/// could be read.
fn imported(read: Result<(), String>, staging: &str, dir: &Path) -> QString {
    let brought = read.and_then(|()| {
        web::import(Path::new(staging), dir)
            .map_err(|e| format!("Can't import into “{}”: {e}", listing::show_path(dir)))
    });
    if brought.is_err() {
        let _ = std::fs::remove_dir_all(staging);
    }
    to_json(&match brought {
        Ok(paths) => json!({ "paths": paths, "error": "" }),
        Err(error) => json!({ "paths": [], "error": error }),
    })
}

/// Brings what the browser's picker gave into the dir `document` (a
/// Document) asked for, and emits its `imported` (see `import_files`):
/// what web.cpp calls once the picker's files are read, with why they
/// couldn't be, if they couldn't.
///
/// # Safety
///
/// `document` must point to a live QObject.
pub unsafe fn web_files_picked(document: *mut cxx_qt::QObject, error: &QString) {
    // SAFETY: the caller's.
    if let Some(document) = unsafe { as_document(document) } {
        document.files_picked(&error.to_string());
    }
}

/// `object` as a Document, if it's one.
///
/// # Safety
///
/// `object` must point to a live QObject.
unsafe fn as_document<'a>(object: *mut cxx_qt::QObject) -> Option<Pin<&'a mut qobject::Document>> {
    // SAFETY: the caller's.
    unsafe { Pin::new_unchecked(&mut *object) }.downcast_pin::<qobject::Document>()
}

/// How a file's text is stored, so saving it writes it back the same way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Encoding {
    #[default]
    Utf8,
    /// UTF-8 after a BOM.
    Utf8Bom,
    /// UTF-16 after a BOM, little-endian: what Windows PowerShell 5 writes.
    Utf16Le,
    /// UTF-16 after a BOM, big-endian.
    Utf16Be,
}

impl Encoding {
    /// The bytes a file stored this way starts with.
    fn bom(self) -> &'static [u8] {
        match self {
            Encoding::Utf8 => &[],
            Encoding::Utf8Bom => &[0xef, 0xbb, 0xbf],
            Encoding::Utf16Le => &[0xff, 0xfe],
            Encoding::Utf16Be => &[0xfe, 0xff],
        }
    }

    /// How `bytes` are stored, by the BOM they start with, which is taken
    /// off them.
    pub(crate) fn take(bytes: &mut Vec<u8>) -> Encoding {
        let encoding = [Encoding::Utf8Bom, Encoding::Utf16Le, Encoding::Utf16Be]
            .into_iter()
            .find(|encoding| bytes.starts_with(encoding.bom()))
            .unwrap_or(Encoding::Utf8);
        bytes.drain(..encoding.bom().len());
        encoding
    }

    /// How two bytes make a unit of UTF-16, or None for UTF-8.
    pub(crate) fn unit(self) -> Option<fn([u8; 2]) -> u16> {
        match self {
            Encoding::Utf8 | Encoding::Utf8Bom => None,
            Encoding::Utf16Le => Some(u16::from_le_bytes),
            Encoding::Utf16Be => Some(u16::from_be_bytes),
        }
    }
}

/// The text of the file `path` and how it's stored, or why it can't be
/// read.
fn read(path: &str) -> Result<(String, Encoding), String> {
    let bytes = std::fs::read(path).map_err(|err| cannot("open", path, &err))?;
    decode(bytes).ok_or_else(|| cannot("open", path, &io::ErrorKind::InvalidData.into()))
}

/// How big a file `read_small` reads at most: shortcuts take a few KB, and
/// a big file picked by mistake mustn't keep Koil reading it.
const SMALL: u64 = 1 << 20;

/// The text of the file `path`, if it's no bigger than `SMALL`, or why it
/// can't be read.
fn read_small(path: &str) -> Result<String, String> {
    let size = std::fs::metadata(path)
        .map_err(|err| cannot("open", path, &err))?
        .len();
    if size > SMALL {
        return Err(cannot("open", path, &io::Error::other("it's over 1 MB")));
    }
    read(path).map(|(text, _)| text)
}

/// The text in `bytes` and how it's stored there: UTF-8, or UTF-16 after a
/// BOM (without one, UTF-16 can't be told from other bytes). None if it's
/// neither, like a picture.
pub(crate) fn decode(mut bytes: Vec<u8>) -> Option<(String, Encoding)> {
    let encoding = Encoding::take(&mut bytes);
    let text = match encoding.unit() {
        None => String::from_utf8(bytes).ok()?,
        // An odd byte at the end is half a unit.
        Some(_) if !bytes.len().is_multiple_of(2) => return None,
        Some(unit) => utf16(&bytes, unit).collect::<Result<_, _>>().ok()?,
    };
    Some((text, encoding))
}

/// The text in `bytes` as `decode` reads it, but with what isn't text as
/// `�` rather than none of it: for text piped in, which is given on purpose,
/// unlike a file, which may be a picture opened by mistake.
pub fn decode_lossy(mut bytes: Vec<u8>) -> String {
    match Encoding::take(&mut bytes).unit() {
        None => String::from_utf8(bytes)
            .unwrap_or_else(|err| String::from_utf8_lossy(err.as_bytes()).into_owned()),
        // An odd byte at the end is half a unit, which is dropped.
        Some(unit) => (utf16(&bytes, unit))
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect(),
    }
}

/// The characters of `bytes` read as UTF-16, each two of them made a unit
/// by `unit` (an odd one at the end left out).
fn utf16(
    bytes: &[u8],
    unit: fn([u8; 2]) -> u16,
) -> std::char::DecodeUtf16<impl Iterator<Item = u16>> {
    let (units, _) = bytes.as_chunks();
    char::decode_utf16(units.iter().map(move |&pair| unit(pair)))
}

/// `text` stored as `encoding` says, BOM and all.
fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
    let mut bytes = encoding.bom().to_vec();
    match encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => bytes.extend_from_slice(text.as_bytes()),
        Encoding::Utf16Le => bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes)),
        Encoding::Utf16Be => bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes)),
    }
    bytes
}

/// Why the file `path` can't be opened or saved (`doing`), as the status
/// line says it: by its name, since the listing (or the title) shows where
/// it is.
fn cannot(doing: &str, path: &str, err: &io::Error) -> String {
    let path = Path::new(path);
    let name = path.file_name().map_or_else(
        || listing::show_path(path),
        |name| name.to_string_lossy().into_owned(),
    );
    let why = match err.kind() {
        // What `read` says about a picture, say.
        io::ErrorKind::InvalidData => "it isn't UTF-8 text".to_string(),
        _ => err.to_string(),
    };
    format!("Can't {doing} `{name}`: {why}")
}

/// The path `arg` from the command line stands for. On Windows, Explorer's
/// "Open in Koil" quotes the folder (`"%V"`), and a drive's root, `"C:\"`,
/// comes as `C:"` (`\"` is a quote); a path can't have a quote in it.
fn command_line_path(arg: String) -> String {
    match arg.strip_suffix('"') {
        Some(path) if cfg!(windows) => format!("{path}\\"),
        _ => arg,
    }
}

/// The path `arg` from the command line, absolute from the dir Koil was
/// started in (see `absolute`); None if there's none.
pub fn given_path(arg: String) -> Option<String> {
    let arg = command_line_path(arg);
    Some(absolute(&std::env::current_dir().ok()?, arg))
}

/// See `Document::start_dir`.
fn start_dir(setting: String) -> String {
    if setting.is_empty() || setting == "~" || setting.starts_with("~/") {
        return setting;
    }
    absolute(&std::env::home_dir().unwrap_or_default(), setting)
}

/// `path` (from the command line, or a setting) made absolute from `dir`
/// (the dir Koil started in, or the home dir), by writing it after that dir
/// and a `/` (`koil_core::with_slashes`), so it keeps a trailing `/` (a
/// pattern's), `..` and `\` as written, which koil reads: on Windows
/// `std::path::absolute` would make every `/` a `\`, and `join` would put a
/// `\` before it, where koil doesn't end a pattern's base dir.
fn absolute(dir: &Path, path: String) -> String {
    let first = Path::new(&path).components().next();
    // A share's URL too (`smb://host/share`), which QML reaches.
    if matches!(first, Some(Component::Prefix(_) | Component::RootDir)) || remote::is_share(&path) {
        return path;
    }
    let dir = koil_core::with_slashes(dir).to_string_lossy().into_owned();
    listing::join_shown(dir, &path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("photo.jpg");
        std::fs::write(&path, [0xff, 0xd8, 0xff, 0xe0]).unwrap();
        let path = path.to_str().unwrap();
        assert_eq!(
            read(path),
            Err("Can't open `photo.jpg`: it isn't UTF-8 text".to_string())
        );
        std::fs::write(path, "text").unwrap();
        assert_eq!(read(path), Ok(("text".to_string(), Encoding::Utf8)));
    }

    #[test]
    fn test_read_small() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("shortcuts.json");
        let path = path.to_str().unwrap();
        assert!(
            read_small(path)
                .unwrap_err()
                .starts_with("Can't open `shortcuts.json`: ")
        );
        std::fs::write(path, "[]").unwrap();
        assert_eq!(read_small(path), Ok("[]".to_string()));
        std::fs::write(path, vec![b' '; SMALL as usize + 1]).unwrap();
        assert_eq!(
            read_small(path),
            Err("Can't open `shortcuts.json`: it's over 1 MB".to_string())
        );
    }

    /// A file kept under another is saved as it's stored, and what changed
    /// it on disk meanwhile is told, as if it was shown all along.
    #[test]
    fn test_kept_file() {
        let temp = tempfile::tempdir().unwrap();
        let (path, over) = (temp.path().join("a"), temp.path().join("b"));
        std::fs::write(&path, "read").unwrap();
        let mut rust = DocumentRust {
            encoding: Encoding::Utf16Le,
            ..Default::default()
        };
        rust.known.set(path.clone(), Stamp::of(&path));
        rust.keep(path.clone());
        // Another is opened over it.
        std::fs::write(&over, "over").unwrap();
        rust.encoding = Encoding::Utf8;
        rust.known.set(over.clone(), Stamp::of(&over));
        assert!(matches!(rust.of(&over).0, Encoding::Utf8));
        assert!(matches!(rust.of(&path).0, Encoding::Utf16Le));
        std::fs::write(&path, "theirs").unwrap();
        assert!(rust.of(&path).1.news(&path).is_some());
        assert!(!rust.of(&path).1.save(&path, b"mine", false).unwrap());
        assert!(rust.of(&over).1.save(&over, b"mine", false).unwrap());
        // Back to it.
        rust.take_back(&path);
        assert!(rust.kept.is_empty());
        assert!(matches!(rust.encoding, Encoding::Utf16Le));
        assert!(rust.known.news(&path).is_some());
        // One that isn't kept changes nothing.
        rust.take_back(&over);
        assert!(matches!(rust.encoding, Encoding::Utf16Le));
    }

    /// A save never loses what something else wrote, unless it's forced, or
    /// the user keeps theirs over it.
    #[test]
    fn test_changed_on_disk() {
        let temp = tempfile::tempdir().unwrap();
        let (path, other) = (temp.path().join("a"), temp.path().join("b"));
        let on_disk = || std::fs::read_to_string(&path).unwrap();
        let changed = |known: &Known| known.changed(&path).is_some();
        std::fs::write(&path, "read").unwrap();
        let mut known = Known::default();
        // Not read yet, it's none of its business.
        assert!(!changed(&known) && known.news(&path).is_none());
        known.set(path.clone(), Stamp::of(&path));
        assert!(!changed(&known));
        assert!(known.save(&path, b"mine", false).unwrap());
        // Its own saves aren't changes.
        assert!(!changed(&known));

        std::fs::write(&path, "another's").unwrap();
        assert!(known.news(&path).is_some());
        assert!(!known.save(&path, b"mine", false).unwrap());
        assert_eq!(on_disk(), "another's");
        // Told once, but a save still asks.
        known.tell(&path, false);
        assert!(known.news(&path).is_none());
        assert!(!known.save(&path, b"mine", false).unwrap());
        assert_eq!(on_disk(), "another's");
        // Changed again, it's told again.
        std::fs::write(&path, "another's, again").unwrap();
        assert!(known.news(&path).is_some());
        assert!(!known.save(&path, b"mine", false).unwrap());
        // Another file isn't it.
        assert!(known.news(&other).is_none());
        known.tell(&other, true);
        assert!(known.news(&path).is_some());
        // Forced, and then it's Koil's.
        assert!(known.save(&path, b"mine!", true).unwrap());
        assert_eq!(on_disk(), "mine!");
        assert!(!changed(&known));

        // Kept, it's written over what was there then, but nothing later.
        std::fs::write(&path, "one more").unwrap();
        known.tell(&path, true);
        assert!(!changed(&known));
        std::fs::write(&path, "and one more").unwrap();
        assert!(!known.save(&path, b"mine", false).unwrap());
        known.tell(&path, true);
        assert!(known.save(&path, b"mine", false).unwrap());
        assert_eq!(on_disk(), "mine");

        // Gone, it's told, and made again.
        std::fs::remove_file(&path).unwrap();
        assert_eq!(known.news(&path), Some(None));
        known.tell(&path, false);
        assert!(known.news(&path).is_none());
        assert!(known.save(&path, b"back", false).unwrap());
        assert_eq!(on_disk(), "back");
        // One that fails changes nothing of what's known: not which file it
        // is, nor that another changed it.
        let gone = temp.path().join("gone/a");
        assert!(known.save(&gone, b"mine", true).is_err());
        assert!(!changed(&known) && known.changed(&gone).is_none());
        std::fs::write(&path, "another's").unwrap();
        assert!(known.save(&gone, b"mine", true).is_err());
        assert!(changed(&known));
        known.tell(&path, true);
        // As Save As does, to any other file.
        std::fs::write(&other, "there").unwrap();
        assert!(known.save(&other, b"mine", false).unwrap());
        assert!(known.news(&path).is_none());
    }

    #[test]
    fn test_encodings() {
        let text = "héllo 🍄\r\n";
        for encoding in [
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
        ] {
            let bytes = encode(text, encoding);
            assert!(bytes.starts_with(encoding.bom()));
            assert_eq!(decode(bytes), Some((text.to_string(), encoding)));
        }
        assert_eq!(&encode("a", Encoding::Utf16Le), &[0xff, 0xfe, b'a', 0]);
        assert_eq!(&encode("a", Encoding::Utf16Be), &[0xfe, 0xff, 0, b'a']);
        // A BOM with nothing after it.
        assert_eq!(
            decode(vec![0xff, 0xfe]),
            Some((String::new(), Encoding::Utf16Le))
        );
        // UTF-16 without a BOM isn't read as UTF-16.
        assert_eq!(
            decode(vec![b'a', 0]),
            Some(("a\0".to_string(), Encoding::Utf8))
        );
        assert_eq!(decode(vec![0, 0xd8]), None);
        // An odd byte, and a lone surrogate.
        assert_eq!(decode(vec![0xff, 0xfe, b'a', 0, b'b']), None);
        assert_eq!(decode(vec![0xff, 0xfe, 0, 0xd8]), None);
    }

    #[test]
    fn test_decode_lossy() {
        assert_eq!(decode_lossy(b"text".to_vec()), "text");
        assert_eq!(decode_lossy(vec![0xff, 0xfe, b'a', 0]), "a");
        assert_eq!(decode_lossy(vec![b'a', 0xff, b'b']), "a\u{fffd}b");
        // A UTF-8 BOM isn't text, nor is half a UTF-16 unit.
        assert_eq!(
            decode_lossy(vec![0xef, 0xbb, 0xbf, b'a', 0xff]),
            "a\u{fffd}"
        );
        assert_eq!(decode_lossy(vec![0xff, 0xfe, b'a', 0, b'b']), "a");
        assert_eq!(
            decode_lossy(vec![0xfe, 0xff, 0xd8, 0, 0, b'a']),
            "\u{fffd}a"
        );
    }

    #[test]
    fn test_start_dir() {
        let home = std::env::home_dir().unwrap();
        let home = koil_core::with_slashes(&home)
            .to_string_lossy()
            .into_owned();
        for setting in ["", "~", "~/src", "~/src/*.rs", "/tmp"] {
            assert_eq!(start_dir(setting.to_string()), setting);
        }
        assert_eq!(start_dir("src".to_string()), format!("{home}/src"));
        assert_eq!(start_dir("../x".to_string()), format!("{home}/../x"));
        assert_eq!(start_dir("~x".to_string()), format!("{home}/~x"));
    }
}
