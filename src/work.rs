//! What may take long, run on a thread of its own while the window keeps
//! drawing: what the user waits for (see `run`), an apply, and reading a
//! share's folder (see remote.rs), which can take minutes once its server is
//! gone; and what they don't (see `Newest`), the preview pane's.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::Hash;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use crate::ffi;

/// Work running on a thread of its own, which `ffi::wait_for_work` waits
/// for: whether it's done (or its thread panicked).
pub struct Work(Arc<AtomicBool>);

impl Work {
    pub fn done(&self) -> bool {
        self.0.load(Ordering::Acquire)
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
const BLOCKS_FOR: Duration = Duration::from_millis(50);

/// Runs `job` on a thread of its own, and gives what it returns. It first
/// waits for it a moment (`BLOCKS_FOR`), and then in an event loop of its
/// own (`ffi::wait_for_work`): the window draws, and Qt's timers and
/// signals run (which mustn't change what the job is changing: see
/// `Koil::waiting`), but the user's input is dropped, unless `stoppable`,
/// where Esc stops waiting, and then it gives None: the job runs on, and
/// what it gives is dropped. None too if the job panicked. On the web,
/// which has no threads, it runs `job` itself.
pub fn run<T: Send + 'static>(
    stoppable: bool,
    job: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    if cfg!(target_os = "emscripten") {
        return Some(job());
    }
    let work = Work(Arc::new(AtomicBool::new(false)));
    let done = Done(work.0.clone());
    let (send, result) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let _done = done;
        let _ = send.send(job());
    });
    match result.recv_timeout(BLOCKS_FOR) {
        Ok(result) => return Some(result),
        Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        Err(mpsc::RecvTimeoutError::Timeout) => {}
    }
    // Also when the app quits while it waits, unless it can be stopped:
    // an apply always ends, and its undo history is kept.
    if !ffi::wait_for_work(&work, stoppable) && stoppable {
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
