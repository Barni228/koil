//! Vim's undo steps of the listing, once files changed on disk while it had
//! edits (see [`follow`]).

use std::collections::{HashMap, HashSet};

use koil_core::{Edit, Entry, Id, Koil, shown_name};
use serde::{Deserialize, Serialize};

use super::{Hidden, Parsed, TextEdit, merge, parse, utf16_len};
use crate::sizes::SizeOf;

/// A step of vim's undo or redo stack, as Vim.qml keeps it: at `start`,
/// undo puts `removed` in place of `inserted`, and redo the other way
/// round, with what their icons hide (`at` counts from `start`), and the
/// cursor goes to `cursor`, where it was before the change. `base` is what
/// Koil had pending elsewhere from after it on (see Vim.qml's `base`), if
/// it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub start: usize,
    pub removed: String,
    pub inserted: String,
    pub removed_hidden: Vec<Hidden>,
    pub inserted_hidden: Vec<Hidden>,
    pub cursor: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u32>,
}

/// Vim's undo and redo stacks, each with its newest step last, and what
/// Koil had pending elsewhere before the first step, if that changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steps {
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u32>,
}

/// What's on disk in the open dir as koil last read it: the IDs, and which
/// are dirs.
pub type OnDisk = HashMap<Id, bool>;

/// How much text (in UTF-16) `follow` goes through at most, all the texts
/// of the steps together: some 100 ms.
const MOST_TEXT: usize = 30_000_000;

/// What the IDs in the listing and in the steps were, before the disk was
/// read again.
pub struct Known(HashMap<Id, Was>);

struct Was {
    /// How the listing shows the name it had, none if it was elsewhere.
    name: Option<String>,
    is_dir: Option<bool>,
    listed: bool,
}

impl Known {
    /// Those in `hidden` (the listing's) and `steps`, as `koil` has them.
    pub fn of(koil: &Koil, hidden: &[Hidden], steps: &Steps) -> Known {
        let is_dir = |id| koil.metadata(id).map(|meta| meta.is_dir);
        Known::with(koil, hidden, steps, |id| (koil.is_listed(id), is_dir(id)))
    }

    /// As [`Known::of`], but as they were `on_disk` when the listing was
    /// shown last, once `koil` has read the disk again.
    pub fn before(koil: &Koil, hidden: &[Hidden], steps: &Steps, on_disk: &OnDisk) -> Known {
        Known::with(koil, hidden, steps, |id| {
            (on_disk.contains_key(&id), on_disk.get(&id).copied())
        })
    }

    /// Whether `id` is in one of them.
    pub fn has(&self, id: Id) -> bool {
        self.0.contains_key(&id) || self.0.contains_key(&id.moving())
    }

    /// `was` says whether each is listed, and a dir.
    fn with(
        koil: &Koil,
        hidden: &[Hidden],
        steps: &Steps,
        was: impl Fn(Id) -> (bool, Option<bool>),
    ) -> Known {
        let steps = steps.undo.iter().chain(&steps.redo);
        let in_steps =
            steps.flat_map(|step| step.removed_hidden.iter().chain(&step.inserted_hidden));
        let ids: HashSet<Id> = hidden.iter().chain(in_steps).filter_map(id_of).collect();
        let known = ids.into_iter().filter_map(|id| {
            let name = koil.relative(koil.path_of(id)?);
            let (listed, is_dir) = was(id);
            let was = Was {
                name: name.map(|name| shown_name(&name)),
                is_dir,
                listed,
            };
            Some((id, was))
        });
        Known(known.collect())
    }
}

fn id_of(hidden: &Hidden) -> Option<Id> {
    hidden.text.parse().ok().map(Id)
}

/// The listing's text at some point.
#[derive(Clone)]
struct State {
    text: Vec<u16>,
    hidden: Vec<Hidden>,
}

impl State {
    /// With `text` (whose icons hide `hidden`, counted from its start) in
    /// place of what's from `start` up to `end`.
    fn with(&self, start: usize, end: usize, text: &str, hidden: &[Hidden]) -> State {
        let text: Vec<u16> = text.encode_utf16().collect();
        let after = start + text.len();
        let before = self.hidden.iter().filter(|h| h.at < start).cloned();
        let put = hidden.iter().map(|h| moved(h, start));
        let rest = self.hidden.iter().filter(|h| h.at >= end);
        State {
            hidden: before
                .chain(put)
                .chain(rest.map(|h| Hidden {
                    at: h.at - end + after,
                    ..h.clone()
                }))
                .collect(),
            text: [&self.text[..start], &text, &self.text[end..]].concat(),
        }
    }

    /// With `edits`, in order and apart.
    fn edited(&self, edits: &[TextEdit]) -> State {
        (edits.iter().rev()).fold(self.clone(), |state, e| {
            state.with(e.start, e.end, &e.text, &e.hidden)
        })
    }

    /// `text` from `from` up to `to`, and what its icons hide.
    fn part(&self, from: usize, to: usize) -> (String, Vec<Hidden>) {
        let hidden = (self.hidden.iter()).filter(|h| (from..to).contains(&h.at));
        let hidden = hidden.map(|h| Hidden {
            at: h.at - from,
            ..h.clone()
        });
        (
            String::from_utf16_lossy(&self.text[from..to]),
            hidden.collect(),
        )
    }

    /// Whether `text` is at `start`.
    fn has(&self, start: usize, text: &str) -> bool {
        let rest = self.text.get(start..).unwrap_or_default();
        utf16_len(text) <= rest.len()
            && text
                .encode_utf16()
                .eq(rest[..utf16_len(text)].iter().copied())
    }
}

fn moved(hidden: &Hidden, by: usize) -> Hidden {
    Hidden {
        at: hidden.at + by,
        ..hidden.clone()
    }
}

/// The step from `older` to `newer`, with the cursor at `cursor` in
/// `older`, or none if they're the same.
fn step(older: &State, newer: &State, cursor: usize) -> Option<Step> {
    let hides = |state: &State| -> HashMap<usize, String> {
        (state.hidden.iter().map(|h| (h.at, h.text.clone()))).collect()
    };
    let (old_hides, new_hides) = (hides(older), hides(newer));
    let (old, new) = (&older.text, &newer.text);
    let shorter = old.len().min(new.len());
    let mut start = (0..shorter)
        .find(|&i| old[i] != new[i] || old_hides.get(&i) != new_hides.get(&i))
        .unwrap_or(shorter);
    if start == old.len() && start == new.len() {
        return None;
    }
    // Not in the middle of a character of two units.
    let is_low = |text: &[u16], i: usize| text.get(i).is_some_and(|c| (0xdc00..0xe000).contains(c));
    if start > 0 && (is_low(old, start) || is_low(new, start)) {
        start -= 1;
    }
    let mut end = (0..shorter - start)
        .find(|&i| {
            let (o, n) = (old.len() - 1 - i, new.len() - 1 - i);
            old[o] != new[n] || old_hides.get(&o) != new_hides.get(&n)
        })
        .unwrap_or(shorter - start);
    if end > 0 && (is_low(old, old.len() - end) || is_low(new, new.len() - end)) {
        end -= 1;
    }
    let (removed, removed_hidden) = older.part(start, old.len() - end);
    let (inserted, inserted_hidden) = newer.part(start, new.len() - end);
    Some(Step {
        start,
        removed,
        inserted,
        removed_hidden,
        inserted_hidden,
        cursor: cursor.min(old.len()),
        base: None,
    })
}

/// Where `at` is after `edits`, as Vim.qml's `movedPast` has it.
fn past(at: usize, edits: &[TextEdit]) -> usize {
    let (mut gone, mut came) = (0, 0);
    for edit in edits {
        let length = utf16_len(&edit.text);
        if edit.start > at {
            break;
        }
        if edit.end > at {
            return edit.start + came - gone + (at - edit.start).min(length.saturating_sub(1));
        }
        gone += edit.end - edit.start;
        came += length;
    }
    at + came - gone
}

/// `steps`, vim's of the listing `text` (with `hidden`), once `edits` were
/// made to it (its `merged` text edits), as `koil` found what changed on
/// disk: each text they go back to (or forward) with that in it as well.
/// Else undoing took what changed for the user's: a file renamed on disk
/// had its old name again, which is a rename back, and one that came was
/// put on the line of another. What `koil` had before is `known`.
/// None if the steps aren't the text's, or too long to go through.
pub fn follow(
    koil: &Koil,
    sizes: &dyn SizeOf,
    known: &Known,
    edits: &[Edit],
    (text, hidden): (&str, &[Hidden]),
    merged: &[TextEdit],
    steps: &Steps,
) -> Option<Steps> {
    let now = State {
        text: text.encode_utf16().collect(),
        hidden: hidden.to_vec(),
    };
    let grown = |steps: &[Step]| -> usize { steps.iter().map(|s| utf16_len(&s.removed)).sum() };
    let count = steps.undo.len() + steps.redo.len() + 1;
    if count * (now.text.len() + grown(&steps.undo)) > MOST_TEXT {
        return None;
    }
    // What's new in the listing, which one of its texts may not have.
    let added: Vec<&Entry> = (edits.iter())
        .filter_map(|edit| match edit {
            Edit::Add(to)
            | Edit::Change {
                from: Entry { id: None, .. },
                to,
            } => Some(to),
            _ => None,
        })
        .filter(|entry| entry.id.is_some())
        .collect();
    let changed = |state: &State| -> (State, Vec<TextEdit>) {
        let text = String::from_utf16_lossy(&state.text);
        let parsed = parse(&text, &state.hidden);
        let edits = known.edits(koil, &parsed, &added);
        let edits = merge(koil, sizes, &text, &parsed, &edits).edits;
        (state.edited(&edits), edits)
    };
    let last = (now.edited(merged), merged.to_vec());

    // The `base` of a step that changes nothing any more is that of the text
    // before it then.
    let mut base = None;
    let mut undo = Vec::new();
    let (mut at, mut after) = (now.clone(), last.clone());
    for s in steps.undo.iter().rev() {
        if !at.has(s.start, &s.inserted) {
            return None;
        }
        at = at.with(
            s.start,
            s.start + utf16_len(&s.inserted),
            &s.removed,
            &s.removed_hidden,
        );
        let older = changed(&at);
        base = base.or(s.base);
        if let Some(made) = step(&older.0, &after.0, past(s.cursor, &older.1)) {
            undo.push(Step {
                base: base.take(),
                ..made
            });
        }
        after = older;
    }
    let first = base.take();
    let mut redo = Vec::new();
    let (mut at, mut after) = (now, last);
    for s in steps.redo.iter().rev() {
        if !at.has(s.start, &s.removed) {
            return None;
        }
        at = at.with(
            s.start,
            s.start + utf16_len(&s.removed),
            &s.inserted,
            &s.inserted_hidden,
        );
        let newer = changed(&at);
        base = s.base.or(base);
        if let Some(made) = step(&after.0, &newer.0, past(s.cursor, &after.1)) {
            redo.push(Step {
                base: base.take(),
                ..made
            });
        }
        after = newer;
    }
    undo.reverse();
    redo.reverse();
    Some(Steps {
        undo,
        redo,
        base: first,
    })
}

impl Known {
    /// [`Known::edits`], of the text the listing has now.
    pub fn edits_now(&self, koil: &Koil, parsed: &Parsed, added: &[Entry]) -> Vec<Edit> {
        self.edits(koil, parsed, &added.iter().collect::<Vec<_>>())
    }

    /// What changed on disk as edits to the listing read as `parsed`, one
    /// the user had or will have: what's gone goes, what's renamed there
    /// is, where they didn't rename it themselves, and `added` comes.
    fn edits(&self, koil: &Koil, parsed: &Parsed, added: &[&Entry]) -> Vec<Edit> {
        let zipped: HashSet<usize> = parsed.zipped.iter().map(|zipped| zipped.entry).collect();
        let mut edits = Vec::new();
        let mut has = HashSet::new();
        for entry in &parsed.entries {
            let Some((id, was)) = entry.id.and_then(|id| Some((id, self.0.get(&id)?))) else {
                continue;
            };
            has.insert(id.plain());
            let Some(meta) = koil.metadata(id) else {
                edits.push(Edit::Remove(entry.clone()));
                continue;
            };
            // Else it's where the user put it.
            if !was.listed || was.name.as_deref() != entry.name.to_str() {
                continue;
            }
            let name = koil.path_of(id).and_then(|path| koil.relative(path));
            match name {
                Some(name) if koil.is_listed(id) => {
                    let same = was.name.as_ref() == Some(&shown_name(&name));
                    if !same || was.is_dir.is_some_and(|was| was != meta.is_dir) {
                        let to = Entry {
                            id: Some(id),
                            name,
                            is_dir: meta.is_dir,
                        };
                        edits.push(Edit::Change {
                            from: entry.clone(),
                            to,
                        });
                    }
                }
                _ => edits.push(Edit::Remove(entry.clone())),
            }
        }
        for &entry in added {
            if entry.id.is_some_and(|id| has.contains(&id.plain())) {
                continue;
            }
            // The new entry the user wrote, which is on disk now.
            let name = shown_name(&entry.name);
            let written = (parsed.entries.iter().enumerate()).find(|(i, e)| {
                e.id.is_none()
                    && e.is_dir == entry.is_dir
                    && e.name.to_str() == Some(&name)
                    && !zipped.contains(i)
            });
            edits.push(match written {
                Some((_, from)) => Edit::Change {
                    from: from.clone(),
                    to: entry.clone(),
                },
                None => Edit::Add(entry.clone()),
            });
        }
        edits
    }
}

#[cfg(test)]
mod tests;
