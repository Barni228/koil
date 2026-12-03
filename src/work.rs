//! What may take long, run on a thread of its own while the window keeps
//! drawing (see `run`): an apply, and reading a share's folder (see
//! remote.rs), which can take minutes once its server is gone.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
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
