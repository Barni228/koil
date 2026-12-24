//! What a zip has, read without unpacking it (see Zips in docs/files.md):
//! its folders and files, from its index alone, for the preview pane and for
//! Koil to show them as a folder that can't be changed, one of its files,
//! read into memory, and what's in it unpacked, for a command or a copy.
//! Without Qt.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, BufReader, Cursor, Read, Seek};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{NaiveDate, TimeDelta};
use koil_core::with_slashes;
use serde::Serialize;
use zip::read::ZipFile;
use zip::{ExtraField, ZipArchive};

use crate::document::Stamp;
use crate::link;
use crate::listing::{self, Hidden};
use crate::stored::{self, Stored};

#[cfg(test)]
pub mod tests;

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
    let read = stored::open(path).and_then(|file| file.take(4).read_to_end(&mut start));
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

/// A zip, and what its index says it has, by name, so what's in a folder is
/// found without going through all of it: a paste asks for each of its
/// entries, and there can be thousands.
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
        let file = stored::open(path).map_err(|why| why.to_string())?;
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
        let mut entries: Vec<Entry> = entries.collect();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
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
        let (Some(first), Some(last)) = (self.entries.first(), self.entries.last()) else {
            return "";
        };
        let (first, last) = (first.name.as_str(), last.name.as_str());
        // What the first and the last in order start with, all between do.
        let pairs = first.bytes().zip(last.bytes());
        let common = pairs.take_while(|(a, b)| a == b).count();
        let end = first.as_bytes()[..common].iter().rposition(|&b| b == b'/');
        let dir = &first[..end.map_or(0, |at| at + 1)];
        // Only an empty folder in a folder: that one, not what isn't in it.
        if last == dir {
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
        let names: BTreeSet<(bool, &str)> = (self.entries[self.inside(dir)].iter())
            .map(|entry| &entry.name[dir.len()..])
            .filter(|rest| !rest.is_empty())
            .map(|rest| match rest.find('/') {
                Some(at) => (false, &rest[..=at]),
                None => (dirs_first, rest),
            })
            .collect();
        names.into_iter().map(|(_, name)| name).collect()
    }

    /// Where in `entries` those are whose names start with `dir` (a folder
    /// with its `/`, or empty for all of them).
    fn inside(&self, dir: &str) -> Range<usize> {
        let start = self.entries.partition_point(|e| e.name.as_str() < dir);
        let in_dir = |e: &Entry| e.name.starts_with(dir);
        start..start + self.entries[start..].partition_point(in_dir)
    }

    /// Where in `entries` those called `name` are: one, or none, but a zip
    /// can have two of one name.
    fn called(&self, name: &str) -> Range<usize> {
        let start = self.entries.partition_point(|e| e.name.as_str() < name);
        start..start + self.entries[start..].partition_point(|e| e.name == name)
    }

    fn has_dir(&self, dir: &str) -> bool {
        dir.is_empty() || !self.inside(dir).is_empty()
    }

    fn has_file(&self, name: &str) -> bool {
        !self.called(name).is_empty()
    }

    /// The file `name` in it, unpacked, or why it can't be read: too big
    /// (see `BIGGEST`), or packed in a way Koil can't, as with a password.
    fn read(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let entry = (self.entries[self.called(name)].first())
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

    /// Unpacks the file that's the `i`th of `entries` to `to`, where there
    /// must be none (a zip can have two whose names are one here, as `a`
    /// and `A` on Windows), as it can be run or not, and modified when it
    /// was, until `stop`; or why it can't be.
    fn write(&mut self, i: usize, to: &Path, stop: &AtomicBool) -> Result<(), String> {
        let Entry { index, size, .. } = self.entries[i];
        let file = (self.zip.by_index(index)).map_err(|why| listing::describe(&why))?;
        #[cfg(unix)]
        let mode = file.unix_mode();
        let modified = modified(&file);
        let mut out = File::create_new(to).map_err(|why| match why.kind() {
            io::ErrorKind::AlreadyExists => "its zip has another of that name".to_string(),
            _ => why.to_string(),
        })?;
        // No more than the index says, which is what was asked for.
        let mut file = Stoppable { file, stop }.take(size.saturating_add(1));
        let written = io::copy(&mut file, &mut out).map_err(|why| why.to_string())?;
        if written > size {
            return Err("it's bigger than its zip says".into());
        }
        // A file's (not a link's, whose text is written).
        #[cfg(unix)]
        if let Some(mode) = mode.filter(|mode| matches!(mode & 0o170000, 0 | 0o100000))
            && mode & 0o111 != 0
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = out.metadata().map_err(|why| why.to_string())?.permissions();
            // For whom it can be read, as a new file's mode says.
            let readable = permissions.mode() & 0o444;
            permissions.set_mode(permissions.mode() | (readable >> 2));
            fs::set_permissions(to, permissions).map_err(|why| why.to_string())?;
        }
        // Not worth failing for.
        let _ = modified.map(|time| out.set_modified(time));
        Ok(())
    }
}

/// When a file in a zip was modified, if it says so: in seconds, as most
/// programs write it, or else in the local time of who made it, as is this
/// computer's.
fn modified<R: Read>(file: &ZipFile<R>) -> Option<SystemTime> {
    let exact = file.extra_data_fields().find_map(|field| match field {
        ExtraField::ExtendedTimestamp(times) => times.mod_time(),
        _ => None,
    });
    if let Some(seconds) = exact {
        return UNIX_EPOCH.checked_add(Duration::from_secs(seconds.into()));
    }
    // 1980's first second is none.
    let time = (file.last_modified()).filter(|time| *time != zip::DateTime::default())?;
    let day = NaiveDate::from_ymd_opt(time.year().into(), time.month().into(), time.day().into())?;
    let local = day.and_hms_opt(
        time.hour().into(),
        time.minute().into(),
        time.second().into(),
    )?;
    // As if it was UTC, then by how far from it this computer is then.
    let utc = |offset: i32| SystemTime::from(local.and_utc() - TimeDelta::seconds(offset.into()));
    let offset = |time| listing::local_time(time).offset().local_minus_utc();
    Some(utc(offset(utc(offset(utc(0))))))
}

/// `file`, which can't be read any more once `stop` is set.
struct Stoppable<'a, R> {
    file: R,
    stop: &'a AtomicBool,
}

impl<R: Read> Read for Stoppable<'_, R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        match self.stop.load(Ordering::Relaxed) {
            true => Err(io::Error::other("stopped")),
            false => self.file.read(bytes),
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

/// Zips read from, each opened once for as long as the places asked for are
/// in it: opening one reads all of its index (1.4 ms with 10,000 entries, so
/// 14 s to unpack them one by one), and a zip in a zip is unpacked into
/// memory. Only the last one's kept, so ask for the places in order.
#[derive(Default)]
pub struct Zips(Option<Opened>);

/// A zip opened (see [`Zips`]).
struct Opened {
    path: PathBuf,
    /// As it was before it was opened: changed since, it's opened again.
    stamp: Option<Stamp>,
    /// It, and then each zip that the last place is in, in the one before
    /// it, with where it is (see [`View::at`]): empty for the zip itself.
    archives: Vec<(String, Archive)>,
}

impl Zips {
    /// The zip that `at` (see [`View::at`]) in the zip at `path` is in,
    /// which is that one, or one in it that `at` goes into, and what's left
    /// of `at` in it; or why it can't be read.
    fn resolve<'a>(&mut self, path: &Path, at: &'a str) -> Result<(&mut Archive, &'a str), String> {
        let cannot = |name: &str, why: String| cannot("open", path, name, why);
        // Before it's read: a change after it is one.
        let stamp = Stamp::of(path);
        let same = |opened: &Opened| opened.path == path && opened.stamp == stamp;
        let opened = match self.0.take().filter(same) {
            Some(opened) => opened,
            None => {
                let archive = Archive::open(path).map_err(|why| cannot("", why))?;
                Opened {
                    path: path.to_path_buf(),
                    stamp,
                    archives: vec![(String::new(), archive)],
                }
            }
        };
        let archives = &mut self.0.insert(opened).archives;
        // Out of those `at` isn't in, then into those it is.
        let around = archives.iter().take_while(|(zip, _)| at.starts_with(zip));
        archives.truncate(around.count());
        loop {
            let depth = archives.len();
            let (zip, archive) = archives.last_mut().expect(ITSELF);
            let rest = &at[zip.len()..];
            let ends = rest.match_indices('/').map(|(end, _)| end);
            // Past a file in it: that's a zip in the zip.
            let inner = (ends.map(|end| &rest[..end]))
                .find(|file| archive.has_file(file) && !archive.has_dir(&format!("{file}/")));
            let Some(inner) = inner else {
                break;
            };
            if depth > DEEPEST {
                let why = format!("Koil goes no deeper than {DEEPEST} zips in each other");
                return Err(cannot(inner, why));
            }
            let bytes = archive.read(inner).map_err(|why| cannot(inner, why))?;
            let zip = at[..zip.len() + inner.len() + 1].to_string();
            let archive =
                Archive::of(Box::new(Cursor::new(bytes))).map_err(|why| cannot(inner, why))?;
            archives.push((zip, archive));
        }
        let (zip, archive) = archives.last_mut().expect(ITSELF);
        Ok((archive, &at[zip.len()..]))
    }
}

/// `Opened::archives` always has the zip itself.
const ITSELF: &str = "the zip itself is first";

/// Unpacks what's at each of `places` (see [`View::at`]) in the zip at
/// `path`, a folder with all it has, into the dir `into`, for a command to
/// run on, and gives where each is there; or why it can't: more than
/// `BIGGEST` together, or a name that's no file's here. Setting `stop` stops
/// it, which is an error too. An error leaves nothing of `into`, a dir of
/// its own.
pub fn unpack(
    path: &Path,
    places: &[String],
    into: &Path,
    stop: &AtomicBool,
) -> Result<Vec<PathBuf>, String> {
    let (mut zips, mut room) = (Zips::default(), Some(BIGGEST));
    let unpacked = places.iter().map(|place| {
        // Where the zip it's in is in `into`, as if it was a folder.
        let to = path_of(place).ok_or_else(|| cannot("unpack", path, place, NO_NAME.into()))?;
        let to = into.join(to);
        unpack_to(&mut zips, path, place, &to, &mut room, stop)?;
        Ok(to)
    });
    let unpacked: Result<Vec<PathBuf>, String> = unpacked.collect();
    if unpacked.is_err() {
        let _ = fs::remove_dir_all(into);
    }
    unpacked
}

/// Unpacks what's at `place`, as [`unpack`] does, to be copied where an
/// entry yanked in the zip is pasted (see pasted.rs), however big it is: as
/// the only thing in the dir `into`, with its own name, or another if no
/// file here can have it, as the paste can give it one that can be. `zips`
/// is for all that's pasted.
pub fn unpack_entry(
    zips: &mut Zips,
    path: &Path,
    place: &str,
    into: &Path,
    stop: &AtomicBool,
) -> Result<PathBuf, String> {
    let name = path_of(&place[parent_length(place)..]).unwrap_or("unpacked".into());
    let to = into.join(name);
    unpack_to(zips, path, place, &to, &mut None, stop)?;
    Ok(to)
}

/// Why something in a zip can't be unpacked: `path_of` gives it no path.
const NO_NAME: &str = "no file here can have its name";

/// Unpacks what's at `place` (see [`View::at`]) in the zip at `path` to
/// `to`, a folder with all it has, taking it from `room`, how many bytes
/// may still be unpacked, if there's a limit. `zips` has it open, if what
/// was unpacked before is in it.
fn unpack_to(
    zips: &mut Zips,
    path: &Path,
    place: &str,
    to: &Path,
    room: &mut Option<u64>,
    stop: &AtomicBool,
) -> Result<(), String> {
    let cannot = |name: &str, why: String| cannot("unpack", path, name, why);
    let (archive, rest) = zips.resolve(path, place)?;
    let entries = match rest.is_empty() || rest.ends_with('/') {
        true => archive.inside(rest),
        false => archive.called(rest),
    };
    if entries.is_empty() {
        return Err(cannot(rest, "it isn't in the zip any more".into()));
    }
    for i in entries {
        let Entry { name, size, .. } = &archive.entries[i];
        let (name, size) = (name.clone(), *size);
        let file = match &name[rest.len()..] {
            "" => to.to_path_buf(),
            inside => to.join(path_of(inside).ok_or_else(|| cannot(&name, NO_NAME.into()))?),
        };
        let dir = match name.ends_with('/') {
            true => Some(file.as_path()),
            false => file.parent(),
        };
        let make = |dir| fs::create_dir_all(dir).map_err(|why| cannot(&name, why.to_string()));
        dir.map_or(Ok(()), make)?;
        if name.ends_with('/') {
            continue;
        }
        if let Some(left) = room {
            *left = left.checked_sub(size).ok_or_else(|| {
                let most = listing::show_size(BIGGEST);
                cannot(rest, format!("Koil unpacks up to {most} for a command"))
            })?;
        }
        (archive.write(i, &file, stop)).map_err(|why| cannot(&name, why))?;
    }
    Ok(())
}

/// What's unpacked for koil to copy (see pasted.rs), and where it was, as
/// Koil shows it (`~/a.zip/src/main.rs`): it's shown as that (see
/// [`came_from`]), as Koil's temp dir says nothing to the user.
static UNPACKED: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

/// Has `path` shown as the place in a zip it was unpacked from, `shown` (an
/// icon's hidden text, after `IN_ZIP`).
pub fn set_came_from(path: &Path, shown: &str) {
    let shown = visible(shown.trim_end_matches('/'));
    UNPACKED.lock().unwrap().insert(path.to_path_buf(), shown);
}

/// The place in a zip that `path`, or a dir it's in, was unpacked from for
/// koil to copy, as Koil shows it: `~/a.zip/src/main.rs`. None for any
/// other path.
pub fn came_from(path: &Path) -> Option<String> {
    let unpacked = UNPACKED.lock().unwrap();
    path.ancestors().find_map(|at| {
        let shown = unpacked.get(at)?;
        let rest = path.strip_prefix(at).ok()?;
        match rest.as_os_str().is_empty() {
            true => Some(shown.clone()),
            false => Some(format!("{shown}/{}", with_slashes(rest).display())),
        }
    })
}

/// The zip, and the place in it (see [`View::at`]), that an entry's icon
/// hides as `shown` (after `IN_ZIP`): `~/a.zip/src/main.rs`. The zip is the
/// first file on that way, as nothing on disk is in a file. None if none
/// is: it's gone.
pub fn place_of(shown: &str) -> Option<(PathBuf, &str)> {
    let ends = shown.match_indices('/').map(|(end, _)| end);
    (ends.filter(|&end| end > 0)).find_map(|end| {
        let path = link::home_expanded(Path::new(&shown[..end]));
        path.is_file().then(|| (path, &shown[end + 1..]))
    })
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
pub fn view(path: &Path, at: &str, dirs_first: bool) -> Result<(View, Stored), String> {
    let cannot = |name: &str, why: String| cannot("open", path, name, why);
    let shown = format!("{}/{at}", listing::show_path(path));
    let mut zips = Zips::default();
    let (archive, rest) = zips.resolve(path, at)?;
    if rest.is_empty() || rest.ends_with('/') {
        if !archive.has_dir(rest) {
            return Err(cannot(rest, "it isn't in the zip any more".into()));
        }
        let dir = folder(shown, at, &archive.list(rest, dirs_first));
        return Ok((dir, Stored::default()));
    }
    let bytes = archive.read(rest).map_err(|why| cannot(rest, why))?;
    if is_zip(rest, &bytes) {
        return view(path, &format!("{at}/"), dirs_first);
    }
    let (text, stored) = stored::decode(bytes).map_err(|why| cannot(rest, why.into()))?;
    let view = View {
        at: at.into(),
        shown: visible(&shown),
        text,
        ..View::default()
    };
    Ok((view, stored))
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
