//! What the preview pane shows of a path (see Preview in docs/listing.md),
//! without Qt, on a thread of its own: a text file's first lines, a
//! folder's entries as its listing would show them, what a zip has, or else
//! that the file's picture shows it (the system's thumbnail, see
//! `useThumbnails` in native.h), and if it has none, or is a sound or an
//! app, its details; and of what isn't downloaded only those (see cloud.rs).

use std::collections::HashMap;
use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use koil_core::{Koil, Settings};
use serde::{Deserialize, Serialize};

use crate::archive::{Archive, is_zip, visible};
use crate::sizes::{DirSize, Measure, SizeOf, Sizes};
use crate::stored::Encoding;
use crate::{cloud, info, listing, names};

#[cfg(test)]
mod tests;

/// How much of a file is read for its text: more than a pane shows.
const TEXT_BYTES: u64 = 64 * 1024;
/// How many of a text's lines, and a folder's entries, are given at most:
/// more than a pane has room for, as it doesn't scroll.
const LINES: usize = 300;
/// How many characters of a line are given at most: a minified file's one
/// line would have Qt lay out all of it, and a pane shows a few hundred.
const COLUMNS: usize = 500;
/// The extensions of files that can be text but are shown better by their
/// picture: a drawing (SVG), a document (RTF), PostScript, and a PDF that
/// isn't compressed.
const PICTURES: &[&str] = &["svg", "rtf", "pdf", "eps", "ps", "ai"];
/// How many characters of a detail are given at most.
const DETAIL: usize = 200;
/// The extension of an app on macOS, where it's a folder.
const APP: &[&str] = &["app"];
/// An app's size while it's counted, as K says it.
const COUNTING: &str = "Counting...";
/// How long an app's details wait for its size, which most apps' takes no
/// longer than, before they're given without it, and how often it's
/// checked whether it's counted.
const SIZE_WAIT: Duration = Duration::from_millis(60);
const SIZE_CHECK: Duration = Duration::from_millis(10);

/// What the pane shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A text file's first lines (`text`).
    Text,
    /// A folder's entries (`text`, a line each, as the listing has them).
    Folder,
    /// What a zip has, as a folder's entries (`text`), and all its files
    /// (`summary`).
    Archive,
    /// The file's picture, which isn't text, or if it has none (or is
    /// `detailed`), its icon, its name and its `details`.
    Picture,
    /// Nothing: not a file nor a folder (a pipe, a device), or one that
    /// can't be read (`message` says why).
    #[default]
    None,
}

/// What the pane shows of a path, as QML takes it.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Preview {
    pub kind: Kind,
    /// A text's lines, or a folder's entries: up to `LINES` of them, each
    /// up to `COLUMNS` characters.
    pub text: String,
    /// Whether a text is shown by its picture, if it has one (`PICTURES`).
    pub picture: bool,
    /// The colors of a folder's icons, in a dark and in a light theme, by
    /// icon (see `listing::icon`).
    pub colors: HashMap<String, [String; 2]>,
    /// How many entries a folder has, also those past `LINES`, or the dir
    /// of a zip that's shown.
    pub count: usize,
    /// How many files a zip has, how big they are, and which of its dirs is
    /// shown, if not its top: `1,234 files, 56 MB unpacked, in src/`.
    pub summary: String,
    /// A file's name, for one shown by its picture or its details.
    pub name: String,
    /// Its icon in the listing (whose colors are in `colors`), for where
    /// the system has none.
    pub icon: String,
    /// What's known of it, as labels and values (see `details`).
    pub details: Vec<(&'static str, String)>,
    /// Whether those are shown whether or not it has a picture: a sound's,
    /// and an app's.
    pub detailed: bool,
    /// Whether its picture is shown then, in place of its icon: a sound's
    /// cover.
    pub cover: bool,
    /// Whether it isn't downloaded (see `cloud::not_downloaded`): then the
    /// system isn't asked for its icon either, which might read it.
    pub online: bool,
    /// Why there's nothing to show, if it's worth saying.
    pub message: String,
}

impl Preview {
    /// Adds a line for the entry `name` (with a `/` after a dir's), as the
    /// listing has it: its icon, two spaces and its name.
    fn push_entry(&mut self, name: &str) {
        let (icon, colors) = listing::icon(name);
        self.colors.entry(icon.to_string()).or_insert(colors);
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text.push_str(&format!("{icon}  {name}"));
    }
}

/// What the system knows of a file besides its size and times, empty (or
/// 0) where it doesn't (see `fileProperties` in native.h, which gives it
/// as JSON).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Properties {
    /// What kind of file it is, as Explorer or Finder calls it.
    pub kind: String,
    /// What a program says it is.
    pub description: String,
    /// A song's title, artist and album.
    pub title: String,
    pub artist: String,
    pub album: String,
    /// How long a sound is, in milliseconds.
    pub duration: f64,
    /// The bits a second of it takes.
    pub bitrate: f64,
    /// Who made a program, its version, and what it says of its copyright.
    pub company: String,
    pub version: String,
    pub copyright: String,
    /// Whether it's a sound (on macOS and Windows), whose details say more
    /// than its thumbnail, and whether that's its cover, as on macOS any
    /// sound has one (a note).
    pub sound: bool,
    pub cover: bool,
    /// Whether a folder is an app (on macOS), not only called one.
    pub app: bool,
}

/// What the pane shows of `path`: a folder as the listing would show it
/// with `settings` (hidden entries, what git ignores, the sort), as it is
/// on disk, without the changes written in Koil's listings; a file that
/// may have no picture also with what the system knows of it (`properties`),
/// and so an app, which is a folder on macOS, but nobody opens as one: its
/// size is for `with_size` to count. What isn't downloaded, as `online` says
/// by its metadata, isn't read. Once `stop` is set, nobody waits for it: it
/// reads no more, and what it gives is of no use.
pub fn read(
    path: &Path,
    settings: &Settings,
    properties: impl FnOnce(&Path) -> Properties,
    online: impl Fn(&Metadata) -> bool,
    stop: &Arc<AtomicBool>,
) -> Preview {
    let stopped = || stop.load(Ordering::Relaxed);
    if stopped() {
        return Preview::default();
    }
    // Followed: a link to a folder is a folder, as the listing shows it.
    let meta = match std::fs::metadata(names::exact(path)) {
        Ok(meta) => meta,
        Err(err) => return unreadable(&err),
    };
    if online(&meta) {
        return not_downloaded(path, &meta);
    }
    // Each may have taken long to read, or will.
    if stopped() {
        return Preview::default();
    }
    if meta.is_dir() {
        if has_extension(path, APP) {
            let known = properties(path);
            if known.app {
                return picture(path, &meta, &known);
            }
        }
        return folder(path, settings, online, stop);
    }
    // A pipe would keep its reader waiting, and a device has no end.
    if !meta.is_file() {
        return Preview::default();
    }
    let (bytes, whole) = match start_of(path) {
        Ok(start) => start,
        Err(err) => return unreadable(&err),
    };
    if stopped() {
        return Preview::default();
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let zip = is_zip(&name, &bytes);
    if let Some(text) = decode(bytes, whole) {
        return Preview {
            kind: Kind::Text,
            text: lines(&text),
            picture: has_extension(path, PICTURES),
            ..Preview::default()
        };
    }
    // One that's broken, or not a zip after all, is shown as any file.
    if zip && let Some(preview) = archive(path, settings) {
        return preview;
    }
    picture(path, &meta, &properties(path))
}

/// The file (or app) at `path`, with `meta`, shown by its picture or its
/// details, with what the system knows of it (`properties`).
fn picture(path: &Path, meta: &Metadata, properties: &Properties) -> Preview {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (icon, colors) = listing::icon(&listing::slashed(&name, meta.is_dir()));
    Preview {
        kind: Kind::Picture,
        details: details(path, meta, properties, SystemTime::now()),
        detailed: properties.sound || properties.app,
        cover: properties.cover,
        name: printable(&name),
        icon: icon.to_string(),
        colors: HashMap::from([(icon.to_string(), colors)]),
        ..Preview::default()
    }
}

/// The file or folder at `path`, with `meta`, which isn't downloaded: what
/// the disk has of it, its type by its name, its size and when it was
/// modified, and that it isn't. Neither read nor asked of the system, whose
/// thumbnail, icon or tags of it might be made by reading it. Nor a folder's
/// size, which its entries would be downloaded for.
fn not_downloaded(path: &Path, meta: &Metadata) -> Preview {
    let kind = if meta.is_dir() { "Folder" } else { "" };
    let known = Properties {
        kind: kind.into(),
        ..Properties::default()
    };
    let mut preview = picture(path, meta, &known);
    if meta.is_dir() {
        preview.details.retain(|&(label, _)| label != "Size");
    }
    let says = ("Status", "Not downloaded".to_string());
    preview.details.push(says);
    Preview {
        detailed: true,
        online: true,
        ..preview
    }
}

/// Gives `give` the `preview` read of `path`: an app's with its size, as K
/// counts it, which `sizes` may know. If counting it takes longer than
/// `SIZE_WAIT`, it's given without it first, then again, unless `dropped`
/// says nobody waits for it any more. Waits for it, so call it on a thread
/// of its own.
pub fn with_size(
    mut preview: Preview,
    path: &Path,
    sizes: &Sizes,
    dropped: impl Fn() -> bool,
    mut give: impl FnMut(&Preview),
) {
    let counts = |&(label, ref value): &(&str, String)| label == "Size" && value == COUNTING;
    let Some(row) = preview.details.iter().position(counts) else {
        return give(&preview);
    };
    // The app's itself, which a link to it is shown as (Safari is one).
    let dir = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let size_of = |sizes: &Sizes| sizes.known(Measure::Size).size_of(&dir);
    let mut size = size_of(sizes);
    if !matches!(size, Some(DirSize::Counted(_))) {
        // Apart from the listing's, which stop when others are asked for,
        // and not kept, as nothing watches it for changes.
        let counter = Sizes::default();
        let (started, mut given) = (Instant::now(), false);
        counter.want([dir.clone()], Measure::Size);
        size = loop {
            match size_of(&counter) {
                Some(DirSize::Counting(_)) if dropped() => {
                    counter.want([], Measure::Size);
                    return;
                }
                Some(DirSize::Counting(_)) => {}
                size => break size,
            }
            if !given && started.elapsed() >= SIZE_WAIT {
                give(&preview);
                given = true;
            }
            thread::sleep(SIZE_CHECK);
        };
    }
    match size {
        Some(DirSize::Counted(bytes)) => preview.details[row].1 = listing::show_size(bytes),
        _ => drop(preview.details.remove(row)),
    }
    give(&preview);
}

/// Nothing, as `err` says why.
fn unreadable(err: &io::Error) -> Preview {
    Preview {
        message: match cloud::refused(err) {
            true => "It isn't downloaded".into(),
            false => format!("Can't read it: {err}"),
        },
        ..Preview::default()
    }
}

/// Whether `path`'s extension is one of `extensions`.
fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    extension.is_some_and(|e| extensions.contains(&e.as_str()))
}

/// The first `TEXT_BYTES` of the file at `path`, and whether that's all.
fn start_of(path: &Path) -> io::Result<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    File::open(names::exact(path))?
        .take(TEXT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    // Read past what's kept, so it's known whether there was more.
    let whole = bytes.len() as u64 <= TEXT_BYTES;
    bytes.truncate(TEXT_BYTES as usize);
    Ok((bytes, whole))
}

/// The text in `bytes`, or None if it isn't text: not UTF-8 (or UTF-16
/// after a BOM, as Koil opens a file, see document.rs), or with a NUL in
/// it, which no text has. Unless they're
/// the `whole` file, a character they end halfway through is left out.
fn decode(mut bytes: Vec<u8>, whole: bool) -> Option<String> {
    match Encoding::take(&mut bytes).unit() {
        None => {
            if bytes.contains(&0) {
                return None;
            }
            match String::from_utf8(bytes) {
                Ok(text) => Some(text),
                // Cut short in a character, not wrong in one.
                Err(err) if !whole && err.utf8_error().error_len().is_none() => {
                    let valid = err.utf8_error().valid_up_to();
                    let mut bytes = err.into_bytes();
                    bytes.truncate(valid);
                    String::from_utf8(bytes).ok()
                }
                Err(_) => None,
            }
        }
        Some(unit) => {
            // An odd byte at the end is half a unit.
            let (units, _) = bytes.as_chunks::<2>();
            let mut units: Vec<u16> = units.iter().map(|&pair| unit(pair)).collect();
            // Cut short after the first half of a pair, not wrong in one.
            if !whole && units.last().is_some_and(|u| (0xd800..0xdc00).contains(u)) {
                units.pop();
            }
            let text: String = char::decode_utf16(units).collect::<Result<_, _>>().ok()?;
            (!text.contains('\0')).then_some(text)
        }
    }
}

/// The first `LINES` lines of `text`, each with its first `COLUMNS`
/// characters, and `\n` between them (a `\r\n`'s `\r` left out).
fn lines(text: &str) -> String {
    let lines = text
        .lines()
        .take(LINES)
        .map(|line| match line.char_indices().nth(COLUMNS) {
            Some((end, _)) => &line[..end],
            None => line,
        });
    lines.collect::<Vec<_>>().join("\n")
}

/// The folder at `path`, as its listing would be with `settings`, its
/// first `LINES` entries a line each, as the listing has them (its icon,
/// two spaces and its name, with a `/` after a dir's), until `stop` is set,
/// as a big one takes seconds to read. Also with what git ignores, if what
/// says so isn't downloaded, by `online` (see `ignores_online`).
fn folder(
    path: &Path,
    settings: &Settings,
    online: impl Fn(&Metadata) -> bool,
    stop: &Arc<AtomicBool>,
) -> Preview {
    let mut koil = Koil::default();
    let mut settings = settings.clone();
    settings.respect_gitignore = settings.respect_gitignore && !ignores_online(path, online);
    if let Err(err) = koil.open_until(path, settings, Arc::clone(stop)) {
        return Preview {
            message: listing::describe_open(&err),
            ..Preview::default()
        };
    }
    let entries = koil.listing();
    let mut preview = Preview {
        kind: Kind::Folder,
        count: entries.len(),
        ..Preview::default()
    };
    for entry in entries.iter().take(LINES) {
        let name = koil_core::shown_name(&entry.name);
        preview.push_entry(&listing::slashed(name, entry.is_dir));
    }
    preview
}

/// Whether a file that says what git ignores in the folder at `path`, there
/// or in a folder it's in, isn't downloaded, as `online` says by its
/// metadata: koil-core reads them, on threads that `cloud::never_download`
/// isn't for, and Windows would get them anyway.
fn ignores_online(path: &Path, online: impl Fn(&Metadata) -> bool) -> bool {
    // A folder before what's in it, which is asked only if it's here.
    const FILES: [&str; 4] = [".gitignore", ".git", ".git/info", ".git/info/exclude"];
    let real = dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let is_online = |file: &Path| match std::fs::metadata(names::exact(file)) {
        Ok(meta) => online(&meta),
        Err(err) => cloud::refused(&err),
    };
    (real.ancestors()).any(|dir| FILES.iter().any(|file| is_online(&dir.join(file))))
}

/// What the zip at `path` has, as a folder's listing would have it (see
/// archive.rs): the entries at its top, or if that's only a dir, as many
/// zips have, those in it (the summary says which: before each name, a long
/// one left no room for the name), all of them, also hidden ones. None if
/// it can't be read.
fn archive(path: &Path, settings: &Settings) -> Option<Preview> {
    let zip = Archive::open(path).ok()?;
    let (files, bytes) = zip.totals();
    let dir = zip.common_dir();
    let names = zip.list(dir, settings.sort.dirs_first);
    let mut summary = format!(
        "{} {}, {} unpacked",
        info::grouped(files),
        if files == 1 { "file" } else { "files" },
        listing::show_size(bytes)
    );
    if !dir.is_empty() {
        summary.push_str(&format!(", in {}", visible(dir)));
    }
    let mut preview = Preview {
        kind: Kind::Archive,
        count: names.len(),
        summary,
        ..Preview::default()
    };
    for name in names.iter().take(LINES) {
        preview.push_entry(&visible(name));
    }
    Some(preview)
}

/// What's known of the file at `path` (with `meta`), for the pane to show
/// under its icon: what it is, what the system knows of it, and its size
/// (`COUNTING` for an app's, see `with_size`) and when it was modified, by
/// `now`, leaving out what isn't known.
fn details(
    path: &Path,
    meta: &Metadata,
    properties: &Properties,
    now: SystemTime,
) -> Vec<(&'static str, String)> {
    let Properties {
        kind,
        description,
        title,
        artist,
        album,
        duration,
        bitrate,
        company,
        version,
        copyright,
        ..
    } = properties;
    let kind = match (kind.trim(), path.extension()) {
        ("", Some(extension)) => format!("{} file", extension.to_string_lossy().to_uppercase()),
        ("", None) => "File".into(),
        (kind, _) => kind.into(),
    };
    let size = match meta.is_dir() {
        true => COUNTING.into(),
        false => listing::show_size(meta.len()),
    };
    let modified = meta.modified().ok();
    let rows = [
        ("Type", kind),
        ("Description", description.clone()),
        ("Title", title.clone()),
        ("Artist", artist.clone()),
        ("Album", album.clone()),
        ("Length", length(*duration)),
        (
            "Bit rate",
            kbps(bits_a_second(*bitrate, *duration, meta.len())),
        ),
        ("Company", company.clone()),
        ("Version", version.clone()),
        ("Copyright", copyright.clone()),
        ("Size", size),
        (
            "Modified",
            modified.map_or(String::new(), |time| info::modified(time, now)),
        ),
    ];
    (rows.into_iter())
        .map(|(label, value)| (label, printable(value.trim())))
        .filter(|(_, value)| !value.is_empty())
        .collect()
}

/// How long `ms` milliseconds are, as players show it: `4:45`, `1:02:03`,
/// or under a second `0.4 s`. Empty for none.
fn length(ms: f64) -> String {
    let seconds = (ms / 1000.0).round() as u64;
    match ms {
        ..1.0 => String::new(),
        ..1000.0 => format!("{:.1} s", ms / 1000.0),
        _ if seconds < 3600 => format!("{}:{:02}", seconds / 60, seconds % 60),
        _ => {
            let minutes = seconds / 60;
            format!("{}:{:02}:{:02}", minutes / 60, minutes % 60, seconds % 60)
        }
    }
}

/// The bits a second a sound of `size` bytes, `ms` milliseconds long, takes:
/// what the system `said`, unless it said nothing, or more than the file
/// has, as Windows says what an Ogg unpacks to (706 kbps, of 14).
fn bits_a_second(said: f64, ms: f64, size: u64) -> f64 {
    if ms < 1.0 {
        return said;
    }
    let has = size as f64 * 8000.0 / ms;
    // Some more, as a length can be a guess.
    match said < 1.0 || said > has * 1.1 {
        true => has,
        false => said,
    }
}

/// `bits` a second, as `320 kbps`. Empty for none.
fn kbps(bits: f64) -> String {
    match (bits / 1000.0).round() {
        ..1.0 => String::new(),
        kilobits => format!("{kilobits} kbps"),
    }
}

/// `text` of a file's (its name, what a program says it is), on one line
/// (see `visible`): its first `DETAIL` characters.
fn printable(text: &str) -> String {
    match text.char_indices().nth(DETAIL) {
        Some((end, _)) => visible(&text[..end]) + "…",
        None => visible(text),
    }
}
