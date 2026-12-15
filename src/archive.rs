//! What a zip has, read without unpacking it (see Zips in docs/files.md):
//! its folders and files, from its index alone, for the preview pane and for
//! Koil to show them as a folder that can't be changed, and one of its files,
//! read into memory. Without Qt.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use serde::Serialize;
use zip::ZipArchive;

use crate::document::{self, Encoding};
use crate::listing::{self, Hidden};

#[cfg(test)]
mod tests;

/// The extensions of files that are zips but that nobody opens as one:
/// documents and drawings. Any other zip (a `.jar`, a `.mcpack`) is shown by
/// what's in it.
const DOCUMENTS: &[&str] = &[
    "docx", "docm", "dotx", "dotm", "xlsx", "xlsm", "xlsb", "xltx", "xltm", "pptx", "pptm", "potx",
    "potm", "ppsx", "ppsm", "vsdx", "xps", "oxps", "odt", "ods", "odp", "odg", "ott", "ots", "otp",
    "epub", "pages", "numbers", "key", "sketch", "fig", "kra", "ora", "usdz", "3mf",
];

/// The biggest file read from a zip, unpacked: it's read into memory, and a
/// small zip can have one of any size. Less in the tests, which make one.
const BIGGEST: u64 = if cfg!(test) { 100_000 } else { 100_000_000 };

/// How many zips in each other are looked into.
const DEEPEST: usize = 8;

/// Whether the file called `name` that starts with `bytes` is a zip (with a
/// file in it, or an empty one), and not a document that's one inside.
pub fn is_zip(name: &str, bytes: &[u8]) -> bool {
    let extension = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    (bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06"))
        && !extension.is_some_and(|e| DOCUMENTS.contains(&e.as_str()))
}

/// Whether the file at `path` is a zip (see [`is_zip`]), by how it starts.
pub fn is_zip_file(path: &Path) -> bool {
    let mut start = Vec::new();
    let read = File::open(path).and_then(|file| file.take(4).read_to_end(&mut start));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    read.is_ok() && is_zip(&name, &start)
}

/// `text` from a file (a name in a zip), on one line: what can't be seen (a
/// line break, a mark that turns text around) as `\u{fffd}`.
pub fn visible(text: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let shown = |c| if hidden(c) { '\u{fffd}' } else { c };
    text.chars().map(shown).collect()
}

/// What a zip is read from: a file, or one in another zip, in memory.
trait Source: Read + Seek {}
impl<T: Read + Seek> Source for T {}

/// A zip, and what its index says it has.
pub struct Archive {
    zip: ZipArchive<Box<dyn Source>>,
    entries: Vec<Entry>,
}

/// A file or a folder in a zip.
struct Entry {
    /// Its path in the zip, with a `/` after a folder's.
    name: String,
    /// Which one it is in the zip.
    index: usize,
    /// Its size, unpacked.
    size: u64,
}

impl Archive {
    /// The zip at `path`, or why it can't be read.
    pub fn open(path: &Path) -> Result<Archive, String> {
        let file = File::open(path).map_err(|why| why.to_string())?;
        Archive::of(Box::new(BufReader::new(file)))
    }

    fn of(source: Box<dyn Source>) -> Result<Archive, String> {
        let zip = ZipArchive::new(source).map_err(|why| listing::describe(&why))?;
        let index = zip.metadata();
        let entries = (0..index.len()).filter_map(|i| {
            let entry = index.entry(i).ok()?;
            // Some zips made on Windows have `\`.
            let name = entry.name().ok()?.replace('\\', "/");
            let name = name.trim_start_matches("./").trim_start_matches('/');
            // Where macOS keeps what a zip can't have of its files.
            let kept = !name.is_empty() && !name.starts_with("__MACOSX/");
            kept.then(|| Entry {
                name: name.into(),
                index: i,
                size: entry.size(),
            })
        });
        let entries = entries.collect();
        Ok(Archive { zip, entries })
    }

    /// How many files it has, and how big they all are, unpacked.
    pub fn totals(&self) -> (u64, u64) {
        let files = self.entries.iter().filter(|e| !e.name.ends_with('/'));
        files.fold((0, 0), |(files, bytes), file| {
            (files + 1, bytes.saturating_add(file.size))
        })
    }

    /// The deepest folder everything in it is in, with its `/`, or empty if
    /// that's its top: where a zip with one folder has what it's for.
    pub fn common_dir(&self) -> &str {
        let names = || self.entries.iter().map(|e| e.name.as_str());
        let (Some(first), Some(last)) = (names().min(), names().max()) else {
            return "";
        };
        // What the first and the last in order start with, all between do.
        let pairs = first.bytes().zip(last.bytes());
        let common = pairs.take_while(|(a, b)| a == b).count();
        let end = first.as_bytes()[..common].iter().rposition(|&b| b == b'/');
        let dir = &first[..end.map_or(0, |at| at + 1)];
        // Only an empty folder in a folder: that one, not what isn't in it.
        if names().all(|name| name == dir) {
            return &dir[..parent_length(dir)];
        }
        dir
    }

    /// The names in its folder `dir` (with a `/` after it, or empty for its
    /// top), each with a `/` after a folder's, by name, with `dirs_first`
    /// the folders first. A folder is often there only in the paths of its
    /// files.
    pub fn list(&self, dir: &str, dirs_first: bool) -> Vec<&str> {
        // A file sorts after the folders, as `true` does after `false`.
        let names: BTreeSet<(bool, &str)> = (self.entries.iter())
            .filter_map(|entry| entry.name.strip_prefix(dir))
            .filter(|rest| !rest.is_empty())
            .map(|rest| match rest.find('/') {
                Some(at) => (false, &rest[..=at]),
                None => (dirs_first, rest),
            })
            .collect();
        names.into_iter().map(|(_, name)| name).collect()
    }

    fn has_dir(&self, dir: &str) -> bool {
        dir.is_empty() || self.entries.iter().any(|e| e.name.starts_with(dir))
    }

    fn has_file(&self, name: &str) -> bool {
        self.entries.iter().any(|e| e.name == name)
    }

    /// The file `name` in it, unpacked, or why it can't be read: too big
    /// (see `BIGGEST`), or packed in a way Koil can't, as with a password.
    fn read(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let entry = (self.entries.iter().find(|e| e.name == name))
            .ok_or("it isn't in the zip any more".to_string())?;
        let too_big = |size| {
            let (size, most) = (listing::show_size(size), listing::show_size(BIGGEST));
            format!("it's {size}, and Koil reads up to {most} from a zip")
        };
        if entry.size > BIGGEST {
            return Err(too_big(entry.size));
        }
        let file = self.zip.by_index(entry.index);
        let mut bytes = Vec::new();
        // The index may say less than there is.
        (file
            .map_err(|why| listing::describe(&why))?
            .take(BIGGEST + 1))
        .read_to_end(&mut bytes)
        .map_err(|why| why.to_string())?;
        match bytes.len() as u64 > BIGGEST {
            true => Err(too_big(bytes.len() as u64)),
            false => Ok(bytes),
        }
    }
}

/// How much of `path` (a path in a zip) the folder it's in is.
fn parent_length(path: &str) -> usize {
    let path = path.strip_suffix('/').unwrap_or(path);
    path.rfind('/').map_or(0, |at| at + 1)
}

/// What Koil shows of a place in a zip: a folder's entries, as the listing
/// has them, or a file's text.
#[derive(Debug, Default, Serialize)]
pub struct View {
    /// Where it is in the zip: a folder's path, with a `/` after it (empty
    /// for its top), or a file's. A zip in it is a folder here.
    pub at: String,
    /// The same as Koil shows it, after the zip's path: `~/a.zip/src/`.
    pub shown: String,
    /// Whether it's a folder.
    pub dir: bool,
    pub text: String,
    /// What a folder's icons hide: where each entry is, after `IN_ZIP`, so
    /// one pasted in a listing says why it can't be there.
    pub hidden: Vec<Hidden>,
    /// The name on each of a folder's lines, with a `/` after a folder's.
    pub names: Vec<String>,
    /// The color of each icon, in a dark and in a light theme.
    pub colors: HashMap<String, [String; 2]>,
}

/// Why `name` in the zip at `path` (or the zip itself, if it's empty) can't
/// be opened or unpacked (`doing`), as the status line says it.
fn cannot(doing: &str, path: &Path, name: &str, why: String) -> String {
    let name = match name.trim_end_matches('/').rsplit('/').next() {
        Some("") | None => path.file_name().unwrap_or_default().to_string_lossy(),
        Some(name) => name.into(),
    };
    format!("Can't {doing} `{}`: {why}", visible(&name))
}

/// The zip that `at` (see [`View::at`]) in the zip at `path` is in, which is
/// that one, or one in it that `at` goes into, and what's left of `at` in
/// it; or why it can't be read.
fn resolve<'a>(path: &Path, at: &'a str) -> Result<(Archive, &'a str), String> {
    let cannot = |name: &str, why: String| cannot("open", path, name, why);
    let mut archive = Archive::open(path).map_err(|why| cannot("", why))?;
    let mut rest = at;
    for _ in 0..DEEPEST {
        let ends = rest.match_indices('/').map(|(end, _)| end);
        // Past a file in it: that's a zip in the zip.
        let inner = ends
            .map(|end| &rest[..end])
            .find(|file| archive.has_file(file) && !archive.has_dir(&format!("{file}/")));
        let Some(inner) = inner else { break };
        let bytes = archive.read(inner).map_err(|why| cannot(inner, why))?;
        archive = Archive::of(Box::new(Cursor::new(bytes))).map_err(|why| cannot(inner, why))?;
        rest = &rest[inner.len() + 1..];
    }
    Ok((archive, rest))
}

/// Unpacks what's at each of `places` (see [`View::at`]) in the zip at
/// `path`, a folder with all it has, into the dir `into`, for a command to
/// run on, and gives where each is there; or why it can't: more than
/// `BIGGEST` together, or a name that's no file's here.
pub fn unpack(path: &Path, places: &[String], into: &Path) -> Result<Vec<PathBuf>, String> {
    let mut room = BIGGEST;
    let mut unpacked = Vec::new();
    for place in places {
        let cannot = |name: &str, why: String| cannot("unpack", path, name, why);
        let (mut archive, rest) = resolve(path, place)?;
        // Where the zip it's in is in `into`, as if it was a folder.
        let zip = &place[..place.len() - rest.len()];
        let wanted = |entry: &&Entry| match rest.is_empty() || rest.ends_with('/') {
            true => entry.name.starts_with(rest),
            false => entry.name == rest,
        };
        let entries = archive.entries.iter().filter(wanted);
        let entries: Vec<(String, u64)> = entries.map(|e| (e.name.clone(), e.size)).collect();
        if entries.is_empty() {
            return Err(cannot(rest, "it isn't in the zip any more".into()));
        }
        let place_path = |name: &str| {
            let path = path_of(&format!("{zip}{name}"))
                .ok_or_else(|| cannot(name, "no file here can have its name".into()))?;
            Ok::<_, String>(into.join(path))
        };
        for (name, size) in &entries {
            let file = place_path(name)?;
            let dir = match name.ends_with('/') {
                true => Some(file.as_path()),
                false => file.parent(),
            };
            let make = |dir| fs::create_dir_all(dir).map_err(|why| cannot(name, why.to_string()));
            dir.map_or(Ok(()), make)?;
            if name.ends_with('/') {
                continue;
            }
            room = room.checked_sub(*size).ok_or_else(|| {
                let most = listing::show_size(BIGGEST);
                cannot(rest, format!("Koil unpacks up to {most} for a command"))
            })?;
            let bytes = archive.read(name).map_err(|why| cannot(name, why))?;
            fs::write(&file, bytes).map_err(|why| cannot(name, why.to_string()))?;
        }
        unpacked.push(place_path(rest)?);
    }
    Ok(unpacked)
}

/// `name` (a path in a zip) as a path in a dir on disk, or None if it isn't
/// one there: one that goes out of the dir (`../a`, `C:a`), which a zip can
/// have, or has a name no file on this system can.
fn path_of(name: &str) -> Option<PathBuf> {
    let can_be = |part: &str| {
        let reserved = |c: char| c.is_control() || "<>:\"|?*\\".contains(c);
        let device = |part: &str| {
            let stem = part.split('.').next().unwrap_or_default().trim_end();
            let stem = stem.to_ascii_uppercase();
            let numbered = stem.strip_prefix("COM").or(stem.strip_prefix("LPT"));
            ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
                || numbered.is_some_and(|n| matches!(n.as_bytes(), [b'0'..=b'9']))
        };
        let windows = !part.contains(reserved) && !part.ends_with(['.', ' ']) && !device(part);
        !matches!(part, "" | "." | "..") && !part.contains('\0') && (windows || !cfg!(windows))
    };
    let parts = name.strip_suffix('/').unwrap_or(name).split('/');
    parts.map(|part| can_be(part).then_some(part)).collect()
}

/// What Koil shows at `at` (see [`View::at`]) in the zip at `path`, a
/// folder's entries as its listing would have them (with `dirs_first`), all
/// of them, also hidden ones, and how a file's text is stored; or why it
/// can't.
pub fn view(path: &Path, at: &str, dirs_first: bool) -> Result<(View, Encoding), String> {
    let cannot = |name: &str, why: String| cannot("open", path, name, why);
    let shown = format!("{}/{at}", listing::show_path(path));
    let (mut archive, rest) = resolve(path, at)?;
    if rest.is_empty() || rest.ends_with('/') {
        if !archive.has_dir(rest) {
            return Err(cannot(rest, "it isn't in the zip any more".into()));
        }
        let dir = folder(shown, at, &archive.list(rest, dirs_first));
        return Ok((dir, Encoding::default()));
    }
    let bytes = archive.read(rest).map_err(|why| cannot(rest, why))?;
    if is_zip(rest, &bytes) {
        return view(path, &format!("{at}/"), dirs_first);
    }
    let (text, encoding) =
        document::decode(bytes).ok_or_else(|| cannot(rest, "it isn't UTF-8 text".into()))?;
    let view = View {
        at: at.into(),
        shown: visible(&shown),
        text,
        ..View::default()
    };
    Ok((view, encoding))
}

/// The folder `at` of a zip, shown as `shown`, which has `names`.
fn folder(shown: String, at: &str, names: &[&str]) -> View {
    let mut view = View {
        at: at.into(),
        shown: visible(&shown),
        dir: true,
        names: names.iter().map(|name| name.to_string()).collect(),
        ..View::default()
    };
    // The text's length, kept rather than counted for each line.
    let mut length = 0;
    for name in names {
        if length > 0 {
            view.text.push('\n');
            length += 1;
        }
        let (icon, colors) = listing::icon(name);
        view.colors.entry(icon.to_string()).or_insert(colors);
        view.hidden.push(Hidden {
            at: length,
            icon: icon.to_string(),
            text: format!("{}{shown}{name}", listing::IN_ZIP),
        });
        let line = format!("{icon}  {}", visible(name));
        length += listing::utf16_len(&line);
        view.text.push_str(&line);
    }
    view
}
