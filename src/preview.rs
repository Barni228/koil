//! What the preview pane shows of a path (see Preview in docs/listing.md),
//! without Qt, on a thread of its own: a text file's first lines, a
//! folder's entries as its listing would show them, what a zip has, or else
//! that the file's picture shows it (the system's thumbnail, see
//! `useThumbnails` in native.h), and if it has none, its details.

use std::collections::{BTreeSet, HashMap};
use std::fs::{File, Metadata};
use std::io::{self, BufReader, Read};
use std::path::Path;
use std::time::SystemTime;

use koil_core::{Koil, Settings};
use serde::{Deserialize, Serialize};

use crate::document::Encoding;
use crate::{info, listing};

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
/// The extensions of files that are zips but that nobody opens as one:
/// documents and drawings, shown by their picture, or else their details.
/// Any other zip (a `.jar`, a `.mcpack`) is shown by what's in it.
const ZIPPED: &[&str] = &[
    "docx", "docm", "dotx", "dotm", "xlsx", "xlsm", "xlsb", "xltx", "xltm", "pptx", "pptm", "potx",
    "potm", "ppsx", "ppsm", "vsdx", "xps", "oxps", "odt", "ods", "odp", "odg", "ott", "ots", "otp",
    "epub", "pages", "numbers", "key", "sketch", "fig", "kra", "ora", "usdz", "3mf",
];
/// How many characters of a detail are given at most.
const DETAIL: usize = 200;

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
    /// The file's picture, which isn't text, or if it has none, its icon,
    /// its name and its `details`.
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
    /// Who made a program, and its version.
    pub company: String,
    pub version: String,
}

/// What the pane shows of `path`: a folder as the listing would show it
/// with `settings` (hidden entries, what git ignores, the sort), as it is
/// on disk, without the changes written in Koil's listings; a file that
/// may have no picture also with what the system knows of it (`properties`).
pub fn read(
    path: &Path,
    settings: &Settings,
    properties: impl FnOnce(&Path) -> Properties,
) -> Preview {
    // Followed: a link to a folder is a folder, as the listing shows it.
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(err) => return unreadable(&err),
    };
    if meta.is_dir() {
        return folder(path, settings);
    }
    // A pipe would keep its reader waiting, and a device has no end.
    if !meta.is_file() {
        return Preview::default();
    }
    let (bytes, whole) = match start_of(path) {
        Ok(start) => start,
        Err(err) => return unreadable(&err),
    };
    let zip = is_zip(&bytes) && !has_extension(path, ZIPPED);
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
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (icon, colors) = listing::icon(&name);
    Preview {
        kind: Kind::Picture,
        details: details(path, &meta, &properties(path), SystemTime::now()),
        name: printable(&name),
        icon: icon.to_string(),
        colors: HashMap::from([(icon.to_string(), colors)]),
        ..Preview::default()
    }
}

/// Nothing, as `err` says why.
fn unreadable(err: &io::Error) -> Preview {
    Preview {
        message: format!("Can't read it: {err}"),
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
    File::open(path)?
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
/// two spaces and its name, with a `/` after a dir's).
fn folder(path: &Path, settings: &Settings) -> Preview {
    let mut koil = Koil::default();
    if let Err(err) = koil.open_with(path, settings.clone()) {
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
        preview.push_entry(&listing::slashed(
            entry.name.to_string_lossy(),
            entry.is_dir,
        ));
    }
    preview
}

/// Whether a file that starts with `bytes` is a zip: with a file in it, or
/// an empty one.
fn is_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
}

/// What the zip at `path` has, as a folder's listing would have it, from
/// its index alone, so without unpacking anything: the entries at its top,
/// or if that's only a dir, as many zips have, those in it (the summary says
/// which: before each name, a long one left no room for the name), all of
/// them, also hidden ones. None if it can't be read.
fn archive(path: &Path, settings: &Settings) -> Option<Preview> {
    let zip = zip::ZipArchive::new(BufReader::new(File::open(path).ok()?)).ok()?;
    let index = zip.metadata();
    let (mut files, mut bytes) = (0u64, 0u64);
    let mut names = Vec::new();
    for entry in (0..index.len()).filter_map(|i| index.entry(i).ok()) {
        let Ok(name) = entry.name() else { continue };
        // Some zips made on Windows have `\`.
        let name = name.replace('\\', "/");
        let name = name.trim_start_matches("./").trim_start_matches('/');
        // Where macOS keeps what a zip can't have of its files.
        if name.is_empty() || name.starts_with("__MACOSX/") {
            continue;
        }
        if !name.ends_with('/') {
            files += 1;
            bytes = bytes.saturating_add(entry.size());
        }
        names.push(name.to_string());
    }
    let mut dir = common_dir(&names);
    // Only an empty dir in a dir: that one, not what isn't in it.
    if names.iter().all(|name| name == dir) {
        let parent = dir.trim_end_matches('/').rfind('/');
        dir = &dir[..parent.map_or(0, |at| at + 1)];
    }
    // A dir is often there only in the paths of its files. A file sorts
    // after the dirs, as `true` does after `false`.
    let entries: BTreeSet<(bool, &str)> = (names.iter())
        .filter_map(|name| name.strip_prefix(dir))
        .filter(|rest| !rest.is_empty())
        .map(|rest| match rest.find('/') {
            Some(at) => (false, &rest[..=at]),
            None => (settings.sort.dirs_first, rest),
        })
        .collect();
    let mut summary = format!(
        "{} {}, {} unpacked",
        info::grouped(files),
        if files == 1 { "file" } else { "files" },
        listing::show_size(bytes)
    );
    if !dir.is_empty() {
        summary.push_str(&format!(", in {}", printable(dir)));
    }
    let mut preview = Preview {
        kind: Kind::Archive,
        count: entries.len(),
        summary,
        ..Preview::default()
    };
    for (_, name) in entries.iter().take(LINES) {
        preview.push_entry(&printable(name));
    }
    Some(preview)
}

/// The deepest dir all of `names` (paths, a dir's with a `/` after it) are
/// in, with its `/`, or empty if that's none.
fn common_dir(names: &[String]) -> &str {
    let (Some(first), Some(last)) = (names.iter().min(), names.iter().max()) else {
        return "";
    };
    // What the first and the last in order start with, all between do.
    let pairs = first.bytes().zip(last.bytes());
    let common = pairs.take_while(|(a, b)| a == b).count();
    let end = first.as_bytes()[..common].iter().rposition(|&b| b == b'/');
    &first[..end.map_or(0, |at| at + 1)]
}

/// What's known of the file at `path` (with `meta`), for the pane to show
/// under its icon: what it is, what the system knows of it, and its size
/// and when it was modified, by `now`, leaving out what isn't known.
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
    } = properties;
    let kind = match (kind.trim(), path.extension()) {
        ("", Some(extension)) => format!("{} file", extension.to_string_lossy().to_uppercase()),
        ("", None) => "File".into(),
        (kind, _) => kind.into(),
    };
    let modified = meta.modified().ok();
    let rows = [
        ("Type", kind),
        ("Description", description.clone()),
        ("Title", title.clone()),
        ("Artist", artist.clone()),
        ("Album", album.clone()),
        ("Length", length(*duration)),
        ("Bit rate", kbps(*bitrate)),
        ("Company", company.clone()),
        ("Version", version.clone()),
        ("Size", listing::show_size(meta.len())),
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

/// `bits` a second, as `320 kbps`. Empty for none.
fn kbps(bits: f64) -> String {
    match (bits / 1000.0).round() {
        ..1.0 => String::new(),
        kilobits => format!("{kilobits} kbps"),
    }
}

/// `text` of a file's (a name in a zip, what a program says it is), on a
/// line of its own: its first `DETAIL` characters, what can't be seen (a
/// line break, a mark that turns text around) as `\u{fffd}`.
fn printable(text: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let shown = |c| if hidden(c) { '\u{fffd}' } else { c };
    let mut line: String = text.chars().take(DETAIL).map(shown).collect();
    if text.chars().nth(DETAIL).is_some() {
        line.push('…');
    }
    line
}
