//! Koil's listing, as the editor shows it: a line per entry: its icon, which
//! hides its ID (the editor's hidden text), two spaces, and its name, with a
//! `/` after a dir's. A new entry has no ID, so the user writes just its name.
//! The open dir (or pattern) is in the path field above it, which is read
//! with it.
//!
//! Positions in the text are in UTF-16 code units, as QML counts them.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::error::Error;
#[cfg(windows)]
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use devicons::Theme;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use koil_core::apply::Undo;
use koil_core::{
    Action, Applied, Conflict, ConflictKind, Edit, Entry, EntryErrorKind, EntryWarning, FindIndex,
    Id, Koil, KoilError, Location, Metadata, OpenError, Pattern, Settings, SoFar, SortBy, Undoable,
    UpdateError, UpdateOpenError, composed, in_drives, shown_name, with_slashes,
};
use serde::{Deserialize, Serialize};

use self::steps::Known;
pub use self::steps::{OnDisk, Steps};
use crate::archive;
use crate::link;
use crate::names;
use crate::sizes::{DirSize, Measure, SizeOf};

/// The icon of a file devicons has none for (its own is `*`, a glob character).
const FILE_ICON: char = '\u{f016}';
/// The color devicons gives its default icons.
const FILE_COLOR: &str = "#7e8ea8";
/// The icon of a dir, as devicons' own (see `icon`), in `FILE_COLOR`.
const DIR_ICON: char = '\u{f115}';
/// The icon of a drive (Nerd Fonts' `nf-md-harddisk`), in the listing of
/// the drives on Windows (see `Koil::shows_drives`), in `FILE_COLOR`.
const DRIVE_ICON: char = '\u{f02ca}';
/// The color of a pending entry's icon (see [`pending_lines`]), in a dark
/// and in a light theme, which no other icon comes near (see [`apart`]).
const PENDING_COLOR: [&str; 2] = ["#ffffff", "#000000"];
/// How far every other icon stays from a pending entry's color, in some
/// channel.
const APART: u8 = 0x33;

/// An icon in the text that hides some text: an entry's ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hidden {
    /// Where the icon starts.
    pub at: usize,
    pub icon: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

/// What an icon hides for an entry in a zip (see archive.rs), before where
/// it is (`~/a.zip/src/main.rs`): it's no ID of an entry on disk, until
/// it's unpacked to be copied where it's pasted (see pasted.rs).
pub const IN_ZIP: &str = "zip:";

/// A warning or an error about a line of the listing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// Counted from 0.
    pub line: usize,
    /// Where the line's name starts (after its icon), so that's what gets
    /// underlined.
    pub column: usize,
    pub severity: Severity,
    pub message: String,
}

/// A listing as the editor shows it.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rendered {
    /// What's open, for the path field.
    pub path: String,
    /// Where it's found by words, and those, if it is.
    pub finds: Option<Finds>,
    pub text: String,
    /// The IDs, behind the icons.
    pub hidden: Vec<Hidden>,
    /// The name on each line, with a `/` after a dir's.
    pub names: Vec<String>,
    /// The color of each icon, in a dark and in a light theme.
    pub colors: HashMap<String, [String; 2]>,
    /// The color of a pending entry's icon (see `PENDING_COLOR`).
    pub pending_color: [&'static str; 2],
    #[serde(flatten)]
    pub notes: Notes,
    #[serde(flatten)]
    pub looks: Looks,
    /// Whether koil found something else on disk there than when it was
    /// shown last (see [`changed_since`]). Set by `Koil::render`.
    pub changed: bool,
}

/// The listing of what `koil` has open, with the sizes of its dirs counted
/// so far (see [`counted`]).
pub fn render(koil: &Koil, sizes: &dyn SizeOf) -> Rendered {
    let entries = koil.listing_with(counted(sizes));
    Rendered {
        looks: looks(koil, entries.iter().filter_map(|e| e.id)),
        ..render_entries(koil, sizes, &entries)
    }
}

/// [`render`] without [`Looks`], for which the disk is asked about each
/// entry: what koil read already, for a share whose server doesn't answer.
pub fn render_read(koil: &Koil, sizes: &dyn SizeOf) -> Rendered {
    render_entries(koil, sizes, &koil.listing_with(counted(sizes)))
}

fn render_entries(koil: &Koil, sizes: &dyn SizeOf, entries: &[Entry]) -> Rendered {
    let mut rendered = Rendered {
        path: show_location(koil),
        finds: finds(koil),
        pending_color: PENDING_COLOR,
        notes: notes(koil, sizes, entries.iter().filter_map(|e| e.id)),
        ..Rendered::default()
    };
    // The text's length, kept rather than counted for each line.
    let mut length = 0;
    for entry in entries {
        if !rendered.names.is_empty() {
            rendered.text.push('\n');
            length += 1;
        }
        let line = entry_line(entry, &mut rendered.colors);
        rendered
            .hidden
            .extend(line.hidden.map(|h| Hidden { at: length, ..h }));
        rendered.text.push_str(&line.text);
        length += utf16_len(&line.text);
        rendered.names.push(entry_name(entry));
    }
    rendered
}

/// What dirs' sizes count when the listing is sorted by `by` (see
/// sizes.rs), None if it isn't sorted by a size, or by how many items
/// they have.
pub fn measure(by: SortBy) -> Option<Measure> {
    match by {
        SortBy::Size => Some(Measure::Size),
        SortBy::Disk => Some(Measure::Disk),
        SortBy::Items => Some(Measure::Items),
        _ => None,
    }
}

/// What koil sorts the dirs by when the listing is sorted by a size (see
/// `Koil::listing_with`): their sizes, as far as they're counted.
fn counted(sizes: &dyn SizeOf) -> impl Fn(&Path) -> Option<u64> {
    |dir| match sizes.size_of(dir) {
        // Counted again, it stays where it was until it's done.
        Some(DirSize::Counted(bytes) | DirSize::Stale(bytes)) => Some(bytes),
        _ => None,
    }
}

/// Lines that copy files in a listing they're pasted in (see
/// [`copy_lines`]).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct CopyLines {
    /// Each with its line break, "" for none.
    pub text: String,
    /// Why there are none, if they couldn't be read.
    pub message: String,
    pub hidden: Vec<Hidden>,
    /// As [`Rendered`]'s.
    pub colors: HashMap<String, [String; 2]>,
}

/// The lines of `files` (each with whether it's a dir, see
/// `pasted::as_on_disk`), as yanked where they are: their icons hide IDs
/// that `koil` has for them, given now if it never listed them, so where
/// they're pasted, applying copies them.
pub fn copy_lines(koil: &mut Koil, files: Vec<(PathBuf, bool)>) -> CopyLines {
    let mut lines = CopyLines::default();
    let mut length = 0;
    let ids = koil.ids_for(files.iter().map(|(path, _)| path.clone()).collect());
    for (id, (path, is_dir)) in ids.into_iter().zip(files) {
        let entry = Entry {
            id: Some(id),
            name: path.file_name().unwrap_or_default().into(),
            is_dir,
        };
        let line = entry_line(&entry, &mut lines.colors);
        lines
            .hidden
            .extend(line.hidden.map(|h| Hidden { at: length, ..h }));
        lines.text.push_str(&line.text);
        lines.text.push('\n');
        length += utf16_len(&line.text) + 1;
    }
    lines
}

/// Lines that move their entries to the listing they're pasted in (see
/// [`moving_lines`]).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct MovingLines {
    /// Each with its line break, "" for none.
    pub text: String,
    pub hidden: Vec<Hidden>,
    /// Which were left out, "" for none.
    pub message: String,
}

/// The lines `text` (each with its line break, whose icons hide `hidden`),
/// as yanked where they are, or files' (see [`copy_lines`]), to move their
/// entries to the listing they're pasted in, which copies them otherwise:
/// their icons hide IDs that say so (`Id::moving`). A line without an ID (a
/// new entry's, a zip's) stays as it is. The line of what's in the open dir
/// already is left out, as it would only be there twice.
pub fn moving_lines(koil: &Koil, text: &str, hidden: &[Hidden]) -> MovingLines {
    let by_start: HashMap<usize, &Hidden> = hidden.iter().map(|h| (h.at, h)).collect();
    let mut lines = MovingLines::default();
    let mut here = Vec::new();
    let (mut next, mut length) = (0, 0);
    for line in text.split_inclusive('\n') {
        let start = next;
        next += utf16_len(line);
        let (icon, _) = line_icon(&by_start, line, start);
        let id = icon.and_then(|h| h.text.parse().ok().map(Id));
        let path = id.and_then(|id| koil.path_of(id));
        if let Some(path) = path.filter(|path| path.parent() == Some(koil.current_dir())) {
            here.push(path);
            continue;
        }
        let from = hidden.partition_point(|h| h.at < start);
        let of_line = hidden[from..].iter().take_while(|h| h.at < next);
        lines.hidden.extend(of_line.map(|h| Hidden {
            at: h.at - start + length,
            icon: h.icon.clone(),
            text: match id.filter(|_| path.is_some() && icon.is_some_and(|icon| icon.at == h.at)) {
                Some(id) => id.moving().0.to_string(),
                None => h.text.clone(),
            },
        }));
        lines.text.push_str(line);
        length += utf16_len(line);
    }
    lines.message = match here[..] {
        [] => String::new(),
        [path] => format!("`{}` is already here", relative(koil, path)),
        _ if lines.text.is_empty() => "They're already here".to_string(),
        _ => format!("{} of them are already here", here.len()),
    };
    lines
}

/// A line of the listing, and the ID its icon hides (at its start).
struct Line {
    text: String,
    hidden: Option<Hidden>,
}

/// The line of `entry` in the listing, with its icon's colors added to
/// `colors`. Its name is as `shown_name` gives it: the editor would lose
/// some characters of it (and so would `parse`), which made what no one
/// touched a rename, and put the icons after it where they aren't.
fn entry_line(entry: &Entry, colors: &mut HashMap<String, [String; 2]>) -> Line {
    let name = slashed(shown_name(&entry.name), entry.is_dir);
    let (icon, icon_colors) = icon(&name);
    colors.entry(icon.to_string()).or_insert(icon_colors);
    Line {
        text: format!("{icon}  {name}"),
        hidden: entry.id.map(|id| Hidden {
            at: 0,
            icon: icon.to_string(),
            text: id.0.to_string(),
        }),
    }
}

/// An entry's name, with a `/` after a dir's.
fn entry_name(entry: &Entry) -> String {
    slashed(entry.name.to_string_lossy(), entry.is_dir)
}

/// `name`, with a `/` after it if it's a dir's, unless it ends with one (a
/// root, like `C:/`).
pub fn slashed(name: impl std::fmt::Display, is_dir: bool) -> String {
    let name = name.to_string();
    match is_dir && !name.ends_with('/') {
        true => name + "/",
        false => name,
    }
}

/// Whether `name` (with its `/`) is a drive's, as the listing of the
/// drives on Windows names it (`C:/`), which a dir's can't be there, as
/// `:` is no character of a name.
fn is_drive(name: &str) -> bool {
    cfg!(windows) && matches!(name.as_bytes(), [letter, b':', b'/'] if letter.is_ascii_alphabetic())
}

/// The icon of the entry `name` (with a `/` after a dir's), and its color
/// in a dark and in a light theme.
pub(crate) fn icon(name: &str) -> (char, [String; 2]) {
    if is_drive(name) {
        return (DRIVE_ICON, [FILE_COLOR.into(), FILE_COLOR.into()]);
    }
    // devicons looks a dir's name up among the files' and the extensions
    // too, so `sub/` had the icon of subtitles, and `lib/` a library's. The
    // one name it has for a dir is `node_modules`.
    if let Some(dir) = name.strip_suffix('/')
        && dir.rsplit('/').next() != Some("node_modules")
    {
        return (DIR_ICON, [FILE_COLOR.into(), FILE_COLOR.into()]);
    }
    // A dir's name ends with `/`, which tells devicons it's a dir. Any
    // other it asks the filesystem about (`Path::is_dir`), a stat for each
    // file, twice (seconds for a dir of 260,000 files), unless the path
    // can't be asked about: Rust refuses one with a NUL in it before any
    // call. devicons reads only its name and extension otherwise.
    let path = PathBuf::from(format!("\0/{name}"));
    let dark = devicons::icon_for_file(&path, &Some(Theme::Dark));
    let light = devicons::icon_for_file(&path, &Some(Theme::Light));
    if dark.icon == '*' {
        return (FILE_ICON, [FILE_COLOR.into(), FILE_COLOR.into()]);
    }
    (
        dark.icon,
        [apart(dark.color, true), apart(light.color, false)],
    )
}

/// `color` (like `#rrggbb`, for a dark theme if `dark`), unless it's within
/// `APART` of a pending entry's icon color (see `PENDING_COLOR`) in every
/// channel, like devicons' white icons: then a fifth of the way from it,
/// darker in a dark theme and lighter in a light one.
fn apart(color: &str, dark: bool) -> String {
    let channel = |i: usize| u8::from_str_radix(color.get(1 + 2 * i..3 + 2 * i)?, 16).ok();
    let Some(channels) = [channel(0), channel(1), channel(2)]
        .into_iter()
        .collect::<Option<Vec<u8>>>()
    else {
        return color.to_string();
    };
    let near = match dark {
        true => channels.iter().all(|&c| c > u8::MAX - APART),
        false => channels.iter().all(|&c| c < APART),
    };
    if !near {
        return color.to_string();
    }
    let moved = channels.iter().map(|&c| match dark {
        true => c - c / 5,
        false => c + (u8::MAX - c) / 5,
    });
    format!("#{}", moved.map(|c| format!("{c:02x}")).collect::<String>())
}

/// What a dir's size ends with while it's being counted, whose dots the
/// editor animates.
const COUNTING: &str = "...";

/// What the editor shows after the listing's lines: what it's sorted by
/// (see [`notes`]).
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notes {
    /// By the ID as its icon hides it.
    pub infos: HashMap<String, String>,
    /// The IDs whose infos are the sizes of dirs still being counted, which
    /// end with `COUNTING`.
    pub busy: Vec<String>,
    /// The IDs whose infos are dirs' sizes, and their dirs: what to count
    /// (see sizes.rs).
    #[serde(skip)]
    pub dirs: Vec<(Id, PathBuf)>,
    /// The IDs whose infos are times, which say how long ago they were
    /// (see [`time_ago`]), so they're given again as time goes on.
    #[serde(skip)]
    pub times: Vec<Id>,
    /// In how many seconds the first of them changes (`5 min ago` becomes
    /// `6 min ago`), None if none will.
    pub times_change: Option<u64>,
}

/// What the listing shows of its entries as they are on disk, whatever
/// it's sorted by (see [`looks`]).
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Looks {
    /// Where each symlink points, by the ID as its icon hides it, which the
    /// editor shows after its line (after its note, if it has one).
    pub links: HashMap<String, LinkTarget>,
    /// The files that can be run, whose names are green (see
    /// [`pending_lines`]).
    #[serde(skip)]
    pub executables: HashSet<Id>,
    /// Every file, by its path, and whether it can be run, so a change of
    /// its permissions can be told from a write (see [`runs`]).
    #[serde(skip)]
    pub files: HashMap<PathBuf, bool>,
}

/// Where a symlink points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LinkTarget {
    /// As it's written (relative to the link's dir if it's relative), as
    /// Koil shows a path, as `ls -l` shows it after the link's name.
    pub target: String,
    /// Whether nothing can be read there.
    pub broken: bool,
}

/// What the listing shows of each of `ids` (see `Koil::path_of`) as it is
/// on disk now, besides its name (see [`Looks`]): read for each, whatever
/// the listing is sorted by, as koil-core keeps only what it sorts by.
/// Nothing in the drives, whose roots are neither links nor files, and
/// a network drive that can't be reached would keep Koil waiting.
pub fn looks(koil: &Koil, ids: impl IntoIterator<Item = Id>) -> Looks {
    let mut looks = Looks::default();
    if koil.shows_drives() {
        return looks;
    }
    // Each once: a copy's ID is on two lines.
    let mut ids: Vec<Id> = ids.into_iter().collect();
    ids.sort_unstable();
    ids.dedup();
    let paths: Vec<(Id, &Path)> = (ids.into_iter())
        .filter_map(|id| Some((id, koil.path_of(id)?)))
        .collect();
    let seen = look_at_all(&paths);
    looks.files.reserve(paths.len());
    for ((id, path), look) in paths.into_iter().zip(seen) {
        match look {
            Look::Link(target) => {
                looks.links.insert(id.0.to_string(), target);
            }
            Look::File { runs } => {
                if runs {
                    looks.executables.insert(id);
                }
                looks.files.insert(path.to_path_buf(), runs);
            }
            Look::Other => {}
        }
    }
    looks
}

/// What's at a path, as the listing shows it (see [`Looks`]).
enum Look {
    Link(LinkTarget),
    /// A file, and whether it can be run.
    File {
        runs: bool,
    },
    /// A dir, or what can't be read.
    Other,
}

/// What's at each of `paths`, asked for each on threads.
#[cfg(not(windows))]
fn look_at_all(paths: &[(Id, &Path)]) -> Vec<Look> {
    read_all(paths, |&(_, path)| look_at(path))
}

/// What's at each of `paths`. Windows takes some 50 us to say it of each, but
/// says it of all that's in a dir as that's read, some 1 us each: so a dir
/// with many of them is read, and only links are asked for.
#[cfg(windows)]
fn look_at_all(paths: &[(Id, &Path)]) -> Vec<Look> {
    const MANY: usize = 100;
    let mut asked: HashMap<&Path, usize> = HashMap::new();
    for dir in paths.iter().filter_map(|(_, path)| path.parent()) {
        *asked.entry(dir).or_default() += 1;
    }
    let kinds: HashMap<&Path, HashMap<OsString, fs::FileType>> = (asked.into_iter())
        .filter(|&(_, asked)| asked >= MANY)
        .map(|(dir, _)| {
            let items = fs::read_dir(names::exact(dir)).into_iter().flatten();
            let kind = |item: fs::DirEntry| Some((item.file_name(), item.file_type().ok()?));
            (dir, items.flatten().filter_map(kind).collect())
        })
        .collect();
    read_all(paths, |&(_, path)| {
        let kind = (path.parent().and_then(|dir| kinds.get(dir)))
            .and_then(|kinds| kinds.get(path.file_name()?));
        match kind {
            // None can be run by its permissions there (see `executable`).
            Some(kind) if kind.is_file() => Look::File { runs: false },
            Some(kind) if kind.is_dir() => Look::Other,
            _ => look_at(path),
        }
    })
}

fn look_at(path: &Path) -> Look {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Look::Other;
    };
    if meta.file_type().is_symlink() {
        return match fs::read_link(path) {
            Ok(written) => Look::Link(LinkTarget {
                target: show_path(&written),
                broken: fs::metadata(path).is_err(),
            }),
            Err(_) => Look::Other,
        };
    }
    match meta.is_file() {
        true => Look::File {
            runs: executable(&meta),
        },
        false => Look::Other,
    }
}

/// `read` of each of `items`, in order, on as many threads as there are
/// cores, as each asks the disk: in a dir of 260,000 files a stat took
/// 10 µs, seconds for all of them in one thread, and under a second on
/// four (more were no faster). In this one for a few, or on the web, which
/// has no threads.
fn read_all<T: Sync, R: Send>(items: &[T], read: impl Fn(&T) -> R + Sync) -> Vec<R> {
    // A thread for fewer is slower than reading them here.
    const LEAST: usize = 1000;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    if cfg!(target_os = "emscripten") || threads < 2 || items.len() < 2 * LEAST {
        return items.iter().map(read).collect();
    }
    let size = items.len().div_ceil(threads).max(LEAST);
    let read = &read;
    std::thread::scope(|scope| {
        let parts: Vec<_> = (items.chunks(size))
            .map(|part| scope.spawn(move || part.iter().map(read).collect::<Vec<R>>()))
            .collect();
        (parts.into_iter())
            .flat_map(|part| part.join().unwrap())
            .collect()
    })
}

/// What the scratchpad shows of the entries pasted in it, as the listing
/// does (see [`pasted_looks`]).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct PastedLooks {
    /// The dir each one that isn't in the open dir is in, by the ID as its
    /// icon hides it, which the editor shows after its line.
    pub infos: HashMap<String, String>,
    /// Where each symlink points (see [`Looks`]).
    pub links: HashMap<String, LinkTarget>,
    /// The IDs of the files that can be run, whose names are green.
    pub executable: Vec<String>,
}

/// What the scratchpad shows of the entries pasted in it (`ids`, as their
/// icons hide them) as they are on disk now, as the listing does (see
/// [`looks`]): where a symlink points, and which files can be run. And
/// after the line of one that isn't in the open dir, the dir it's in, as
/// the confirmations show a path (see [`relative`]): there a name alone
/// doesn't say which file it is (two `main.rs` put aside from two dirs),
/// and the line's text is the name it gets where it's pasted, so it
/// can't say.
pub fn pasted_looks(koil: &Koil, ids: &[String]) -> PastedLooks {
    pasted_as(koil, ids, looks(koil, known(ids)))
}

/// What of [`pasted_looks`] needn't be read from disk: where they're from.
pub fn pasted_from(koil: &Koil, ids: &[String]) -> PastedLooks {
    pasted_as(koil, ids, Looks::default())
}

/// `ids` as koil-core has them, those that are any.
pub fn known(ids: &[String]) -> impl Iterator<Item = Id> {
    ids.iter().filter_map(|id| id.parse().ok().map(Id))
}

fn pasted_as(koil: &Koil, ids: &[String], looks: Looks) -> PastedLooks {
    let mut infos = HashMap::new();
    for id in known(ids) {
        let path = koil.path_of(id);
        let dir = path.and_then(Path::parent);
        if let Some(from) = path.and_then(archive::came_from) {
            // The folder of the zip it's in, not where it's unpacked.
            let dir = from.rfind('/').map_or(0, |at| at + 1);
            infos.insert(id.0.to_string(), from[..dir].to_string());
        } else if let Some(dir) = dir.filter(|dir| *dir != koil.current_dir()) {
            infos.insert(id.0.to_string(), slashed(relative(koil, dir), true));
        }
    }
    let mut executable: Vec<Id> = looks.executables.into_iter().collect();
    executable.sort();
    PastedLooks {
        infos,
        links: looks.links,
        executable: executable.iter().map(|id| id.0.to_string()).collect(),
    }
}

/// Whether the file at `path` can be run (see [`Looks`]); false for a dir,
/// a link, and what can't be read.
pub fn runs(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file() && executable(&meta))
}

/// Whether a file with `meta` can be run: has an execute permission, for
/// anyone (as `ls` and eza color it). Windows has none.
#[cfg(unix)]
fn executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn executable(_meta: &fs::Metadata) -> bool {
    false
}

/// Whether the listing leaves out what's at `path` unless hidden entries
/// are shown: a name that starts with a `.`, or on Windows, one its
/// attributes hide, as koil-core's walk (the `ignore` crate's) hides them.
pub fn hidden(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default();
    name.as_encoded_bytes().starts_with(b".")
        || cfg!(windows) && fs::symlink_metadata(path).is_ok_and(|meta| hidden_attribute(&meta))
}

/// As [`hidden`], of an entry of a dir that's being read, which on Windows
/// has its attributes, so the disk isn't asked for each again.
pub fn hidden_entry(entry: &fs::DirEntry) -> bool {
    entry.file_name().as_encoded_bytes().starts_with(b".")
        || cfg!(windows) && entry.metadata().is_ok_and(|meta| hidden_attribute(&meta))
}

/// Whether Windows hides an entry by its attributes (a link's own, as the
/// walk reads them).
#[cfg(windows)]
fn hidden_attribute(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN;
    meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

#[cfg(not(windows))]
fn hidden_attribute(_meta: &fs::Metadata) -> bool {
    false
}

/// The dirs whose sizes the listing of what `koil` has open shows (see
/// [`notes`]), to count before it's rendered: none unless it's sorted by
/// size, size on disk or items.
pub fn size_dirs(koil: &Koil) -> Vec<PathBuf> {
    if measure(koil.sort().by).is_none() {
        return Vec::new();
    }
    let ids = koil.listing().into_iter().filter_map(|e| e.id);
    let dirs = ids.filter(|&id| koil.metadata(id).is_some_and(|meta| meta.is_dir));
    dirs.filter_map(|id| Some(koil.path_of(id)?.to_path_buf()))
        .collect()
}

/// What the listing is sorted by, for each of `ids` (see `Koil::metadata`):
/// a file's size (or size on disk), a dir's as far as `sizes` has it (or how
/// many items are in it, which a file has none of), or when it was modified,
/// created or accessed. None when it's sorted by name.
pub fn notes(koil: &Koil, sizes: &dyn SizeOf, ids: impl IntoIterator<Item = Id>) -> Notes {
    let mut notes = Notes::default();
    let by = koil.sort().by;
    if !by.reads_metadata() {
        return notes;
    }
    let now = SystemTime::now();
    for id in ids {
        let key = id.0.to_string();
        if notes.infos.contains_key(&key) {
            continue;
        }
        let Some(meta) = koil.metadata(id) else {
            continue;
        };
        let counted = measure(by).filter(|_| meta.is_dir);
        let info = match counted.zip(koil.path_of(id)) {
            Some((measure, dir)) => {
                notes.dirs.push((id, dir.to_path_buf()));
                let size = sizes.size_of(dir);
                if !matches!(size, Some(DirSize::Counted(_) | DirSize::Unreadable)) {
                    notes.busy.push(key.clone());
                }
                dir_info(measure, size)
            }
            None => match time_of(by, &meta) {
                Some(time) => {
                    let (ago, change) = time_ago(time, now);
                    notes.times.push(id);
                    notes.times_change = [notes.times_change, change].into_iter().flatten().min();
                    Some(ago)
                }
                None => info(by, &meta),
            },
        };
        if let Some(info) = info {
            notes.infos.insert(key, info);
        }
    }
    notes
}

/// What the listing is sorted by, for an entry with `meta` on disk, if
/// it's a file's size or size on disk. None if it isn't known, for a dir's
/// size (see [`dir_info`]), and for a time (see [`time_of`]).
fn info(by: SortBy, meta: &Metadata) -> Option<String> {
    match by {
        SortBy::Size | SortBy::Disk if meta.is_dir => None,
        SortBy::Size => Some(show_size(meta.size)),
        SortBy::Disk => meta.disk_size.map(show_size),
        _ => None,
    }
}

/// When the entry with `meta` on disk was modified, created or accessed,
/// if the listing is sorted by that, and it's known.
fn time_of(by: SortBy, meta: &Metadata) -> Option<SystemTime> {
    match by {
        SortBy::Modified => meta.modified,
        SortBy::Created => meta.created,
        SortBy::Accessed => meta.accessed,
        _ => None,
    }
}

/// A dir's size by `measure`, as far as it's counted (`size`, None before it
/// starts), with `COUNTING` after it until it is (or what it was, while it's
/// counted again). None if it can't be read.
fn dir_info(measure: Measure, size: Option<DirSize>) -> Option<String> {
    let show = |size| match measure {
        Measure::Size | Measure::Disk => show_size(size),
        Measure::Items => show_items(size),
    };
    match size {
        Some(DirSize::Counted(size)) => Some(show(size)),
        Some(DirSize::Counting(size @ 1..) | DirSize::Stale(size)) => {
            Some(format!("{}{COUNTING}", show(size)))
        }
        Some(DirSize::Counting(_)) | None => Some(COUNTING.to_string()),
        Some(DirSize::Unreadable) => None,
    }
}

/// How many items a dir has: `1 item`, `1,204,331 items`.
fn show_items(n: u64) -> String {
    let items = if n == 1 { "item" } else { "items" };
    format!("{} {items}", crate::info::grouped(n))
}

/// `bytes` as people read a size, with a KB of 1000 bytes, as macOS counts:
/// `340 B`, `1.2 KB`, `56 MB`.
pub fn show_size(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut size = bytes as f64;
    let mut shown = String::new();
    for unit in ["KB", "MB", "GB", "TB", "PB", "EB"] {
        size /= 1000.0;
        // A decimal below 10 (1.2 KB, but 12 KB), and 999,999 bytes are
        // 1.0 MB, not 1000 KB.
        let number = match size < 9.95 {
            true => format!("{size:.1}"),
            false => format!("{size:.0}"),
        };
        shown = format!("{number} {unit}");
        if size < 999.5 {
            break;
        }
    }
    shown
}

/// What the status line says of an apply, an undo or a create that's `so_far`,
/// after what it's `doing`: the change it's at, if there are more, and what
/// takes it long: how much it copied, of how much, and how many files and
/// dirs it deleted for good. Like `Applying 3 of 12: 1.2 of 2.7 GB`.
pub fn progress_text(doing: &str, so_far: &SoFar) -> String {
    let SoFar {
        done,
        total,
        copied,
        to_copy,
        deleted,
    } = *so_far;
    let grouped = |n: usize| crate::info::grouped(n as u64);
    let mut shown = doing.to_string();
    if total > 1 {
        let at = grouped((done + 1).min(total));
        shown.push_str(&format!(" {at} of {}", grouped(total)));
    }
    let mut parts = Vec::new();
    let (size, whole) = (show_size(copied), show_size(to_copy));
    if copied > to_copy {
        // More than there was when it was counted.
        parts.push(size);
    } else if to_copy > 0 {
        let unit = |size: &str| size.split_once(' ').map(|(_, unit)| unit.to_string());
        // The unit once, if it's one.
        let size = match unit(&size) == unit(&whole) {
            true => size.split_once(' ').map_or("", |(number, _)| number),
            false => &size,
        };
        parts.push(format!("{size} of {whole}"));
    }
    if deleted > 0 {
        parts.push(format!("{} deleted", crate::info::grouped(deleted)));
    }
    if !parts.is_empty() {
        shown.push_str(&format!(": {}", parts.join(", ")));
    }
    shown
}

/// How long ago `time` was (see [`time_ago`]).
fn show_time(time: SystemTime) -> String {
    time_ago(time, SystemTime::now()).0
}

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;
const MONTH: u64 = 30 * DAY;
const YEAR: u64 = 365 * DAY;

/// `time` in the local time zone, or the first or last time jiff has, if
/// it's before or after those (the years -9999 to 9999), as a broken
/// file's can be.
pub fn local_time(time: SystemTime) -> jiff::ZonedDateTime {
    let time = Timestamp::try_from(time).unwrap_or(match time < SystemTime::UNIX_EPOCH {
        true => Timestamp::MIN,
        false => Timestamp::MAX,
    });
    time.to_zoned_datetime(TimeZone::system())
}

/// How old `time` is at `now`, by what [`time_ago`] counts it in, which
/// the undo history colors it by: `today` (under a day), `days`, `weeks`,
/// `months`, or `years` (a year or more, or a time after `now`, both
/// shown as the time itself).
pub fn age(time: SystemTime, now: SystemTime) -> &'static str {
    match now.duration_since(time).map(|ago| ago.as_secs()) {
        Ok(..DAY) => "today",
        Ok(DAY..WEEK) => "days",
        Ok(WEEK..MONTH) => "weeks",
        Ok(MONTH..YEAR) => "months",
        Ok(YEAR..) => "years",
        Err(ahead) if ahead.duration().as_secs() < MINUTE => "today",
        Err(_) => "years",
    }
}

/// How long before `now` `time` was, as people say it, rounded down:
/// `just now`, `5 min ago`, `3 hours ago`, `2 days ago`, `3 weeks ago`,
/// `5 months ago`, and in how many seconds after `now` that changes. A
/// year or more before (where months say too little), or later than a
/// moment after it (a clock that's wrong), it's the time in the local time
/// zone, like `2026-10-06 14:03`, which doesn't change.
pub fn time_ago(time: SystemTime, now: SystemTime) -> (String, Option<u64>) {
    let ago = match now.duration_since(time) {
        Ok(ago) => ago.as_secs(),
        // A file written as the listing was read can be a moment ahead.
        Err(ahead) if ahead.duration().as_secs() < MINUTE => 0,
        Err(_) => u64::MAX,
    };
    // What it counts in, up to when, and its name.
    let (unit, until, name) = match ago {
        ..HOUR => (MINUTE, HOUR, "min"),
        HOUR..DAY => (HOUR, DAY, "hour"),
        DAY..WEEK => (DAY, WEEK, "day"),
        WEEK..MONTH => (WEEK, MONTH, "week"),
        MONTH..YEAR => (MONTH, YEAR, "month"),
        YEAR.. => {
            let time = local_time(time);
            return (time.strftime("%Y-%m-%d %H:%M").to_string(), None);
        }
    };
    let count = ago / unit;
    let shown = match (name, count) {
        (_, 0) => "just now".to_string(),
        ("min", _) => format!("{count} min ago"),
        // 11 at most: 360 days aren't a year, but 12 months are.
        ("month", 12) => "11 months ago".to_string(),
        (_, 1) => format!("1 {name} ago"),
        _ => format!("{count} {name}s ago"),
    };
    (shown, Some((unit - ago % unit).min(until - ago)))
}

/// A listing as the user edited it.
#[derive(Debug, Default)]
pub struct Parsed {
    pub entries: Vec<Entry>,
    /// Where each entry is: its line, and where its name starts on it.
    pub spots: Vec<(usize, usize)>,
    /// Lines that can't be read: an icon that hides something other than an
    /// ID.
    pub problems: Vec<Problem>,
    /// Which of `entries` are from a zip, and have no ID yet.
    pub zipped: Vec<Zipped>,
}

/// An entry yanked in a zip, pasted in a listing. To koil it's a new one
/// until the next update, which unpacks it first (see pasted.rs), and so
/// makes it a copy.
#[derive(Debug, PartialEq, Eq)]
pub struct Zipped {
    /// Its index in [`Parsed::entries`].
    pub entry: usize,
    /// Where it is, as its icon hides it, after `IN_ZIP`.
    pub place: String,
}

impl Parsed {
    fn problem(&mut self, line: usize, column: usize, message: impl Into<String>) {
        self.problems.push(Problem {
            line,
            column,
            severity: Severity::Error,
            message: message.into(),
        });
    }
}

/// Reads the listing back from its text and hidden texts. A line is an
/// existing entry if its first character is an icon that hides an ID, and a
/// new one otherwise (an icon without an ID, as `render` gives a new entry,
/// isn't part of the name), which can be from a zip (see [`Zipped`]). Blank
/// lines are left out, and names are trimmed.
pub fn parse(text: &str, hidden: &[Hidden]) -> Parsed {
    let hidden: HashMap<usize, &Hidden> = hidden.iter().map(|h| (h.at, h)).collect();
    let mut parsed = Parsed::default();
    // Where the next line starts.
    let mut next = 0;
    for (i, line) in text.split('\n').enumerate() {
        let start = next;
        next += utf16_len(line) + 1;
        if line.trim().is_empty() {
            continue;
        }
        let (icon, rest) = line_icon(&hidden, line, start);
        let place = icon.and_then(|h| h.text.strip_prefix(IN_ZIP));
        let (id, rest) = match icon {
            Some(h) if place.is_some() => (None, &rest[h.icon.len()..]),
            Some(h) => match h.text.parse() {
                Ok(id) => (Some(Id(id)), &rest[h.icon.len()..]),
                Err(_) => {
                    let why = format!("The icon hides `{}`, which isn't an ID", h.text);
                    parsed.problem(i, 0, why);
                    continue;
                }
            },
            _ => (None, rest.strip_prefix(is_private_use).unwrap_or(rest)),
        };
        let name = rest.trim();
        let column = utf16_len(&line[..line.len() - rest.trim_start().len()]);
        let (name, is_dir) = match name.strip_suffix('/') {
            Some(dir) => (dir.trim_end_matches('/'), true),
            None => (name, false),
        };
        // What it is in its zip, as an ID says whether it's a dir.
        let is_dir = place.map_or(is_dir, |place| place.ends_with('/'));
        parsed.zipped.extend(place.map(|place| Zipped {
            entry: parsed.entries.len(),
            place: place.to_string(),
        }));
        parsed.entries.push(Entry {
            id,
            name: name.into(),
            is_dir,
        });
        parsed.spots.push((i, column));
    }
    parsed
}

/// [`parse`], with each entry as `koil` reads it back (`Koil::read_shown`):
/// a name with characters a line can't have (a no-break space, a line
/// break, what isn't Unicode) is shown with others in their place (see
/// [`entry_line`]), which would otherwise read as a rename to those.
fn read(koil: &Koil, text: &str, hidden: &[Hidden]) -> Parsed {
    let mut parsed = parse(text, hidden);
    let entries = std::mem::take(&mut parsed.entries);
    parsed.entries = (entries.into_iter())
        .map(|entry| koil.read_shown(entry))
        .collect();
    parsed
}

/// The icon hiding something that `line` (which starts at `start`) starts
/// with, after its indent, if any, and the line after its indent.
fn line_icon<'a, 'l>(
    hidden: &HashMap<usize, &'a Hidden>,
    line: &'l str,
    start: usize,
) -> (Option<&'a Hidden>, &'l str) {
    let rest = &line[indent(line).len()..];
    let icon = hidden.get(&(start + utf16_len(indent(line))));
    (icon.filter(|h| rest.starts_with(&h.icon)).copied(), rest)
}

/// The spaces at the start of `line`.
fn indent(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// Whether `c` is in a Private Use Area, where Nerd Fonts put their icons.
fn is_private_use(c: char) -> bool {
    matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}')
}

pub(crate) fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// What [`check`] says of the listing as it's edited.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Checked {
    /// Its warnings and errors, sorted by line.
    pub problems: Vec<Problem>,
    /// What applying would do, had it been updated. None with an error, as
    /// it can't be read then.
    pub pending: Option<Pending>,
}

/// How many changes of each kind there are to apply (see [`kinds`]), also
/// in other dirs. Empty if there are none.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Pending {
    pub text: String,
    pub spans: Vec<[usize; 2]>,
}

/// Reads the edited listing into a copy of `koil`, as the next update will
/// into it: what's wrong with it, and what's pending then.
pub fn check(koil: &Koil, text: &str, hidden: &[Hidden]) -> Checked {
    let parsed = read(koil, text, hidden);
    let mut problems = parsed.problems.clone();
    let mut read = koil.clone();
    let mut pending = None;
    match read.update(&parsed.entries) {
        Ok(warnings) => {
            // With one already, the line it's on wasn't read.
            pending = problems.is_empty().then(|| pending_kinds(&read, &parsed));
            problems.extend(warning_problems(&parsed, &warnings));
        }
        Err(error) => problems.extend(update_problems(koil, &parsed, &error)),
    }
    problems.sort_by_key(|p| p.line);
    Checked { problems, pending }
}

/// What applying would do, `koil` having read `parsed`. An entry from a zip
/// is new to it, but the update makes it a copy (see [`Zipped`]).
fn pending_kinds(koil: &Koil, parsed: &Parsed) -> Pending {
    let zipped: HashSet<PathBuf> = (parsed.zipped.iter())
        .map(|zipped| koil.current_dir().join(&parsed.entries[zipped.entry].name))
        .collect();
    let changes = koil.changes();
    let words = changes.iter().map(|change| match &change.action {
        Action::CreateFile(path) | Action::CreateDir(path) if zipped.contains(path) => "COPY",
        action => action_word(action),
    });
    let (text, spans) = kinds(&count_kinds(words), 0);
    Pending { text, spans }
}

fn update_problems(koil: &Koil, parsed: &Parsed, error: &UpdateError) -> Vec<Problem> {
    let errors = error.errors.iter().map(|e| {
        let message = match &e.kind {
            EntryErrorKind::Duplicate { path, first } => format!(
                "`{}` appears more than once, first on line {}",
                shown_name(path),
                parsed.spots[*first].0 + 1
            ),
            kind => kind.message(|path| relative(koil, path)),
        };
        problem(parsed, e.entry, Severity::Error, message)
    });
    errors
        .chain(warning_problems(parsed, &error.warnings))
        .collect()
}

fn warning_problems(parsed: &Parsed, warnings: &[EntryWarning]) -> Vec<Problem> {
    let problems = warnings
        .iter()
        .map(|w| problem(parsed, w.entry, Severity::Warning, w.kind.to_string()));
    problems.collect()
}

/// An error about the line of the `entry`th of `parsed.entries`.
pub fn error_on(parsed: &Parsed, entry: usize, message: String) -> Problem {
    problem(parsed, entry, Severity::Error, message)
}

fn problem(parsed: &Parsed, entry: usize, severity: Severity, message: String) -> Problem {
    let (line, column) = parsed.spots[entry];
    Problem {
        line,
        column,
        severity,
        message,
    }
}

/// The lines of the listing colored for their entries (see
/// [`pending_lines`]).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct EntryLines {
    /// Entries applying would change, whose icons get `PENDING_COLOR`.
    pub pending: Vec<usize>,
    /// Files that can be run (see [`Looks`]), whose names are green.
    pub executable: Vec<usize>,
}

/// The lines (from 0) of entries that aren't on disk as the listing shows
/// them yet, which applying would change (`Koil::is_pending`): new ones, and
/// ones whose path isn't their ID's (renamed, copied, or moved here from
/// another dir); and those whose IDs are of the files in `executables` (see
/// [`Looks`]), wherever they are, as it's the same file.
pub fn pending_lines(
    koil: &Koil,
    text: &str,
    hidden: &[Hidden],
    executables: &HashSet<Id>,
) -> EntryLines {
    let parsed = read(koil, text, hidden);
    let mut lines = EntryLines::default();
    for (entry, &(line, _)) in parsed.entries.iter().zip(&parsed.spots) {
        if koil.is_pending(entry) {
            lines.pending.push(line);
        }
        // Also one just pasted to move it here (see [`moving_lines`]).
        let runs = |id: Id| executables.contains(&id) || executables.contains(&id.plain());
        if entry.id.is_some_and(runs) {
            lines.executable.push(line);
        }
    }
    lines
}

/// What [`update`] did.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Updated {
    /// False if the listing wasn't read, or the location to open couldn't be
    /// opened: the problems and `message` say why. Koil is then as it was.
    pub ok: bool,
    /// The listing's.
    pub problems: Vec<Problem>,
    /// The path field's: there's no path, or it can't be opened.
    pub path_problems: Vec<Problem>,
    /// Whether a different dir (or pattern) is open now, or the settings
    /// changed which entries are shown.
    pub moved: bool,
    /// If the dir open now is above the one that was, the entry that leads
    /// back to it, like `dir/`, so the cursor can go there.
    pub from: String,
    /// Something to tell the user, like an error or a dir that wasn't found.
    pub message: String,
}

/// Reads the edited listing into `koil`, then uses `settings`, and then opens
/// `open` (a dir, relative to the open one) if given, else `path` (the path
/// field, as written) if it changed, or if the pattern open must be read
/// again with `settings` (see [`rereads`]), all in `Koil::update_and_open`,
/// which reads the entries with the settings they were listed with. If
/// anything fails, `koil` is left as it was. Entries from zips have IDs by
/// then (see `pasted::Unpacking`): one without would be made empty, so it's
/// an error. With `words`, it finds those there (see `Koil::find`), if they
/// aren't what's open.
pub fn update(
    koil: &mut Koil,
    path: &str,
    text: &str,
    hidden: &[Hidden],
    settings: &Settings,
    open: Option<&str>,
    words: Option<&str>,
) -> Updated {
    let mut parsed = read(koil, text, hidden);
    for i in 0..parsed.zipped.len() {
        let message = "Koil can't copy this out of its zip".to_string();
        let problem = error_on(&parsed, parsed.zipped[i].entry, message);
        parsed.problems.push(problem);
    }
    let failed = |problems: Vec<Problem>, path_problems: Vec<Problem>, message: String| Updated {
        problems,
        path_problems,
        message,
        ..Updated::default()
    };
    if let Some(p) = parsed.problems.first() {
        return failed(parsed.problems.clone(), Vec::new(), p.message.clone());
    }
    let location = path.trim();
    if location.is_empty() {
        let message = "Write the path to open".to_string();
        return failed(Vec::new(), vec![path_problem(path, &message)], message);
    }
    let before_dir = koil.current_dir().to_path_buf();
    let words = words.filter(|words| !words.trim().is_empty());
    let found = finds(koil).map(|finds| finds.words);
    let changed = location != show_location(koil)
        || rereads(koil, settings)
        || open.is_none() && words.map(str::to_string) != found;
    let target = open.or(changed.then_some(location));
    let entries = &parsed.entries;
    let updated = match (target, words) {
        (Some(target), Some(words)) => {
            koil.update_and_find(entries, settings.clone(), Path::new(target), words)
        }
        (target, _) => koil.update_and_open(entries, settings.clone(), target.map(Path::new)),
    };
    let updated = match updated {
        Ok(updated) => updated,
        Err(UpdateOpenError::Update(error)) => {
            let problems = update_problems(koil, &parsed, &error);
            let count = error.errors.len();
            let message = match count {
                1 => problems[0].message.clone(),
                _ => format!("{count} errors in the listing"),
            };
            return failed(problems, Vec::new(), message);
        }
        Err(UpdateOpenError::Open(error)) => {
            let message = describe_open(&error);
            // The path field's, unless the dir was Enter's or `-`'s.
            let path_problems = match (open, target) {
                (None, Some(_)) => vec![path_problem(path, &message)],
                _ => Vec::new(),
            };
            return failed(Vec::new(), path_problems, message);
        }
        // What koil-core may add (its error enums can grow).
        Err(error) => return failed(Vec::new(), Vec::new(), describe(&error)),
    };
    // As the listing names it, so in the drives, its drive (`C:`).
    let from = koil.relative(&before_dir);
    let from = from.as_ref().and_then(|rest| rest.components().next());
    // Not at each update of the same listing.
    let note = || match updated.moved {
        true => not_searched(koil),
        false => String::new(),
    };
    Updated {
        ok: true,
        problems: warning_problems(&parsed, &updated.warnings),
        moved: updated.moved,
        from: from
            .map(|dir| format!("{}/", dir.as_os_str().to_string_lossy()))
            .unwrap_or_default(),
        message: (updated.warning.as_ref()).map_or_else(note, |warning| warning.message(show_path)),
        ..Updated::default()
    }
}

/// What to tell the user of the open pattern if it found nothing (see
/// [`nothing_found`]): that the user's `Library` on macOS isn't searched
/// (see `Koil::not_searched`), as it may have what they look for. Nothing
/// if something was found (said at each search, it was in the way), or
/// nothing is left out.
pub fn not_searched(koil: &Koil) -> String {
    match koil.not_searched() {
        Some(dir) if koil.listing().is_empty() => nothing_found(Some(&dir)),
        _ => String::new(),
    }
}

/// What to say when nothing is found, and `not_searched`, the user's
/// `Library` on macOS, if it wasn't searched (see `Koil::not_searched`).
fn nothing_found(not_searched: Option<&Path>) -> String {
    match not_searched {
        Some(dir) => format!(
            "Nothing found, but `{}` isn't searched ({} shows hidden entries, and searches it)",
            show_path(dir),
            key("g.")
        ),
        None => "Nothing found".to_string(),
    }
}

/// Whether the pattern `koil` has open must be read again for `settings`:
/// it's a glob and they read patterns as regexes, or the other way round.
/// Koil keeps a pattern as it was read when only the settings change, so
/// `:set regex` would leave the field's pattern read as it wasn't anymore.
/// Words to find are the same either way.
pub fn rereads(koil: &Koil, settings: &Settings) -> bool {
    match koil.pattern() {
        Some(Pattern::Glob(_)) => settings.regex,
        Some(Pattern::Regex(_)) => !settings.regex,
        Some(Pattern::Find(_)) | None => false,
    }
}

/// Words to find files and dirs by, and where, which the path field shows
/// apart (see `Pattern::Find`): the dir as shown, which is then what's open
/// (see `Koil::find`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finds {
    pub dir: String,
    pub words: String,
}

/// What `koil` has open, if it's found by words.
pub fn finds(koil: &Koil) -> Option<Finds> {
    let Some(Pattern::Find(words)) = koil.pattern() else {
        return None;
    };
    Some(Finds {
        dir: show_path(koil.current_dir()),
        words: words.clone(),
    })
}

/// The names in `names`, as :set findskip has them (`backups, my files`).
pub fn names_between_commas(names: &str) -> Vec<String> {
    (names.split(',').map(str::trim))
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

/// The parts of each of `names` (a line's name, as the listing has it) that
/// `words` are (see `Pattern::marks`), to highlight, as `[start, end]`
/// UTF-16 indexes into the name.
pub fn found_marks(words: &str, names: &[String]) -> Vec<Vec<[usize; 2]>> {
    let words = Pattern::Find(words.to_string());
    (names.iter())
        .map(|name| {
            (words.marks(name).into_iter())
                .map(|mark| [utf16_len(&name[..mark.start]), utf16_len(&name[..mark.end])])
                .collect()
        })
        .collect()
}

/// How many of what words find are shown while they're typed: more than a
/// window has room for, and few enough to show at each key.
const MOST_FOUND: usize = 300;

/// What words being typed find, to show over the listing until they're
/// opened.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Found {
    /// The first `MOST_FOUND`, a line each, as the listing will have them.
    pub text: String,
    /// The color of each icon, as [`Rendered`] has them.
    pub colors: HashMap<String, [String; 2]>,
    /// How many there are.
    pub count: usize,
    /// Why they can't be looked for.
    pub message: String,
    /// What to say if there are none (see [`nothing_found`]), else empty.
    pub nothing: String,
}

/// What `words` would find in `dir` (as the path field has it, see [`Finds`])
/// with `settings` (see `Koil::preview_find`), in `index` if there's one (a
/// walk of `dir`, see `Koil::preview_find_in`), until `stop` is set: then
/// it's None.
pub fn find(
    koil: &Koil,
    index: Option<&FindIndex>,
    dir: &str,
    words: &str,
    settings: Settings,
    stop: Arc<AtomicBool>,
) -> Option<Found> {
    let (most, until) = (MOST_FOUND, Arc::clone(&stop));
    let preview = match index {
        Some(index) => koil.preview_find_in(index, dir, words, settings, most, until),
        None => koil.preview_find(dir, words, settings, most, until),
    };
    let found = match preview {
        _ if stop.load(Ordering::Relaxed) => return None,
        Ok(found) => found,
        Err(error) => {
            return Some(Found {
                message: describe_open(&error),
                ..Found::default()
            });
        }
    };
    let mut colors = HashMap::new();
    let lines: Vec<String> = (found.entries.iter())
        .map(|entry| entry_line(entry, &mut colors).text)
        .collect();
    Some(Found {
        text: lines.join("\n"),
        colors,
        count: found.count,
        message: String::new(),
        nothing: match found.count {
            0 => nothing_found(found.not_searched.as_deref()),
            _ => String::new(),
        },
    })
}

/// An error about the path field (`path`, as written), underlined from
/// where the path starts.
fn path_problem(path: &str, message: &str) -> Problem {
    Problem {
        line: 0,
        column: utf16_len(indent(path)),
        severity: Severity::Error,
        message: message.to_string(),
    }
}

/// A change to the listing's text: `text` replaces [`start`, `end`), and
/// its icons hide `hidden` (whose `at` count from `start`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextEdit {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub hidden: Vec<Hidden>,
}

/// Edits to the listing's text, in order and apart, and the colors of the
/// icons they add.
#[derive(Debug, Default, Serialize)]
pub struct Merge {
    pub edits: Vec<TextEdit>,
    pub colors: HashMap<String, [String; 2]>,
}

/// What [`sync`] found changed on disk.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Synced {
    /// How the listing changes to show it, with the user's edits kept.
    #[serde(flatten)]
    pub merge: Merge,
    /// Vim's undo steps then, if it had any (see [`steps::follow`]).
    pub steps: Option<Steps>,
    /// What changed against the user's edits, to ask about one at a time.
    pub questions: Vec<Question>,
    /// Whether the listing must be shown as a new one, as something else is
    /// open now (the open dir is gone): `edits` are of no use then.
    pub moved: bool,
    /// What's open, for the path field: the open dir may have been renamed.
    pub path: String,
    pub finds: Option<Finds>,
    /// Why something else is open, or why it couldn't be read.
    pub message: String,
    /// Whether `message` is an error: nothing changed.
    pub failed: bool,
    /// What's shown after the lines, as it is on disk now.
    #[serde(flatten)]
    pub notes: Notes,
    #[serde(flatten)]
    pub looks: Looks,
}

/// A question about the conflicts of one kind, which Yes resolves (see
/// `Koil::resolve`) and No leaves as they are.
#[derive(Debug, Serialize)]
pub struct Question {
    pub text: String,
    pub details: String,
    /// What Yes and No are named, by what they do, like "Delete" and
    /// "Keep".
    pub yes: &'static str,
    pub no: &'static str,
    pub conflicts: Vec<Conflict>,
}

/// Reads what `koil` has open from disk again (see `Koil::sync`), and
/// returns how the listing `text` (with `hidden`), as the user has it now,
/// changes to show what changed there, and what to ask about. `sizes` are
/// its dirs' as far as they're counted, and `steps` vim's undo steps of it.
pub fn sync(
    koil: &mut Koil,
    sizes: &dyn SizeOf,
    text: &str,
    hidden: &[Hidden],
    steps: &Steps,
) -> Synced {
    let parsed = read(koil, text, hidden);
    // Not those from a zip, which koil would take for new: what appeared on
    // disk with the name of one would be it, and the paste would be lost.
    let mut entries = Cow::Borrowed(&parsed.entries);
    for zipped in parsed.zipped.iter().rev() {
        entries.to_mut().remove(zipped.entry);
    }
    let stepped = !steps.undo.is_empty() || !steps.redo.is_empty();
    let known = stepped.then(|| Known::of(koil, hidden, steps));
    let synced = match koil.sync(&entries) {
        Ok(synced) => synced,
        Err(error) => {
            let dir = show_path(koil.current_dir());
            return Synced {
                path: show_location(koil),
                finds: finds(koil),
                message: format!("Can't read `{dir}`: {}", describe(&error)),
                failed: true,
                ..Synced::default()
            };
        }
    };
    let added = synced.edits.iter().filter_map(|edit| match edit {
        Edit::Add(entry) | Edit::Change { to: entry, .. } => Some(entry),
        Edit::Remove(_) => None,
    });
    // Not those it takes out: the watcher goes by which files are listed.
    let removed: HashSet<(Option<Id>, &Path)> = (synced.edits.iter())
        .filter_map(|edit| match edit {
            Edit::Remove(entry) => Some((entry.id, entry.name.as_path())),
            _ => None,
        })
        .collect();
    let ids: Vec<Id> = (parsed.entries.iter())
        .filter(|e| !removed.contains(&(e.id, e.name.as_path())))
        .chain(added)
        .filter_map(|e| e.id)
        .collect();
    let merge = match synced.moved {
        true => Merge::default(),
        false => merge(koil, sizes, text, &parsed, &synced.edits),
    };
    let steps = known.filter(|_| !synced.moved).and_then(|known| {
        let (edits, merged) = (&synced.edits, &merge.edits);
        steps::follow(koil, sizes, &known, edits, (text, hidden), merged, steps)
    });
    Synced {
        notes: notes(koil, sizes, ids.iter().copied()),
        looks: looks(koil, ids),
        merge,
        steps,
        questions: questions(koil, &synced.conflicts),
        moved: synced.moved,
        path: show_location(koil),
        finds: finds(koil),
        message: (synced.warning.as_ref())
            .map(|warning| warning.message(show_path))
            .unwrap_or_default(),
        failed: false,
    }
}

/// What's on disk in the open dir, as `koil` last read it.
pub fn as_read(koil: &Koil) -> OnDisk {
    let is_dir = |id| koil.metadata(id).is_some_and(|meta| meta.is_dir);
    koil.listed().map(|id| (id, is_dir(id))).collect()
}

/// How the listing's text, and vim's undo steps of it, change for what
/// changed on disk (see [`changed_since`]).
#[derive(Debug, Default, Serialize)]
pub struct Followed {
    #[serde(flatten)]
    pub merge: Merge,
    pub steps: Option<Steps>,
}

/// How the listing `text` (with `hidden`) and `steps`, vim's undo steps of
/// it, change for what `koil` found changed on disk since that was `before`,
/// as it read the open dir again for something else than a sync (a sort, a
/// `:e .`, a discard): what a [`sync`] would have changed, had it come first.
/// The listing is then shown as an edit, and undoing that took a file that
/// came meanwhile for one the user deleted. None if it's as it was.
///
/// A text `restored` from before an apply can lack what a sync added since.
pub fn changed_since(
    koil: &Koil,
    sizes: &dyn SizeOf,
    before: &OnDisk,
    (text, hidden): (&str, &[Hidden]),
    steps: &Steps,
    restored: bool,
) -> Option<Followed> {
    let known = Known::before(koil, hidden, steps, before);
    let came = |id: Id| !known.has(id) && (restored || !before.contains_key(&id));
    // Not what's pending to be deleted, or moved away.
    let added: Vec<Entry> = match koil.listed().any(came) {
        true => (koil.listing().into_iter())
            .filter(|entry| entry.id.is_some_and(|id| koil.is_listed(id) && came(id)))
            .collect(),
        false => Vec::new(),
    };
    if added.is_empty() && before.keys().all(|&id| koil.is_listed(id)) {
        return None;
    }
    let parsed = read(koil, text, hidden);
    let edits = known.edits_now(koil, &parsed, &added);
    let merge = merge(koil, sizes, text, &parsed, &edits);
    let added: Vec<Edit> = added.into_iter().map(Edit::Add).collect();
    let steps = steps::follow(
        koil,
        sizes,
        &known,
        &added,
        (text, hidden),
        &merge.edits,
        steps,
    );
    Some(Followed { merge, steps })
}

/// Takes the other way in `conflicts` (a [`Question`]'s, which the user
/// said yes to), and returns how the listing `text` (with `hidden`) changes
/// for it.
pub fn resolve(
    koil: &mut Koil,
    sizes: &dyn SizeOf,
    text: &str,
    hidden: &[Hidden],
    conflicts: &[Conflict],
) -> Merge {
    let edits: Vec<Edit> = conflicts.iter().flat_map(|c| koil.resolve(c)).collect();
    merge(koil, sizes, text, &read(koil, text, hidden), &edits)
}

/// `edits` to the entries of the listing `text` (read as `parsed`) as
/// edits to the text: a line changes or goes for the entry on it, and a new
/// one goes among the others where `render` would put it (with `sizes`).
fn merge(koil: &Koil, sizes: &dyn SizeOf, text: &str, parsed: &Parsed, edits: &[Edit]) -> Merge {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut colors = HashMap::new();
    // The lines of each ID's entries (new entries under none), as a listing
    // can have thousands.
    let mut by_id: HashMap<Option<Id>, Vec<(usize, &Entry)>> = HashMap::new();
    for (&(line, _), entry) in parsed.spots.iter().zip(&parsed.entries) {
        by_id.entry(entry.id).or_default().push((line, entry));
    }
    let lines_of = |entry: &Entry| -> Vec<usize> {
        let like =
            |e: &&Entry| e.name == entry.name && (e.id.is_some() || e.is_dir == entry.is_dir);
        let of = by_id.get(&entry.id).into_iter().flatten();
        of.filter(|(_, e)| like(e)).map(|&(line, _)| line).collect()
    };
    let existing: Vec<(&Entry, usize)> = (parsed.entries.iter().zip(&parsed.spots))
        .filter(|(e, _)| e.id.is_some())
        .map(|(e, &(line, _))| (e, line))
        .collect();
    let sorted = existing
        .windows(2)
        .all(|w| koil.compare_with(w[0].0, w[1].0, counted(sizes)).is_le());
    // What each changed line becomes (nothing, if it goes), and the lines
    // that go before each line (or at the end, after the last).
    let mut replaced: BTreeMap<usize, Option<Line>> = BTreeMap::new();
    let mut inserted: BTreeMap<usize, Vec<(Entry, Line)>> = BTreeMap::new();
    for edit in edits {
        match edit {
            Edit::Remove(entry) => {
                for line in lines_of(entry) {
                    replaced.insert(line, None);
                }
            }
            Edit::Change { from, to } => {
                for line in lines_of(from) {
                    replaced.insert(line, Some(entry_line(to, &mut colors)));
                }
            }
            Edit::Add(entry) => {
                let line = entry_line(entry, &mut colors);
                let at = insert_at(koil, sizes, parsed, &existing, sorted, entry, lines.len());
                inserted.entry(at).or_default().push((entry.clone(), line));
            }
        }
    }

    let mut starts = Vec::with_capacity(lines.len() + 1);
    let (mut at, mut byte) = (0, 0);
    for line in &lines {
        starts.push((at, byte));
        at += utf16_len(line) + 1;
        byte += line.len() + 1;
    }
    // The end of the text, where a line break after the last line would
    // end.
    starts.push((at, byte));
    let n = lines.len();
    let mut merged = Merge {
        colors,
        ..Merge::default()
    };
    let mut i = 0;
    while i <= n {
        if !inserted.contains_key(&i) && !replaced.contains_key(&i) {
            i += 1;
            continue;
        }
        // The lines from `first` up to `i` are replaced by `new`.
        let first = i;
        let mut new = Vec::new();
        loop {
            if let Some(mut lines) = inserted.remove(&i) {
                lines.sort_by(|(a, _), (b, _)| koil.compare_with(a, b, counted(sizes)));
                new.extend(lines.into_iter().map(|(_, line)| line));
            }
            match replaced.remove(&i) {
                Some(line) => {
                    new.extend(line);
                    i += 1;
                }
                None => break,
            }
        }
        merged.edits.push(region(text, &starts, first, i, new));
    }
    merged
}

/// The line a new line for `entry` goes before (`lines`, the number of
/// lines, for after the last one): one with an ID before the first of the
/// `existing` entries (those with IDs, and their lines; `sorted` if they're
/// in `render`'s order, as they usually are) that `render` lists after it
/// (`Koil::compare_with`), or after the last of them; a new one (or one
/// with an ID, if no other has one) after the last entry.
fn insert_at(
    koil: &Koil,
    sizes: &dyn SizeOf,
    parsed: &Parsed,
    existing: &[(&Entry, usize)],
    sorted: bool,
    entry: &Entry,
    lines: usize,
) -> usize {
    if entry.id.is_some()
        && let Some(&(_, last)) = existing.last()
    {
        let after = |&(e, _): &(&Entry, usize)| koil.compare_with(e, entry, counted(sizes)).is_gt();
        let first = match sorted {
            true => Some(existing.partition_point(|e| !after(e))).filter(|&i| i < existing.len()),
            false => existing.iter().position(after),
        };
        return first.map_or(last + 1, |i| existing[i].1);
    }
    parsed.spots.last().map_or(lines, |&(line, _)| line + 1)
}

/// The edit that replaces the lines of `text` from `first` up to `last`
/// (the number of lines, for all the rest) with `new`, where `starts` has
/// where each line starts (and the text ends), in UTF-16 and in bytes.
fn region(
    text: &str,
    starts: &[(usize, usize)],
    first: usize,
    last: usize,
    new: Vec<Line>,
) -> TextEdit {
    let n = starts.len() - 1;
    let empty = new.is_empty();
    let mut joined = String::new();
    let mut hidden = Vec::new();
    // `joined`'s length, kept rather than counted for each line (thousands of files can
    // appear at once)
    let mut at = 0;
    for (k, line) in new.into_iter().enumerate() {
        if k > 0 {
            joined.push('\n');
            at += 1;
        }
        hidden.extend(line.hidden.map(|h| Hidden { at, ..h }));
        joined.push_str(&line.text);
        at += utf16_len(&line.text);
    }
    // The text's end, without the line break `starts` counts after it.
    let end = (starts[n].0 - 1, starts[n].1 - 1);
    let (start, stop, new_text) = if last < n {
        // Each line with its line break.
        let with_breaks = match empty {
            true => String::new(),
            false => joined + "\n",
        };
        (starts[first], starts[last], with_breaks)
    } else if first == n && text.is_empty() {
        ((0, 0), (0, 0), joined)
    } else if first == n {
        (end, end, format!("\n{joined}"))
    } else if !empty || first == 0 {
        (starts[first], end, joined)
    } else {
        // The last lines go, with the line break before them.
        let before = (starts[first].0 - 1, starts[first].1 - 1);
        (before, end, String::new())
    };
    let shift = utf16_len(&new_text) - utf16_len(new_text.trim_start_matches('\n'));
    let hidden = hidden.into_iter().map(|h| Hidden {
        at: h.at + shift,
        ..h
    });
    trim_breaks(
        TextEdit {
            start: start.0,
            end: stop.0,
            text: new_text,
            hidden: hidden.collect(),
        },
        &text[start.1..stop.1],
    )
}

/// `edit` (of `old`) without the line breaks it keeps at its start and end,
/// so it touches only the lines it changes.
fn trim_breaks(mut edit: TextEdit, mut old: &str) -> TextEdit {
    while let (Some(rest), Some(text)) = (old.strip_prefix('\n'), edit.text.strip_prefix('\n')) {
        old = rest;
        edit.text = text.to_string();
        edit.start += 1;
        for h in &mut edit.hidden {
            h.at -= 1;
        }
    }
    while let (Some(rest), Some(text)) = (old.strip_suffix('\n'), edit.text.strip_suffix('\n')) {
        old = rest;
        edit.text = text.to_string();
        edit.end -= 1;
    }
    edit
}

/// What to ask about `conflicts`: a question for each kind there is.
fn questions(koil: &Koil, conflicts: &[Conflict]) -> Vec<Question> {
    let kinds = [
        ConflictKind::Deleted,
        ConflictKind::Renamed,
        ConflictKind::Gone,
        ConflictKind::Taken,
    ];
    let questions = kinds.into_iter().filter_map(|kind| {
        let of: Vec<&Conflict> = conflicts.iter().filter(|c| c.kind == kind).collect();
        (!of.is_empty()).then(|| question(koil, kind, &of))
    });
    questions.collect()
}

/// The question about `conflicts`, all of `kind`: what happened, with
/// paths as the confirmations show them, and what Yes does.
fn question(koil: &Koil, kind: ConflictKind, conflicts: &[&Conflict]) -> Question {
    let path = |p: &Path, is_dir: bool| slashed(relative(koil, p), is_dir);
    let from = |c: &Conflict| path(&c.from, c.is_dir);
    let to = |c: &Conflict| {
        c.to.as_deref()
            .map(|p| path(p, c.is_dir))
            .unwrap_or_default()
    };
    // The paths the user put it at.
    let yours = |c: &Conflict| {
        let listed = c
            .listed
            .iter()
            .map(|e| path(&koil.current_dir().join(&e.name), c.is_dir));
        let elsewhere = c.elsewhere.iter().map(|p| path(p, c.is_dir));
        listed.chain(elsewhere).collect::<Vec<_>>()
    };
    let quoted = |paths: &[String]| {
        let quoted: Vec<String> = paths.iter().map(|p| format!("`{p}`")).collect();
        quoted.join(", ")
    };
    // Renamed in the dir it was in, or moved to another.
    let moved = |c: &Conflict| match c.to.as_deref().and_then(Path::parent) == c.from.parent() {
        true => "renamed",
        false => "moved",
    };
    // What the user did, to put it at `yours`.
    let renamed = |yours: &[String]| match yours.len() {
        1 => "renamed",
        _ => "renamed or copied",
    };
    let one = conflicts.len() == 1;
    let c = conflicts[0];
    let (text, details) = match kind {
        ConflictKind::Deleted if one => (
            format!(
                "`{}` was {} to `{}` on disk, but you deleted it. Delete it anyway?",
                from(c),
                moved(c),
                to(c)
            ),
            Vec::new(),
        ),
        ConflictKind::Deleted => (
            "These were renamed or moved on disk, but you deleted them. Delete them anyway?"
                .to_string(),
            conflicts
                .iter()
                .map(|c| format!("{} -> {}", from(c), to(c)))
                .collect(),
        ),
        ConflictKind::Renamed if one => (
            format!(
                "`{}` was {} to `{}` on disk, but you {} it to {}. Keep `{}` instead?",
                from(c),
                moved(c),
                to(c),
                renamed(&yours(c)),
                quoted(&yours(c)),
                to(c)
            ),
            Vec::new(),
        ),
        ConflictKind::Renamed => (
            "These were renamed or moved on disk, but you renamed them too. Keep the names \
             they have on disk instead?"
                .to_string(),
            (conflicts.iter())
                .map(|c| format!("{} -> {} (yours: {})", from(c), to(c), yours(c).join(", ")))
                .collect(),
        ),
        ConflictKind::Gone if one => {
            let yours = yours(c);
            let what = if c.is_dir { "dir" } else { "file" };
            let (them, what) = match yours.len() {
                1 => ("it", format!("a new, empty {what}")),
                _ => ("them", format!("new, empty {what}s")),
            };
            (
                format!(
                    "`{}` is no longer on disk, but you {} it to {}. Create {them} as {what} \
                     instead?",
                    from(c),
                    renamed(&yours),
                    quoted(&yours),
                ),
                Vec::new(),
            )
        }
        ConflictKind::Gone => (
            "These are no longer on disk, but you renamed or copied them. Create what you \
             wrote as new, empty files and dirs instead?"
                .to_string(),
            (conflicts.iter())
                .map(|c| format!("{} -> {}", from(c), yours(c).join(", ")))
                .collect(),
        ),
        ConflictKind::Taken => {
            // What the user put there: an entry renamed (or moved) there, or
            // a new one.
            let theirs = |c: &Conflict| {
                let entry = c.listed.first();
                match entry.and_then(|e| koil.path_of(e.id?)) {
                    Some(p) => format!("{} -> {}", path(p, p.is_dir()), to(c)),
                    None => format!("new {}", to(c)),
                }
            };
            match one {
                true => (
                    format!(
                        "`{}` appeared on disk, where you put `{}`. Replace it with yours? \
                         It goes to the trash when the changes are applied.",
                        to(c),
                        theirs(c)
                    ),
                    Vec::new(),
                ),
                false => (
                    "These appeared on disk where you put other entries. Replace them with \
                     yours? They go to the trash when the changes are applied."
                        .to_string(),
                    (conflicts.iter())
                        .map(|c| format!("{} (yours: {})", to(c), theirs(c)))
                        .collect(),
                ),
            }
        }
    };
    let (yes, no) = match kind {
        ConflictKind::Deleted => ("Delete", "Keep"),
        ConflictKind::Renamed => ("Keep Disk's", "Keep Mine"),
        ConflictKind::Gone => ("Create", "Don't Create"),
        ConflictKind::Taken => ("Replace", "Keep Both"),
    };
    Question {
        text,
        details: details.join("\n"),
        yes,
        no,
        conflicts: conflicts.iter().map(|&c| c.clone()).collect(),
    }
}

/// What Enter on a line of the listing opens (see [`target_on_line`]).
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    /// A dir, relative to the open one.
    Dir(String),
    /// A file on disk, and its name on the line.
    File { path: String, name: String },
    /// A new file, which isn't there until the changes are applied (or
    /// until it's created on its own, see [`create_steps`]): where it goes,
    /// and its name on the line.
    New { path: String, name: String },
    /// A copy, which isn't there until the changes are applied (or until
    /// it's made on its own, see [`create_steps`]): where it goes, its name
    /// on the line, what it copies (as the listing shows it, relative to
    /// the open dir), and whether that's a dir.
    Copy {
        path: String,
        name: String,
        from: String,
        dir: bool,
    },
    /// Why it can't be opened (see [`unicode`]).
    Error(String),
}

/// What Enter on `line` opens: the dir of an entry whose name ends with `/`,
/// or else the file the entry is on disk; for an entry renamed or moved
/// here, where its ID is on disk, as it's the same file or dir, which
/// applying then moves. But a copy isn't the file it copies, whose changes
/// the copy would get, nor a new file: it's made first (see [`copies`]),
/// and so is one from a zip (see [`Zipped`]).
/// None on a line without an entry, or with an ID koil doesn't know.
pub fn target_on_line(koil: &Koil, text: &str, hidden: &[Hidden], line: usize) -> Option<Target> {
    let parsed = read(koil, text, hidden);
    let i = parsed.spots.iter().position(|&(l, _)| l == line)?;
    let entry = &parsed.entries[i];
    let name = entry.name.to_string_lossy().into_owned();
    let at = koil.current_dir().join(&entry.name);
    let by_name = || dir_named(&entry.name).map(Target::Dir);
    if let Some(zipped) = parsed.zipped.iter().find(|zipped| zipped.entry == i) {
        let copy = unicode(&at).map(|path| Target::Copy {
            path,
            name,
            from: archive::visible(&zipped.place),
            dir: entry.is_dir,
        });
        return Some(copy.unwrap_or_else(Target::Error));
    }
    let target = match entry.id.map(|id| koil.path_of(id)) {
        None if entry.is_dir => by_name(),
        None => unicode(&at).map(|path| Target::New { path, name }),
        // opened by its name, as an ID koil doesn't know is no file
        Some(None) => {
            return entry
                .is_dir
                .then(|| by_name().unwrap_or_else(Target::Error));
        }
        Some(Some(path)) => match copies(koil, &parsed.entries, &[entry]).remove(&at) {
            Some(from) => unicode(&at).map(|path| Target::Copy {
                path,
                name,
                from: slashed(relative(koil, &from), from.is_dir()),
                dir: from.is_dir(),
            }),
            None if path.is_dir() && koil.is_pending(entry) => {
                let name = path.strip_prefix(koil.current_dir()).unwrap_or(path);
                dir_named(name).map(Target::Dir)
            }
            // a dir with the `/` taken off its name, or a file shown as one
            None if entry.is_dir || path.is_dir() => by_name(),
            None => unicode(path).map(|path| Target::File { path, name }),
        },
    };
    Some(target.unwrap_or_else(Target::Error))
}

/// The dir `name` (relative to the open one) as a location to open: one
/// named `~` would be the home dir.
fn dir_named(name: &Path) -> Result<String, String> {
    let name = unicode(&with_slashes(name))?;
    Ok(match name.starts_with('~') {
        true => format!("./{name}"),
        false => name,
    })
}

/// A copy of `koil` that has read `entries` (a listing as read), as the
/// next update will, to say what applying them does before then. None if
/// they can't be read: the update says why.
fn with_entries(koil: &Koil, entries: &[Entry]) -> Option<Koil> {
    let mut read = koil.clone();
    read.update(entries).ok()?;
    Some(read)
}

/// Which of `these` (some of `entries`, a listing as read) applying would
/// make as copies (see `Koil::copied_from`), by their paths, each with what
/// it copies: those with an ID that isn't at its path, whose file stays
/// where it is, or goes to another line. Found by reading `entries` into a
/// copy of `koil`, only if one of `these` isn't at its ID's path. None if
/// they can't be read: the update says why.
fn copies(koil: &Koil, entries: &[Entry], these: &[&Entry]) -> HashMap<PathBuf, PathBuf> {
    let moved: Vec<PathBuf> = (these.iter())
        .filter(|entry| entry.id.is_some() && koil.is_pending(entry))
        .map(|entry| koil.current_dir().join(&entry.name))
        .collect();
    if moved.is_empty() {
        return HashMap::new();
    }
    let Some(read) = with_entries(koil, entries) else {
        return HashMap::new();
    };
    if let [path] = &moved[..] {
        let from = read.copied_from(path);
        return from.map(|from| (path.clone(), from)).into_iter().collect();
    }
    // All at once, as `copied_from` goes through every change for each (`%`
    // on 2000 renamed lines took 9 s).
    let moved: HashSet<PathBuf> = moved.into_iter().collect();
    (read.changes().into_iter())
        .filter_map(|change| match change.action {
            Action::Copy(from, to) if moved.contains(&to) => Some((to, from)),
            _ => None,
        })
        .collect()
}

/// Where `-` goes (see [`up`]).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Up {
    /// What [`update`] opens, relative to the open dir.
    pub open: String,
    /// The entry there to put the cursor on, if `update`'s `from` doesn't
    /// find it (it finds the dir it came from, not the pattern): the dir
    /// (or file) the entry on the cursor's line is in, else none.
    pub from: String,
}

/// Where `-` goes, `count` levels up from what `koil` has open, where a
/// pattern is a level of its own: `dir/*` goes to `dir` (on the dir or
/// file there that the entry on `line` is in), then to the dir it's in.
pub fn up(koil: &Koil, text: &str, hidden: &[Hidden], line: usize, count: usize) -> Up {
    let levels = count.max(1);
    let parents = |n: usize| vec![".."; n].join("/");
    if koil.pattern().is_none() {
        return Up {
            open: parents(levels),
            ..Up::default()
        };
    }
    if levels > 1 {
        return Up {
            open: parents(levels - 1),
            ..Up::default()
        };
    }
    let parsed = read(koil, text, hidden);
    let i = parsed.spots.iter().position(|&(l, _)| l == line);
    let from = i.and_then(|i| {
        let entry = &parsed.entries[i];
        let mut parts = entry.name.components();
        let Some(Component::Normal(first)) = parts.next() else {
            return None;
        };
        let slash = if entry.is_dir || parts.next().is_some() {
            "/"
        } else {
            ""
        };
        Some(format!("{}{slash}", first.to_string_lossy()))
    });
    Up {
        open: ".".to_string(),
        from: from.unwrap_or_default(),
    }
}

/// Where `g-` goes (see [`folder_on_line`]).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Folder {
    /// What [`update`] opens, relative to the open dir; empty if that's all
    /// that's listed, so there's nowhere to go.
    pub open: String,
    /// The entry there to put the cursor on, as its line there names it.
    pub from: String,
    /// Whether it's listed there only with hidden entries (see [`hidden`]).
    pub hidden: bool,
    /// Why there's none, if there isn't.
    pub message: String,
}

/// Where `g-` goes: the dir that the entry on `line` is in, on that entry,
/// by its name on the line, as an update then lists it there, also if it's
/// renamed, new or a copy. In a pattern's listing that can be the open dir
/// itself, without the pattern.
pub fn folder_on_line(koil: &Koil, text: &str, hidden: &[Hidden], line: usize) -> Folder {
    let failed = |message: String| Folder {
        message,
        ..Folder::default()
    };
    let parsed = read(koil, text, hidden);
    let Some(i) = parsed.spots.iter().position(|&(l, _)| l == line) else {
        return failed(NO_ENTRY.to_string());
    };
    let entry = &parsed.entries[i];
    let parent = entry.name.parent().unwrap_or(Path::new(""));
    let open = match parent.as_os_str().is_empty() {
        true if koil.pattern().is_none() => return Folder::default(),
        true => Ok(".".to_string()),
        false => dir_named(parent),
    };
    let name = entry.name.file_name().unwrap_or_default();
    match open {
        Ok(open) => Folder {
            open,
            from: slashed(name.to_string_lossy().into_owned(), entry.is_dir),
            hidden: self::hidden(&koil.current_dir().join(&entry.name)),
            message: String::new(),
        },
        Err(message) => failed(message),
    }
}

/// The file `:e` opens for `location`, if it's one on disk: read as the
/// path field reads a location (quotes, `\`, `~`, from the open dir: see
/// `Koil::read_location`), but as written first, as a dir is, so a name
/// like `a[1].txt` isn't a pattern. None for anything else, which is
/// listed (a dir or a pattern) or can't be opened, as the path field says.
/// A path in the drives (see `koil_core::in_drives`: from them, or with a
/// root but no drive) isn't looked for as written, as Windows would look on
/// its current drive.
pub fn file_at(koil: &Koil, location: &str) -> Option<PathBuf> {
    let location = location.trim();
    let mut written = link::home_expanded(Path::new(location));
    // `/x` is in the drives, so nowhere: joined, it'd be in the root of the
    // open one, or of the open share, whose server may not say.
    if !in_drives(&written) {
        written = koil.current_dir().join(written);
    }
    if !in_drives(&written) && names::exact(&written).is_file() {
        return Some(link::normalized(&written));
    }
    match koil.read_location(location, false) {
        Location {
            dir, pattern: None, ..
        } if !in_drives(&dir) && dir.is_file() => Some(dir),
        // as the listing shows it, and Tab completes it
        _ => koil.path_shown(&written).filter(|path| path.is_file()),
    }
}

/// Where `location` is, as written (no pattern, no quotes), from the open dir,
/// `~` being the home dir: the file `:sav` saves to.
pub fn written_path(koil: &Koil, location: &str) -> PathBuf {
    let written = link::home_expanded(Path::new(location.trim()));
    link::normalized(&koil.current_dir().join(written))
}

/// Where the entry on `line` is on disk, for Space r to show: where its ID
/// points, even if the line renames it (as Enter opens it); or else why
/// there's none (see [`on_disk`]: it's new, or a copy), or no entry on the
/// line (or one with an ID koil doesn't know).
pub fn path_on_line(
    koil: &Koil,
    text: &str,
    hidden: &[Hidden],
    line: usize,
) -> Result<String, String> {
    let parsed = read(koil, text, hidden);
    let i = parsed.spots.iter().position(|&(l, _)| l == line);
    let path = i.and_then(|i| {
        let entry = &parsed.entries[i];
        on_disk(koil, entry, &copies(koil, &parsed.entries, &[entry]))
    });
    path.unwrap_or_else(|| Err(NO_ENTRY.to_string()))
}

/// Where the entries on `lines` are on disk, as [`path_on_line`] finds
/// each, leaving out lines without one, for a shell command run on them; or
/// else why it can't be: one of them is new or a copy, or there are none.
/// `lines` are spans of lines, `(first, last)`, in order and apart: a
/// range's, or the marked lines (see Marked lines in Vim.qml).
pub fn paths_on_lines(
    koil: &Koil,
    text: &str,
    hidden: &[Hidden],
    lines: &[(usize, usize)],
) -> Result<Vec<String>, String> {
    let paths = entries_on_lines(koil, text, hidden, lines)?;
    match (paths.is_empty(), lines) {
        (false, _) => Ok(paths),
        (true, [(first, last)]) if first == last => Err(NO_ENTRY.to_string()),
        (true, _) => Err("No entries on these lines".to_string()),
    }
}

/// What a shell command's `%` is from the path field: the open dir, or if
/// a pattern is open, the entries it lists, as [`paths_on_lines`] finds
/// those of every line, so `wc -l %` with `src/**/*.rs` open counts the
/// files it matches, as a shell's glob would, rather than failing on
/// `src`, where the command runs anyway. So are the drives' roots, which
/// are in no dir (see `Koil::shows_drives`).
pub fn paths_in_field(koil: &Koil, text: &str, hidden: &[Hidden]) -> Result<Vec<String>, String> {
    if koil.pattern().is_none() && !koil.shows_drives() {
        return unicode(koil.current_dir()).map(|dir| vec![dir]);
    }
    let paths = entries_on_lines(koil, text, hidden, &[(0, usize::MAX)])?;
    match paths.is_empty() {
        false => Ok(paths),
        true => Err("No entries are listed".to_string()),
    }
}

/// Where the entries on `lines` are on disk, as [`paths_on_lines`] says,
/// but none if there are none.
fn entries_on_lines(
    koil: &Koil,
    text: &str,
    hidden: &[Hidden],
    lines: &[(usize, usize)],
) -> Result<Vec<String>, String> {
    let parsed = read(koil, text, hidden);
    let these: Vec<&Entry> = (parsed.spots.iter().zip(&parsed.entries))
        .filter(|&(&(line, _), _)| on_lines(lines, line))
        .map(|(_, entry)| entry)
        .collect();
    let copies = copies(koil, &parsed.entries, &these);
    let mut paths = Vec::new();
    for entry in these {
        if let Some(path) = on_disk(koil, entry, &copies) {
            paths.push(path?);
        }
    }
    Ok(paths)
}

/// Where the entry pasted with its ID on a line of a file's or the
/// scratchpad's text is on disk, as `<cfile>` takes it (see
/// [`links_on_lines`]), for gf, wherever the cursor is on the line:
/// `hidden` is the line's, from its start. None if it has none.
pub fn pasted_entry(koil: &Koil, line: &str, hidden: &[Hidden]) -> Option<Result<String, String>> {
    let hidden = hidden.iter().map(|h| (h.at, h)).collect();
    entry_on_line(koil, &hidden, line, 0).map(unicode)
}

/// Where the entry on `line` (which starts at `start` in the text) is on
/// disk, if its icon hides an ID koil knows.
fn entry_on_line<'a>(
    koil: &'a Koil,
    hidden: &HashMap<usize, &Hidden>,
    line: &str,
    start: usize,
) -> Option<&'a Path> {
    let (icon, _) = line_icon(hidden, line, start);
    icon.and_then(|h| koil.path_of(Id(h.text.parse().ok()?)))
}

/// What `<cfile>` stands for on `lines` of a file's or the scratchpad's
/// text, in a shell command run on them (see `shell::expand`), as on the
/// listing's entries (see [`paths_on_lines`]): with `at` (a column, in
/// UTF-16, of the only line, the cursor's), the link there, as gf opens it
/// (see `link::link_at`), and else on each line, its first (see
/// `link::first_link`). A relative path is looked for in each of `dirs` in
/// turn, and must be on disk (see `link::target`), and a URL is as it
/// opens. A line with an entry pasted with its ID is where that is on
/// disk. Blank lines are left out, and a line without a link says why.
pub fn links_on_lines(
    koil: &Koil,
    text: &str,
    hidden: &[Hidden],
    lines: &[(usize, usize)],
    at: Option<usize>,
    dirs: &[PathBuf],
) -> Result<Vec<String>, String> {
    let hidden: HashMap<usize, &Hidden> = hidden.iter().map(|h| (h.at, h)).collect();
    let end = lines.last().map_or(0, |&(_, last)| last + 1);
    let mut paths = Vec::new();
    // Where the next line starts, while there are icons to find.
    let mut next = 0;
    for (i, line) in text.split('\n').enumerate().take(end) {
        let start = next;
        if !hidden.is_empty() {
            next += utf16_len(line) + 1;
        }
        if !on_lines(lines, i) || line.trim().is_empty() {
            continue;
        }
        if let Some(path) = entry_on_line(koil, &hidden, line, start) {
            paths.push(unicode(path)?);
            continue;
        }
        let units: Vec<u16> = line.encode_utf16().collect();
        let link = match at {
            Some(at) => link::link_at(&units, at, true),
            None => link::first_link(&units),
        };
        let Some(link) = link else {
            return Err(match at {
                Some(_) => NO_FILE_NAME.to_string(),
                None => format!("No file name on line {}", i + 1),
            });
        };
        match link::target(&String::from_utf16_lossy(&units[link]), dirs) {
            link::Target::Path(path) | link::Target::Url(path) => paths.push(path),
            link::Target::Error(why) => return Err(why),
        }
    }
    match (paths.is_empty(), lines) {
        (false, _) => Ok(paths),
        (true, _) if at.is_some() => Err(NO_FILE_NAME.to_string()),
        (true, [(first, last)]) if first == last => Err("No file name on this line".to_string()),
        (true, _) => Err("No file names on these lines".to_string()),
    }
}

/// Whether `line` is in one of the spans of `lines` (see [`paths_on_lines`]).
fn on_lines(lines: &[(usize, usize)], line: usize) -> bool {
    let i = lines.partition_point(|&(_, last)| last < line);
    lines.get(i).is_some_and(|&(first, _)| first <= line)
}

/// vim's error for `<cfile>` with no file name under the cursor.
const NO_FILE_NAME: &str = "E446: No file name under cursor";

/// Why the cursor's line stands for no entry on disk.
const NO_ENTRY: &str = "No entry on this line";

/// Where `entry` is on disk, as QML takes it: where its ID points, even if
/// the line renames it; or else why there's none to give: it's new, or a
/// copy (one of `copies`, see [`copies`]), which isn't the file it copies,
/// so it isn't on disk until the changes are applied, or its path isn't
/// Unicode (see [`unicode`]). None if its ID isn't one koil knows.
fn on_disk(
    koil: &Koil,
    entry: &Entry,
    copies: &HashMap<PathBuf, PathBuf>,
) -> Option<Result<String, String>> {
    let not_yet = || {
        Err(format!(
            "“{}” isn't on disk until the changes are applied",
            entry_name(entry)
        ))
    };
    match entry.id {
        _ if copies.contains_key(&koil.current_dir().join(&entry.name)) => Some(not_yet()),
        Some(id) => Some(unicode(koil.path_of(id)?)),
        None => Some(not_yet()),
    }
}

/// The path the ID `id` (an icon's hidden text) stands for, as the hover
/// shows it: like the confirmations (see [`relative`]), with a `/` after a
/// dir's. None if it isn't an ID koil knows.
pub fn id_path(koil: &Koil, id: &str) -> Option<String> {
    let path = koil.path_of(Id(id.parse().ok()?))?;
    Some(slashed(relative(koil, path), path.is_dir()))
}

/// A line of what applying would do (see [`actions`]).
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ActionLine {
    /// Like `MOVE a -> b`.
    pub text: String,
    /// The lines it can't be applied without (`Change::needs`), which the
    /// confirmation picks with it, and leaves out without it.
    pub needs: Vec<usize>,
    /// Whether it deletes something, which the "When deleting" setting
    /// asks about before applying.
    pub deletes: bool,
    /// What it does, for `Koil::apply_only`.
    #[serde(skip)]
    pub action: Action,
}

/// What applying would do (`Koil::changes`), as the user sees it, like
/// `MOVE a -> b`: a swap's renames are two lines, not the three steps
/// through a temp name that `Koil::apply` takes.
pub fn actions(koil: &Koil) -> Vec<ActionLine> {
    (koil.changes().into_iter())
        .map(|change| ActionLine {
            text: action_text(koil, &change.action),
            needs: change.needs,
            deletes: matches!(change.action, Action::DeleteFile(_) | Action::DeleteDir(_)),
            action: change.action,
        })
        .collect()
}

/// `action` as the user sees it, like `MOVE a -> b`.
fn action_text(koil: &Koil, action: &Action) -> String {
    let path = |p: &Path| relative(koil, p);
    let dir = |p: &Path| slashed(path(p), p.is_dir());
    // As wide as the longest, so what follows lines up.
    let word = format!("{:<6}", action_word(action));
    match action {
        Action::CreateFile(p) | Action::DeleteFile(p) => format!("{word} {}", path(p)),
        Action::CreateDir(p) | Action::DeleteDir(p) => format!("{word} {}/", path(p)),
        Action::Rename(s, d) | Action::Copy(s, d) => format!("{word} {} -> {}", dir(s), path(d)),
    }
}

/// The word `action`'s line starts with (see [`action_text`]), which the
/// GUI colors by the change it stands for. ADD, as CREATE looks too much
/// like DELETE.
fn action_word(action: &Action) -> &'static str {
    match action {
        Action::CreateFile(_) | Action::CreateDir(_) => "ADD",
        Action::DeleteFile(_) | Action::DeleteDir(_) => "DELETE",
        Action::Rename(..) => "MOVE",
        Action::Copy(..) => "COPY",
    }
}

/// How many of `actions` there are of each kind, as the words their lines
/// start with (see [`kinds`]).
pub fn action_kinds(actions: &[Action]) -> Vec<(String, usize)> {
    count_kinds(actions.iter().map(action_word))
}

/// How many of undo `steps` there are of each kind, as the words the undo
/// history's lines start with (see [`undo_text`], [`kinds`]).
pub fn undo_kinds<'a>(steps: impl IntoIterator<Item = &'a Undo>) -> Vec<(String, usize)> {
    count_kinds(steps.into_iter().map(undo_word))
}

/// How many of each word `words` has, most first (then in the order they
/// come in), as the undo history's closed groups count their lines' words.
fn count_kinds<'a>(words: impl IntoIterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for word in words {
        match counts.iter_mut().find(|(seen, _)| seen == word) {
            Some((_, count)) => *count += 1,
            None => counts.push((word.to_string(), 1)),
        }
    }
    // A stable sort keeps the order of those with as many.
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    counts
}

/// `counts` (see [`action_kinds`], [`undo_kinds`]) as an apply or undo says
/// what it did, after how many changes it made: like `5 DELETE · 2 MOVE ·
/// 1 COPY`. With where each word is in it from `at` on (`[start, length]`,
/// in UTF-16 units, as Qt counts them), which the status line colors.
pub fn kinds(counts: &[(String, usize)], at: usize) -> (String, Vec<[usize; 2]>) {
    let (mut text, mut words) = (String::new(), Vec::new());
    for (word, count) in counts {
        if !text.is_empty() {
            text.push_str(" · ");
        }
        text.push_str(&format!("{count} "));
        words.push([at + utf16_len(&text), utf16_len(word)]);
        text.push_str(word);
    }
    (text, words)
}

/// What making the new files or copies at `paths` before the other
/// changes are applied takes (`Koil::create_steps`), like `actions`' lines:
/// their creates and copies, after those of the new dirs they're in. Fails
/// if they can't be made on their own (see [`describe_create`]).
pub fn create_steps(koil: &Koil, paths: &[PathBuf]) -> Result<Vec<String>, String> {
    let steps = koil
        .create_steps(paths)
        .map_err(|e| describe_create(koil, &e))?;
    Ok(steps.iter().map(|a| action_text(koil, a)).collect())
}

/// What Koil has open, to open it again: a dir, or a pattern or words in one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    location: PathBuf,
    words: Option<String>,
}

impl Place {
    /// What `koil` has open now.
    pub fn of(koil: &Koil) -> Place {
        let words = match koil.pattern() {
            Some(Pattern::Find(words)) => Some(words.clone()),
            _ => None,
        };
        Place {
            location: koil.location(),
            words,
        }
    }

    /// Opens it in `koil`, if something else is open there (as an apply took
    /// the dir away). Whether it's open then: it can be gone.
    pub fn open_in(&self, koil: &mut Koil) -> bool {
        if Place::of(koil) == *self {
            return true;
        }
        let settings = koil.settings().clone();
        let opened = match &self.words {
            Some(words) => koil.find_with(&self.location, words, settings),
            None => koil.open_with(&self.location, settings),
        };
        opened.is_ok()
    }
}

/// Makes the new files or copies at `paths` now, with the new dirs they're
/// in, keeping the other changes (`Koil::create_now`). Returns what the
/// status line says, like "`notes` created", "`notes 2` copied" or "2
/// copies made", or why they can't be made.
pub fn create_now(koil: &mut Koil, paths: &[PathBuf]) -> Result<String, String> {
    let copied = match paths {
        [path] => koil.copied_from(path).is_some(),
        // All at once, as `copied_from` goes through every change for each.
        _ => {
            let copies = koil.changes().into_iter().filter_map(|c| match c.action {
                Action::Copy(_, to) => Some(to),
                _ => None,
            });
            let copies: HashSet<PathBuf> = copies.collect();
            paths.iter().all(|path| copies.contains(path))
        }
    };
    let made = match paths {
        [path] => format!(
            "`{}` {}",
            relative(koil, path),
            if copied { "copied" } else { "created" }
        ),
        _ if copied => format!("{} copies made", paths.len()),
        _ => format!("{} made", paths.len()),
    };
    match koil.create_now(paths) {
        Ok(report) => Ok(match report.warning {
            Some(warning) => format!("{made}; {}", warning.message(show_path)),
            None => made,
        }),
        Err(error) => Err(describe_create(koil, &error)),
    }
}

/// The copies applying would make of a file, or of a dir it's in
/// (`Koil::copies_of`), which would get what changes in it, and what making
/// them now takes (see [`create_steps`]).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Copies {
    /// Where they go, as QML gives them back to [`create_now`].
    pub paths: Vec<String>,
    /// Like `actions`' lines.
    pub steps: Vec<String>,
}

/// The [`Copies`] of the file at `path`, or with none, every copy applying
/// would make (what a shell command could change), as koil will have them
/// once it has read the listing `text`, if there's one (see
/// [`with_entries`]), or if it can't be read, as it has them now. None if
/// there are none, or else why they can't be made before the other changes
/// are applied.
pub fn copies_of(
    koil: &Koil,
    path: Option<&Path>,
    listing: Option<(&str, &[Hidden])>,
) -> Result<Copies, String> {
    let copies = |koil: &Koil| match path {
        Some(path) => koil.copies_of(path),
        // Not what's unpacked from a zip, which no command changes.
        None => (koil.changes().into_iter())
            .filter_map(|change| match change.action {
                Action::Copy(from, to) => archive::came_from(&from).is_none().then_some(to),
                _ => None,
            })
            .collect(),
    };
    let mut made = copies(koil);
    // A line that puts an ID at another path, or a copy the listing may
    // not have anymore, which only reading it tells.
    let read = listing
        .map(|(text, hidden)| read(koil, text, hidden).entries)
        .filter(|entries| {
            !made.is_empty() || entries.iter().any(|e| e.id.is_some() && koil.is_pending(e))
        })
        .and_then(|entries| with_entries(koil, &entries));
    let koil = read.as_ref().unwrap_or(koil);
    if read.is_some() {
        made = copies(koil);
    }
    if made.is_empty() {
        return Ok(Copies::default());
    }
    let steps = koil
        .create_steps(&made)
        .map_err(|error| match (error, path) {
            (KoilError::NeedsChanges(copy), Some(path)) => format!(
                "`{}` would copy what changes in `{}`, and can't be made before the other changes \
             are applied ({})",
                relative(koil, &copy),
                relative(koil, path),
                key("Space Space")
            ),
            (KoilError::NeedsChanges(copy), None) => format!(
                "`{}` would copy what the command could change, and can't be made before the other \
             changes are applied ({})",
                relative(koil, &copy),
                key("Space Space")
            ),
            (error, _) => describe_create(koil, &error),
        })?;
    Ok(Copies {
        paths: (made.iter())
            .map(|p| unicode(p))
            .collect::<Result<_, _>>()?,
        steps: steps.iter().map(|a| action_text(koil, a)).collect(),
    })
}

/// Why an apply or an undo failed, and what caused it, naming paths as the
/// confirmations do (see [`relative`]).
pub fn describe_apply(koil: &Koil, error: &KoilError) -> String {
    with_causes(error.message(|path| relative(koil, path)), error)
}

/// Why `Koil::create_steps` or `Koil::create_now` failed, as
/// [`describe_apply`] says it, with the keys that apply the changes it
/// needs.
pub fn describe_create(koil: &Koil, error: &KoilError) -> String {
    let keys = match error {
        KoilError::NeedsChanges(_) => format!(" ({})", key("Space Space")),
        // Nothing was asked to be applied.
        KoilError::ApplyStopped { done, total, .. } => {
            return match done.len() {
                0 => "Stopped, nothing was made".to_string(),
                done => format!("Stopped, {done} of {total} were made"),
            };
        }
        _ => String::new(),
    };
    describe_apply(koil, error) + &keys
}

/// What deleting `paths` for good now takes (`Koil::delete_steps`), like
/// `actions`' lines, to ask first. Fails if it can't be done (see
/// [`describe_delete`]): a change not applied yet has to copy or move
/// something from there, or it's the home folder, or a disk.
pub fn delete_steps(koil: &Koil, paths: &[PathBuf]) -> Result<Vec<String>, String> {
    let steps = (koil.delete_steps(paths)).map_err(|e| describe_delete(koil, &e))?;
    Ok(action_lines(koil, &steps))
}

/// Deletes `paths` for good now (`Koil::delete_now`), and returns what the
/// status line says, like "`notes` permanently deleted" or "3 permanently
/// deleted", or why it can't be done.
pub fn delete_now(koil: &mut Koil, paths: &[PathBuf]) -> Result<String, String> {
    // While it's there, which says whether it's a dir.
    let steps = koil.delete_steps(paths);
    let what = match steps.as_deref() {
        Ok([Action::DeleteDir(path)]) => format!("`{}/`", relative(koil, path)),
        Ok([Action::DeleteFile(path)]) => format!("`{}`", relative(koil, path)),
        Ok(steps) => crate::info::grouped(steps.len() as u64),
        Err(_) => String::new(),
    };
    match koil.delete_now(paths) {
        Ok(_) => Ok(format!("{what} permanently deleted")),
        Err(error) => Err(describe_delete(koil, &error)),
    }
}

/// Why `Koil::delete_steps` or `Koil::delete_now` failed, as
/// [`describe_apply`] says it: with the keys that apply the change it
/// waits for, and what's gone by then.
pub fn describe_delete(koil: &Koil, error: &KoilError) -> String {
    let deleted = |done: usize, total: usize, partly: Option<String>| {
        let partly = partly.map(|dir| format!("a part of {dir}"));
        match (done, partly) {
            (0, None) => "nothing was deleted".to_string(),
            (0, Some(partly)) => format!("but {partly} was permanently deleted"),
            (done, None) => format!("{done} of {total} were permanently deleted"),
            (done, Some(partly)) => {
                format!("{done} of {total} were permanently deleted, and {partly}")
            }
        }
    };
    match error {
        KoilError::TakenFrom(_) => {
            describe_apply(koil, error) + &format!(" ({})", key("Space Space"))
        }
        KoilError::ApplyStopped {
            done,
            total,
            partly,
        } => {
            let partly = partly.as_ref();
            let dir = partly.map(|dir| format!("`{}/`", relative(koil, dir)));
            format!("Stopped, {}", deleted(done.len(), *total, dir))
        }
        KoilError::ApplyFailed {
            action,
            done,
            total,
            partly,
            ..
        } => {
            let failed = format!(
                "Failed to {}, {}",
                action.message(|path| relative(koil, path)),
                deleted(*done, *total, partly.then(|| "it".to_string()))
            );
            with_causes(failed, error)
        }
        _ => describe_apply(koil, error),
    }
}

/// `keys` as a message for the status line names them, marked, so it shows
/// them in a color of their own: what text.js's `key` gives, which says
/// more. Only for what's shown there, which takes the marks out.
pub fn key(keys: &str) -> String {
    format!("\u{e}{keys}\u{f}")
}

/// An apply with more steps than this shows them only once the user opens
/// it.
const SHOWN_STEPS: usize = 10;

/// The undo history as the confirmation shows it (see [`history`]): the
/// applies, each a heading, with their steps under them, the lines to pick
/// from.
#[derive(Debug, Default, Serialize)]
pub struct HistoryList {
    /// Newest first.
    pub applies: Vec<HistoryApply>,
    /// An apply's after another's, in the order they'd run.
    pub steps: Vec<HistoryStep>,
    /// The applies, as `applies` has them.
    #[serde(skip)]
    pub applied: Vec<Applied>,
}

/// An apply of the undo history: the heading of its steps.
#[derive(Debug, Serialize)]
pub struct HistoryApply {
    /// What tells it apart from the others, also when the list is made
    /// again: when it was applied.
    pub key: String,
    /// When it was applied, and where, if not in the open dir.
    pub text: String,
    /// When it was applied, as `text` starts with it, and how old that is
    /// (see [`age`]), which colors it.
    pub time: String,
    pub age: &'static str,
    /// Why it can't all be undone now (see `Undoable::blocked`), if it
    /// can't.
    pub blocked: Option<String>,
    /// What undoing it does, every step, relative to the open dir, as `u`
    /// lists the last apply on its own.
    pub steps: Vec<String>,
    /// Whether its steps show at first: not those of one with many.
    pub open: bool,
}

/// A step of an apply of the undo history, as the confirmation shows it to
/// pick from.
#[derive(Debug, Serialize)]
pub struct HistoryStep {
    /// What it does, like `TRASH   a`, relative to where it was applied,
    /// and on a line after it, why it can't be undone now, if it can't.
    pub text: String,
    /// Its apply (in `applies`), and which of its steps it is.
    pub group: usize,
    pub step: usize,
    /// The lines (in `steps`) it can't be undone without: those that run
    /// before it and changed the same paths.
    pub needs: Vec<usize>,
    /// Why it can't be undone now (see `UndoableStep::blocked`), if it
    /// can't.
    pub blocked: Option<String>,
    /// Whether it can't be undone either once the others that can't are
    /// forgotten (see `UndoableStep::stuck`), so forgetting it too loses
    /// nothing.
    pub stuck: bool,
}

/// Koil's undo history (`Koil::undoable`), newest first, as headings and
/// the lines to pick from. Fails if there are changes that aren't applied.
pub fn history(koil: &Koil) -> Result<HistoryList, String> {
    let undoable = koil.undoable().map_err(|e| describe(&e))?;
    // Where each apply's steps start in the list, by its index in koil's.
    let mut starts = vec![0; undoable.len()];
    let mut next = 0;
    for (j, undoable) in undoable.iter().enumerate().rev() {
        starts[j] = next;
        next += undoable.steps.len();
    }
    let (open, now) = (koil.current_dir(), SystemTime::now());
    let mut list = HistoryList::default();
    for (group, undoable) in undoable.into_iter().rev().enumerate() {
        let Undoable {
            applied,
            blocked,
            steps,
            ..
        } = undoable;
        let dir = &applied.dir;
        for (step, (undo, each)) in applied.steps.iter().zip(steps).enumerate() {
            let blocked = (each.blocked.as_ref()).map(|(_, why)| why.message(|p| shown_in(dir, p)));
            let mut text = undo_text(dir, undo);
            if let Some(why) = &blocked {
                text += &format!("\nCan't be undone: {why}");
            }
            list.steps.push(HistoryStep {
                text,
                group,
                step,
                needs: each.needs.iter().map(|&(j, k)| starts[j] + k).collect(),
                blocked,
                stuck: each.stuck,
            });
        }
        let time = show_time(applied.time);
        let since = applied.time.duration_since(SystemTime::UNIX_EPOCH);
        list.applies.push(HistoryApply {
            key: since.map_or(0, |since| since.as_nanos()).to_string(),
            // Where, if it's not the open dir.
            text: match dir == open {
                true => time.clone(),
                false => format!("{time}  {}", show_path(dir)),
            },
            time,
            age: age(applied.time, now),
            blocked: blocked.map(|(_, why)| why.message(|p| shown_in(dir, p))),
            steps: (applied.steps.iter())
                .map(|step| undo_text(open, step))
                .collect(),
            open: applied.steps.len() <= SHOWN_STEPS,
        });
        list.applied.push(applied);
    }
    Ok(list)
}

/// What undo `step` of an apply in `dir` does, as the user sees it, like
/// `TRASH   a`.
fn undo_text(dir: &Path, step: &Undo) -> String {
    let path = |p: &Path| shown_in(dir, p);
    let dir_path = |p: &Path| slashed(path(p), p.is_dir());
    let word = undo_word(step);
    match step {
        Undo::Trash(p) => format!("{word:<7} {}", dir_path(p)),
        Undo::Restore(t) => format!("{word} {}", path(&t.original)),
        // What was deleted for good, which can't come back (see
        // `Blocked::message`).
        Undo::Lost(p) => format!("{word} {}", path(p)),
        Undo::Rename(s, d) => format!("{word:<7} {} -> {}", dir_path(s), path(d)),
    }
}

/// The word undo `step`'s line starts with (see [`undo_text`]), which the
/// GUI colors by the change it stands for.
fn undo_word(step: &Undo) -> &'static str {
    match step {
        Undo::Trash(_) => "TRASH",
        Undo::Restore(_) | Undo::Lost(_) => "RESTORE",
        Undo::Rename(..) => "MOVE",
    }
}

/// `actions` as the confirmation lists them (see [`actions`]), like
/// `DELETE a`: what applying them would delete for good, to ask first.
pub fn action_lines(koil: &Koil, actions: &[Action]) -> Vec<String> {
    (actions.iter())
        .map(|action| action_text(koil, action))
        .collect()
}

/// Undo `steps` as the undo history lists them (see [`history`]), like
/// `TRASH   a`, relative to the open dir `dir`: what undoing them would
/// delete for good, to ask first.
pub fn undo_lines(dir: &Path, steps: &[Undo]) -> Vec<String> {
    steps.iter().map(|step| undo_text(dir, step)).collect()
}

/// `path` relative to `dir` if it's in it, else as [`show_path`] does, or as
/// where it is in a zip, if it was unpacked to be copied (see pasted.rs).
pub fn shown_in(dir: &Path, path: &Path) -> String {
    match path.strip_prefix(dir) {
        Ok(rest) if !rest.as_os_str().is_empty() => shown_name(rest),
        _ => archive::came_from(path).unwrap_or_else(|| show_path(path)),
    }
}

/// What Tab completes in the path field, or `:e`'s path (see [`complete`]).
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Completion {
    /// Where the part of the path being written starts (after its last
    /// `/`): each option replaces it, up to the cursor.
    pub start: usize,
    /// What Tab fills in at once: the only option, or the longest start
    /// all of them share, if that's more than what's written. Empty if
    /// it's neither, and Tab shows the options.
    pub fill: String,
    pub options: Vec<Choice>,
}

/// A dir the path can go on to, or a file it can be, shown like its line
/// in the listing.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    /// With a `/` after it, a dir's.
    pub name: String,
    /// What the options show for it, if not `name`: the name as it is,
    /// where `name` is written as a shell reads it (see
    /// `shell::complete`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    pub icon: String,
    /// The icon's color in a dark and in a light theme.
    pub colors: [String; 2],
}

/// The dirs the path field `line` can go on to from the cursor (`cursor`),
/// as `Koil::complete` reads the path from its start up to there, with the
/// settings the next update uses; with `files`, the files it can be too
/// (`Koil::complete_with_files`), for `:e`'s path, which opens either.
pub fn complete(
    koil: &Koil,
    line: &str,
    cursor: usize,
    settings: &Settings,
    files: bool,
) -> Completion {
    let before = &line[..byte_index(line, cursor)];
    let path = before.trim_start();
    let completion = match files {
        true => koil.complete_with_files(path, settings),
        false => koil.complete(path, settings),
    };
    let start = utf16_len(indent(before)) + utf16_len(&path[..completion.start]);
    completion_of(&completion.names, &completion.part, start)
}

/// What Tab completes in `word`, a path in a shell command (see
/// `shell::complete`), files too: with the names as they are on disk, as
/// the shell reads them, where the path field has what's shown for some
/// (`␣` for a no-break space, see `koil_core::shown_name`), which the
/// options still show. `word` has them as they are too.
pub fn complete_for_shell(koil: &Koil, word: &str, settings: &Settings) -> Completion {
    // Koil reads them as shown, each as one character of theirs.
    let shown = (word.split('/'))
        .map(|part| {
            let spaces = part.len() - part.trim_start().len();
            let rest = shown_name(Path::new(&format!("{}x", &part[spaces..])));
            let rest = rest.strip_suffix('x').unwrap_or(&rest);
            format!("{}{rest}", "␣".repeat(part[..spaces].chars().count()))
        })
        .collect::<Vec<_>>()
        .join("/");
    let completion = koil.complete_with_files(&shown, settings);
    let before = shown[..completion.start].chars().count();
    let written: String = word.chars().skip(before).collect();
    let part = match written.chars().count() == completion.part.chars().count() {
        true => written,
        false => completion.part,
    };
    let on_disk = |name: &String| {
        let path = completion.dir.join(name.trim_end_matches('/'));
        let real = koil.path_shown(&path)?.file_name()?.to_str()?.to_string();
        Some(match name.ends_with('/') {
            true => format!("{real}/"),
            false => real,
        })
    };
    let names: Vec<String> = (completion.names.iter())
        .map(|name| on_disk(name).unwrap_or_else(|| name.clone()))
        .collect();
    let mut completed = completion_of(&names, &part, utf16_len(&shown[..completion.start]));
    for (option, name) in completed.options.iter_mut().zip(completion.names) {
        if option.name != name {
            option.label = name;
        }
    }
    completed
}

/// Tab's completion of `part`, written from `start`, to `names` (each with
/// its icon): the only one, or what they all start with, if that's more
/// than `part` and has its characters in order (see `Completion::fill`).
pub(crate) fn completion_of(names: &[String], part: &str, start: usize) -> Completion {
    let options = names.iter().map(|name| {
        let (icon, colors) = icon(name);
        Choice {
            name: name.clone(),
            label: String::new(),
            icon: icon.to_string(),
            colors,
        }
    });
    let shared = shared_start(names);
    let fill = match names {
        [name] => name.clone(),
        _ if shared.chars().count() > part.chars().count() && has_in_order(shared, part) => {
            shared.to_string()
        }
        _ => String::new(),
    };
    Completion {
        start,
        fill,
        options: options.collect(),
    }
}

/// Whether `text` has the characters of `part` in order, with case ignored
/// unless `part` has an uppercase letter, as `Koil::complete` matches a part
/// no dir starts with: what all of the dirs `ts` gives start with
/// (`my_t`, of `my_tests/` and `my_tools/`) mustn't fill in without its `s`.
pub(crate) fn has_in_order(text: &str, part: &str) -> bool {
    let ignore_case = !part.chars().any(char::is_uppercase);
    let as_matched = |s: &str| match ignore_case {
        true => composed(s).to_lowercase(),
        false => composed(s).into_owned(),
    };
    let text = as_matched(text);
    let mut rest = text.chars();
    as_matched(part).chars().all(|c| rest.any(|t| t == c))
}

/// The longest text all of `names` start with.
fn shared_start(names: &[String]) -> &str {
    let Some((first, rest)) = names.split_first() else {
        return "";
    };
    let mut shared = first.as_str();
    for name in rest {
        let differs = shared
            .char_indices()
            .zip(name.chars())
            .find(|((_, a), b)| a != b);
        let end = differs.map_or(shared.len().min(name.len()), |((i, _), _)| i);
        shared = &shared[..end];
    }
    shared
}

/// Where the UTF-16 position `at` is in `s`, in bytes (its end, if past it).
fn byte_index(s: &str, at: usize) -> usize {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if units >= at {
            return i;
        }
        units += c.len_utf16();
    }
    s.len()
}

/// A part of the path field to color: the `pattern` (all of it, after the
/// dirs it's in, so it's told apart from them), then its parts: an
/// `escape`, a `class`, a regex's `quantifier`, a `group` (or a regex's
/// `|`, a glob's `{a,b}`), or an `anchor` (a regex's `.`, `,`, `^` and `$`,
/// a glob's `*` and `?`, which match any character, or a place).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Span {
    pub start: usize,
    pub length: usize,
    pub kind: &'static str,
}

/// The parts of the pattern in the path field `line`, to color. None unless
/// it has one. It's read as a regex if `regex` (the setting the next update
/// reads it with, see [`rereads`]) is on, else as a glob. The pattern
/// starts where `Koil::open` would read it from (see [`pattern_start`]).
pub fn path_syntax(koil: &Koil, line: &str, regex: bool) -> Vec<Span> {
    let path = line.trim();
    let Some(start) = pattern_start(koil, path, regex) else {
        return Vec::new();
    };
    let pattern = &path[start..];
    let at = utf16_len(indent(line)) + utf16_len(&path[..start]);
    let span = |s: usize, e: usize, kind| Span {
        start: at + utf16_len(&pattern[..s]),
        length: utf16_len(&pattern[s..e]),
        kind,
    };
    let parts = match regex {
        true => regex_parts(pattern),
        false => glob_parts(pattern),
    };
    let parts = parts.into_iter().map(|(s, e, kind)| span(s, e, kind));
    [span(0, pattern.len(), "pattern")]
        .into_iter()
        .chain(parts)
        .collect()
}

/// Where the pattern (a regex if `regex`, else a glob) starts in `path`
/// (the path field, as written), as `Koil::read_location` says: after the
/// longest part of the path that's a dir, at the first part with a special
/// character that isn't quoted. None if it isn't a pattern.
fn pattern_start(koil: &Koil, path: &str, regex: bool) -> Option<usize> {
    let start = koil.read_location(path, regex).pattern_start?;
    path.is_char_boundary(start).then_some(start)
}

/// The parts of the words to find in the path field (see [`Finds`]) to
/// color, as [`Span`]s: all of them as a `pattern`, not in the dirs' color
/// as a path, then a word left out (`-target`) as a `class`, and in the
/// others, a `*` as an `anchor`, and what's in quotes as a `quantifier`.
pub fn find_syntax(words: &str) -> Vec<Span> {
    let span = |(start, end, kind): (usize, usize, &'static str)| Span {
        start: utf16_len(&words[..start]),
        length: utf16_len(&words[start..end]),
        kind,
    };
    let all = (!words.is_empty()).then_some((0, words.len(), "pattern"));
    (all.into_iter().chain(find_parts(words)))
        .map(span)
        .collect()
}

/// The parts of `words` for [`find_syntax`], as byte ranges and their kinds.
fn find_parts(find: &str) -> Vec<(usize, usize, &'static str)> {
    let mut parts = Vec::new();
    // Where the word, its quote and what's left out start.
    let (mut in_word, mut quote, mut without) = (false, None, None);
    for (at, c) in find.char_indices() {
        if c.is_whitespace() && quote.is_none() {
            parts.extend(without.take().map(|start| (start, at, "class")));
            in_word = false;
            continue;
        }
        if !in_word && c == '-' {
            without = Some(at);
        }
        in_word = true;
        match (c, quote) {
            ('"', None) => quote = Some(at),
            ('"', Some(start)) => {
                quote = None;
                if without.is_none() {
                    parts.push((start, at + 1, "quantifier"));
                }
            }
            ('*', None) if without.is_none() => parts.push((at, at + 1, "anchor")),
            _ => {}
        }
    }
    // Not closed yet, or the last word.
    match (without, quote) {
        (Some(start), _) => parts.push((start, find.len(), "class")),
        (None, Some(start)) => parts.push((start, find.len(), "quantifier")),
        _ => {}
    }
    parts
}

/// The parts of `glob` to color, as byte ranges and their kinds (see
/// [`Span`]), as globset reads it: a `,` is a `group` only in `{...}`, and
/// a class ends at its first `]` (but one first in it). One that isn't
/// valid (yet) is colored too, as [`regex_parts`] colors a regex.
fn glob_parts(glob: &str) -> Vec<(usize, usize, &'static str)> {
    let chars: Vec<(usize, char)> = glob.char_indices().collect();
    let at = |i: usize| chars.get(i).map_or(glob.len(), |&(at, _)| at);
    let is = |i: usize, c: char| chars.get(i).is_some_and(|&(_, d)| d == c);
    let mut parts = Vec::new();
    let mut braces = 0;
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        i += 1;
        let kind = match chars[start].1 {
            '\\' => {
                i += 1;
                "escape"
            }
            '[' => {
                // `!` or `^` negates it, and a `]` first is in it
                if is(i, '!') || is(i, '^') {
                    i += 1;
                }
                if is(i, ']') {
                    i += 1;
                }
                while i < chars.len() && !is(i, ']') {
                    i += 1;
                }
                i += 1;
                "class"
            }
            '*' | '?' => "anchor",
            '{' => {
                braces += 1;
                "group"
            }
            '}' if braces > 0 => {
                braces -= 1;
                "group"
            }
            ',' if braces > 0 => "group",
            _ => continue,
        };
        parts.push((at(start), at(i), kind));
    }
    parts
}

/// The parts of `regex` to color, as byte ranges and their kinds (see
/// [`Span`]). Only its syntax is read, so one that isn't valid (yet) is
/// colored too.
fn regex_parts(regex: &str) -> Vec<(usize, usize, &'static str)> {
    let chars: Vec<(usize, char)> = regex.char_indices().collect();
    let at = |i: usize| chars.get(i).map_or(regex.len(), |&(at, _)| at);
    let is = |i: usize, c: char| chars.get(i).is_some_and(|&(_, d)| d == c);
    let mut parts = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        let kind = match chars[i].1 {
            '\\' => {
                i += 2;
                // A group again or a kind of character, with its name:
                // `\k<name>`, `\p{L}`, `\x{1F600}`.
                let close = match (chars.get(i - 1), chars.get(i)) {
                    (Some((_, 'k' | 'g')), Some((_, '<'))) => Some('>'),
                    (Some((_, 'k' | 'g' | 'p' | 'P' | 'x')), Some((_, '{'))) => Some('}'),
                    _ => None,
                };
                if let Some(close) = close
                    && let Some(length) = chars[i..].iter().position(|&(_, c)| c == close)
                {
                    i += length + 1;
                }
                "escape"
            }
            '[' => {
                i = class_end(&chars, i);
                "class"
            }
            '(' => {
                i += 1;
                if is(i, '?') {
                    // A look around or an atomic group, which starts what
                    // it looks for at once: `(?=`, `(?!`, `(?<=`, `(?<!`,
                    // `(?>`.
                    let behind = is(i + 1, '<') && (is(i + 2, '=') || is(i + 2, '!'));
                    if behind {
                        i += 3;
                    } else if is(i + 1, '=') || is(i + 1, '!') || is(i + 1, '>') {
                        i += 2;
                    } else {
                        // Flags or a name, like `(?:`, `(?i)` or `(?P<name>`.
                        while i < chars.len() && !matches!(chars[i].1, ':' | ')' | '>') {
                            i += 1;
                        }
                        i += 1;
                    }
                }
                "group"
            }
            ')' | '|' => {
                i += 1;
                "group"
            }
            // With a `?` after it it takes as little as it can, with a `+`
            // it gives nothing back.
            '*' | '+' | '?' => {
                i += if is(i + 1, '?') || is(i + 1, '+') {
                    2
                } else {
                    1
                };
                "quantifier"
            }
            '{' => match repetition_end(&chars, i) {
                Some(end) => {
                    i = if is(end, '?') || is(end, '+') {
                        end + 1
                    } else {
                        end
                    };
                    "quantifier"
                }
                None => {
                    i += 1;
                    continue;
                }
            },
            '.' | ',' | '^' | '$' => {
                i += 1;
                "anchor"
            }
            _ => {
                i += 1;
                continue;
            }
        };
        parts.push((at(start), at(i), kind));
    }
    parts
}

/// Where the class that starts at `chars[i]` (a `[`) ends: after its `]`.
/// Classes nest, like `[a[:digit:]]`, and a `]` first in one is in it.
fn class_end(chars: &[(usize, char)], mut i: usize) -> usize {
    let is = |i: usize, c: char| chars.get(i).is_some_and(|&(_, d)| d == c);
    let mut depth = 0;
    while i < chars.len() {
        match chars[i].1 {
            '\\' => i += 1,
            '[' => {
                depth += 1;
                if is(i + 1, '^') {
                    i += 1;
                }
                if is(i + 1, ']') {
                    i += 1;
                }
            }
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    i
}

/// Where the repetition that starts at `chars[i]` (a `{`) ends, like `{2}`
/// or `{1,3}`: after its `}`. None if it isn't one, so `{` is a character.
fn repetition_end(chars: &[(usize, char)], i: usize) -> Option<usize> {
    let close = (i + 1..chars.len()).find(|&j| chars[j].1 == '}')?;
    let inside: String = chars[i + 1..close].iter().map(|&(_, c)| c).collect();
    let (min, max) = inside.split_once(',').unwrap_or((&inside, ""));
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    (!min.is_empty() && digits(min) && digits(max)).then_some(close + 1)
}

/// `path` as the confirmations show it: relative to the open dir if it's in
/// it (as `Koil::relative` gives it), else as [`show_path`] does.
fn relative(koil: &Koil, path: &Path) -> String {
    shown_in(koil.current_dir(), path)
}

/// `path` as QML takes it, a string (as it is, with `\` on Windows), or
/// else why it can't be: it isn't Unicode (only on Linux, or a malformed
/// name on Windows), which a string can't hold, so Koil only shows it, with
/// `�` (see [`read`]), and can neither open it nor put it in a command.
pub fn unicode(path: &Path) -> Result<String, String> {
    match path.to_str() {
        Some(path) => Ok(path.to_string()),
        None => Err(format!(
            "Koil can't use `{}`, as its path isn't valid Unicode",
            show_path(path)
        )),
    }
}

/// What `koil` has open, as the path field shows it: `Koil::location` (the
/// dir, then a `/` and the pattern as written, if there is one), with `~`
/// for the home dir. The dir is as `shown_name` gives it, as the field
/// would lose some of its characters, and then ask for another dir; koil
/// reads it back.
pub fn show_location(koil: &Koil) -> String {
    let location = koil.location();
    let (location, dir) = (location.to_string_lossy(), with_slashes(koil.current_dir()));
    let pattern = location.strip_prefix(&*dir.to_string_lossy());
    with_tilde(&(shown_name(&dir) + pattern.unwrap_or_default()))
}

/// `path` (a dir or a file, not a pattern) as Koil shows it: with `/`
/// between its parts, also on Windows (`koil_core::with_slashes`: users
/// write only `/`, as koil reads a `\` in a pattern as an escape, and ends a
/// pattern's base dir only at a `/`), its names as the listing has them
/// (`koil_core::shown_name`), and `~` for the home dir.
pub fn show_path(path: &Path) -> String {
    with_tilde(&shown_name(path))
}

/// `path` (as Koil shows it, with `/`) with `~` for the home dir at its
/// start. Only that part is read, so a pattern after it stays as written.
pub fn with_tilde(path: &str) -> String {
    let Some(home) = home() else {
        return path.to_string();
    };
    match path.strip_prefix(&home) {
        Some("") => "~".to_string(),
        Some(rest) if rest.starts_with('/') && !home.ends_with('/') => format!("~{rest}"),
        _ => path.to_string(),
    }
}

/// `rest` (a pattern or a relative path) after the dir `dir`, with a `/`
/// between them, unless `dir` (a root, like `/` or `C:/`) ends with one.
pub fn join_shown(dir: String, rest: &str) -> String {
    match dir.ends_with('/') {
        true => dir + rest,
        false => format!("{dir}/{rest}"),
    }
}

/// The home dir, as Koil shows it (see [`show_path`]).
fn home() -> Option<String> {
    let home = std::env::home_dir()?;
    Some(with_slashes(&home).to_string_lossy().into_owned())
}

/// Why `Koil::open` failed, and what caused it, with `~` for the home dir
/// in a path it names (see [`show_path`]).
pub fn describe_open(error: &OpenError) -> String {
    with_causes(error.message(show_path), error)
}

/// An error, followed by what caused it.
pub fn describe(error: &dyn Error) -> String {
    with_causes(error.to_string(), error)
}

/// What `error` says, as `message`, followed by what caused it.
fn with_causes(message: String, error: &dyn Error) -> String {
    let causes = std::iter::successors(error.source(), |&e| e.source());
    causes.fold(message, |message, e| format!("{message}: {e}"))
}

mod steps;
#[cfg(test)]
mod tests;
