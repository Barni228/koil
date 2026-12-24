//! What words being typed are found in (see `Koil.find`): the dir walked
//! once (`koil_core::FindIndex`), on a thread of its own, from when words are
//! about to be typed (Space f, see `Indexes::prepare`), so each key matches
//! them against what it walked rather than walking the dir again: a home
//! dir's walk took a third of a second, and as each key stopped the last
//! one's, nothing showed until the user stopped typing for that long.
//!
//! It's what was on disk when it was walked, so it's walked again when words
//! are about to be typed again, unless it was just walked and nothing is
//! told to have changed on disk since (see `changed`); until that's done, the
//! one walked before is used, and then what was found from it is found again
//! (`prepare`'s `done`). Enter walks the dir, as ever.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use koil_core::{FindIndex, Settings};

/// The walks of what words are found in, the last one only, which its
/// clones share.
#[derive(Default, Clone)]
pub struct Indexes(Arc<(Mutex<State>, Condvar)>);

#[derive(Default)]
struct State {
    /// The last walk done, of what, and when it started.
    done: Option<(Key, Arc<FindIndex>, Instant)>,
    /// What's being walked, what stops it, and when it started.
    walking: Option<(Key, Arc<AtomicBool>, Instant)>,
    /// When something was last told to be made, renamed or deleted on disk:
    /// a walk that started before may not have it.
    changed: Option<Instant>,
    /// What couldn't be walked (a dir that isn't one, or one with more
    /// paths than a pattern can search): words there are found walking it at
    /// each key, which says why.
    failed: Option<Key>,
}

/// What a walk is of: the dir, as the path field has it, and the settings
/// that change what it has.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    dir: String,
    show_hidden: bool,
    respect_gitignore: bool,
    find_skip: Vec<String>,
}

impl Key {
    fn new(dir: &str, settings: &Settings) -> Key {
        Key {
            dir: dir.to_string(),
            show_hidden: settings.show_hidden,
            respect_gitignore: settings.respect_gitignore,
            find_skip: settings.find_skip.clone(),
        }
    }
}

/// What words are found in, see `Indexes::get`.
pub enum Found {
    /// The walk of their dir.
    Index(Arc<FindIndex>),
    /// The dir couldn't be walked once: they're found walking it.
    Walk,
    /// It was stopped meanwhile.
    Stopped,
}

/// How long a walk is used before words about to be typed walk it again: it's
/// of no use to walk it again each time Space f is pressed.
const FRESH: Duration = Duration::from_secs(5);

/// How often `get` looks at whether to stop, while it waits for a walk.
const LOOKS_EVERY: Duration = Duration::from_millis(10);

impl Indexes {
    /// Has `dir` (as the path field has it) walked for words with `settings`,
    /// with `koil` (which reads it as `Koil::find` does), on a thread, unless
    /// it's being walked, or was walked in the last `FRESH`. A walk of it done
    /// before is used meanwhile, and once this one's done, `done` is called,
    /// if it took that one's place. On the web, which has no threads, it's
    /// walked when it's first needed then (see `get`).
    pub fn prepare(
        &self,
        koil: Arc<koil_core::Koil>,
        dir: &str,
        settings: &Settings,
        done: impl FnOnce() + Send + 'static,
    ) {
        let key = Key::new(dir, settings);
        let mut state = self.0.0.lock().unwrap();
        if cfg!(target_os = "emscripten") {
            (state.done, state.failed) = (None, None);
            return;
        }
        let changed = state.changed;
        let has_all = |started: Instant| changed.is_none_or(|at| at < started);
        let fresh = |(walked, _, started): &(Key, _, Instant)| {
            *walked == key && started.elapsed() < FRESH && has_all(*started)
        };
        let walking = (state.walking.as_ref())
            .is_some_and(|(walked, _, started)| *walked == key && has_all(*started));
        if !walking && !state.done.as_ref().is_some_and(fresh) {
            self.walk(&mut state, koil, key, settings.clone(), done);
        }
    }

    /// Something was made, renamed or deleted on disk (by Koil, or as the
    /// watcher tells): the walks from before are used only until words are
    /// about to be typed again, however soon that is.
    pub fn changed(&self) {
        self.0.0.lock().unwrap().changed = Some(Instant::now());
    }

    /// What words are found in, in `dir` (as the path field has it) with
    /// `settings`: the last walk of it done, else the one walking it once it's
    /// done (walking it if none is), until `stop`.
    pub fn get(
        &self,
        koil: &Arc<koil_core::Koil>,
        dir: &str,
        settings: &Settings,
        stop: &AtomicBool,
    ) -> Found {
        let key = Key::new(dir, settings);
        let (lock, walked) = &*self.0;
        let mut state = lock.lock().unwrap();
        if cfg!(target_os = "emscripten") {
            return walk_here(&mut state, koil, key, settings.clone(), stop);
        }
        loop {
            if let Some((_, index, _)) = state.done.as_ref().filter(|(k, ..)| *k == key) {
                return Found::Index(Arc::clone(index));
            }
            if state.failed.as_ref() == Some(&key) {
                return Found::Walk;
            }
            if stop.load(Ordering::Relaxed) {
                return Found::Stopped;
            }
            if state.walking.as_ref().is_none_or(|(k, ..)| *k != key) {
                let koil = Arc::clone(koil);
                self.walk(&mut state, koil, key.clone(), settings.clone(), || {});
            }
            state = walked.wait_timeout(state, LOOKS_EVERY).unwrap().0;
        }
    }

    /// Walks `key`'s dir on a thread, stopping what's walked meanwhile, and
    /// calls `done` once it's done, if it took the place of one of it.
    fn walk(
        &self,
        state: &mut MutexGuard<State>,
        koil: Arc<koil_core::Koil>,
        key: Key,
        settings: Settings,
        done: impl FnOnce() + Send + 'static,
    ) {
        let stop = Arc::new(AtomicBool::new(false));
        let started = Instant::now();
        let walk = (key.clone(), Arc::clone(&stop), started);
        if let Some((_, before, _)) = state.walking.replace(walk) {
            before.store(true, Ordering::Relaxed);
        }
        let shared = Arc::clone(&self.0);
        thread::spawn(move || {
            let index = koil.find_index(&key.dir, settings, Arc::clone(&stop));
            drop(koil);
            let (lock, walked) = &*shared;
            let mut state = lock.lock().unwrap();
            // Another took its place.
            if !state
                .walking
                .as_ref()
                .is_some_and(|(_, s, _)| Arc::ptr_eq(s, &stop))
            {
                return;
            }
            state.walking = None;
            let again = state.done.as_ref().is_some_and(|(k, ..)| *k == key);
            match index {
                Ok(index) => {
                    state.failed = state.failed.take().filter(|failed| *failed != key);
                    state.done = Some((key, Arc::new(index), started));
                }
                Err(_) => state.failed = Some(key),
            }
            walked.notify_all();
            drop(state);
            if again {
                done();
            }
        });
    }
}

/// `get` on the web, which has no threads: the last walk done, else one now.
fn walk_here(
    state: &mut State,
    koil: &koil_core::Koil,
    key: Key,
    settings: Settings,
    stop: &AtomicBool,
) -> Found {
    if let Some((_, index, _)) = state.done.as_ref().filter(|(k, ..)| *k == key) {
        return Found::Index(Arc::clone(index));
    }
    if state.failed.as_ref() == Some(&key) {
        return Found::Walk;
    }
    if stop.load(Ordering::Relaxed) {
        return Found::Stopped;
    }
    let started = Instant::now();
    match koil.find_index(&key.dir, settings, Arc::default()) {
        Ok(index) => {
            let index = Arc::new(index);
            state.done = Some((key, Arc::clone(&index), started));
            Found::Index(index)
        }
        Err(_) => {
            state.failed = Some(key);
            Found::Walk
        }
    }
}

#[cfg(test)]
mod tests;
