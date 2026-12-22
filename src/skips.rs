//! The names that finding by words could leave out (`:set findskip`), for
//! the Settings window to list: the ones that hold most of what it goes
//! through.
//!
//! Every folder's name is counted, but most say nothing: one that holds
//! everything (`~/src`), or that's a part of another (`debug` and `deps`, in
//! every `target`). So only two kinds are suggested: names that git ignores
//! (`target`, `node_modules`), as those are made by something, and then names
//! that several folders have, as a name is what's skipped, wherever it is
//! (one folder with a lot in it is what sorting by items shows). And none
//! that's mostly in the folders of those before it, nor of the second kind,
//! one that's mostly another in it (`lib`, for its `site-packages`), as
//! that one leaves out less that may be looked for.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use koil_core::{FindDir, Koil, OpenError, Settings};
use serde::Serialize;

/// What finding goes through in a dir, and the names it could skip.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Skips {
    /// How many files and folders it goes through.
    pub items: u64,
    /// Those that git ignores first, each kind by how much is in them.
    pub names: Vec<Name>,
    /// Why it can't be told, else empty.
    pub message: String,
}

/// A name that could be skipped.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Name {
    /// As `findskip` takes it.
    pub name: String,
    /// How many files and folders are in the folders with it.
    pub items: u64,
    /// How many folders have it, but those in another one that does.
    pub folders: usize,
    /// Whether git ignores them (most of what's in them).
    pub ignored: bool,
    /// The one with the most in it, relative to the dir, with `/`.
    pub biggest: String,
}

/// A name with fewer files and folders than this in its folders isn't worth
/// skipping, nor one with less than a `SHARE`th of all.
const LEAST: u64 = 100;
const SHARE: u64 = 1000;

/// A name isn't suggested if another one in its folders has this much of
/// what's in them, in percent, but that one.
const MOSTLY: u64 = 75;

/// How many names are suggested at most.
const MOST: usize = 50;

/// What finding goes through in `dir` (as the path field has it) with
/// `settings`, and what it could skip, until `stop` is set: then it's an
/// error, as for what can't be read.
pub fn skips(
    koil: &Koil,
    dir: &str,
    settings: Settings,
    stop: Arc<AtomicBool>,
) -> Result<Skips, OpenError> {
    let dirs = koil.find_dirs(dir, settings.clone(), Arc::clone(&stop))?;
    // Walked again without what git ignores, unless that's left out already.
    let tracked = match settings.respect_gitignore {
        true => None,
        false => {
            let settings = Settings {
                respect_gitignore: true,
                ..settings
            };
            Some(koil.find_dirs(dir, settings, stop)?)
        }
    };
    let tracked: Option<HashSet<&Path>> =
        (tracked.as_ref()).map(|dirs| dirs.iter().map(|dir| dir.path.as_path()).collect());
    let ignored = |dir: &Path| (tracked.as_ref()).is_some_and(|tracked| !tracked.contains(dir));
    Ok(suggest(&dirs, ignored))
}

/// A folder finding goes through.
struct Folder {
    parent: Option<usize>,
    /// Where the folders in it end, which come right after it.
    end: usize,
    /// How many files and folders are in it, at any depth.
    items: u64,
    /// Those of them that aren't in a folder with a name suggested already.
    left: u64,
    ignored: bool,
}

/// The folders with a name, but those in another one with it.
#[derive(Default)]
struct Named<'a> {
    folders: Vec<usize>,
    /// How it's written, None if not always the same.
    spelled: Option<&'a str>,
    items: u64,
    /// How many of the items are in folders that git ignores, and whether
    /// it ignores one of them itself, not only a folder it's in.
    ignored_items: u64,
    ignored: bool,
}

/// What could be skipped of `dirs` (each followed by those in it, the first
/// the dir they're all in), where git ignores those `ignored` says.
fn suggest(dirs: &[FindDir], ignored: impl Fn(&Path) -> bool) -> Skips {
    let mut folders: Vec<Folder> = Vec::with_capacity(dirs.len());
    // By the name in lowercase, as skipping one ignores case.
    let mut names: HashMap<String, Named> = HashMap::new();
    // The folders the next one may be in, each in the one before, with its
    // name if no other one there has it.
    let mut within: Vec<(usize, Option<String>)> = Vec::new();
    let mut open: HashSet<String> = HashSet::new();
    for (i, dir) in dirs.iter().enumerate() {
        while let Some((last, name)) =
            within.pop_if(|(last, _)| !dir.path.starts_with(&dirs[*last].path))
        {
            folders[last].end = i;
            if let Some(name) = name {
                open.remove(&name);
            }
        }
        let parent = within.last().map(|&(last, _)| last);
        folders.push(Folder {
            parent,
            end: dirs.len(),
            items: dir.entries,
            left: 0,
            ignored: ignored(&dir.path),
        });
        let name = dir.path.file_name().and_then(|name| name.to_str());
        let key = name.filter(|name| can_skip(name)).map(str::to_lowercase);
        let key = key.filter(|key| open.insert(key.clone()));
        if let (Some(name), Some(key)) = (name, &key) {
            let named = names.entry(key.clone()).or_default();
            named.spelled = match named.folders.is_empty() {
                true => Some(name),
                false => named.spelled.filter(|&spelled| spelled == name),
            };
            named.folders.push(i);
        }
        within.push((i, key));
    }
    // What's in a folder comes after it, so it's added up from the last.
    for i in (0..folders.len()).rev() {
        folders[i].left = folders[i].items;
        if let Some(parent) = folders[i].parent {
            folders[parent].items += folders[i].items;
        }
    }

    let items = folders.first().map_or(0, |all| all.items);
    for named in names.values_mut() {
        for &i in &named.folders {
            let folder = &folders[i];
            named.items += folder.items;
            if folder.ignored {
                named.ignored_items += folder.items;
                named.ignored |= folder.parent.is_none_or(|parent| !folders[parent].ignored);
            }
        }
    }
    let least = LEAST.max(items / SHARE);
    let mut names: Vec<(bool, String, Named)> = (names.into_iter())
        .filter(|(_, named)| named.items >= least)
        .map(|(key, named)| {
            let ignored = named.ignored && 2 * named.ignored_items > named.items;
            (ignored, key, named)
        })
        .filter(|(ignored, _, named)| *ignored || named.folders.len() > 1)
        .collect();
    names.sort_by(|(a_ignored, a_key, a), (b_ignored, b_key, b)| {
        (b_ignored.cmp(a_ignored))
            .then(b.items.cmp(&a.items))
            .then_with(|| a_key.cmp(b_key))
    });

    let mut suggested = Vec::new();
    for at in 0..names.len() {
        let at = match names[at].0 {
            true => at,
            false => narrowest(&folders, &names, at),
        };
        let (ignored, key, named) = &names[at];
        // None of one suggested before.
        let left: u64 = named.folders.iter().map(|&i| folders[i].left).sum();
        if left < least || 2 * left < named.items {
            continue;
        }
        for &i in &named.folders {
            take_out(&mut folders, i);
        }
        let biggest = (named.folders.iter()).max_by_key(|&&i| (folders[i].items, Reverse(i)));
        suggested.push(Name {
            name: named.spelled.unwrap_or(key).to_string(),
            items: named.items,
            folders: named.folders.len(),
            ignored: *ignored,
            biggest: biggest.map_or(String::new(), |&i| {
                (koil_core::with_slashes(&dirs[i].path).to_string_lossy()).into_owned()
            }),
        });
        if suggested.len() == MOST {
            break;
        }
    }
    Skips {
        items,
        names: suggested,
        message: String::new(),
    }
}

/// The name of `names` to suggest for the one `at`: it, or one whose folders
/// in its own have most of what's in them (see `MOSTLY`), or in that one's.
/// It comes after it, as they're in the order of how much they have (and
/// one before it would have been suggested already).
fn narrowest(folders: &[Folder], names: &[(bool, String, Named)], mut at: usize) -> usize {
    let mostly = |of: &Named, items: u64| 100 * items >= MOSTLY * of.items;
    for next in at + 1..names.len() {
        let (outer, inner) = (&names[at].2, &names[next].2);
        if !mostly(outer, inner.items) {
            break;
        }
        // Both are in order, and none is in another of its own.
        let mut around = outer.folders.iter().map(|&i| i..folders[i].end).peekable();
        let within = (inner.folders.iter()).filter(|&&i| {
            while around.next_if(|outer| outer.end <= i).is_some() {}
            around.peek().is_some_and(|outer| outer.contains(&i))
        });
        if mostly(outer, within.map(|&i| folders[i].items).sum()) {
            at = next;
        }
    }
    at
}

/// Leaves what's in the folder `i` out of what's left (see `Folder::left`),
/// of it, those in it and those it's in.
fn take_out(folders: &mut [Folder], i: usize) {
    let left = folders[i].left;
    let end = folders[i].end;
    for folder in &mut folders[i..end] {
        folder.left = 0;
    }
    let mut parent = folders[i].parent;
    while let Some(i) = parent {
        folders[i].left -= left;
        parent = folders[i].parent;
    }
}

/// Whether `findskip` can have `name`, for that name alone: names are
/// between commas there, without blanks around them, and a `*` is any text.
fn can_skip(name: &str) -> bool {
    !name.contains([',', '*']) && name.trim() == name
}

#[cfg(test)]
mod tests;
