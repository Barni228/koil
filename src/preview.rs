//! What the preview pane shows of a path (see Preview in docs/listing.md),
//! without Qt, on a thread of its own: a text file's first lines, a
//! folder's entries as its listing would show them, or else that the
//! file's picture shows it (the system's thumbnail, see `useThumbnails` in
//! native.h).

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use koil_core::{Koil, Settings};
use serde::Serialize;

use crate::document::Encoding;
use crate::listing;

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

/// What the pane shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A text file's first lines (`text`).
    Text,
    /// A folder's entries (`text`, a line each, as the listing has them).
    Folder,
    /// The file's picture, which isn't text.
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
    /// How many entries a folder has, also those past `LINES`.
    pub count: usize,
    /// Why there's nothing to show, if it's worth saying.
    pub message: String,
}

/// What the pane shows of `path`: a folder as the listing would show it
/// with `settings` (hidden entries, what git ignores, the sort), as it is
/// on disk, without the changes written in Koil's listings.
pub fn read(path: &Path, settings: &Settings) -> Preview {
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
    match text_of(path) {
        Ok(Some(text)) => Preview {
            kind: Kind::Text,
            text,
            picture: is_picture(path),
            ..Preview::default()
        },
        Ok(None) => Preview {
            kind: Kind::Picture,
            ..Preview::default()
        },
        Err(err) => unreadable(&err),
    }
}

/// Nothing, as `err` says why.
fn unreadable(err: &io::Error) -> Preview {
    Preview {
        message: format!("Can't read it: {err}"),
        ..Preview::default()
    }
}

/// Whether `path`'s picture shows it better than its text (`PICTURES`).
fn is_picture(path: &Path) -> bool {
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    extension.is_some_and(|e| PICTURES.contains(&e.as_str()))
}

/// The first lines of the file at `path` (see `lines`), if it's text: UTF-8,
/// or UTF-16 after a BOM, as Koil opens a file (see document.rs). None if
/// it isn't, as a picture.
fn text_of(path: &Path) -> io::Result<Option<String>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(TEXT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    // Read past what's kept, so it's known whether there was more.
    let whole = bytes.len() as u64 <= TEXT_BYTES;
    bytes.truncate(TEXT_BYTES as usize);
    Ok(decode(bytes, whole).map(|text| lines(&text)))
}

/// The text in `bytes`, or None if it isn't text: not UTF-8 (or UTF-16
/// after a BOM), or with a NUL in it, which no text has. Unless they're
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
        let name = listing::slashed(entry.name.to_string_lossy(), entry.is_dir);
        let (icon, colors) = listing::icon(&name);
        preview.colors.entry(icon.to_string()).or_insert(colors);
        if !preview.text.is_empty() {
            preview.text.push('\n');
        }
        preview.text.push_str(&format!("{icon}  {name}"));
    }
    preview
}
