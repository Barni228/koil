//! What may take long, run on a thread of its own while the window keeps
//! drawing: what the user waits for (see `run`), an apply, and reading the
//! listing (a pattern's walk, or a share's folder, see remote.rs, which can
//! take minutes once its server is gone); and what they don't (see
//! `Newest`), reading it again as it changes, the preview pane's and the
//! listing's problems.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::Hash;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use koil_core::Progress;

use crate::ffi;

/// What Esc does while `run` waits for a job.
#[derive(Clone)]
pub enum OnEsc {
    /// Stops waiting for it: it runs on, as it only reads, and what it
    /// gives is dropped.
    Leave,
    /// Has the job stop, which changes the disk, as soon as it can, and
    /// waits until it did, for what it gives.
    Stop(Arc<Progress>),
}

/// Work running on a thread of its own, which `ffi::wait_for_work` waits
/// for: whether it's done (or its thread panicked), and what Esc does.
pub struct Work {
    done: Arc<AtomicBool>,
    on_esc: OnEsc,
}

impl Work {
    pub fn done(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }

    /// What Esc does (see `OnEsc`). Whether to stop waiting.
    pub fn stop(&self) -> bool {
        match &self.on_esc {
            OnEsc::Leave => true,
            OnEsc::Stop(progress) => {
                progress.stop();
                false
            }
        }
    }
}

/// Sets the work done once its thread is, also if it panicked, so nothing
/// waits for it forever.
struct Done(Arc<AtomicBool>);

impl Drop for Done {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// How long `run` waits for the work as Qt's thread waits for anything,
/// without drawing: most of it is done by then, and no event comes in
/// meanwhile (see `run`).
pub const BLOCKS_FOR: Duration = Duration::from_millis(50);

/// `BLOCKS_FOR` for reading this computer's disks, which a server that's
/// gone can't hold up: longer, as what's typed before the event loop runs
/// comes in after it's read, where the loop drops it, and a pattern's walk
/// of a home dir takes most of it.
pub const READS_FOR: Duration = Duration::from_millis(500);

/// Runs `job` on a thread of its own, and gives what it returns. It first
/// waits for it for `moment` (like `BLOCKS_FOR`), and then in an event loop
/// of its own (`ffi::wait_for_work`): the window draws, and Qt's timers and
/// signals run (which mustn't change what the job is changing: see
/// `Koil::waiting`), but the user's input is dropped, but Esc, which does
/// what `on_esc` says: None if it stopped waiting. None too if the job
/// panicked. On the web, which has no threads, it runs `job` itself.
pub fn run<T: Send + 'static>(
    moment: Duration,
    on_esc: OnEsc,
    job: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    if cfg!(target_os = "emscripten") {
        return Some(job());
    }
    let work = Work {
        done: Arc::new(AtomicBool::new(false)),
        on_esc,
    };
    let done = Done(work.done.clone());
    let (send, result) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let _done = done;
        let _ = send.send(job());
    });
    match result.recv_timeout(moment) {
        Ok(result) => return Some(result),
        Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        Err(mpsc::RecvTimeoutError::Timeout) => {}
    }
    // Also when the app quits while it waits, unless it only reads: an
    // apply always ends, and its undo history is kept.
    if !ffi::wait_for_work(&work) && matches!(work.on_esc, OnEsc::Leave) {
        return None;
    }
    result.recv().ok()
}

/// Runs jobs on threads of their own, where only the newest one matters, as
/// what asked for the others has moved on (a preview of what the cursor is
/// on): at most `MOST` at once, and of those asked for meanwhile only the
/// last, once one is done, so however many are asked for, they don't pile
/// up. Each `lane` has its own, so what waits for one share's server, which
/// nothing can stop, holds up nothing else.
pub struct Newest<L, const MOST: usize>(Arc<Mutex<HashMap<L, Lane>>>);

/// What runs in a lane of `Newest`, and what waits to.
#[derive(Default)]
struct Lane {
    running: usize,
    next: Option<Job>,
}

type Job = Box<dyn FnOnce() + Send>;

impl<L, const MOST: usize> Default for Newest<L, MOST> {
    fn default() -> Self {
        Newest(Arc::default())
    }
}

impl<L: Clone + Eq + Hash + Send + 'static, const MOST: usize> Newest<L, MOST> {
    /// Runs `job` (see `run`), and waits for what it gives for `moment`, as
    /// most are done by then; else `give` gets it, on the job's thread, unless
    /// another took its place.
    pub fn run_for<T: Send + 'static>(
        &self,
        moment: Duration,
        lane: L,
        job: impl FnOnce() -> T + Send + 'static,
        give: impl FnOnce(T) + Send + 'static,
    ) -> Option<T> {
        // With no room in it, what's sent is either taken, or given back.
        let (send, result) = mpsc::sync_channel(0);
        self.run(lane, move || {
            if let Err(mpsc::SendError(late)) = send.send(job()) {
                give(late);
            }
        });
        result.recv_timeout(moment).ok()
    }

    /// Runs `job` in `lane`: now, or if `MOST` are running there, once one
    /// is done, unless another is asked for before, which takes its place.
    pub fn run(&self, lane: L, job: impl FnOnce() + Send + 'static) {
        let mut lanes = self.0.lock().unwrap();
        let there = lanes.entry(lane.clone()).or_default();
        if there.running >= MOST {
            there.next = Some(Box::new(job));
            return;
        }
        there.running += 1;
        drop(lanes);
        let lanes = Arc::clone(&self.0);
        thread::spawn(move || {
            let mut job: Job = Box::new(job);
            loop {
                // One that panics mustn't keep its place forever.
                let _ = catch_unwind(AssertUnwindSafe(job));
                let mut lanes = lanes.lock().unwrap();
                let Entry::Occupied(mut there) = lanes.entry(lane.clone()) else {
                    return;
                };
                match there.get_mut().next.take() {
                    Some(next) => job = next,
                    None if there.get().running > 1 => {
                        there.get_mut().running -= 1;
                        return;
                    }
                    None => {
                        there.remove();
                        return;
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::*;

    /// A job that says it started, and then waits to be let go.
    fn held(
        name: &'static str,
        started: &Sender<&'static str>,
    ) -> (impl FnOnce() + use<>, Sender<()>) {
        let (started, (let_go, held)) = (started.clone(), channel::<()>());
        let job = move || {
            started.send(name).unwrap();
            let _ = held.recv();
        };
        (job, let_go)
    }

    fn next(started: &Receiver<&'static str>) -> &'static str {
        started.recv_timeout(Duration::from_secs(10)).unwrap()
    }

    /// Nothing more starts (for a moment).
    fn none(started: &Receiver<&'static str>) {
        let more = started.recv_timeout(Duration::from_millis(100));
        assert_eq!(more, Err(mpsc::RecvTimeoutError::Timeout));
    }

    /// Esc leaves what only reads to itself, and has what changes the disk
    /// stop, which is waited for still.
    #[test]
    fn esc_stops() {
        let work = |on_esc| Work {
            done: Arc::default(),
            on_esc,
        };
        assert!(work(OnEsc::Leave).stop());
        let progress = Arc::new(Progress::default());
        let work = work(OnEsc::Stop(progress.clone()));
        assert!(!progress.is_stopping());
        assert!(!work.stop() && !work.done());
        assert!(progress.is_stopping());
    }

    /// Of many asked for while as many as can run do, only the last runs,
    /// and a lane that's held up holds up no other.
    #[test]
    fn newest_only() {
        let newest = Newest::<&str, 2>::default();
        let (started, starts) = channel();
        let ((a, a_go), (b, b_go)) = (held("a", &started), held("b", &started));
        newest.run("share", a);
        assert_eq!(next(&starts), "a");
        newest.run("share", b);
        assert_eq!(next(&starts), "b");
        // More than run at once.
        let mut waiting = Vec::new();
        for name in ["c", "d", "e"] {
            let (job, go) = held(name, &started);
            newest.run("share", job);
            waiting.push(go);
        }
        none(&starts);
        // Another lane isn't held up.
        let (other, other_go) = held("other", &started);
        newest.run("disk", other);
        assert_eq!(next(&starts), "other");
        // Once one is done, the last one asked for runs, and no other.
        a_go.send(()).unwrap();
        assert_eq!(next(&starts), "e");
        b_go.send(()).unwrap();
        none(&starts);
        waiting.pop().unwrap().send(()).unwrap();
        other_go.send(()).unwrap();
        // Nothing is kept of a lane where nothing runs, and it runs again.
        let start = std::time::Instant::now();
        while !newest.0.lock().unwrap().is_empty() {
            assert!(start.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(1));
        }
        let (again, _) = held("again", &started);
        newest.run("share", again);
        assert_eq!(next(&starts), "again");
    }

    /// What a job gives comes at once if it's soon done, else later, and
    /// never twice, nor not at all.
    #[test]
    fn newest_waited_for() {
        let newest = Newest::<(), 1>::default();
        let (late, lates) = channel();
        let run = |moment: u64, name: &'static str, wait: Box<dyn FnOnce() + Send>| {
            let late = late.clone();
            let job = move || {
                wait();
                name
            };
            let give = move |name| late.send(name).unwrap();
            newest.run_for(Duration::from_millis(moment), (), job, give)
        };
        assert_eq!(run(10_000, "soon", Box::new(|| {})), Some("soon"));
        let ((started, starts), (let_go, held)) = (channel(), channel::<()>());
        let wait = move || {
            started.send("late").unwrap();
            held.recv().unwrap();
        };
        assert_eq!(run(1, "late", Box::new(wait)), None);
        // Once it runs, the next waits for it to be done, and the one after
        // that takes its place.
        assert_eq!(next(&starts), "late");
        assert_eq!(run(1, "dropped", Box::new(|| {})), None);
        assert_eq!(run(1, "last", Box::new(|| {})), None);
        none(&lates);
        let_go.send(()).unwrap();
        assert_eq!(next(&lates), "late");
        assert_eq!(next(&lates), "last");
        none(&lates);
        // Whichever it is, as close as it gets.
        for _ in 0..50 {
            let wait = || thread::sleep(Duration::from_millis(5));
            match run(5, "either", Box::new(wait)) {
                Some(name) => assert_eq!(name, "either"),
                None => assert_eq!(next(&lates), "either"),
            }
        }
        none(&lates);
    }

    /// One that panics lets the next run.
    #[test]
    fn newest_after_a_panic() {
        let newest = Newest::<(), 1>::default();
        let (started, starts) = channel();
        let (panics, go) = channel::<()>();
        newest.run((), move || {
            let _ = go.recv();
            panic!("as a test");
        });
        let (next_one, _) = held("next", &started);
        newest.run((), next_one);
        none(&starts);
        drop(panics);
        assert_eq!(next(&starts), "next");
    }
}
