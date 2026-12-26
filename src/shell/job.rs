//! What a command and all it starts are in, to stop them (see `Job`).

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use std::ptr::null;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    /// Has a process started suspended run. It isn't documented, but what
    /// is needs its thread's handle, which `Command` doesn't give (its
    /// `main_thread_handle` isn't stable yet), and looking for that among
    /// all of the system's took 45 ms.
    fn NtResumeProcess(process: HANDLE) -> i32;
}

/// A job a command runs in, as does all it starts, whoever starts it: so all
/// of it can be stopped. `taskkill /T`, which goes by each process's parent,
/// left what Git Bash's programs start (its runtime starts a program from a
/// copy of itself, which is gone by then), and took 0.3 s. Dropped, what's
/// still in it runs on (`start notepad`).
///
/// Nothing may leave it (`JOB_OBJECT_LIMIT_BREAKAWAY_OK`): Git Bash's
/// runtime has all it starts leave a job that lets it.
#[derive(Debug)]
pub struct Job(OwnedHandle);

impl Job {
    /// Starts `command` in a job of its own, with no console window.
    pub fn spawn(command: &mut Command) -> io::Result<(Child, Job)> {
        // SAFETY: neither a name nor who may use it is given.
        let job = unsafe { CreateJobObjectW(null(), null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: it's open, and nothing else closes it.
        let job = Job(unsafe { OwnedHandle::from_raw_handle(job) });
        // It only starts once it's in the job, so all it starts is.
        command.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        let mut child = command.spawn()?;
        let process = child.as_raw_handle();
        // SAFETY: both are open.
        let failed = unsafe {
            if AssignProcessToJobObject(job.0.as_raw_handle(), process) == 0 {
                Some(io::Error::last_os_error())
            } else if NtResumeProcess(process) < 0 {
                Some(io::Error::other("it doesn't start"))
            } else {
                None
            }
        };
        if let Some(err) = failed {
            let _ = child.kill();
            return Err(err);
        }
        Ok((child, job))
    }

    /// Ends all that's in it, at once.
    pub fn end(&self) {
        // SAFETY: the job is open. It fails only if there's no right to.
        unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
    }
}
