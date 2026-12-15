use std::io;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::time::{SystemTime, UNIX_EPOCH};

use cxx_qt::casting::{Downcast, Upcast};
use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList, QUrl};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::json;

use crate::convert::{Coalesced, path_string, to_json};
#[cfg(target_os = "macos")]
use crate::install;
use crate::{archive, cli, ffi, listing, remote, web};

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

        /// Unpacks what's at `places` (each as `open_zip`'s `at`) in the zip
        /// `path` for a shell command to run on (see `archive::unpack`), in
        /// a dir of its own next to the scratchpad's file, and gives where,
        /// as JSON, `{ paths, message }`, as `shell::Paths` (why it can't).
        #[qinvokable]
        fn unpack_zip(self: Pin<&mut Document>, path: &QString, places: &QStringList) -> QString;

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
        /// since). The scratchpad's file (see `write_scratchpad`) is told
        /// apart, so writing it doesn't hide a change to the file kept under
        /// the scratchpad. Each change is told once.
        #[qinvokable]
        fn file_change(self: Pin<&mut Document>, path: &QString) -> QString;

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
        /// was; or else emits `failed`.
        #[qinvokable]
        fn save_file(self: Pin<&mut Document>, path: &QString, text: &QString) -> bool;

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
    /// The file Koil read or wrote last, as it was then (none if it wasn't
    /// there), which `file_change` tells changes from, and the
    /// scratchpad's file as it was written last.
    known: Option<(PathBuf, Option<Stamp>)>,
    scratch_known: Option<(PathBuf, Option<Stamp>)>,
    /// Watches the file shown, for `file_changed`.
    watcher: Option<FileWatcher>,
    /// Koil's own dir in the temp dir, once it's made (see `temp_dir`), and
    /// how many times something was unpacked in it (see `unpack_zip`).
    temp_dir: Option<PathBuf>,
    unpacked: usize,
    /// Whether the line break at the end of the scratchpad's file was added.
    scratch_break: bool,
    /// What the browser's picker is open for, while it is.
    picking: Option<Picking>,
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
    /// The scratchpad's file (see `Document::write_scratchpad`).
    fn scratchpad_file(&mut self) -> io::Result<PathBuf> {
        Ok(self.temp_dir()?.join(SCRATCHPAD))
    }

    /// The dir for what shell commands are given that isn't on disk, made
    /// the first time, and taken away as the window goes: a new one, which
    /// only the user can read, so nothing else can be in its place (`/tmp`
    /// is everyone's on Linux).
    fn temp_dir(&mut self) -> io::Result<PathBuf> {
        if self.temp_dir.is_none() {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos());
            let dir = std::env::temp_dir().join(format!("koil-{}-{nanos}", std::process::id()));
            #[cfg_attr(not(unix), allow(unused_mut))]
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            builder.create(&dir)?;
            self.temp_dir = Some(dir);
        }
        Ok(self.temp_dir.clone().unwrap())
    }
}

impl Drop for DocumentRust {
    fn drop(&mut self) {
        if let Some(dir) = &self.temp_dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// The name of the scratchpad's file.
const SCRATCHPAD: &str = "scratchpad.txt";

/// What tells that a file changed on disk: its size, and when it was
/// modified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    /// The file `path`'s, or None if it isn't there.
    fn of(path: &Path) -> Option<Stamp> {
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
                rust.known = Some((file, stamp));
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
                rust.known = Some((file, stamp));
                to_json(&view)
            }
            Err(error) => to_json(&json!({ "error": error })),
        }
    }

    fn unpack_zip(mut self: Pin<&mut Self>, path: &QString, places: &QStringList) -> QString {
        let places: Vec<String> = (places.iter()).map(|place| place.to_string()).collect();
        let mut rust = self.as_mut().rust_mut();
        // A new one each time: a command before may have changed what it was
        // given, or an app it opened still has it.
        rust.unpacked += 1;
        let name = format!("zip-{}", rust.unpacked);
        let unpacked = (rust.temp_dir())
            .map_err(|why| format!("Can't make a dir to unpack it in: {why}"))
            .and_then(|dir| {
                archive::unpack(Path::new(&path.to_string()), &places, &dir.join(name))
            });
        to_json(&match unpacked {
            Ok(paths) => json!({ "paths": paths, "message": "" }),
            Err(message) => json!({ "paths": [], "message": message }),
        })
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

    fn file_change(self: Pin<&mut Self>, path: &QString) -> QString {
        let path = PathBuf::from(path.to_string());
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        let scratch = rust
            .scratch_known
            .as_ref()
            .is_some_and(|(file, _)| *file == path);
        let known = if scratch {
            &mut rust.scratch_known
        } else {
            &mut rust.known
        };
        let Some((known, was)) = known else {
            return QString::default();
        };
        let now = Stamp::of(&path);
        if *known != path || now == *was {
            return QString::default();
        }
        *was = now;
        QString::from(if now.is_some() { "changed" } else { "gone" })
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

    fn save_file(self: Pin<&mut Self>, path: &QString, text: &QString) -> bool {
        let encoding = self.encoding;
        self.write(path, &text.to_string(), encoding)
    }

    fn save_new_file(self: Pin<&mut Self>, path: &QString, text: &QString) -> bool {
        self.write(path, &text.to_string(), Encoding::Utf8)
    }

    fn read_text(&self, path: &QString) -> QString {
        to_json(&match read_small(&path.to_string()) {
            Ok(text) => json!({ "text": text }),
            Err(error) => json!({ "error": error }),
        })
    }

    fn write_text(&self, path: &QString, text: &QString) -> QString {
        let path = path.to_string();
        match std::fs::write(&path, text.to_string()) {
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
                rust.scratch_known = Some((path.clone(), Stamp::of(&path)));
                path_string(&path)
            }
            Err(err) => {
                self.failed(QString::from(cannot("save", SCRATCHPAD, &err).as_str()));
                QString::default()
            }
        }
    }

    fn read_scratchpad(&self) -> QString {
        let file = self.temp_dir.as_ref().map(|dir| dir.join(SCRATCHPAD));
        let bytes = file.and_then(|file| std::fs::read(file).ok());
        let text = decode_lossy(bytes.unwrap_or_default());
        let text = match self.scratch_break {
            true => text.strip_suffix('\n').unwrap_or(&text),
            false => &text,
        };
        QString::from(text)
    }

    /// Writes `text` to the file `path`, stored as `encoding` says; or else
    /// emits `failed`.
    fn write(mut self: Pin<&mut Self>, path: &QString, text: &str, encoding: Encoding) -> bool {
        let path = path.to_string();
        match std::fs::write(&path, encode(text, encoding)) {
            Ok(()) => {
                web::disk_changed();
                let path = PathBuf::from(path);
                let stamp = Stamp::of(&path);
                self.as_mut().rust_mut().known = Some((path, stamp));
                true
            }
            Err(err) => {
                self.failed(QString::from(cannot("save", &path, &err).as_str()));
                false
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
/// it is, and a long path would push why out of view.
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
