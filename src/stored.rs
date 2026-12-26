//! How a file's text is stored (its encoding and its line ends), so saving
//! it writes it back the same way, and that text as the editor can have it
//! (see Files in docs/files.md). Without Qt.

use std::borrow::Cow;
use std::fs::{self, File};
use std::io;
use std::path::Path;

use crate::names;

#[cfg(test)]
mod tests;

/// Why a folder can't be opened or saved as a file: Windows only says that
/// it denies access.
pub const FOLDER: &str = "it's a folder, not a file";

/// The characters Qt's text can't have, as it makes a line break of each,
/// and what stands for them in the editor: noncharacters, which no text has
/// (they're for programs' own use), as private use characters are the icons.
/// text.js's `heldChars` has them too.
const HELD: [(char, char); 5] = [
    ('\r', '\u{fdd2}'),
    ('\u{2028}', '\u{fdd3}'),
    ('\u{2029}', '\u{fdd4}'),
    ('\u{fdd0}', '\u{fdd5}'),
    ('\u{fdd1}', '\u{fdd6}'),
];

/// How a file's text is stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stored {
    pub encoding: Encoding,
    pub ends: Ends,
}

/// What ends a file's lines, all of them, which is a `\n` in the editor. In
/// a file with more than one kind, each `\r` is a character of its own, as
/// in vim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ends {
    #[default]
    Lf,
    /// `\r\n`, as most of Windows' files.
    CrLf,
    /// `\r`: an old Mac's file.
    Cr,
}

impl Ends {
    /// Those of `text`, as it's stored. Known at its first line for most.
    fn of(text: &str) -> Ends {
        let bytes = text.as_bytes();
        let mut breaks = text.match_indices('\n').map(|(at, _)| at);
        let after_cr = |at: usize| at > 0 && bytes[at - 1] == b'\r';
        match breaks.next() {
            None if text.contains('\r') => Ends::Cr,
            Some(first) if after_cr(first) && breaks.all(after_cr) => Ends::CrLf,
            _ => Ends::Lf,
        }
    }

    /// As `:set fileformat` calls them, vim's names.
    pub fn name(self) -> &'static str {
        match self {
            Ends::Lf => "unix",
            Ends::CrLf => "dos",
            Ends::Cr => "mac",
        }
    }

    pub fn named(name: &str) -> Option<Ends> {
        [Ends::Lf, Ends::CrLf, Ends::Cr]
            .into_iter()
            .find(|ends| ends.name() == name)
    }

    fn as_text(self) -> &'static str {
        match self {
            Ends::Lf => "\n",
            Ends::CrLf => "\r\n",
            Ends::Cr => "\r",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encoding {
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
    pub fn take(bytes: &mut Vec<u8>) -> Encoding {
        let encoding = [Encoding::Utf8Bom, Encoding::Utf16Le, Encoding::Utf16Be]
            .into_iter()
            .find(|encoding| bytes.starts_with(encoding.bom()))
            .unwrap_or(Encoding::Utf8);
        bytes.drain(..encoding.bom().len());
        encoding
    }

    /// How two bytes make a unit of UTF-16, or None for UTF-8.
    pub fn unit(self) -> Option<fn([u8; 2]) -> u16> {
        match self {
            Encoding::Utf8 | Encoding::Utf8Bom => None,
            Encoding::Utf16Le => Some(u16::from_le_bytes),
            Encoding::Utf16Be => Some(u16::from_be_bytes),
        }
    }
}

/// Opens the file at `path` (see `names::exact`) to read it, but not a
/// pipe, which would keep its reader waiting for good, nor a device, which
/// can have no end.
pub fn open(path: &Path) -> io::Result<File> {
    let path = names::exact(path);
    let kind = fs::metadata(&path)?.file_type();
    if kind.is_dir() {
        return Err(io::Error::other(FOLDER));
    }
    match kind.is_file() {
        true => File::open(path),
        false => Err(io::Error::other("it's a pipe or a device, not a file")),
    }
}

/// The text in `bytes`, as the editor can have it (see [`held`]), and how
/// it's stored there: UTF-8, or UTF-16 after a BOM (without one, UTF-16
/// can't be told from other bytes); or why there's none, as in a picture.
pub fn decode(mut bytes: Vec<u8>) -> Result<(String, Stored), &'static str> {
    const NOT_TEXT: &str = "it isn't UTF-8 text";
    let encoding = Encoding::take(&mut bytes);
    let text = match encoding.unit() {
        None => String::from_utf8(bytes).map_err(|_| NOT_TEXT)?,
        // An odd byte at the end is half a unit.
        Some(_) if !bytes.len().is_multiple_of(2) => return Err(NOT_TEXT),
        Some(unit) => (utf16(&bytes, unit).collect::<Result<_, _>>()).map_err(|_| NOT_TEXT)?,
    };
    let stands_in = |c| HELD.iter().any(|&(_, held)| held == c);
    if may_have_held(&text) && text.contains(stands_in) {
        // They'd be saved as what they stand for.
        return Err("it has characters that no text has (U+FDD2 to U+FDD6)");
    }
    let ends = Ends::of(&text);
    let text = match ends {
        Ends::Lf => text,
        ends => text.replace(ends.as_text(), "\n"),
    };
    Ok((held(text), Stored { encoding, ends }))
}

/// The text in `bytes` as `decode` reads it, but with what isn't text as
/// `�` rather than none of it: for text piped in, which is given on purpose,
/// unlike a file, which may be a picture opened by mistake. With its line
/// breaks as they are.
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

/// The text in `bytes`, as [`decode_lossy`] reads it, for the editor, but
/// not a file's (what a command wrote, or the scratchpad's): each `\r\n` is
/// a `\n`, unless it's for a text that has `\r`s before its line breaks (see
/// [`has_cr`]).
pub fn decode_for_editor(bytes: Vec<u8>, keep_cr: bool) -> String {
    let text = decode_lossy(bytes);
    held(match keep_cr {
        true => text,
        false => text.replace("\r\n", "\n"),
    })
}

/// Whether the editor's `text` has a line that ends in `\r\n` in a file
/// whose lines don't all (see [`Ends`]).
pub fn has_cr(text: &str) -> bool {
    text.contains("\u{fdd2}\n") || text.ends_with('\u{fdd2}')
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

/// The editor's `text` stored as `stored` says, BOM and all.
pub fn encode(text: &str, stored: Stored) -> Vec<u8> {
    let broken = match stored.ends {
        Ends::Lf => Cow::Borrowed(text),
        ends => Cow::Owned(text.replace('\n', ends.as_text())),
    };
    let text = unheld(&broken);
    let mut bytes = stored.encoding.bom().to_vec();
    match stored.encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => bytes.extend_from_slice(text.as_bytes()),
        Encoding::Utf16Le => bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes)),
        Encoding::Utf16Be => bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes)),
    }
    bytes
}

/// Whether `text` may have any of `HELD`, or what stands for it, by the
/// bytes these start with: gone through many at once, as a file can be a
/// gigabyte.
fn may_have_held(text: &str) -> bool {
    (text.as_bytes().chunks(1 << 16)).any(|chunk| {
        let found = |found, &b: &u8| found | (b == b'\r') | (b == 0xe2) | (b == 0xef);
        chunk.iter().fold(false, found)
    })
}

/// `text` as the editor can have it: with what stands for each of `HELD`,
/// which `unheld` takes back.
pub fn held(text: String) -> String {
    let held = |c: char| HELD.iter().find(|(real, _)| *real == c);
    if !may_have_held(&text) || !text.contains(|c| held(c).is_some()) {
        return text;
    }
    (text.chars())
        .map(|c| held(c).map_or(c, |&(_, held)| held))
        .collect()
}

/// The editor's `text` as it is outside of it, with the characters some of
/// it stand for (see `HELD`): what's saved, copied or given to a command.
pub fn unheld(text: &str) -> Cow<'_, str> {
    let real = |c: char| HELD.iter().find(|(_, held)| *held == c);
    if !may_have_held(text) || !text.contains(|c| real(c).is_some()) {
        return Cow::Borrowed(text);
    }
    (text.chars())
        .map(|c| real(c).map_or(c, |&(real, _)| real))
        .collect()
}
