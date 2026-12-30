use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList};
use koil_core::apply::Undo;
use koil_core::{
    Action, Applied, Conflict, Id, KoilError, Pattern, Pending, Progress, Report, Settings, Sort,
    SortBy, Watched,
};
use notify::EventKind;
use notify::event::ModifyKind;
#[cfg(not(windows))]
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::archive;
use crate::convert::{Coalesced, from_json, path_string, paths, to_json};
use crate::ffi;
use crate::history::History;
use crate::index::{self, Indexes};
use crate::info::{self, Info};
use crate::link;
use crate::listing::{self, CopyLines, Hidden, Notes, Place, Steps};
use crate::pasted::{Pasted, all_moved, as_on_disk};
use crate::preview;
use crate::recent::{self, Recent};
use crate::sizes::{Measure, SizeOf, Sizes};
use crate::skips::{self, Skips};
#[cfg(windows)]
use crate::watch;
use crate::work::{self, BLOCKS_FOR, Newest, OnEsc};
use crate::{cloud, remote, shell, web};

/// Koil itself (koil-core): the dir or pattern that's open, the changes
/// written in its listings so far, and applying and undoing them. Takes and
/// gives the listing as the editor shows it (see listing.rs), with anything
/// structured as JSON.
#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, show_hidden)]
        #[qproperty(bool, gitignore)]
        #[qproperty(bool, regex)]
        #[qproperty(QString, sort)]
        #[qproperty(bool, sort_reverse)]
        #[qproperty(QString, find_sort)]
        #[qproperty(bool, find_sort_reverse)]
        #[qproperty(QString, find_skip)]
        #[qproperty(bool, dirs_first)]
        /// What Koil waits for, while it waits for work on a thread of its
        /// own (see `work::run`), like "Applying"; "" if it doesn't. Its
        /// calls that would change what the work changes do nothing then,
        /// but say it's busy.
        #[qproperty(QString, waiting)]
        /// Whether that changes the disk (an apply, an undo, a create), so
        /// it's waited for till it ends: Esc has it stop as soon as it can,
        /// where it only stops waiting for anything else.
        #[qproperty(bool, changes_disk)]
        type Koil = super::KoilRust;

        /// Emitted when something changed on disk that can change what
        /// `sync` finds (see `watch`), on the GUI thread, soon after.
        #[qsignal]
        fn changed_on_disk(self: Pin<&mut Koil>);

        /// Emitted when the last `sync` is done, if it wasn't at once, on
        /// the GUI thread.
        #[qsignal]
        fn synced(self: Pin<&mut Koil>);

        /// What `check` found in the listing given to it last, which it
        /// couldn't give at once, as it gives it, on the GUI thread.
        #[qsignal]
        fn checked(self: Pin<&mut Koil>, found: QString);

        /// The parts of the pattern in the path field `line`, given to
        /// `path_syntax` last, which that couldn't give at once, as it gives
        /// them, on the GUI thread.
        #[qsignal]
        fn path_colored(self: Pin<&mut Koil>, line: QString, syntax: QString);

        /// What the words given to `find` last find in `dir`, which that
        /// couldn't give at once, as it gives them, on the GUI thread.
        #[qsignal]
        fn found(self: Pin<&mut Koil>, dir: QString, words: QString, found: QString);

        /// The dir given to `prepare_find` was walked again, in place of a
        /// walk of it that `find` found words in meanwhile, which can find
        /// them again.
        #[qsignal]
        fn find_indexed(self: Pin<&mut Koil>);

        /// What `find_skips` was asked for last: a `skips::Skips`, as JSON,
        /// on the GUI thread.
        #[qsignal]
        fn skips_found(self: Pin<&mut Koil>, skips: QString);

        /// What `info` was asked for last, of `path`, which it couldn't give
        /// at once, as it gives it, on the GUI thread; not once it's closed
        /// (see `info_closed`).
        #[qsignal]
        fn info_read(self: Pin<&mut Koil>, path: QString, info: QString);

        /// What `pasted_looks` was asked for last, of the IDs `ids` (a line
        /// each), which it couldn't give at once, as it gives it, on the GUI
        /// thread.
        #[qsignal]
        fn pasted_looked(self: Pin<&mut Koil>, ids: QString, looks: QString);

        /// What `read_preview` read of `path`: a `preview::Preview`, as
        /// JSON, on the GUI thread.
        #[qsignal]
        fn preview_read(self: Pin<&mut Koil>, path: QString, preview: QString);

        /// Watches what's open, and the dirs of changes made in other
        /// listings, for `changedOnDisk` (see `koil_core::Koil::watched`),
        /// and the dirs whose sizes are kept (see `Sizes::watches`). Call
        /// it after anything that may change them.
        #[qinvokable]
        fn watch(self: Pin<&mut Koil>);

        /// Keeps what's pending elsewhere than in the listing (in others, or
        /// under names it doesn't show, as `dir/a`), for `back_elsewhere`,
        /// and gives its number, that of the same if it was kept (see
        /// koil-core's `Koil::keep_elsewhere`).
        #[qinvokable]
        fn keep_elsewhere(self: Pin<&mut Koil>) -> i32;

        /// Has what `keep_elsewhere` kept as `kept` pending elsewhere again,
        /// as vim's undo gave the listing the text from then: the next
        /// `update` reads it so.
        #[qinvokable]
        fn back_elsewhere(self: Pin<&mut Koil>, kept: i32);

        /// Forgets what `keep_elsewhere` kept, as a listing is shown whose
        /// undo history starts over.
        #[qinvokable]
        fn forget_elsewhere(self: Pin<&mut Koil>);

        /// Reads what's open from disk again, to follow what changed there
        /// in the listing `text` (with `hidden`), as the user has it now,
        /// while they go on (on a thread; `work::run` would drop what they
        /// type). `steps` are vim's undo steps of it (JSON, as
        /// `listing::Steps`), if it has any, which then go on from what's
        /// on disk now. True if that's done at once, else `synced` is emitted
        /// once it is: then `take_sync` gives it. The last one, if it isn't
        /// done yet, is stopped.
        #[qinvokable]
        fn sync(self: Pin<&mut Koil>, text: &QString, hidden: &QString, steps: &QString) -> bool;

        /// Takes what the last `sync` read as what Koil shows, and returns
        /// how the listing it was given changes to show it, as
        /// `listing::Synced`: only if that's still what the listing is. ""
        /// if Koil changed since `sync`, which must then read it again.
        #[qinvokable]
        fn take_sync(self: Pin<&mut Koil>) -> QString;

        /// Stops what the last `sync` reads, as the listing it was given
        /// changed: it's read for nothing.
        #[qinvokable]
        fn stop_sync(self: Pin<&mut Koil>);

        /// Takes the other way in `conflicts` (a `listing::Question`'s, as
        /// JSON), and returns how the listing `text` (with `hidden`) changes
        /// for it, as `listing::Merge`.
        #[qinvokable]
        fn resolve(
            self: Pin<&mut Koil>,
            text: &QString,
            hidden: &QString,
            conflicts: &QString,
        ) -> QString;

        /// Opens `location`, a dir or a pattern (see `Koil::open`), with the
        /// settings, dropping the listing shown so far (see `update` for
        /// keeping it). Returns `{ ok, message }`.
        #[qinvokable]
        fn open(self: Pin<&mut Koil>, location: &QString) -> QString;

        /// Has koil take the settings, if it hasn't them, reading what's
        /// open again with them: for a listing shown anew, as nothing of
        /// the text before is read (`update` reads it with the settings it
        /// was shown with first), like back from a file, where `:set`
        /// updates nothing (a pattern is read again as `:set regex` says,
        /// see `listing::rereads`). Returns what to tell: something else
        /// is open now (the open dir is gone), or it can't be read.
        #[qinvokable]
        fn take_settings(self: Pin<&mut Koil>) -> QString;

        /// The listing of what's open: `{ path, text, hidden, names, colors,
        /// infos, busy, changed }` (see `listing::Rendered`). Counts the sizes of its
        /// dirs, when it's sorted by size (see `dirSizes`). On a share, the
        /// disk is asked about its entries on the work's thread, and once
        /// the user stops waiting, they're shown without that.
        #[qinvokable]
        fn render(self: Pin<&mut Koil>) -> QString;

        /// How the listing `text`, whose icons hide `hidden`, and `steps`,
        /// vim's undo steps of it (JSON, see `listing::Steps`), change for
        /// what changed on disk since it was shown or synced, before the
        /// one last rendered takes its place (see `listing::changed_since`,
        /// also for `restored`): `{ edits, colors, steps }`, or "" if
        /// nothing did.
        #[qinvokable]
        fn follow(
            self: &Koil,
            text: &QString,
            hidden: &QString,
            steps: &QString,
            restored: bool,
        ) -> QString;

        /// What's shown after the lines of the dirs whose sizes are being
        /// counted, as far as they are, and which still are: `{ infos, busy
        /// }` (see `listing::Notes`), for the dirs of the last `render` or
        /// `sync`.
        #[qinvokable]
        fn dir_sizes(self: &Koil) -> QString;

        /// What's shown after the lines that are times, as they are now:
        /// `{ infos }` (see `listing::Notes`), for the entries of the last
        /// `render` or `sync`. A time says how long ago it was (`5 min
        /// ago`), so the listing asks again as time goes on.
        #[qinvokable]
        fn times(self: &Koil) -> QString;

        /// The parts of the pattern in the path field `line` to color, as a
        /// list of `listing::Span`: none unless it has one. As `check`, it
        /// gives "" if a share takes a while to say which dirs there are, and
        /// `path_colored` then gives them.
        #[qinvokable]
        fn path_syntax(self: &Koil, line: &QString) -> QString;

        /// What `words` would find in `dir` (see `listing::Finds`), as
        /// they're typed: the first of it, as `listing::Found`. It's looked
        /// for on a thread, in the walk of `dir` (see index.rs, which waits
        /// for it), and if that takes more than a moment, this gives "",
        /// and `found` gives it later; what was looked for before is
        /// stopped.
        #[qinvokable]
        fn find(self: Pin<&mut Koil>, dir: &QString, words: &QString) -> QString;

        /// Words are about to be typed to find in `dir`: it's walked for
        /// `find` (see index.rs), on a thread, unless it just was.
        #[qinvokable]
        fn prepare_find(self: Pin<&mut Koil>, dir: &QString);

        /// Looks for the names that finding in `dir` (as the path field has
        /// it) could skip, besides those in `skip` (between commas, as
        /// `findSkip`, in place of it), on a thread: `skips_found` gives
        /// them. What it looked for before is stopped.
        #[qinvokable]
        fn find_skips(self: Pin<&mut Koil>, dir: &QString, skip: &QString);

        /// The same for the user to wait for: a `skips::Skips`, once
        /// they're found, whose `message` says if Esc stopped it.
        #[qinvokable]
        fn skips(self: Pin<&mut Koil>, dir: &QString, skip: &QString) -> QString;

        /// What `find_skips` looks for isn't waited for any more.
        #[qinvokable]
        fn stop_skips(self: Pin<&mut Koil>);

        /// The parts of the words to find in the path field to color, as a
        /// list of `listing::Span` (see `listing::find_syntax`).
        #[qinvokable]
        fn find_syntax(self: &Koil, words: &QString) -> QString;

        /// The parts of each of `names` (a list of the names on the lines
        /// of what words found) that `words` are, to highlight: a list of
        /// `[start, end]` for each (see `listing::found_marks`).
        #[qinvokable]
        fn found_marks(self: &Koil, words: &QString, names: &QString) -> QString;

        /// What `find` looks for isn't waited for any more.
        #[qinvokable]
        fn stop_find(self: Pin<&mut Koil>);

        /// The regex, as it's written after a dir in the path field, that
        /// matches what `words` find.
        #[qinvokable]
        fn find_regex(self: &Koil, words: &QString) -> QString;

        /// What Tab completes in the path field `line` at `cursor`, as
        /// `listing::Completion`; with `files`, the files too (`:e`'s
        /// path).
        #[qinvokable]
        fn complete(self: Pin<&mut Koil>, line: &QString, cursor: i32, files: bool) -> QString;

        /// What Tab completes at the end of the shell command `command`
        /// (as typed after `:!`, up to the cursor) for `shell`, as
        /// `listing::Completion` (see `shell::complete`): a command's name
        /// from the PATH it runs with, read from the user's shell with
        /// `environment` (the setting), as `:!` runs it.
        #[qinvokable]
        fn complete_shell(
            self: Pin<&mut Koil>,
            command: &QString,
            shell: &QString,
            environment: bool,
        ) -> QString;

        /// The warnings and errors in the listing `text`, whose icons hide
        /// `hidden` (JSON, as vim keeps it), and how many changes of each
        /// kind it has to apply, as `listing::Checked` (`{ problems,
        /// pending }`). They're looked for on a thread, and if that takes
        /// more than a moment (many changes, or a share whose server may
        /// not answer), this gives "", and `checked` then gives them,
        /// unless it's asked again meanwhile.
        #[qinvokable]
        fn check(self: Pin<&mut Koil>, text: &QString, hidden: &QString) -> QString;

        /// Reads the listing `text` (with `hidden`), uses the settings, and
        /// opens `open` (relative to the open dir) if it isn't empty, else
        /// `path` (the path field) if it changed; with `words`, finds those
        /// there (see `listing::update`). Returns `listing::Updated`.
        /// Entries pasted from a zip are unpacked first (see pasted.rs).
        #[qinvokable]
        fn update(
            self: Pin<&mut Koil>,
            path: &QString,
            text: &QString,
            hidden: &QString,
            open: &QString,
            words: &QString,
        ) -> QString;

        /// The lines of the listing `text` (with `hidden`) whose entries
        /// applying would change, and those of files that can be run, as
        /// `{ pending, executable }` (see `listing::pending_lines`).
        #[qinvokable]
        fn pending_lines(self: &Koil, text: &QString, hidden: &QString) -> QString;

        /// What Enter on `line` (from 0) opens, as `listing::Target` (like
        /// `{ "dir": "src" }`), or null.
        #[qinvokable]
        fn target_on_line(
            self: Pin<&mut Koil>,
            text: &QString,
            hidden: &QString,
            line: i32,
        ) -> QString;

        /// Where `-` goes, `count` levels up, the cursor on `line` (from
        /// 0) of the listing `text`, as `listing::Up`: `{ open, from }`.
        #[qinvokable]
        fn up(self: &Koil, text: &QString, hidden: &QString, line: i32, count: i32) -> QString;

        /// Where `g-` goes, the cursor on `line` (from 0) of the listing
        /// `text`, as a `listing::Folder`: `{ open, from, hidden, message }`.
        #[qinvokable]
        fn folder_on_line(self: &Koil, text: &QString, hidden: &QString, line: i32) -> QString;

        /// Where the entry on `line` (from 0) is on disk, for Space r and
        /// Space o (see `listing::path_on_line`): `{ path, message }`, where
        /// `message` says why there's none (a new entry); with a negative
        /// `line` (the path field), the open dir, which the drives aren't
        /// (see `Koil::shows_drives`).
        #[qinvokable]
        fn path_on_line(self: &Koil, text: &QString, hidden: &QString, line: i32) -> QString;

        /// Where the entries on `lines` are on disk, for a shell command
        /// run on them (see `listing::paths_on_lines`), `lines` being a
        /// list of `[first, last]` spans of lines (from 0), in order and
        /// apart: `{ paths, message }`, where `message` says why there are
        /// none. With no lines (the path field), the open dir, or a
        /// pattern's entries (see `listing::paths_in_field`).
        #[qinvokable]
        fn paths_on_lines(
            self: &Koil,
            text: &QString,
            hidden: &QString,
            lines: &QString,
        ) -> QString;

        /// Unpacks what's at `places` (each as `Document.openZip`'s `at`) in
        /// the zip `path` for a shell command to run on (see
        /// `archive::unpack`), and gives where, `{ paths, message }`, as
        /// `paths_on_lines` does: why it can't, also if the user stopped
        /// waiting for it (see `waiting`).
        #[qinvokable]
        fn unpack_zip(self: Pin<&mut Koil>, path: &QString, places: &QStringList) -> QString;

        /// What `<cfile>` stands for on `lines` of a file's or the
        /// scratchpad's text, for a shell command run on them (see
        /// `listing::links_on_lines`): with `at` (not negative), the link
        /// at that column of the cursor's line, else each line's first,
        /// relative paths looked for in each of `dirs` in turn: `{ paths,
        /// message }`, as `paths_on_lines` gives.
        #[qinvokable]
        fn links_on_lines(
            self: &Koil,
            text: &QString,
            hidden: &QString,
            lines: &QString,
            at: i32,
            dirs: &QStringList,
        ) -> QString;

        /// The dir that's open (a pattern's base dir), where shell commands
        /// run.
        #[qinvokable]
        fn current_dir(self: &Koil) -> QString;

        /// The same as Koil shows it (see `listing::show_path`), which on
        /// Windows has `/`.
        #[qinvokable]
        fn shown_dir(self: &Koil) -> QString;

        /// The file `:e` opens for `location` (see `listing::file_at`):
        /// `{ path, message }`, `path` "" if it isn't one, which is then
        /// listed, and `message` why there's none to tell: the user
        /// stopped waiting for a share's (see `waiting`).
        #[qinvokable]
        fn file_at(self: Pin<&mut Koil>, location: &QString) -> QString;

        /// What's at `path` (absolute) on disk, or what a link there leads
        /// to: "file", "dir", or "" for neither, and for a share's that
        /// the user stopped waiting for (see `was_stopped`): it may not
        /// answer, and Qt's thread would hold up every window.
        #[qinvokable]
        fn kind_at(self: Pin<&mut Koil>, path: &QString) -> QString;

        /// The settings that what's listed was read with, by the names of the
        /// properties they come from (`showHidden` and so on), as JSON: not
        /// the ones there if the user stopped waiting for the update that
        /// was to use them.
        #[qinvokable]
        fn used_settings(self: &Koil) -> QString;

        /// What the status line says while Koil waits (see `waiting`), as
        /// JSON: `{ text, stopping }`, `text` like "Applying 3 of 12: 1.2
        /// of 2.7 GB" while the disk is changed (see
        /// `listing::progress_text`), or "Stopping", with `stopping` true,
        /// once Esc said so. Asked now and then, as nothing tells it.
        #[qinvokable]
        fn progress(self: &Koil) -> QString;

        /// Whether the user stopped waiting (Esc) for what was asked last of
        /// those that wait (see `waiting`), so it isn't asked again.
        #[qinvokable]
        fn was_stopped(self: &Koil) -> bool;

        /// Where `location` is, as written, from the open dir (see
        /// `listing::written_path`): the file `:sav` saves to.
        #[qinvokable]
        fn path_from(self: &Koil, location: &QString) -> QString;

        /// Where the entry pasted with its ID on `line` of a file's or the
        /// scratchpad's text is on disk (see `listing::pasted_entry`),
        /// `hidden` being the line's: `{ path, message }`, as
        /// `path_on_line` gives, both "" if it has none.
        #[qinvokable]
        fn pasted_entry(self: &Koil, line: &QString, hidden: &QString) -> QString;

        /// What the scratchpad shows of the entries pasted in it, whose
        /// IDs are `ids` (see `listing::pasted_looks`): `{ infos, links,
        /// executable }`, the first two by ID, as the editor takes the
        /// listing's, and the IDs of the files that can be run. Of those from
        /// a share that doesn't say at once, only the first, and then
        /// `pasted_looked` gives them.
        #[qinvokable]
        fn pasted_looks(self: &Koil, ids: &QStringList) -> QString;

        /// What `files` (their paths), copied in Finder or Explorer, paste
        /// as in the listing (see `listing::copy_lines`): `{ text, hidden,
        /// colors, message }`, where `message` says why they can't be, if
        /// the user stopped waiting for a share they're on, and then `text`
        /// is empty.
        #[qinvokable]
        fn copy_lines(self: Pin<&mut Koil>, files: &QStringList) -> QString;

        /// The lines `text`, whose icons hide `hidden`, so pasting them in
        /// the listing moves their entries here, rather than copies them
        /// (see `listing::moving_lines`): `{ text, hidden, message }`, where
        /// `message` says which are left out, as they're here already.
        #[qinvokable]
        fn moving_lines(self: &Koil, text: &QString, hidden: &QString) -> QString;

        /// The path the ID `id` (an icon's hidden text) stands for (see
        /// `listing::id_path`), or "" if koil doesn't know it.
        #[qinvokable]
        fn id_path(self: &Koil, id: &QString) -> QString;

        /// K: everything there is to know of what's at `path` (see
        /// info.rs), as `{ text, counting }`. A dir's size is counted, by
        /// what the listing's dirs are (see `measure`), and with
        /// `counting` it isn't done yet: `info_again` shows it again. What's
        /// on a share that doesn't say at once is only said to be read, and
        /// `info_read` gives it.
        #[qinvokable]
        fn info(self: Pin<&mut Koil>, path: &QString) -> QString;

        /// What `info` showed last, as `info` gives it, with its dir's size
        /// as far as it's counted now; `text` is "" if it showed nothing
        /// that's still counted.
        #[qinvokable]
        fn info_again(self: Pin<&mut Koil>) -> QString;

        /// The box that showed `info` is closed: its dir's size isn't
        /// counted any more (but what's counted of it is kept).
        #[qinvokable]
        fn info_closed(self: Pin<&mut Koil>);

        /// Reads what the preview pane shows of `path` (see preview.rs), a
        /// folder with the listing's settings, on a thread of its own, as
        /// a file can be on a share that's slow to answer, or a folder
        /// big; `previewRead` gives it, an app's twice if its size takes
        /// counting. It stops reading the one before, which nobody waits
        /// for any more. Not on the web, which has no threads (nor the
        /// pane).
        #[qinvokable]
        fn read_preview(self: Pin<&mut Koil>, path: &QString);

        /// The pane shows something else than what `readPreview` read last
        /// (as it does when that's asked for another): it stops reading it,
        /// and counting its size.
        #[qinvokable]
        fn stop_preview(self: &Koil);

        /// What applying would do, as a list of `listing::ActionLine`s
        /// (`{ text, needs, deletes }`, `text` like `MOVE a -> b`), which
        /// `apply` picks from.
        #[qinvokable]
        fn actions(self: Pin<&mut Koil>) -> QString;

        /// Whether there are changes to apply.
        #[qinvokable]
        fn has_changes(self: &Koil) -> bool;

        /// Applies the changes of the lines `picked` (a list of indexes into
        /// what `actions` gave last), keeping the others to apply later,
        /// where what was applied moved them (`Koil::apply_only`), then reads
        /// the open dir again. Returns `{ ok, message, unapply, forGood }`,
        /// where `unapply` (null if it applied nothing) is what `unapply`
        /// takes to undo it as if it never ran, which QML keeps as it is.
        /// A delete of what can't go to the trash (on a share) deletes for
        /// good only with `for_good`: without, if there's one, nothing is
        /// applied, and `forGood` lists them, to ask first (else it's
        /// empty).
        #[qinvokable]
        fn apply(self: Pin<&mut Koil>, picked: &QString, for_good: bool) -> QString;

        /// Undoes the apply `unapply` (what `apply` gave, as JSON) stands
        /// for, which must be the last one, and has the changes that were
        /// pending before it pending again, in place of those pending now
        /// (`Koil::unapply`), then reads what was open before it again:
        /// `u` in the question asked again after it. Returns `{ ok,
        /// message, forGood, moved }`, where `forGood` lists the steps that
        /// delete for good what the apply made where there's no trash,
        /// without `for_good`, as `apply` does, and `moved` is whether what
        /// was open can't be opened again, so the listing is another's.
        #[qinvokable]
        fn unapply(self: Pin<&mut Koil>, unapply: &QString, for_good: bool) -> QString;

        /// Takes back the changes of the lines `picked` (indexes into what
        /// `actions` gave last), and those that need them, changing nothing
        /// on disk (`Koil::discard_only`), then reads the open dir again.
        /// Returns `{ ok, message, spans }`: how many of each kind it took
        /// back, its words' places in the message (see `apply`).
        #[qinvokable]
        fn discard(self: Pin<&mut Koil>, picked: &QString) -> QString;

        /// What making the new files or copies at `paths` (a list) before
        /// the other changes are applied takes (see
        /// `listing::create_steps`): `{ steps, message }`, where `message`
        /// says why they can't be, and then `steps` is empty.
        #[qinvokable]
        fn create_steps(self: Pin<&mut Koil>, paths: &QString) -> QString;

        /// Makes the new files or copies at `paths` (a list) now, with the
        /// new dirs they're in, keeping the other changes, then reads the
        /// open dir again (see `listing::create_now`), on the work's thread,
        /// as a copy of a big dir takes long. Returns `{ ok, message }`.
        #[qinvokable]
        fn create(self: Pin<&mut Koil>, paths: &QString) -> QString;

        /// What deleting `paths` (a list) for good now takes (see
        /// `listing::delete_steps`), to ask first: `{ steps, message }`,
        /// where `message` says why it can't be done, and then `steps` is
        /// empty.
        #[qinvokable]
        fn delete_steps(self: Pin<&mut Koil>, paths: &QString) -> QString;

        /// Deletes `paths` (a list) for good now, also where there's a
        /// trash, keeping the changes to anything else (see
        /// `listing::delete_now`), on the work's thread. The listing shows
        /// it once it syncs. Returns `{ ok, message }`.
        #[qinvokable]
        fn delete_now(self: Pin<&mut Koil>, paths: &QString) -> QString;

        /// The copies applying would make of the file at `path`, or of a
        /// dir it's in, which would get what changes in it, or with an
        /// empty `path`, every copy (see `listing::copies_of`): `{ copies:
        /// { paths, steps }, message }`, where `message` says why they
        /// can't be made now. With the listing `text` (not empty), as Koil
        /// will have them once it's read, or if it can't be, as it has
        /// them now.
        #[qinvokable]
        fn copies_of(
            self: Pin<&mut Koil>,
            path: &QString,
            text: &QString,
            hidden: &QString,
        ) -> QString;

        /// The applies that can be undone, newest first, and their steps,
        /// which `undo` picks from (a `listing::HistoryList`): `{ history:
        /// { applies, steps }, message }`, where `message` says why nothing
        /// can be undone now. They're those of every session (see
        /// history.rs).
        #[qinvokable]
        fn history(self: Pin<&mut Koil>) -> QString;

        /// Undoes the steps `picked` (a list of indexes into the `steps`
        /// `history` gave last), newest first, then reads the open dir
        /// again. Returns `{ ok, message, forGood }`, where `forGood` lists
        /// the steps that delete for good what an apply made where there's
        /// no trash, without `for_good`, as `apply` does.
        #[qinvokable]
        fn undo(self: Pin<&mut Koil>, picked: &QString, for_good: bool) -> QString;

        /// Forgets the steps `picked` (a list of indexes into the `steps`
        /// `history` gave last), so they can't be undone, also in other
        /// sessions (see history.rs).
        #[qinvokable]
        fn forget_history(self: Pin<&mut Koil>, picked: &QString);

        /// A visit of the dir open, to the recent folders (see recent.rs),
        /// unless it's none of them (a pattern, the home dir).
        #[qinvokable]
        fn visited(self: Pin<&mut Koil>);

        /// The recent folders, best first, those that have the words in
        /// `words` (see `recent::matches`; all if it's blank), but the dir
        /// open, at most `most` (all for 0): a list of `recent::Shown`, `{
        /// path, dir }`.
        #[qinvokable]
        fn recent_folders(self: Pin<&mut Koil>, words: &QString, most: i32) -> QString;

        /// Whether each of the recent folders `dirs` (a list of their
        /// `dir`s) has the words in `words`, as `:z` takes them (see
        /// `recent::matches`): a list of bools, for the list's search.
        #[qinvokable]
        fn recent_matches(self: &Koil, dirs: &QString, words: &QString) -> QString;

        /// Forgets the recent folders `dirs` (a list of their `dir`s), also
        /// in other sessions. Returns them as they were (a list of
        /// `recent::Folder`s, without those forgotten already), which
        /// `bring_back_folders` takes to bring them back.
        #[qinvokable]
        fn forget_folders(self: Pin<&mut Koil>, dirs: &QString) -> QString;

        /// Brings back the recent folders `forgotten` (what `forget_folders`
        /// returned), also in other sessions.
        #[qinvokable]
        fn bring_back_folders(self: Pin<&mut Koil>, forgotten: &QString);

        /// Where `location` is on this computer, if it's a share written
        /// as a URL (`smb://host/share/path`), which it mounts first if it
        /// must (see `remote::share_path`), else `location` itself: `{
        /// path, message }`, `message` why it can't be reached (then `path`
        /// is "").
        #[qinvokable]
        fn mount(self: Pin<&mut Koil>, location: &QString) -> QString;
    }

    impl cxx_qt::Threading for Koil {}
}

#[derive(Default)]
pub struct KoilRust {
    show_hidden: bool,
    gitignore: bool,
    regex: bool,
    /// What the listing is sorted by, as `koil_core::SortBy` names it (like
    /// "size"), whether the other way round, and whether dirs go before
    /// files (false here, but main.qml binds it).
    sort: QString,
    sort_reverse: bool,
    /// The same for what words find, instead of those.
    find_sort: QString,
    find_sort_reverse: bool,
    /// The names words never find, nor what's in them, between commas (see
    /// `koil_core::Settings::find_skip`).
    find_skip: QString,
    dirs_first: bool,
    waiting: QString,
    changes_disk: bool,
    /// How far what changes the disk is (see `changing`), while it runs.
    progress: Option<Arc<Progress>>,
    /// See `was_stopped`.
    stopped: bool,
    koil: Current,
    /// Runs the syncs (see `sync`), one at a time, those of a share apart
    /// (by where it's mounted), as its server may not answer. How many were
    /// asked for, as only the last one counts, and what it gave, until it's
    /// taken: Koil as it read it, and how the listing changes.
    syncs: Newest<Option<PathBuf>, 1>,
    sync_count: u64,
    sync: Option<(koil_core::Koil, listing::Synced)>,
    /// What was on disk in the open dir when the listing was shown, or
    /// synced, last, and the time before that (see `follow`).
    on_disk: listing::OnDisk,
    was_on_disk: listing::OnDisk,
    /// What `actions` showed, which `apply` picks from: what the user saw,
    /// so a change they didn't see is never applied.
    shown: Vec<Action>,
    /// The undo history kept across sessions, and what `history` showed of
    /// it, which `undo` picks from.
    history: History,
    shown_history: Vec<Applied>,
    shown_steps: Vec<(usize, usize)>,
    /// The recent folders, kept across sessions.
    recent: Recent,
    /// Made on the first `watch`, None if it can't be.
    watcher: Option<DiskWatcher>,
    /// Counts the sizes of the dirs listed, when it's sorted by size, and
    /// keeps them, and the IDs of the dirs listed.
    sizes: Sizes,
    sized: Vec<Id>,
    /// What K showed last (see `info`), while its dir's size is counted.
    inspected: Option<info::Entry>,
    /// Reads what K shows of what's on a share, each apart, as its server
    /// may not answer, and how many times it was asked for, or closed: only
    /// the last one is given.
    infos: Newest<Option<PathBuf>, 1>,
    infos_asked: u64,
    /// Reads the previews (see `read_preview`), those on a share apart (by
    /// where it's mounted), as its server may not answer, and what stops
    /// reading the last one, as it isn't waited for any more.
    previews: Newest<Option<PathBuf>, PREVIEWS>,
    preview_stop: Mutex<Arc<AtomicBool>>,
    /// What's asked as the user types that can take a while (see `check`
    /// and `path_syntax`), each apart, and how many times the problems
    /// were asked for: only the last ones are given.
    typed: Newest<Typed, 1>,
    checks: u64,
    /// Finds what words being typed find (see `find`), those on a share
    /// apart (by where it's mounted), and what stops the last one.
    finds: Newest<Option<PathBuf>, 1>,
    find_stop: Arc<AtomicBool>,
    /// The walk of the dir words are found in.
    indexes: Indexes,
    /// What stops looking for names to skip (see `find_skips`).
    skips_stop: Arc<AtomicBool>,
    /// Whether a dir that's watched (see `watch`) is on a share: the one
    /// open, or one with changes made in its listing, which koil asks the
    /// disk about with any other's.
    on_share: bool,
    /// The IDs of the entries listed whose notes are times (see `times`).
    timed: Vec<Id>,
    /// The files listed that can be run (see `listing::Looks`), whose
    /// lines `pending_lines` gives, and every file listed, by its path, and
    /// whether it can be run, for the watcher (see `Filter`).
    executables: HashSet<Id>,
    files: Arc<HashMap<PathBuf, bool>>,
    /// What was unpacked of the entries pasted from zips. After `watcher`,
    /// which may watch its dir, so it goes after that.
    pasted: Pasted,
}

/// koil-core's Koil as it is now, while a copy of it may be reading the disk
/// again, to take its place (see `sync`). Changing it stops that, as the
/// copy hasn't the change.
#[derive(Default)]
struct Current {
    /// Shared with what asks it on other threads (see `shared`), and copied
    /// only if it changes while they do.
    koil: Arc<koil_core::Koil>,
    /// What stops the copy's reading, while there's one that can take its
    /// place.
    reading: Option<Arc<AtomicBool>>,
}

impl Current {
    /// A copy to read again, and what stops that, in place of the last one.
    fn copy_to_read(&mut self) -> (koil_core::Koil, Arc<AtomicBool>) {
        self.stop_reading();
        let stop = self.reading.insert(Arc::default());
        ((*self.koil).clone(), Arc::clone(stop))
    }

    /// It as it is now, to ask on another thread, without copying it, as it
    /// can have a lot of paths: copying it on the GUI thread at the first key
    /// of words to find after it changed took longer the longer Koil ran.
    fn shared(&self) -> Arc<koil_core::Koil> {
        Arc::clone(&self.koil)
    }

    /// Has `koil` take its place, as a copy that did something gives it
    /// back.
    fn set(&mut self, koil: koil_core::Koil) {
        self.stop_reading();
        self.koil = Arc::new(koil);
    }

    fn stop_reading(&mut self) {
        if let Some(stop) = self.reading.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    /// Whether the last copy can take its place: nothing changed since.
    fn is_as_copied(&self) -> bool {
        self.reading.is_some()
    }
}

impl Deref for Current {
    type Target = koil_core::Koil;

    fn deref(&self) -> &koil_core::Koil {
        &self.koil
    }
}

impl DerefMut for Current {
    fn deref_mut(&mut self) -> &mut koil_core::Koil {
        self.stop_reading();
        Arc::make_mut(&mut self.koil)
    }
}

/// What's asked of the disk as the user types (see `KoilRust::typed`).
#[derive(Clone, PartialEq, Eq, Hash)]
enum Typed {
    Problems,
    /// Those on a share, apart: one whose server is gone would hold up the
    /// others.
    RemoteProblems,
    Path,
    /// What the scratchpad shows of what's pasted in it.
    Pasted,
}

/// How long `sync` waits for what it reads, as Qt's thread does, without
/// drawing: most dirs are read by then, so the listing is right at once, and
/// for the others the window misses no more than a frame.
const SYNC_BLOCKS_FOR: Duration = Duration::from_millis(10);

/// How many previews are read at once, at most, on this computer's disks,
/// and on each share: more than one, as a read that's stopped can still take
/// a while to end (a zip's index, a server that doesn't answer).
const PREVIEWS: usize = 4;

/// What `unapply` takes to undo an apply as if it never ran, which `apply`
/// gives QML to keep.
#[derive(Serialize, Deserialize)]
struct Unapply {
    /// The apply's time, which tells it apart in the history.
    time: SystemTime,
    /// How many changes it applied, as the question listed them, and how
    /// many of each kind (see `listing::kinds`), which undoing it says.
    changes: usize,
    kinds: Vec<(String, usize)>,
    /// What was pending before it.
    pending: Pending,
    /// What was open before it, which the apply may have renamed or deleted.
    place: Place,
}

/// Watches dirs for changes on disk, and emits `changedOnDisk` for those
/// that matter, and tells `Sizes` what changed.
struct DiskWatcher {
    #[cfg(not(windows))]
    watcher: RecommendedWatcher,
    /// Which has none of the dirs open that others may rename or delete.
    #[cfg(windows)]
    watcher: watch::DirWatch,
    /// What it's asked to watch, and whether what's inside its dirs too,
    /// and those it couldn't.
    dirs: BTreeMap<PathBuf, bool>,
    failed: BTreeSet<PathBuf>,
    /// Which changes matter, which the watcher's thread reads.
    filter: Arc<Mutex<Filter>>,
    /// The dirs on a share on macOS, which FSEvents tells only what this
    /// Mac changed of, and those it watches, each alone (see
    /// `remote::DirWatch`).
    #[cfg(target_os = "macos")]
    shares: Option<(remote::DirWatch, Vec<PathBuf>)>,
}

/// What tells the changes that can change the listing from the others (see
/// `Filter::matters`).
#[derive(Default)]
struct Filter {
    watched: Watched,
    /// Whether writing a file matters too: the listing shows its size or
    /// when it changed (see `listing::info`).
    writes: bool,
    /// Every file listed, and whether it can be run, which its name shows
    /// (see `listing::Looks`).
    files: Arc<HashMap<PathBuf, bool>>,
    /// Whether hidden entries aren't shown, which a file's attributes make
    /// it on Windows.
    hides: bool,
}

impl Filter {
    /// Whether `event` can change the listing: not reading a file, nor
    /// writing one, unless `writes`; but a change of a file's permissions
    /// that it can be run now, or can't any more, which the platforms tell
    /// as a change of its metadata, as they do a write's new time. So for
    /// a file listed, its permissions are read again, which costs a write
    /// little more than not syncing for it did.
    fn matters(&self, event: &notify::Event) -> bool {
        match event.kind {
            EventKind::Access(_) => false,
            EventKind::Modify(ModifyKind::Metadata(_)) if !self.writes => {
                (event.paths.iter()).any(|path| {
                    self.files
                        .get(path)
                        .is_some_and(|&runs| listing::runs(path) != runs)
                })
            }
            EventKind::Modify(ModifyKind::Data(_)) if !self.writes => false,
            // Windows tells a write and a change of attributes alike: only
            // one that hides what's listed, or may show what wasn't, matters.
            EventKind::Modify(ModifyKind::Any) if cfg!(windows) && !self.writes => {
                self.hides
                    && (event.paths.iter()).any(|path| match self.files.contains_key(path) {
                        true => listing::hidden(path),
                        false => self.watched.affects(path) && !listing::hidden(path),
                    })
            }
            _ => event.need_rescan() || event.paths.iter().any(|p| self.watched.affects(p)),
        }
    }
}

impl DiskWatcher {
    fn new(
        thread: CxxQtThread<qobject::Koil>,
        sizes: Sizes,
        indexes: Indexes,
    ) -> Option<DiskWatcher> {
        // The web has no threads to watch on, and nothing but Koil changes
        // its disk.
        if cfg!(target_os = "emscripten") {
            return None;
        }
        let filter = Arc::new(Mutex::new(Filter::default()));
        let changed = Coalesced::new(thread);
        let read_filter = filter.clone();
        let handler = move |event: notify::Result<notify::Event>| {
            match &event {
                // Reading changes no size.
                Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
                Ok(event) if event.paths.is_empty() && event.need_rescan() => sizes.forget(),
                // What changed in them wasn't told.
                Ok(event) if event.need_rescan() => {
                    for path in &event.paths {
                        sizes.lost(path);
                    }
                }
                Ok(event) => {
                    for path in &event.paths {
                        sizes.changed(path);
                    }
                }
                Err(_) => sizes.forget(),
            }
            // Not a write of a file, which changes no name.
            if !matches!(
                event.as_ref().map(|event| event.kind),
                Ok(EventKind::Access(_)
                    | EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Metadata(_)))
            ) {
                indexes.changed();
            }
            let matters = match event {
                Ok(event) => read_filter.lock().unwrap().matters(&event),
                // Changes may have been missed.
                Err(_) => true,
            };
            if matters {
                changed.emit(|koil| koil.changed_on_disk());
            }
        };
        #[cfg(windows)]
        let watcher = watch::DirWatch::new(handler);
        #[cfg(not(windows))]
        let handler = Arc::new(handler);
        #[cfg(not(windows))]
        let notified = Arc::clone(&handler);
        #[cfg(not(windows))]
        let watcher = notify::recommended_watcher(move |event| notified(event)).ok()?;
        // A share's dir tells only that something in it changed: it's read
        // again, and so are the sizes in it.
        #[cfg(target_os = "macos")]
        let shares = remote::DirWatch::new(move |dir: &Path| {
            let event = notify::Event::new(EventKind::Any).add_path(dir.to_path_buf());
            handler(Ok(event.set_flag(notify::event::Flag::Rescan)));
        });
        #[cfg(not(any(target_os = "macos", windows)))]
        drop(handler);
        Some(DiskWatcher {
            watcher,
            dirs: BTreeMap::new(),
            failed: BTreeSet::new(),
            filter,
            #[cfg(target_os = "macos")]
            shares: shares.ok().map(|watch| (watch, Vec::new())),
        })
    }

    /// Watches what `filter` says (see `Filter`), and `sizes` with what's
    /// inside them, instead of what it did. Returns the dirs of `sizes` it
    /// can't watch. The watches are changed only if the dirs did, and only
    /// those that did, at once (on macOS it starts over each time), trying
    /// again those it couldn't watch. On macOS, a share's dirs are watched
    /// each alone, and what's inside the dirs of `sizes` there can't be.
    fn set(&mut self, filter: Filter, sizes: &[PathBuf]) -> Vec<PathBuf> {
        let mut dirs: BTreeMap<PathBuf, bool> = filter.watched.dirs.iter().cloned().collect();
        *self.filter.lock().unwrap() = filter;
        #[cfg(target_os = "macos")]
        let (sizes, mut unwatched) = self.set_shares(&mut dirs, sizes);
        #[cfg(not(target_os = "macos"))]
        let mut unwatched = Vec::new();
        dirs.extend(sizes.iter().map(|dir| (dir.clone(), true)));
        #[cfg(windows)]
        let broken = self.watcher.is_broken();
        #[cfg(not(windows))]
        let broken = false;
        if dirs == self.dirs && !broken {
            return unwatched;
        }
        self.failed = self.watch(&dirs);
        self.dirs = dirs;
        unwatched.extend(
            (sizes.iter())
                .filter(|dir| self.failed.contains(*dir))
                .cloned(),
        );
        unwatched
    }

    /// Has the watcher watch `dirs`, and returns those it can't.
    #[cfg(windows)]
    fn watch(&mut self, dirs: &BTreeMap<PathBuf, bool>) -> BTreeSet<PathBuf> {
        self.watcher.set(dirs)
    }

    #[cfg(not(windows))]
    fn watch(&mut self, dirs: &BTreeMap<PathBuf, bool>) -> BTreeSet<PathBuf> {
        let mut paths = self.watcher.paths_mut();
        for (dir, recursive) in &self.dirs {
            if dirs.get(dir) != Some(recursive) && !self.failed.contains(dir) {
                let _ = paths.remove(dir);
            }
        }
        let mut failed = BTreeSet::new();
        for (dir, &recursive) in dirs {
            if self.dirs.get(dir) == Some(&recursive) && !self.failed.contains(dir) {
                continue;
            }
            let mode = match recursive {
                true => RecursiveMode::Recursive,
                false => RecursiveMode::NonRecursive,
            };
            // A dir that isn't there yet (a new one) can't be watched.
            if paths.add(dir, mode).is_err() {
                failed.insert(dir.clone());
            }
        }
        let _ = paths.commit();
        failed
    }

    /// Watches the dirs of `dirs` on a share each alone (see
    /// `remote::DirWatch`), and takes them out of `dirs`. Returns the dirs
    /// of `sizes` that aren't on one, to watch with FSEvents, and those
    /// that are, which can't be watched. Nothing if there's no `DirWatch`.
    #[cfg(target_os = "macos")]
    fn set_shares(
        &mut self,
        dirs: &mut BTreeMap<PathBuf, bool>,
        sizes: &[PathBuf],
    ) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let Some((watch, watched)) = &mut self.shares else {
            return (sizes.to_vec(), Vec::new());
        };
        let on_shares: Vec<PathBuf> = (dirs.keys())
            .filter(|dir| remote::is_network(dir))
            .cloned()
            .collect();
        dirs.retain(|dir, _| !on_shares.contains(dir));
        if on_shares != *watched {
            watch.set(on_shares.clone());
            *watched = on_shares;
        }
        sizes
            .iter()
            .cloned()
            .partition(|dir| !remote::is_network(dir))
    }
}

/// What to watch for the sizes kept in `dirs` (see `Sizes::watches`): the
/// dirs, but on Windows the roots of their drives, as a dir that has one
/// watched in it can't be renamed or deleted there, and the user may want
/// to, long after leaving it.
fn size_watches(dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        let roots = dirs.iter().filter_map(|dir| dir.ancestors().last());
        let roots: BTreeSet<PathBuf> = roots.map(|root| root.to_path_buf()).collect();
        roots.into_iter().collect()
    }
    #[cfg(not(windows))]
    dirs
}

impl KoilRust {
    /// Counts the sizes of the dirs `notes` show them for (those that
    /// aren't known or kept), and stops counting every other one. Those it
    /// starts are in `notes` as they are after the moment it waits for
    /// them (see `Sizes::want`).
    fn count_sizes(&mut self, notes: &mut Notes) {
        self.sized = notes.dirs.iter().map(|&(id, _)| id).collect();
        let dirs = notes.dirs.iter().map(|(_, dir)| dir.clone());
        if !self.want_sizes(dirs) {
            return;
        }
        let sizes = self.sizes.known(self.measure());
        let now = listing::notes(&self.koil, &sizes, self.sized.iter().copied());
        for id in &self.sized {
            notes.infos.remove(&id.0.to_string());
        }
        notes.infos.extend(now.infos);
        notes.busy = now.busy;
    }

    /// Counts the sizes of `dirs`, and of the dir K shows (see `info`),
    /// and stops counting every other one (see `Sizes::want`). True if it
    /// starts any.
    fn want_sizes(&self, dirs: impl IntoIterator<Item = PathBuf>) -> bool {
        let shown = self.inspected.as_ref().and_then(info::Entry::dir);
        let dirs = dirs.into_iter().chain(shown.map(Path::to_path_buf));
        self.sizes.want(dirs, self.measure())
    }

    /// What finds the names that finding in `dir` could skip, besides those
    /// in `skip` (see `find_skips`), on any thread, until `stop` is set: a
    /// `skips::Skips`, as JSON.
    fn skips_in(
        &self,
        dir: &QString,
        skip: &QString,
        stop: Arc<AtomicBool>,
    ) -> impl FnOnce() -> QString + Send + use<> {
        let settings = Settings {
            find_skip: listing::names_between_commas(&skip.to_string()),
            ..self.settings()
        };
        let (koil, dir) = (self.koil.shared(), dir.to_string());
        move || {
            let found = skips::skips(&koil, &dir, settings, stop);
            to_json(&found.unwrap_or_else(|error| Skips {
                message: listing::describe_open(&error),
                ..Skips::default()
            }))
        }
    }

    /// The dirs whose sizes the listing shows (see `sized`).
    fn sized_dirs(&self) -> Vec<PathBuf> {
        (self.sized.iter())
            .filter_map(|&id| Some(self.koil.path_of(id)?.to_path_buf()))
            .collect()
    }

    /// What K shows (see `info`), with its dir's size as far as it's
    /// counted.
    fn show_inspected(&self) -> Info {
        let Some(entry) = &self.inspected else {
            return Info::default();
        };
        let size_of = |measure| {
            let dir = entry.dir()?;
            self.sizes.known(measure).size_of(dir)
        };
        entry.show(size_of, self.measure())
    }

    /// Stops counting the size of the dir K showed (see `info`), if it was.
    /// True if it was.
    fn stop_inspecting(&mut self) -> bool {
        let counted = self.inspected.take().is_some_and(|e| e.dir().is_some());
        if counted {
            self.want_sizes(self.sized_dirs());
        }
        counted
    }

    /// What dirs' sizes are measured by, when the listing is sorted by them
    /// (only then are they asked for).
    fn measure(&self) -> Measure {
        listing::measure(self.koil.sort().by).unwrap_or_default()
    }

    /// Why what's asked can't be done now, if Koil waits for work (see
    /// `waiting`), which it would change.
    fn busy(&self) -> Option<String> {
        let waiting = self.waiting.to_string();
        (!waiting.is_empty()).then(|| format!("Still {}", waiting.to_lowercase()))
    }

    /// Whether reading what's open, or `locations` (as written, from the
    /// open dir), may take long: one of them is on a share (see
    /// `remote::is_network`), or what's changed in another listing is.
    fn reads_remote(&self, locations: &[&str]) -> bool {
        let dir = self.koil.current_dir();
        let written = |location: &str| dir.join(link::home_expanded(Path::new(location.trim())));
        self.on_share
            || remote::is_network(dir)
            || (locations.iter())
                .any(|location| !location.is_empty() && remote::is_network(&written(location)))
    }

    /// Whether one of `ids` stands for what's on a share (see
    /// `remote::is_network`), as one pasted from there does.
    fn any_remote(&self, ids: impl Iterator<Item = Id>) -> bool {
        remote::any_network(ids.filter_map(|id| self.koil.path_of(id)))
    }

    /// Has `entry` be what K shows (see `info`), and counts its size if
    /// it's a dir, instead of the one's before. True if the dirs counted
    /// changed.
    fn inspect(&mut self, entry: Option<info::Entry>) -> bool {
        // The dir counted before stops, unless it's this one.
        let dir = |entry: &Option<info::Entry>| entry.as_ref().is_some_and(|e| e.dir().is_some());
        let wanted = dir(&self.inspected) || dir(&entry);
        self.inspected = entry;
        if wanted {
            self.want_sizes(self.sized_dirs());
        }
        wanted
    }

    fn settings(&self) -> Settings {
        let sort = |by: &QString, reverse| Sort {
            by: serde_json::from_value(serde_json::Value::String(by.to_string()))
                .unwrap_or_default(),
            reverse,
            dirs_first: self.dirs_first,
        };
        Settings {
            show_hidden: self.show_hidden,
            respect_gitignore: self.gitignore,
            regex: self.regex,
            sort: sort(&self.sort, self.sort_reverse),
            find_sort: sort(&self.find_sort, self.find_sort_reverse),
            find_skip: listing::names_between_commas(&self.find_skip.to_string()),
        }
    }
}

/// What `open`, `undo` and `create` did: the message they show,
/// or why they failed.
#[derive(Serialize)]
struct Outcome {
    ok: bool,
    message: String,
}

fn outcome(result: Result<String, String>) -> QString {
    to_json(&match result {
        Ok(message) => Outcome { ok: true, message },
        Err(message) => Outcome { ok: false, message },
    })
}

/// Empties the clipboard, as Explorer does, if the files cut there are
/// ones that `actions`, which ran, moved: they're no longer where it says.
fn forget_cut(koil: &koil_core::Koil, actions: &[Action]) {
    if ffi::clipboard_cut() && all_moved(koil, &paths(&ffi::clipboard_files()), actions) {
        ffi::clear_clipboard();
    }
}

fn read_hidden(hidden: &QString) -> Vec<Hidden> {
    from_json(hidden)
}

/// A list (or a path), or why there is none (then empty), as QML takes
/// it: `{ <key>, message }` (the paths a shell command runs on, the steps
/// creating a file takes, the applies that can be undone).
fn listed<T: Serialize + Default>(key: &str, list: Result<T, String>) -> QString {
    let (list, message) = match list {
        Ok(list) => (list, String::new()),
        Err(message) => (T::default(), message),
    };
    to_json(&json!({ key: list, "message": message }))
}

/// The items of `shown` at the indexes QML gave in `picked`, as JSON.
fn pick<T: Clone>(shown: &[T], picked: &QString) -> Vec<T> {
    let picked: Vec<usize> = from_json(picked);
    (picked.iter())
        .filter_map(|&i| shown.get(i).cloned())
        .collect()
}

/// The steps of the undo history QML gave in `picked` (indexes into
/// `steps`, each an apply of `applies` and one of its steps), as JSON: each
/// apply with the indexes of its steps picked.
fn picked_steps(
    applies: &[Applied],
    steps: &[(usize, usize)],
    picked: &QString,
) -> Vec<(Applied, Vec<usize>)> {
    let picked: Vec<usize> = from_json(picked);
    let mut by_apply: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(apply, step) in picked.iter().filter_map(|&i| steps.get(i)) {
        if applies.get(apply).is_some_and(|a| step < a.steps.len()) {
            by_apply.entry(apply).or_default().push(step);
        }
    }
    (by_apply.into_iter())
        .map(|(apply, steps)| (applies[apply].clone(), steps))
        .collect()
}

/// What a call says once the user stopped waiting for it (see `in_work`).
const STOPPED: &str = "Stopped waiting";

impl qobject::Koil {
    /// Runs `job` on a thread of its own (see `work::run`, also for
    /// `moment` and `on_esc`), while `waiting` says what for; it's None if
    /// Esc stopped waiting. None too if the job panicked. Called while it
    /// waits already (a signal's), it runs `job` itself.
    fn in_work<T: Send + 'static>(
        mut self: Pin<&mut Self>,
        waiting: &str,
        (moment, on_esc): (Duration, OnEsc),
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        if !self.waiting.is_empty() {
            return Some(job());
        }
        let leaves = matches!(on_esc, OnEsc::Leave);
        self.as_mut().set_changes_disk(!leaves);
        self.as_mut().set_waiting(QString::from(waiting));
        let done = work::run(moment, on_esc, job);
        self.as_mut().rust_mut().stopped = leaves && done.is_none();
        self.as_mut().set_waiting(QString::default());
        done
    }

    /// Runs `job` with a copy of Koil (and the sizes kept), on a thread of
    /// its own (see `in_work`), which then takes Koil's place, as the job
    /// left it; None if it didn't end, and Koil is as it was.
    fn with_koil<T: Send + 'static>(
        mut self: Pin<&mut Self>,
        waiting: &str,
        (moment, on_esc): (Duration, OnEsc),
        job: impl FnOnce(&mut koil_core::Koil, &Sizes) -> T + Send + 'static,
    ) -> Option<T> {
        // A sync would only be in its way.
        self.as_mut().rust_mut().koil.stop_reading();
        let (mut koil, sizes) = (self.koil.clone(), self.sizes.clone());
        let (koil, result) = self.as_mut().in_work(waiting, (moment, on_esc), move || {
            let result = job(&mut koil, &sizes);
            (koil, result)
        })?;
        self.rust_mut().koil.set(koil);
        Some(result)
    }

    /// Runs `job`, which has Koil change files (an apply, an undo, a create),
    /// as `with_koil` does, keeping what it did as it goes, for a Koil
    /// that's killed meanwhile (see `History::start`), and telling how far
    /// it is (see `progress`). Esc has it stop as soon as it can, which it
    /// then fails with (`KoilError::ApplyStopped`, `UndoStopped`). The
    /// history is merged after it.
    fn changing<T: Send + 'static>(
        mut self: Pin<&mut Self>,
        waiting: &str,
        job: impl FnOnce(&mut koil_core::Koil) -> T + Send + 'static,
    ) -> Option<T> {
        let running = self.as_mut().rust_mut().history.start();
        let indexes = self.indexes.clone();
        let progress = Arc::new(Progress::default());
        self.as_mut().rust_mut().progress = Some(progress.clone());
        let on_esc = OnEsc::Stop(progress.clone());
        let done = self
            .as_mut()
            .with_koil(waiting, (BLOCKS_FOR, on_esc), move |koil, _| {
                let done = koil.with_progress(progress, |koil| match running {
                    Some(running) => koil.recording(move |ran| running.add(ran), job),
                    None => job(koil),
                });
                // Before the watcher tells.
                indexes.changed();
                done
            });
        self.rust_mut().progress = None;
        done
    }

    /// Runs `job`, which has Koil read the disk, as `with_koil` does, until
    /// Esc, which stops the reading too (a pattern's walk can take long on
    /// any disk). It waits for a share (`remote`, see `reads_remote`)
    /// without drawing only as long as for anything.
    fn reading<T: Send + 'static>(
        self: Pin<&mut Self>,
        remote: bool,
        job: impl FnOnce(&mut koil_core::Koil) -> T + Send + 'static,
    ) -> Option<T> {
        let moment = match remote {
            true => BLOCKS_FOR,
            false => work::READS_FOR,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let read = self.with_koil("Reading", (moment, OnEsc::Leave), move |koil, _| {
            koil.until(stopped, job)
        });
        if read.is_none() {
            stop.store(true, Ordering::Relaxed);
        }
        read
    }

    /// Runs `job` with Koil (and the sizes kept), which it changes nothing
    /// of: if `slow`, on a clone of it, on a thread of its own, until Esc (see
    /// `in_work`), and then it's None.
    fn ask_koil<T: Send + 'static>(
        self: Pin<&mut Self>,
        slow: bool,
        job: impl FnOnce(&koil_core::Koil, &Sizes) -> T + Send + 'static,
    ) -> Option<T> {
        if !slow {
            return Some(job(&self.koil, &self.sizes));
        }
        let (koil, sizes) = (self.koil.clone(), self.sizes.clone());
        self.in_work("Reading", (BLOCKS_FOR, OnEsc::Leave), move || {
            job(&koil, &sizes)
        })
    }

    fn watch(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        if rust.watcher.is_none() {
            rust.watcher = DiskWatcher::new(thread, rust.sizes.clone(), rust.indexes.clone());
        }
        let by = rust.koil.sort().by;
        let filter = Filter {
            watched: rust.koil.watched(),
            // Writing a file changes no dir's number of items.
            writes: by.reads_metadata() && by != SortBy::Items,
            files: rust.files.clone(),
            hides: !rust.koil.settings().show_hidden,
        };
        let dirs = filter.watched.dirs.iter();
        rust.on_share = remote::any_network(dirs.map(|(dir, _)| dir.as_path()));
        let sizes = size_watches(rust.sizes.watches());
        let unwatched = match &mut rust.watcher {
            Some(watcher) => watcher.set(filter, &sizes),
            // Nothing is watched (as on the web): no size can be kept.
            None => sizes,
        };
        for dir in unwatched {
            rust.sizes.unwatched(&dir);
        }
    }

    fn keep_elsewhere(self: Pin<&mut Self>) -> i32 {
        self.rust_mut().koil.keep_elsewhere() as i32
    }

    fn back_elsewhere(self: Pin<&mut Self>, kept: i32) {
        if self.busy().is_none() {
            self.rust_mut().koil.back_elsewhere(kept as usize);
        }
    }

    fn forget_elsewhere(self: Pin<&mut Self>) {
        self.rust_mut().koil.forget_elsewhere();
    }

    fn sync(mut self: Pin<&mut Self>, text: &QString, hidden: &QString, steps: &QString) -> bool {
        let (text, hidden) = (text.to_string(), read_hidden(hidden));
        let steps: Steps = match steps.is_empty() {
            true => Steps::default(),
            false => from_json(steps),
        };
        let (measure, thread) = (self.measure(), self.qt_thread());
        let share = remote::share_of(self.koil.current_dir());
        let mut rust = self.as_mut().rust_mut();
        let rust = &mut *rust;
        rust.sync_count += 1;
        rust.sync = None;
        let this = rust.sync_count;
        rust.history.merge_new(&mut rust.koil);
        let ((mut koil, stop), sizes) = (rust.koil.copy_to_read(), rust.sizes.clone());
        let job = move || {
            let sizes = sizes.known(measure);
            let synced = koil.until(stop, |koil| {
                listing::sync(koil, &sizes, &text, &hidden, &steps)
            });
            (koil, synced)
        };
        // Without threads, on the web.
        if cfg!(target_os = "emscripten") {
            rust.sync = Some(job());
            return true;
        }
        let give = move |synced| {
            let _ = thread.queue(move |mut koil| {
                if koil.sync_count == this {
                    koil.as_mut().rust_mut().sync = Some(synced);
                    koil.synced();
                }
            });
        };
        rust.sync = (rust.syncs).run_for(SYNC_BLOCKS_FOR, share, job, give);
        rust.sync.is_some()
    }

    fn stop_sync(mut self: Pin<&mut Self>) {
        let mut rust = self.as_mut().rust_mut();
        rust.koil.stop_reading();
        rust.sync = None;
    }

    fn take_sync(mut self: Pin<&mut Self>) -> QString {
        let mut rust = self.as_mut().rust_mut();
        let rust = &mut *rust;
        let Some((koil, mut synced)) = rust.sync.take() else {
            return QString::default();
        };
        if !rust.koil.is_as_copied() || !rust.waiting.is_empty() {
            return QString::default();
        }
        rust.koil.set(koil);
        if !synced.failed {
            rust.on_disk = listing::as_read(&rust.koil);
        }
        // Moved, the listing is rendered again.
        if !synced.failed && !synced.moved {
            rust.count_sizes(&mut synced.notes);
            rust.timed = synced.notes.times.clone();
            rust.executables = std::mem::take(&mut synced.looks.executables);
            rust.files = Arc::new(std::mem::take(&mut synced.looks.files));
        }
        // The undo steps follow what was renamed on disk.
        rust.history.merge_changed(&mut rust.koil);
        to_json(&synced)
    }

    fn resolve(
        self: Pin<&mut Self>,
        text: &QString,
        hidden: &QString,
        conflicts: &QString,
    ) -> QString {
        if self.busy().is_some() {
            return to_json(&listing::Merge::default());
        }
        let mut rust = self.rust_mut();
        let hidden = read_hidden(hidden);
        let conflicts: Vec<Conflict> = from_json(conflicts);
        let rust = &mut *rust;
        let sizes = rust.sizes.known(rust.measure());
        to_json(&listing::resolve(
            &mut rust.koil,
            &sizes,
            &text.to_string(),
            &hidden,
            &conflicts,
        ))
    }

    fn open(mut self: Pin<&mut Self>, location: &QString) -> QString {
        if let Some(busy) = self.busy() {
            return outcome(Err(busy));
        }
        let (settings, location) = (self.settings(), location.to_string());
        let remote = self.reads_remote(&[&location]);
        let opened = self.as_mut().reading(remote, move |koil| {
            (koil.open_with(location, settings))
                .map(|()| listing::not_searched(koil))
                .map_err(|e| listing::describe_open(&e))
        });
        outcome(opened.unwrap_or_else(|| Err(STOPPED.to_string())))
    }

    fn take_settings(mut self: Pin<&mut Self>) -> QString {
        if let Some(busy) = self.busy() {
            return QString::from(busy.as_str());
        }
        let settings = self.settings();
        if &settings == self.koil.settings() {
            return QString::default();
        }
        let remote = self.reads_remote(&[]);
        let message = (self.as_mut()).reading(remote, move |koil| take_settings(koil, settings));
        QString::from(message.unwrap_or_else(|| STOPPED.to_string()).as_str())
    }

    fn render(mut self: Pin<&mut Self>) -> QString {
        let (measure, slow) = (self.measure(), self.reads_remote(&[]));
        // Before it's sorted by them, so the small ones are known.
        let dirs = listing::size_dirs(&self.koil);
        self.want_sizes(dirs);
        let rendered = self.as_mut().ask_koil(slow, move |koil, sizes| {
            listing::render(koil, &sizes.known(measure))
        });
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        // Stopped, it's shown all the same: koil has read it.
        let mut rendered = rendered
            .unwrap_or_else(|| listing::render_read(&rust.koil, &rust.sizes.known(measure)));
        rust.count_sizes(&mut rendered.notes);
        rust.timed = rendered.notes.times.clone();
        rust.executables = std::mem::take(&mut rendered.looks.executables);
        rust.files = Arc::new(std::mem::take(&mut rendered.looks.files));
        let on_disk = listing::as_read(&rust.koil);
        rendered.changed = on_disk != rust.on_disk;
        rust.was_on_disk = std::mem::replace(&mut rust.on_disk, on_disk);
        to_json(&rendered)
    }

    fn follow(&self, text: &QString, hidden: &QString, steps: &QString, restored: bool) -> QString {
        let followed = listing::changed_since(
            &self.koil,
            &self.sizes.known(self.measure()),
            &self.was_on_disk,
            (&text.to_string(), &read_hidden(hidden)),
            &from_json(steps),
            restored,
        );
        followed.map_or(QString::default(), |followed| to_json(&followed))
    }

    fn dir_sizes(&self) -> QString {
        let sized = self.sized.iter().copied();
        let sizes = self.sizes.known(self.measure());
        to_json(&listing::notes(&self.koil, &sizes, sized))
    }

    fn times(&self) -> QString {
        let timed = self.timed.iter().copied();
        let sizes = self.sizes.known(self.measure());
        to_json(&listing::notes(&self.koil, &sizes, timed))
    }

    fn path_syntax(&self, line: &QString) -> QString {
        let (path, regex) = (line.to_string(), self.regex);
        if !self.reads_remote(&[&path]) {
            return to_json(&listing::path_syntax(&self.koil, &path, regex));
        }
        let (koil, thread, line) = (self.koil.clone(), self.qt_thread(), line.clone());
        let job = move || listing::path_syntax(&koil, &path, regex);
        let give = move |spans| {
            let _ = thread.queue(move |koil| koil.path_colored(line, to_json(&spans)));
        };
        let spans = (self.typed).run_for(BLOCKS_FOR, Typed::Path, job, give);
        spans.map_or(QString::default(), |spans| to_json(&spans))
    }

    fn find(mut self: Pin<&mut Self>, dir: &QString, words: &QString) -> QString {
        let (place, settings) = ((dir.to_string(), words.to_string()), self.settings());
        let thread = self.qt_thread();
        let share = remote::share_of(self.koil.current_dir());
        let mut rust = self.as_mut().rust_mut();
        let rust = &mut *rust;
        let stop = Arc::new(AtomicBool::new(false));
        std::mem::replace(&mut rust.find_stop, Arc::clone(&stop)).store(true, Ordering::Relaxed);
        let (koil, stopped) = (rust.koil.shared(), Arc::clone(&stop));
        let indexes = rust.indexes.clone();
        let job = move || {
            let index = match indexes.get(&koil, &place.0, &settings, &stop) {
                index::Found::Index(index) => Some(index),
                index::Found::Walk => None,
                index::Found::Stopped => return QString::default(),
            };
            let (dir, words) = (&place.0, &place.1);
            let found = listing::find(&koil, index.as_deref(), dir, words, settings, stop);
            found.map_or(QString::default(), |found| to_json(&found))
        };
        // Without threads, on the web.
        if cfg!(target_os = "emscripten") {
            return job();
        }
        let (dir, words) = (dir.clone(), words.clone());
        let give = move |found: QString| {
            let _ = thread.queue(move |koil| {
                if !stopped.load(Ordering::Relaxed) {
                    koil.found(dir, words, found);
                }
            });
        };
        let found = (rust.finds).run_for(SYNC_BLOCKS_FOR, share, job, give);
        found.unwrap_or_default()
    }

    fn stop_find(self: Pin<&mut Self>) {
        self.find_stop.store(true, Ordering::Relaxed);
    }

    fn prepare_find(self: Pin<&mut Self>, dir: &QString) {
        let (settings, thread) = (self.settings(), self.qt_thread());
        let done = move || {
            let _ = thread.queue(|koil| koil.find_indexed());
        };
        let koil = self.koil.shared();
        self.indexes
            .prepare(koil, &dir.to_string(), &settings, done);
    }

    fn find_skips(mut self: Pin<&mut Self>, dir: &QString, skip: &QString) {
        self.as_mut().stop_skips();
        let stopped = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().skips_stop = Arc::clone(&stopped);
        let job = self.skips_in(dir, skip, Arc::clone(&stopped));
        // Without threads, on the web.
        if cfg!(target_os = "emscripten") {
            return self.skips_found(job());
        }
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let found = job();
            let _ = thread.queue(move |koil| {
                if !stopped.load(Ordering::Relaxed) {
                    koil.skips_found(found);
                }
            });
        });
    }

    fn skips(mut self: Pin<&mut Self>, dir: &QString, skip: &QString) -> QString {
        let stop = Arc::new(AtomicBool::new(false));
        let job = self.skips_in(dir, skip, Arc::clone(&stop));
        let found = self
            .as_mut()
            .in_work("Looking", (BLOCKS_FOR, OnEsc::Leave), job);
        found.unwrap_or_else(|| {
            stop.store(true, Ordering::Relaxed);
            to_json(&Skips {
                message: STOPPED.to_string(),
                ..Skips::default()
            })
        })
    }

    fn stop_skips(self: Pin<&mut Self>) {
        self.skips_stop.store(true, Ordering::Relaxed);
    }

    fn found_marks(&self, words: &QString, names: &QString) -> QString {
        let names: Vec<String> = from_json(names);
        to_json(&listing::found_marks(&words.to_string(), &names))
    }

    fn find_syntax(&self, words: &QString) -> QString {
        to_json(&listing::find_syntax(&words.to_string()))
    }

    fn find_regex(&self, words: &QString) -> QString {
        let regex = Pattern::Find(words.to_string()).to_regex(&self.settings().find_skip);
        QString::from(regex.unwrap_or_default().as_str())
    }

    fn complete(self: Pin<&mut Self>, line: &QString, cursor: i32, files: bool) -> QString {
        let cursor = usize::try_from(cursor).unwrap_or(0);
        to_json(&self.completion(line.to_string(), cursor, files))
    }

    fn complete_shell(
        mut self: Pin<&mut Self>,
        command: &QString,
        shell: &QString,
        environment: bool,
    ) -> QString {
        let kind = shell::Kind::of(&shell.to_string());
        let path = shell::search_path(environment);
        let completion = shell::complete(&command.to_string(), kind, &path, |word| {
            let (settings, slow) = (self.settings(), self.reads_remote(&[word]));
            let word = word.to_string();
            let completion = self.as_mut().ask_koil(slow, move |koil, _| {
                listing::complete_for_shell(koil, &word, &settings)
            });
            completion.unwrap_or_default()
        });
        to_json(&completion)
    }

    /// What Tab completes in the path `line` at `cursor` (see
    /// `listing::complete`), on the work's thread if it's on a share.
    fn completion(
        mut self: Pin<&mut Self>,
        line: String,
        cursor: usize,
        files: bool,
    ) -> listing::Completion {
        let (settings, slow) = (self.settings(), self.reads_remote(&[line.trim()]));
        let completion = self.as_mut().ask_koil(slow, move |koil, _| {
            listing::complete(koil, &line, cursor, &settings, files)
        });
        completion.unwrap_or_default()
    }

    fn check(mut self: Pin<&mut Self>, text: &QString, hidden: &QString) -> QString {
        let (text, hidden) = (text.to_string(), read_hidden(hidden));
        let this = self.checks + 1;
        self.as_mut().rust_mut().checks = this;
        // Those pasted: the others are the open dir's.
        let ids = hidden.iter().filter_map(|h| h.text.parse().ok().map(Id));
        let pasted = ids.filter(|&id| !self.koil.is_listed(id));
        let lane = match self.reads_remote(&[]) || self.any_remote(pasted) {
            true => Typed::RemoteProblems,
            false => Typed::Problems,
        };
        if cfg!(target_os = "emscripten") {
            return to_json(&listing::check(&self.koil, &text, &hidden));
        }
        let (koil, thread) = (self.koil.shared(), self.qt_thread());
        let job = move || listing::check(&koil, &text, &hidden);
        let give = move |found| {
            let _ = thread.queue(move |koil| {
                if koil.checks == this {
                    koil.checked(to_json(&found));
                }
            });
        };
        let found = (self.typed).run_for(BLOCKS_FOR, lane, job, give);
        found.map_or(QString::default(), |found| to_json(&found))
    }

    fn update(
        mut self: Pin<&mut Self>,
        path: &QString,
        text: &QString,
        hidden: &QString,
        open: &QString,
        words: &QString,
    ) -> QString {
        let failed = |message| listing::Updated {
            message,
            ..listing::Updated::default()
        };
        if let Some(busy) = self.busy() {
            return to_json(&failed(busy));
        }
        let settings = self.settings();
        let (path, text, open) = (path.to_string(), text.to_string(), open.to_string());
        let words = words.to_string();
        let mut hidden = read_hidden(hidden);
        let remote = self.reads_remote(&[path.trim(), &open]);
        let update = move |koil: &mut _, text: &str, hidden: &[Hidden]| {
            let open = (!open.is_empty()).then_some(open.as_str());
            let words = (!words.is_empty()).then_some(words.as_str());
            listing::update(koil, &path, text, hidden, &settings, open, words)
        };
        if !hidden.iter().any(|h| h.text.starts_with(listing::IN_ZIP)) {
            let updated = (self.as_mut()).reading(remote, move |koil| update(koil, &text, &hidden));
            return to_json(&updated.unwrap_or_else(|| failed(STOPPED.to_string())));
        }
        // Entries pasted from a zip are unpacked first, however big.
        let mut unpacking = match self.as_mut().rust_mut().pasted.unpacking() {
            Ok(unpacking) => unpacking,
            Err(why) => return to_json(&failed(format!("Can't make a dir to unpack in: {why}"))),
        };
        let stop = unpacking.stop.clone();
        let updated =
            self.as_mut()
                .with_koil("Unpacking", (BLOCKS_FOR, OnEsc::Leave), move |koil, _| {
                    let updated = match unpacking.give_ids(koil, &text, &mut hidden) {
                        Ok(()) => update(koil, &text, &hidden),
                        Err(problem) => listing::Updated {
                            message: problem.message.clone(),
                            problems: vec![problem],
                            ..listing::Updated::default()
                        },
                    };
                    (updated, unpacking)
                });
        let Some((updated, unpacking)) = updated else {
            stop.store(true, Ordering::Relaxed);
            return to_json(&failed(STOPPED.to_string()));
        };
        self.rust_mut().pasted.keep(unpacking);
        to_json(&updated)
    }

    fn pending_lines(&self, text: &QString, hidden: &QString) -> QString {
        to_json(&listing::pending_lines(
            &self.koil,
            &text.to_string(),
            &read_hidden(hidden),
            &self.executables,
        ))
    }

    fn target_on_line(
        self: Pin<&mut Self>,
        text: &QString,
        hidden: &QString,
        line: i32,
    ) -> QString {
        let Ok(line) = usize::try_from(line) else {
            return to_json(&None::<listing::Target>);
        };
        let (text, hidden, slow) = (
            text.to_string(),
            read_hidden(hidden),
            self.reads_remote(&[]),
        );
        let target = self.ask_koil(slow, move |koil, _| {
            listing::target_on_line(koil, &text, &hidden, line)
        });
        to_json(&target.unwrap_or_else(|| Some(listing::Target::Error(STOPPED.to_string()))))
    }

    fn up(&self, text: &QString, hidden: &QString, line: i32, count: i32) -> QString {
        to_json(&listing::up(
            &self.koil,
            &text.to_string(),
            &read_hidden(hidden),
            usize::try_from(line).unwrap_or(usize::MAX),
            usize::try_from(count).unwrap_or(0),
        ))
    }

    fn folder_on_line(&self, text: &QString, hidden: &QString, line: i32) -> QString {
        to_json(&listing::folder_on_line(
            &self.koil,
            &text.to_string(),
            &read_hidden(hidden),
            usize::try_from(line).unwrap_or(usize::MAX),
        ))
    }

    fn path_on_line(&self, text: &QString, hidden: &QString, line: i32) -> QString {
        let path = match usize::try_from(line) {
            Ok(line) => {
                listing::path_on_line(&self.koil, &text.to_string(), &read_hidden(hidden), line)
            }
            // `/`, which Windows would read as its current drive's root.
            Err(_) if self.koil.shows_drives() => {
                Err("The drives aren't a folder on disk".to_string())
            }
            Err(_) => listing::unicode(self.koil.current_dir()),
        };
        listed("path", path)
    }

    fn paths_on_lines(&self, text: &QString, hidden: &QString, lines: &QString) -> QString {
        let lines: Vec<(usize, usize)> = from_json(lines);
        let (text, hidden) = (text.to_string(), read_hidden(hidden));
        let paths = if lines.is_empty() {
            listing::paths_in_field(&self.koil, &text, &hidden)
        } else {
            listing::paths_on_lines(&self.koil, &text, &hidden, &lines)
        };
        listed("paths", paths)
    }

    fn unpack_zip(mut self: Pin<&mut Self>, path: &QString, places: &QStringList) -> QString {
        let unpacked = |paths: Result<Vec<PathBuf>, String>| listed("paths", paths);
        if let Some(busy) = self.busy() {
            return unpacked(Err(busy));
        }
        let into = match self.as_mut().rust_mut().pasted.for_command() {
            Ok(into) => into,
            Err(why) => return unpacked(Err(format!("Can't make a dir to unpack it in: {why}"))),
        };
        let path = PathBuf::from(path.to_string());
        let places: Vec<String> = places.iter().map(ToString::to_string).collect();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        let paths = self
            .as_mut()
            .in_work("Unpacking", (BLOCKS_FOR, OnEsc::Leave), move || {
                archive::unpack(&path, &places, &into, &stopped)
            });
        unpacked(paths.unwrap_or_else(|| {
            // Not only the wait: it would go on filling the disk.
            stop.store(true, Ordering::Relaxed);
            Err(STOPPED.to_string())
        }))
    }

    fn links_on_lines(
        &self,
        text: &QString,
        hidden: &QString,
        lines: &QString,
        at: i32,
        dirs: &QStringList,
    ) -> QString {
        let lines: Vec<(usize, usize)> = from_json(lines);
        let text = text.to_string();
        let links = listing::links_on_lines(
            &self.koil,
            &text,
            &read_hidden(hidden),
            &lines,
            usize::try_from(at).ok(),
            &paths(dirs),
        );
        listed("paths", links)
    }

    fn pasted_entry(&self, line: &QString, hidden: &QString) -> QString {
        let entry = listing::pasted_entry(&self.koil, &line.to_string(), &read_hidden(hidden));
        listed("path", entry.unwrap_or(Ok(String::new())))
    }

    fn pasted_looks(&self, ids: &QStringList) -> QString {
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        if !self.any_remote(listing::known(&ids)) {
            return to_json(&listing::pasted_looks(&self.koil, &ids));
        }
        let (koil, thread, asked) = (self.koil.shared(), self.qt_thread(), ids.clone());
        let job = move || listing::pasted_looks(&koil, &asked);
        let key = QString::from(ids.join("\n").as_str());
        let give = move |looks| {
            let _ = thread.queue(move |koil| koil.pasted_looked(key, to_json(&looks)));
        };
        let looks = (self.typed).run_for(BLOCKS_FOR, Typed::Pasted, job, give);
        to_json(&looks.unwrap_or_else(|| listing::pasted_from(&self.koil, &ids)))
    }

    fn current_dir(&self) -> QString {
        path_string(self.koil.current_dir())
    }

    fn shown_dir(&self) -> QString {
        QString::from(listing::show_path(self.koil.current_dir()).as_str())
    }

    fn file_at(mut self: Pin<&mut Self>, location: &QString) -> QString {
        let location = location.to_string();
        let shown = |file: Option<PathBuf>| file.unwrap_or_default().to_string_lossy().into_owned();
        let slow = self.reads_remote(&[&location]);
        let file = self
            .as_mut()
            .ask_koil(slow, move |koil, _| listing::file_at(koil, &location));
        listed("path", file.map(shown).ok_or_else(|| STOPPED.to_string()))
    }

    fn kind_at(mut self: Pin<&mut Self>, path: &QString) -> QString {
        let path = PathBuf::from(path.to_string());
        self.as_mut().rust_mut().stopped = false;
        let slow = remote::is_network(&path);
        let ask = move || match path.metadata() {
            Ok(meta) if meta.is_dir() => "dir",
            Ok(meta) if meta.is_file() => "file",
            _ => "",
        };
        let kind = match slow {
            true => self.in_work("Reading", (BLOCKS_FOR, OnEsc::Leave), ask),
            false => Some(ask()),
        };
        QString::from(kind.unwrap_or_default())
    }

    fn used_settings(&self) -> QString {
        let settings = self.koil.settings();
        to_json(&serde_json::json!({
            "showHidden": settings.show_hidden,
            "gitignore": settings.respect_gitignore,
            "regex": settings.regex,
            "sort": settings.sort.by,
            "sortReverse": settings.sort.reverse,
            "findSort": settings.find_sort.by,
            "findSortReverse": settings.find_sort.reverse,
            "dirsFirst": settings.sort.dirs_first,
            "findSkip": settings.find_skip.join(","),
        }))
    }

    fn progress(&self) -> QString {
        let waiting = self.waiting.to_string();
        let stopping = self.progress.as_ref().is_some_and(|p| p.is_stopping());
        let text = match &self.progress {
            _ if stopping => "Stopping".to_string(),
            Some(progress) => listing::progress_text(&waiting, &progress.so_far()),
            None => waiting,
        };
        to_json(&json!({ "text": text, "stopping": stopping }))
    }

    fn was_stopped(&self) -> bool {
        self.stopped
    }

    fn path_from(&self, location: &QString) -> QString {
        path_string(&listing::written_path(&self.koil, &location.to_string()))
    }

    fn id_path(&self, id: &QString) -> QString {
        let path = listing::id_path(&self.koil, &id.to_string());
        QString::from(path.unwrap_or_default().as_str())
    }

    fn info(mut self: Pin<&mut Self>, path: &QString) -> QString {
        let path = PathBuf::from(path.to_string());
        let this = self.infos_asked + 1;
        self.as_mut().rust_mut().infos_asked = this;
        let share = remote::share_of(&path);
        if share.is_none() {
            return self.inspect(Some(info::read(&path)));
        }
        let (thread, read) = (self.qt_thread(), path.clone());
        let give = move |entry: info::Entry| {
            let _ = thread.queue(move |mut koil| {
                if koil.infos_asked == this {
                    let path = path_string(entry.path());
                    let info = koil.as_mut().inspect(Some(entry));
                    koil.info_read(path, info);
                }
            });
        };
        let entry = (self.infos).run_for(BLOCKS_FOR, share, move || info::read(&read), give);
        if entry.is_some() {
            return self.inspect(entry);
        }
        self.inspect(None);
        to_json(&info::reading(&path))
    }

    fn info_again(self: Pin<&mut Self>) -> QString {
        let info = self.show_inspected();
        self.give_info(info, false)
    }

    fn info_closed(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().infos_asked += 1;
        if self.as_mut().rust_mut().stop_inspecting() {
            self.watch();
        }
    }

    fn read_preview(self: Pin<&mut Self>, path: &QString) {
        if cfg!(target_os = "emscripten") {
            return;
        }
        let (thread, settings) = (self.qt_thread(), self.koil.settings().clone());
        let sizes = self.sizes.clone();
        // The last one's, stopped, and this one's in its place.
        let stop = Arc::new(AtomicBool::new(false));
        let last = std::mem::replace(&mut *self.preview_stop.lock().unwrap(), Arc::clone(&stop));
        last.store(true, Ordering::Relaxed);
        let path = path.to_string();
        let share = remote::share_of(Path::new(&path));
        self.previews.run(share, move || {
            cloud::never_download();
            let properties = |file: &Path| {
                let json = ffi::file_properties(&QString::from(&*file.to_string_lossy()));
                serde_json::from_str(&json.to_string()).unwrap_or_default()
            };
            let give = |preview: &preview::Preview| {
                let (path, preview) = (QString::from(&path), to_json(preview));
                let _ = thread.queue(move |koil| koil.preview_read(path, preview));
            };
            let dropped = || stop.load(Ordering::Relaxed);
            let file = Path::new(&path);
            let preview = preview::read(file, &settings, properties, cloud::not_downloaded, &stop);
            if !dropped() {
                preview::with_size(preview, file, &sizes, dropped, give);
            }
        });
    }

    fn stop_preview(&self) {
        let stop = self.preview_stop.lock().unwrap();
        stop.store(true, Ordering::Relaxed);
    }

    /// Has `entry` be what K shows (see `KoilRust::inspect`), and gives it
    /// as `info` does.
    fn inspect(mut self: Pin<&mut Self>, entry: Option<info::Entry>) -> QString {
        let wanted = self.as_mut().rust_mut().inspect(entry);
        let info = self.show_inspected();
        self.give_info(info, wanted)
    }

    /// `info` as QML takes it, once its dir isn't counted any more if it's
    /// done (see `stop_inspecting`), and the dirs counted are watched (see
    /// `watch`) if they changed, which `wanted` says they did.
    fn give_info(mut self: Pin<&mut Self>, info: Info, mut wanted: bool) -> QString {
        if !info.counting {
            wanted |= self.as_mut().rust_mut().stop_inspecting();
        }
        if wanted {
            self.as_mut().watch();
        }
        to_json(&info)
    }

    fn actions(mut self: Pin<&mut Self>) -> QString {
        let lines = listing::actions(&self.koil);
        self.as_mut().rust_mut().shown = lines.iter().map(|l| l.action.clone()).collect();
        to_json(&lines)
    }

    fn has_changes(&self) -> bool {
        self.koil.has_changes()
    }

    fn apply(mut self: Pin<&mut Self>, picked: &QString, for_good: bool) -> QString {
        let failed = |message: String, lost: Vec<String>| {
            let failed = json!({ "ok": false, "stopped": false, "message": message, "spans": [], "unapply": null, "forGood": lost });
            to_json(&failed)
        };
        if let Some(busy) = self.busy() {
            return failed(busy, Vec::new());
        }
        let actions: Vec<Action> = pick(&self.shown, picked);
        let (pending, had) = (self.koil.pending(), self.koil.history().len());
        let place = Place::of(&self.koil);
        // What it deletes for good is asked about first (see `for_good`),
        // as there's no trash where it is.
        let picked = actions.clone();
        let applied = self.as_mut().changing("Applying", move |koil| {
            let lost: Vec<Option<PathBuf>> = (picked.iter())
                .map(|action| Some(action.deletes_for_good()?.to_path_buf()))
                .collect();
            if !for_good && lost.iter().any(Option::is_some) {
                return Err(lost);
            }
            let lost: Vec<PathBuf> = lost.into_iter().flatten().collect();
            Ok(koil.apply_only(&picked, &lost))
        });
        let applied = match applied {
            Some(Ok(applied)) => applied,
            Some(Err(lost)) => {
                let lost: Vec<Action> = (actions.iter().zip(lost))
                    .filter(|(_, lost)| lost.is_some())
                    .map(|(action, _)| action.clone())
                    .collect();
                return failed(String::new(), listing::action_lines(&self.koil, &lost));
            }
            None => return failed("The apply failed".to_string(), Vec::new()),
        };
        let mut this = self.rust_mut();
        let this = &mut *this;
        // The apply it made, if it ran anything.
        // As many as the confirmation listed, not Koil's steps (a swap
        // takes three), of each kind, and how many are left to apply later.
        // Stopped, what it had done by then.
        let stopped = match &applied {
            Err(KoilError::ApplyStopped { done, .. }) => Some(done),
            _ => None,
        };
        let done = stopped.unwrap_or(&actions);
        let (changes, kinds) = (done.len(), listing::action_kinds(done));
        let stopped = stopped.is_some();
        if applied.is_ok() || stopped {
            forget_cut(&this.koil, done);
        }
        let history = this.koil.history();
        let made = ((applied.is_ok() || stopped) && history.len() > had).then(|| history.last());
        let unapply = made.flatten().map(|made| Unapply {
            time: made.time,
            changes,
            kinds: kinds.clone(),
            pending,
            place,
        });
        let left = match this.koil.changes().len() {
            0 => String::new(),
            left => format!(", {left} left"),
        };
        let applied = (applied
            .map(|report| counted_message(of_changes(report, changes), "applied", &kinds, &left)))
        .map_err(|e| match stopped {
            true => listing::describe_apply(&this.koil, &e) + &left,
            false => listing::describe_apply(&this.koil, &e),
        });
        // The sizes kept that it changed, before the watcher tells.
        for action in &actions {
            for path in action.removes().into_iter().chain(action.creates()) {
                this.sizes.changed(path);
            }
        }
        this.history.merge(&mut this.koil);
        web::disk_changed();
        let (ok, (message, spans)) = match applied {
            Ok(said) => (true, said),
            Err(message) => (false, (message, Vec::new())),
        };
        let applied = json!({ "ok": ok, "stopped": stopped, "message": message, "spans": spans, "unapply": unapply, "forGood": [] });
        to_json(&applied)
    }

    fn discard(self: Pin<&mut Self>, picked: &QString) -> QString {
        if let Some(busy) = self.busy() {
            return outcome(Err(busy));
        }
        let actions: Vec<Action> = pick(&self.shown, picked);
        let remote = self.reads_remote(&[]);
        let discarded = self.reading(remote, move |koil| {
            let before: Vec<Action> = koil.changes().into_iter().map(|c| c.action).collect();
            let report = (koil.discard_only(&actions))
                .map_err(|e| format!("Can't read the listing again: {e}"))?;
            // Of the kinds it took back, with those that needed one (more
            // than picked, maybe): what's no longer pending.
            let left: HashSet<Action> = koil.changes().into_iter().map(|c| c.action).collect();
            let gone: Vec<Action> = before.into_iter().filter(|a| !left.contains(a)).collect();
            Ok(counted_message(
                report,
                "discarded",
                &listing::action_kinds(&gone),
                "",
            ))
        });
        said_outcome(discarded.unwrap_or_else(|| Err(STOPPED.to_string())))
    }

    fn create_steps(self: Pin<&mut Self>, paths: &QString) -> QString {
        let (paths, slow): (Vec<PathBuf>, _) = (from_json(paths), self.reads_remote(&[]));
        let steps = self.ask_koil(slow, move |koil, _| listing::create_steps(koil, &paths));
        listed("steps", steps.unwrap_or_else(|| Err(STOPPED.to_string())))
    }

    fn create(mut self: Pin<&mut Self>, paths: &QString) -> QString {
        if let Some(busy) = self.busy() {
            return outcome(Err(busy));
        }
        let paths: Vec<PathBuf> = from_json(paths);
        // A copy can be of a big dir.
        let copies = (paths.iter()).any(|path| self.koil.copied_from(path).is_some());
        let waiting = if copies { "Copying" } else { "Creating" };
        let making = paths.clone();
        let created = self
            .as_mut()
            .changing(waiting, move |koil| listing::create_now(koil, &making));
        let created = created.unwrap_or_else(|| Err(format!("{waiting} failed")));
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        // With the new dirs they're in.
        for path in &paths {
            rust.sizes.changed(path);
        }
        rust.history.merge(&mut rust.koil);
        web::disk_changed();
        outcome(created)
    }

    fn copy_lines(mut self: Pin<&mut Self>, files: &QStringList) -> QString {
        let paths = paths(files);
        let slow = remote::any_network(paths.iter().map(PathBuf::as_path));
        let files = (self.as_mut()).ask_koil(slow, move |koil, _| as_on_disk(koil, &paths));
        to_json(&match files {
            // Without changing Koil, which would stop a sync.
            Some(files) if files.is_empty() => CopyLines::default(),
            Some(files) => listing::copy_lines(&mut self.rust_mut().koil, files),
            None => CopyLines {
                message: STOPPED.to_string(),
                ..CopyLines::default()
            },
        })
    }

    fn moving_lines(&self, text: &QString, hidden: &QString) -> QString {
        let hidden = read_hidden(hidden);
        to_json(&listing::moving_lines(
            &self.koil,
            &text.to_string(),
            &hidden,
        ))
    }

    fn delete_steps(self: Pin<&mut Self>, paths: &QString) -> QString {
        let (paths, slow): (Vec<PathBuf>, _) = (from_json(paths), self.reads_remote(&[]));
        let steps = self.ask_koil(slow, move |koil, _| listing::delete_steps(koil, &paths));
        listed("steps", steps.unwrap_or_else(|| Err(STOPPED.to_string())))
    }

    fn delete_now(mut self: Pin<&mut Self>, paths: &QString) -> QString {
        if let Some(busy) = self.busy() {
            return outcome(Err(busy));
        }
        let paths: Vec<PathBuf> = from_json(paths);
        let deleting = paths.clone();
        let deleted = self
            .as_mut()
            .changing("Deleting", move |koil| listing::delete_now(koil, &deleting));
        let deleted = deleted.unwrap_or_else(|| Err("The delete failed".to_string()));
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        for path in &paths {
            rust.sizes.changed(path);
        }
        rust.history.merge(&mut rust.koil);
        web::disk_changed();
        outcome(deleted)
    }

    fn copies_of(
        self: Pin<&mut Self>,
        path: &QString,
        text: &QString,
        hidden: &QString,
    ) -> QString {
        let (path, slow) = (PathBuf::from(path.to_string()), self.reads_remote(&[]));
        let (text, hidden) = (text.to_string(), read_hidden(hidden));
        let copies = self.ask_koil(slow, move |koil, _| {
            let path = (!path.as_os_str().is_empty()).then_some(path.as_path());
            let listing = (!text.is_empty()).then_some((text.as_str(), hidden.as_slice()));
            listing::copies_of(koil, path, listing)
        });
        listed("copies", copies.unwrap_or_else(|| Err(STOPPED.to_string())))
    }

    fn history(self: Pin<&mut Self>) -> QString {
        if let Some(busy) = self.busy() {
            return listed("history", Err::<listing::HistoryList, _>(busy));
        }
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        // With what other Koils applied or undid.
        rust.history.merge(&mut rust.koil);
        web::disk_changed();
        let mut list = listing::history(&rust.koil);
        if let Ok(list) = &mut list {
            rust.shown_history = std::mem::take(&mut list.applied);
            rust.shown_steps = (list.steps.iter())
                .map(|step| (step.group, step.step))
                .collect();
        }
        listed("history", list)
    }

    fn undo(mut self: Pin<&mut Self>, picked: &QString, for_good: bool) -> QString {
        if let Some(busy) = self.busy() {
            return undo_outcome(Err(busy), Vec::new());
        }
        let steps = {
            let mut rust = self.as_mut().rust_mut();
            let rust = &mut *rust;
            let steps = picked_steps(&rust.shown_history, &rust.shown_steps, picked);
            // Those another Koil undid since aren't undone again.
            rust.history.merge(&mut rust.koil);
            web::disk_changed();
            steps
        };
        let picked = steps.clone();
        let undone = self.as_mut().changing("Undoing", move |koil| {
            let steps = picked
                .iter()
                .flat_map(|(applied, steps)| steps.iter().filter_map(|&k| applied.steps.get(k)));
            undo_for_good(koil, steps, for_good, |koil, lost| {
                koil.undo_some(&picked, lost)
            })
        });
        let undone = match undone {
            Some(Ok(undone)) => undone,
            Some(Err(lost)) => {
                return undo_outcome(
                    Ok((String::new(), Vec::new())),
                    listing::undo_lines(self.koil.current_dir(), &lost),
                );
            }
            None => return undo_outcome(Err("The undo failed".to_string()), Vec::new()),
        };
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        // Of the kinds the undo history listed them as.
        let kinds = listing::undo_kinds(
            (steps.iter()).flat_map(|(applied, steps)| steps.iter().map(|&k| &applied.steps[k])),
        );
        let undone = undo_message(&rust.koil, undone, &kinds);
        // The sizes kept that it changed, before the watcher tells.
        for (applied, steps) in &steps {
            for path in steps.iter().flat_map(|&k| applied.steps[k].paths()) {
                rust.sizes.changed(path);
            }
        }
        rust.history.merge(&mut rust.koil);
        web::disk_changed();
        undo_outcome(undone, Vec::new())
    }

    fn unapply(mut self: Pin<&mut Self>, unapply: &QString, for_good: bool) -> QString {
        if let Some(busy) = self.busy() {
            return undo_outcome(Err(busy), Vec::new());
        }
        let Some(Unapply {
            time,
            changes,
            kinds,
            pending,
            place,
        }) = from_json(unapply)
        else {
            return undo_outcome(Err(KoilError::NothingToUndo.to_string()), Vec::new());
        };
        let applied = {
            let mut rust = self.as_mut().rust_mut();
            let rust = &mut *rust;
            // As another Koil left it (undone there, it isn't here).
            rust.history.merge(&mut rust.koil);
            web::disk_changed();
            rust.koil.history().iter().find(|a| a.time == time).cloned()
        };
        let picked = applied.clone();
        let undone = self.as_mut().changing("Undoing", move |koil| {
            let Some(applied) = picked else {
                return Ok((Err(KoilError::NothingToUndo), true));
            };
            undo_for_good(koil, &applied.steps, for_good, |koil, lost| {
                let undone = koil.unapply(&applied, pending, lost);
                // Where the user was, if the apply took that away.
                let back = undone.is_err() || place.open_in(koil);
                (undone, back)
            })
        });
        let (undone, back) = match undone {
            Some(Ok(undone)) => undone,
            Some(Err(lost)) => {
                return undo_outcome(
                    Ok((String::new(), Vec::new())),
                    listing::undo_lines(self.koil.current_dir(), &lost),
                );
            }
            None => return undo_outcome(Err("The undo failed".to_string()), Vec::new()),
        };
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        // As many as the question listed, of the kinds it listed, which
        // are pending again, as `apply` says.
        let undone = undo_message(
            &rust.koil,
            undone.map(|report| of_changes(report, changes)),
            &kinds,
        );
        // The sizes kept that it changed, before the watcher tells.
        for path in applied
            .iter()
            .flat_map(|a| &a.steps)
            .flat_map(|step| step.paths())
        {
            rust.sizes.changed(path);
        }
        rust.history.merge(&mut rust.koil);
        web::disk_changed();
        undo_outcome_at(undone, Vec::new(), !back)
    }

    fn forget_history(self: Pin<&mut Self>, picked: &QString) {
        if self.busy().is_some() {
            return;
        }
        let mut rust = self.rust_mut();
        let rust = &mut *rust;
        let steps = picked_steps(&rust.shown_history, &rust.shown_steps, picked);
        rust.history.forget(&mut rust.koil, &steps);
    }

    fn visited(self: Pin<&mut Self>) {
        let mut rust = self.rust_mut();
        if let Some(dir) = recent::open_dir(&rust.koil) {
            rust.recent.visit(&dir, recent::now());
        }
    }

    fn recent_folders(self: Pin<&mut Self>, words: &QString, most: i32) -> QString {
        let mut rust = self.rust_mut();
        let (words, open) = (words.to_string(), recent::open_dir(&rust.koil));
        let words: Vec<&str> = words.split_whitespace().collect();
        let most = usize::try_from(most).unwrap_or(0);
        let folders = rust.recent.folders();
        to_json(&recent::listed(
            folders,
            &words,
            open.as_deref(),
            most,
            recent::now(),
        ))
    }

    fn recent_matches(&self, dirs: &QString, words: &QString) -> QString {
        let dirs: Vec<String> = from_json(dirs);
        let words = words.to_string();
        let words: Vec<&str> = words.split_whitespace().collect();
        let found: Vec<bool> = dirs
            .iter()
            .map(|dir| recent::matches(dir, &words))
            .collect();
        to_json(&found)
    }

    fn forget_folders(self: Pin<&mut Self>, dirs: &QString) -> QString {
        let dirs: Vec<String> = from_json(dirs);
        to_json(&self.rust_mut().recent.forget(&dirs))
    }

    fn bring_back_folders(self: Pin<&mut Self>, forgotten: &QString) {
        self.rust_mut().recent.bring_back(from_json(forgotten));
    }

    fn mount(mut self: Pin<&mut Self>, location: &QString) -> QString {
        let location = location.to_string();
        let found =
            |path: &str, message: String| to_json(&json!({ "path": path, "message": message }));
        if !remote::is_share(&location) {
            return found(&location, String::new());
        }
        let path = self
            .as_mut()
            .in_work("Connecting", (BLOCKS_FOR, OnEsc::Leave), move || {
                remote::share_path(&location)
            });
        match path.flatten() {
            Some(Ok(path)) => found(
                &koil_core::with_slashes(&path).to_string_lossy(),
                String::new(),
            ),
            Some(Err(message)) => found("", message),
            None => found("", STOPPED.to_string()),
        }
    }
}

/// What an undo did, or why it didn't, as QML takes it: `{ ok, message,
/// spans, forGood }` (see `apply`), with what it would delete for good
/// (`lost`), to ask first.
fn undo_outcome(result: Result<(String, Vec<[usize; 2]>), String>, lost: Vec<String>) -> QString {
    undo_outcome_at(result, lost, false)
}

/// `undo_outcome`, with whether something else is open than before what was
/// undone was applied (`moved`, see `unapply`).
fn undo_outcome_at(
    result: Result<(String, Vec<[usize; 2]>), String>,
    lost: Vec<String>,
    moved: bool,
) -> QString {
    let (ok, (message, spans)) = match result {
        Ok(said) => (true, said),
        Err(message) => (false, (message, Vec::new())),
    };
    let ok = ok && lost.is_empty();
    let outcome =
        json!({ "ok": ok, "message": message, "spans": spans, "forGood": lost, "moved": moved });
    to_json(&outcome)
}

/// What a discard did, or why it didn't, as QML takes it: `{ ok, message,
/// spans }` (see `apply`).
fn said_outcome(result: Result<(String, Vec<[usize; 2]>), String>) -> QString {
    let (ok, (message, spans)) = match result {
        Ok(said) => (true, said),
        Err(message) => (false, (message, Vec::new())),
    };
    to_json(&json!({ "ok": ok, "message": message, "spans": spans }))
}

/// Runs `undo` on `koil` with what of `steps` it would delete for good
/// (see `Undo::deletes_for_good`) if `for_good`; if there's any without,
/// it runs nothing, and gives those steps, to ask first.
fn undo_for_good<'a, T>(
    koil: &mut koil_core::Koil,
    steps: impl IntoIterator<Item = &'a Undo>,
    for_good: bool,
    undo: impl FnOnce(&mut koil_core::Koil, &[PathBuf]) -> T,
) -> Result<T, Vec<Undo>> {
    let lost: Vec<(&Undo, PathBuf)> = (steps.into_iter())
        .filter_map(|step| Some((step, step.deletes_for_good()?.to_path_buf())))
        .collect();
    if !for_good && !lost.is_empty() {
        return Err(lost.into_iter().map(|(step, _)| step.clone()).collect());
    }
    let paths: Vec<PathBuf> = lost.into_iter().map(|(_, path)| path).collect();
    Ok(undo(koil, &paths))
}

/// Has `koil` take `settings` (see `take_settings`), and says what to tell.
fn take_settings(koil: &mut koil_core::Koil, settings: Settings) -> String {
    // A pattern to read the other way is opened again; if it can't be,
    // koil stays as it was, and the next update says why too.
    if listing::rereads(koil, &settings) {
        let location = koil.location();
        return match koil.open_with(location, settings) {
            Ok(()) => String::new(),
            Err(error) => listing::describe_open(&error),
        };
    }
    match koil.set_settings(settings) {
        Ok(warning) => (warning.as_ref())
            .map(|warning| warning.message(listing::show_path))
            .unwrap_or_default(),
        Err(error) => {
            let dir = listing::show_path(koil.current_dir());
            format!("Can't read `{dir}`: {}", listing::describe(&error))
        }
    }
}

/// `report`, of as many `changes` as the question listed.
fn of_changes(mut report: Report, changes: usize) -> Report {
    report.changes = changes;
    report
}

/// What the status line says of an undo of the kinds `kinds`: like "3
/// changes undone (2 TRASH · 1 MOVE)", with where its words are (see
/// [`counted_message`]), or why it couldn't.
fn undo_message(
    koil: &koil_core::Koil,
    undone: Result<Report, KoilError>,
    kinds: &[(String, usize)],
) -> Result<(String, Vec<[usize; 2]>), String> {
    match undone {
        Ok(report) => Ok(counted_message(report, "undone", kinds, "")),
        Err(KoilError::UndoBlocked { blocked, .. }) => Err(format!(
            "Can't undo: {}",
            blocked.message(|path| listing::shown_in(koil.current_dir(), path))
        )),
        Err(error) => Err(listing::describe_apply(koil, &error)),
    }
}

/// `n` changes, as a report says how many: `1 change`, `3 changes`.
fn changes_text(n: usize) -> String {
    match n {
        1 => "1 change".to_string(),
        n => format!("{n} changes"),
    }
}

/// What an apply or undo of `report`'s changes says, of the kinds `kinds`
/// (see `listing::kinds`): like "3 changes applied (2 MOVE · 1 COPY)",
/// then `rest` (", 2 left"), and a warning if there is one. With where the
/// kinds' words are in it, which the status line colors in the colors the
/// list of changes has them in.
fn counted_message(
    report: Report,
    done: &str,
    kinds: &[(String, usize)],
    rest: &str,
) -> (String, Vec<[usize; 2]>) {
    if kinds.is_empty() {
        return (report_message(report, &format!("{done}{rest}")), Vec::new());
    }
    let at = listing::utf16_len(&format!("{} {done} (", changes_text(report.changes)));
    let (counted, spans) = listing::kinds(kinds, at);
    (
        report_message(report, &format!("{done} ({counted}){rest}")),
        spans,
    )
}

/// Like "3 changes applied", and a warning if there is one.
fn report_message(report: Report, done: &str) -> String {
    let changes = changes_text(report.changes);
    match report.warning {
        Some(warning) => format!("{changes} {done}; {}", warning.message(listing::show_path)),
        None => format!("{changes} {done}"),
    }
}

// Unix's alone: Windows has no execute permission.
#[cfg(all(test, unix))]
mod tests {
    use std::fs;

    use notify::event::{DataChange, MetadataKind};

    use super::*;

    /// What's read in a copy takes Koil's place only if it didn't change
    /// since: any change stops it, and so does another copy.
    #[test]
    fn changes_stop_the_copy() {
        let dir = tempfile::tempdir().unwrap();
        let mut current = Current::default();
        let stopped = |stop: &Arc<AtomicBool>| stop.load(Ordering::Relaxed);
        assert!(!current.is_as_copied());
        let (mut copy, stop) = current.copy_to_read();
        copy.open(dir.path()).unwrap();
        // looking at it changes nothing
        assert!(!current.has_changes());
        assert!(current.is_as_copied() && !stopped(&stop));
        current.set(copy);
        assert!(!current.is_as_copied());

        let (_, stop) = current.copy_to_read();
        current.refresh().unwrap();
        assert!(!current.is_as_copied() && stopped(&stop));

        let (_, first) = current.copy_to_read();
        let (_, second) = current.copy_to_read();
        assert!(stopped(&first) && !stopped(&second));
        assert!(current.is_as_copied());
        current.stop_reading();
        assert!(!current.is_as_copied() && stopped(&second));
    }

    /// Windows tells a write as it tells a change of attributes: only one
    /// that hides what's listed, or shows what wasn't, matters, and with
    /// hidden entries shown, none does.
    #[cfg(windows)]
    #[test]
    fn writes_on_windows() {
        let dir = tempfile::tempdir().unwrap();
        // As koil-core has it, which the paths told are compared with.
        let root = dunce::canonicalize(dir.path()).unwrap();
        let (listed, other) = (root.join("listed"), root.join("other"));
        for file in [&listed, &other] {
            fs::write(file, "").unwrap();
        }
        let attrib = |flag: &str, path: &Path| {
            let mut command = std::process::Command::new("attrib");
            assert!(command.arg(flag).arg(path).status().unwrap().success());
        };
        let event = |kind, path: &Path| notify::Event::new(kind).add_path(path.to_path_buf());
        let modify = EventKind::Modify(ModifyKind::Any);
        let mut koil = koil_core::Koil::default();
        koil.open(&root).unwrap();
        let filter = |hides, writes| Filter {
            watched: koil.watched(),
            writes,
            files: Arc::new(HashMap::from([(listed.clone(), false)])),
            hides,
        };
        attrib("+h", &other);
        assert!(!filter(true, false).matters(&event(modify, &listed)));
        assert!(!filter(true, false).matters(&event(modify, &other)));
        // Sorted by size, a write changes what's shown.
        assert!(filter(true, true).matters(&event(modify, &listed)));
        // Files that come and go always matter.
        let create = EventKind::Create(notify::event::CreateKind::Any);
        assert!(filter(true, false).matters(&event(create, &root.join("new"))));
        attrib("+h", &listed);
        attrib("-h", &other);
        assert!(filter(true, false).matters(&event(modify, &listed)));
        assert!(filter(true, false).matters(&event(modify, &other)));
        assert!(!filter(false, false).matters(&event(modify, &listed)));
    }

    /// A chmod that makes a file listed one that can be run, or one that
    /// can't any more, matters, though it comes as a change of metadata, as
    /// a write's new time does; a write, a chmod that leaves it as it was,
    /// and a file that isn't listed don't.
    #[test]
    fn permissions_matter() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("run.sh");
        fs::write(&file, "").unwrap();
        let event = |kind, path: &Path| notify::Event::new(kind).add_path(path.to_path_buf());
        let metadata = EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any));
        let write = EventKind::Modify(ModifyKind::Data(DataChange::Content));
        let filter = Filter {
            files: Arc::new(HashMap::from([(file.clone(), false)])),
            ..Filter::default()
        };
        assert!(!filter.matters(&event(metadata, &file)));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o744)).unwrap();
        assert!(filter.matters(&event(metadata, &file)));
        assert!(!filter.matters(&event(write, &file)));
        let other = dir.path().join("other");
        fs::write(&other, "").unwrap();
        fs::set_permissions(&other, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!filter.matters(&event(metadata, &other)));
        // shown as one that can be run, it matters once it can't
        let filter = Filter {
            files: Arc::new(HashMap::from([(file.clone(), true)])),
            ..Filter::default()
        };
        assert!(!filter.matters(&event(metadata, &file)));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(filter.matters(&event(metadata, &file)));
    }
}
