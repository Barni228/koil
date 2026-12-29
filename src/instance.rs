//! One Koil at a time (see docs/launch.md, Running Koil): the command line
//! hands what it asks for (a `cli::Start`, as a line of JSON) to the Koil
//! running already, on a local socket only the user's processes reach,
//! which opens it in a window (native.cpp's `RequestServer`) and answers,
//! at once, or as the window closes if the command line waits (`-w`,
//! `-p`). With none running, it starts one apart first, unless this
//! process should be the app itself. A lock says which Koil that is (see
//! `Place`), so two started at once don't both take the socket.

use std::fs::File;
use std::io::{self, BufRead, BufReader, IsTerminal, Write};
#[cfg(windows)]
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::ExitStatus;
#[cfg(unix)]
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::cli::{self, Args, Start};

/// What the Koil running answers: for `-p`, the scratchpad's text as the
/// window closed; or why it couldn't open what was asked. To a command
/// line that waits, first a line that's only `taken`, as its window opens.
#[derive(Debug, Default, Deserialize)]
struct Answer {
    #[serde(default)]
    taken: bool,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

/// What became of a request (see `ask`).
#[derive(Debug)]
enum Asked {
    Answered(Answer),
    /// Koil quit before it took it (its last window had closed), so nothing
    /// came of it, and it's another Koil's to take.
    NotTaken,
}

/// How long the Koil running, or one started apart, has to listen.
const STARTING: Duration = Duration::from_secs(15);
/// How often one that doesn't listen yet is tried again.
const POLL: Duration = Duration::from_millis(20);
/// How many Koils that quit as they're asked are followed by another.
const TRIES: usize = 5;

/// The socket the Koil running listens on, as QLocalServer takes it: on
/// Unix a path, in a dir of the user's (macOS's temp dir for the user,
/// else `XDG_RUNTIME_DIR`, or the temp dir with the user's ID); on Windows
/// a pipe's name, with the user's. A debug build has its own, so
/// `cargo run` doesn't reach the Koil installed.
pub fn name() -> String {
    let file = if cfg!(debug_assertions) {
        "koil-dev"
    } else {
        "koil"
    };
    #[cfg(unix)]
    {
        // SAFETY: getuid always succeeds.
        let uid = unsafe { libc::getuid() };
        user_dir()
            .join(format!("{file}-{uid}.sock"))
            .to_string_lossy()
            .into_owned()
    }
    #[cfg(windows)]
    {
        let user = std::env::var("USERNAME").unwrap_or_default();
        format!("{file}-{user}")
    }
}

/// macOS's temp dir for the user (`/var/folders/…/T`), as confstr gives
/// it: `TMPDIR` is it too, but a shell may change it.
#[cfg(target_os = "macos")]
fn user_dir() -> std::path::PathBuf {
    use std::os::unix::ffi::OsStringExt;

    let mut buf = vec![0u8; 1024];
    // SAFETY: `buf` is as long as said.
    let len = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    if len == 0 || len > buf.len() {
        return std::env::temp_dir();
    }
    buf.truncate(len - 1); // its NUL
    std::ffi::OsString::from_vec(buf).into()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn user_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(std::env::temp_dir)
}

/// The file `kind`'s lock is on: beside the socket on Unix, and on Windows,
/// where that's no file, in the user's temp dir.
fn lock_path(kind: &str) -> PathBuf {
    let path = format!("{}.{kind}", name());
    match cfg!(windows) {
        true => std::env::temp_dir().join(path),
        false => path.into(),
    }
}

/// `path`'s lock, which the system lets go of with the process, however it
/// ends; none while another process has it.
fn lock(path: &Path) -> io::Result<Option<File>> {
    let file = (File::options().create(true).truncate(false))
        .write(true)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(err)) => Err(err),
    }
}

/// Being the Koil that listens: held from before it does until it stops
/// (as it quits), so the command line can tell one that can't be reached
/// for a moment (it's starting, quitting, or has too many asking at once)
/// from none. And only it takes away the socket a Koil that crashed left:
/// another Koil's, still used, would be gone too.
#[derive(Debug)]
pub struct Place(#[allow(dead_code)] Option<File>);

impl Place {
    /// None if another Koil has it. A lock the system can't give (a dir
    /// that can't be written) doesn't keep Koil from listening.
    fn take() -> Option<Place> {
        Place::at(&lock_path("lock"))
    }

    fn at(path: &Path) -> Option<Place> {
        match lock(path) {
            Ok(None) => None,
            Ok(file) => Some(Place(file)),
            Err(_) => Some(Place(None)),
        }
    }
}

#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;
#[cfg(windows)]
type Stream = std::fs::File;

/// The Koil running, if one listens.
fn connect() -> Option<Stream> {
    #[cfg(unix)]
    {
        // A socket a Koil that crashed left refuses.
        Stream::connect(name()).ok()
    }
    #[cfg(windows)]
    {
        const ERROR_PIPE_BUSY: i32 = 231;
        let pipe = format!(r"\\.\pipe\{}", name());
        // Busy: every instance of the pipe taken, for a moment.
        for _ in 0..100 {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&pipe)
            {
                Ok(file) => return Some(file),
                Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(_) => return None,
            }
        }
        None
    }
}

/// Asks the Koil at the other end of `stream` to open `start`, and waits
/// for its answer: at once, or as the window closes.
fn ask(mut stream: Stream, start: &Start) -> io::Result<Asked> {
    #[cfg(windows)]
    let_to_front(&stream);
    let mut line = serde_json::to_vec(start)?;
    line.push(b'\n');
    if stream
        .write_all(&line)
        .and_then(|()| stream.flush())
        .is_err()
    {
        return Ok(Asked::NotTaken);
    }
    let mut answers = BufReader::new(stream);
    let mut taken = false;
    loop {
        let mut line = String::new();
        // One that quit ends it, or on Windows breaks the pipe.
        let read = answers.read_line(&mut line);
        if line.is_empty() && !taken {
            return Ok(Asked::NotTaken);
        }
        read?;
        if line.is_empty() {
            return Err(quit_early());
        }
        let answer: Answer = serde_json::from_str(&line)?;
        if !answer.taken {
            return Ok(Asked::Answered(answer));
        }
        taken = true;
    }
}

/// Lets the Koil at the other end of `stream` bring its window to the front.
/// Windows lets only the program in front do that, or one it started, as
/// this is by the terminal; what it asks for opened behind the terminal.
#[cfg(windows)]
fn let_to_front(stream: &Stream) {
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

    if let Some(koil) = server_of(stream) {
        // SAFETY: it only gives a process the right this one has, if any.
        unsafe { AllowSetForegroundWindow(koil) };
    }
}

/// The process at the other end of the pipe `stream`, which made it.
#[cfg(windows)]
fn server_of(stream: &Stream) -> Option<u32> {
    use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;

    let mut id = 0;
    // SAFETY: the pipe is open, and `id` is there to write in.
    let told = unsafe { GetNamedPipeServerProcessId(stream.as_raw_handle(), &mut id) };
    (told != 0).then_some(id)
}

fn quit_early() -> io::Error {
    io::Error::new(io::ErrorKind::UnexpectedEof, "Koil quit before it answered")
}

/// What this process is, once it has read its command line.
pub enum Role {
    /// Done: another Koil opened what it was asked for.
    Done,
    /// Koil, which listens if it has the place to.
    Koil(Option<Place>),
}

/// Hands what the command line `args` asks for to the Koil running, or to
/// one it starts apart, and prints `-p`'s text; then this process is done.
/// Or it should be Koil: with `--foreground` (or `--serve`, which the
/// command line started), or with none running when nothing waits for it to
/// return, as when Finder, the Dock or Explorer start Koil (not from a
/// terminal, nor the `koil` command, nor `-w` or `-p`), or if the one
/// started apart didn't answer. It exits if the Koil asked says it can't.
pub fn hand_over(args: &Args) -> Role {
    #[cfg(windows)]
    if args.from_cli {
        keep_handles();
    }
    if args.foreground {
        // A Koil that runs already takes the requests.
        return Role::Koil(match connect() {
            Some(_) => None,
            None => Place::take(),
        });
    }
    if args.serve {
        // Another Koil came first, which the command line finds.
        return Place::take().map_or(Role::Done, |place| Role::Koil(Some(place)));
    }
    let start = args.start();
    let apart = start.wait || args.from_cli || from_terminal();
    for _ in 0..TRIES {
        let stream = match reach(apart) {
            Ok(Reached::Koil(stream)) => stream,
            Ok(Reached::None(place)) => return Role::Koil(Some(place)),
            Err(err) => {
                cli::attach_console();
                eprintln!("koil: couldn't start Koil apart ({err}), so it runs here");
                return Role::Koil(None);
            }
        };
        match ask(stream, &start) {
            Ok(Asked::NotTaken) => {}
            Ok(Asked::Answered(answer)) => {
                finish(Ok(answer), &start);
                return Role::Done;
            }
            Err(err) => {
                finish(Err(err), &start);
                return Role::Done;
            }
        }
    }
    finish(Err(quit_early()), &start);
    Role::Done
}

/// What `reach` found.
enum Reached {
    Koil(Stream),
    /// None runs, and this process has the place to be it.
    None(Place),
}

/// Reaches the Koil running, or else one it starts apart, or without
/// `apart`, takes the place for this process. Only one command line at a
/// time starts a Koil (a lock of its own), so the others wait for the one
/// it starts, rather than each starting one. While a Koil has the place but
/// can't be reached, it waits: that one is starting, quitting, or has more
/// asking it at once than the system keeps waiting.
fn reach(apart: bool) -> io::Result<Reached> {
    let until = Instant::now() + STARTING;
    let mut starting = None;
    let mut child: Option<Apart> = None;
    loop {
        if let Some(stream) = connect() {
            return Ok(Reached::Koil(stream));
        }
        if starting.is_none() {
            // A lock that can't be had is as if it was.
            starting = lock(&lock_path("starting"))
                .map(|file| file.map(Some))
                .unwrap_or(Some(None));
        } else {
            let quit = child.as_mut().map(Apart::try_wait).transpose()?.flatten();
            // One that quit without an error found another in its place.
            if let Some(status) = quit.filter(|status| !status.success()) {
                return Err(io::Error::other(format!("it quit, {status}")));
            }
            if (child.is_none() || quit.is_some())
                && let Some(place) = Place::take()
            {
                if !apart {
                    return Ok(Reached::None(place));
                }
                drop(place);
                child = Some(start_apart()?);
            }
        }
        if Instant::now() > until {
            return Err(io::Error::other("it didn't listen"));
        }
        thread::sleep(POLL);
    }
}

/// Whether Koil was started from a terminal, which waits for it: stdin,
/// stdout or stderr is one, or on Windows the program that started Koil
/// has a console (see `parent_console`).
fn from_terminal() -> bool {
    let std = io::stdin().is_terminal() || io::stdout().is_terminal() || io::stderr().is_terminal();
    #[cfg(windows)]
    let std = std || parent_console();
    std
}

/// Whether the program that started Koil has a console, as a shell in a
/// terminal has (cmd, PowerShell, bash in Windows Terminal or VS Code), and
/// Explorer hasn't. A release build is a GUI app, which gets no console of
/// its own, so its stdin, stdout and stderr are no terminal's even there:
/// Koil ran in the command's process, and bash, which waits for any
/// program, waited until Koil quit. Told by attaching to that console for
/// a moment; attaching makes it stdin, stdout and stderr, which are put
/// back as they were, so `cli::attach_console` still finds none.
#[cfg(windows)]
fn parent_console() -> bool {
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, FreeConsole, GetStdHandle, STD_ERROR_HANDLE,
        STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
    };

    let kinds = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];
    // SAFETY: these only read and set the process's console and its
    // standard handles; it has no console of its own here (a debug build,
    // which has, fails to attach, and is told by `is_terminal` above).
    unsafe {
        let handles = kinds.map(|kind| GetStdHandle(kind));
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return false;
        }
        FreeConsole();
        for (kind, handle) in kinds.into_iter().zip(handles) {
            SetStdHandle(kind, handle);
        }
    }
    true
}

/// Keeps this process's stdin, stdout and stderr from the programs it
/// starts (`:!` commands, in a Koil the `koil` command started that runs
/// here, as it couldn't start one apart; that has no handles at all, see
/// `spawn_apart`). Windows gives a program every handle that can be
/// inherited, not only the stdin, stdout and stderr it's given, and a
/// pipe (the `koil` command's, or `| sort`'s) isn't done until every
/// program that has it ends.
#[cfg(windows)]
fn keep_handles() {
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };

    for kind in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: only the handle's flag changes; for none (a GUI app's
        // stdout, unless it was given one) it fails, as it may.
        unsafe { SetHandleInformation(GetStdHandle(kind), HANDLE_FLAG_INHERIT, 0) };
    }
}

/// Prints what the Koil asked answered for `start`: `-p`'s text, or why
/// it couldn't (then exits).
fn finish(answer: io::Result<Answer>, start: &Start) {
    let why = match answer {
        Ok(Answer {
            error: Some(why), ..
        }) => why,
        Ok(answer) => {
            if start.print {
                cli::print_scratchpad(&answer.text.unwrap_or_default());
            }
            return;
        }
        Err(err) => err.to_string(),
    };
    cli::attach_console();
    eprintln!("koil: {why}");
    std::process::exit(1);
}

/// Koil started apart (see `start_apart`), to see whether it quit.
#[cfg(unix)]
type Apart = Child;

/// Koil started apart (see `start_apart`), or another program of its own,
/// to see whether it quit: its process.
#[cfg(windows)]
#[derive(Debug)]
pub struct Apart(OwnedHandle);

#[cfg(windows)]
impl Apart {
    /// How it quit, or none while it runs, as `Child::try_wait`.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        use std::os::windows::process::ExitStatusExt;

        use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
        use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};

        let process = self.0.as_raw_handle();
        // SAFETY: the process's handle is open while `self` is.
        match unsafe { WaitForSingleObject(process, 0) } {
            WAIT_TIMEOUT => return Ok(None),
            WAIT_OBJECT_0 => {}
            _ => return Err(io::Error::last_os_error()),
        }
        let mut code = 0;
        // SAFETY: as above, and `code` is there to write in.
        match unsafe { GetExitCodeProcess(process, &mut code) } {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(Some(ExitStatus::from_raw(code))),
        }
    }
}

/// Starts Koil apart (`--serve`: with a window only for what it's asked),
/// in a process that outlives this one, with none of its stdin, stdout and
/// stderr: it would keep a pipe (`koil -p | sort`) open, or the terminal
/// waiting. Nor in the terminal's dir, whose disk couldn't be ejected (or
/// on Windows, which couldn't be deleted) until Koil quits, whatever it
/// shows by then: what it's asked for has absolute paths.
fn start_apart() -> io::Result<Apart> {
    // Absolute, as it's looked for from there.
    let program = std::path::absolute(std::env::current_exe()?)?;
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;

        let mut command = Command::new(program);
        command
            .arg("--serve")
            .current_dir(cli::away())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // A session of its own, which the terminal's hangup doesn't reach.
        // SAFETY: setsid is async-signal-safe.
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        command.spawn()
    }
    #[cfg(windows)]
    {
        spawn_apart(&program, "--serve", &cli::away())
    }
}

/// Runs `program` with `args` (as in a command line) in `dir`, without a
/// console, and with none of this process's handles. `Command` gives what
/// it runs every handle that can be inherited, which are more than this
/// process's stdin, stdout and stderr: PowerShell gives what it runs its
/// own too, so who read the output of a PowerShell that ran `koil dir`
/// waited until the Koil started apart quit. (`CommandExt`'s
/// `inherit_handles` isn't stable yet.)
#[cfg(windows)]
pub fn spawn_apart(program: &Path, args: &str, dir: &Path) -> io::Result<Apart> {
    use std::ffi::{OsStr, OsString};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;

    use windows_sys::Win32::System::Threading::{
        CREATE_NEW_PROCESS_GROUP, CreateProcessW, DETACHED_PROCESS, PROCESS_INFORMATION,
        STARTUPINFOW,
    };

    let wide = |text: &OsStr| -> Vec<u16> { text.encode_wide().chain([0]).collect() };
    // A path has no quotes.
    let mut line = OsString::from("\"");
    line.push(program);
    line.push("\" ");
    line.push(args);
    let (program, mut line, dir) = (
        wide(program.as_os_str()),
        wide(&line),
        wide(dir.as_os_str()),
    );
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut made = PROCESS_INFORMATION::default();
    // SAFETY: the texts end with a NUL and, as `startup` and `made`, are
    // there until it returns; `line` can be written in, as it asks.
    let done = unsafe {
        CreateProcessW(
            program.as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            0, // no handle is inherited
            DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP,
            null(),
            dir.as_ptr(),
            &startup,
            &mut made,
        )
    };
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both are open, and nothing else closes them.
    unsafe {
        drop(OwnedHandle::from_raw_handle(made.hThread));
        Ok(Apart(OwnedHandle::from_raw_handle(made.hProcess)))
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use std::io::Read;
    use std::sync::mpsc;

    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

    use super::*;

    /// Who's let to the front is who made the pipe.
    #[test]
    fn test_server_of() {
        use std::os::windows::ffi::OsStrExt;

        use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows_sys::Win32::System::Pipes::CreateNamedPipeW;

        let id = std::process::id();
        let name = format!(r"\\.\pipe\koil-test-{id}");
        let wide: Vec<u16> = std::ffi::OsStr::new(&name)
            .encode_wide()
            .chain([0])
            .collect();
        // SAFETY: the name ends with a NUL, and the rest is as asked.
        let _pipe = unsafe {
            let pipe = CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                0,
                1,
                64,
                64,
                0,
                std::ptr::null(),
            );
            OwnedHandle::from_raw_handle(pipe)
        };
        let stream = File::options().read(true).write(true).open(&name).unwrap();
        assert_eq!(server_of(&stream), Some(id));
        // one that's no pipe is no one's
        assert_eq!(server_of(&tempfile::tempfile().unwrap()), None);
    }

    /// What's started apart has none of this process's handles, also one
    /// that isn't its stdin, stdout or stderr: PowerShell gives `koil` its
    /// own too, and who read PowerShell's output waited until Koil quit.
    #[test]
    fn test_apart_has_no_handles() {
        let (mut read, write) = io::pipe().unwrap();
        // SAFETY: the handle is open while `write` is.
        let set = unsafe {
            let handle = write.as_raw_handle();
            SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT)
        };
        assert_ne!(set, 0, "{}", io::Error::last_os_error());
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let mut child = spawn_apart(&system.join("ping.exe"), "-n 8 127.0.0.1", &system).unwrap();
        drop(write);
        let (done, ended) = mpsc::channel();
        thread::spawn(move || done.send(read.read_to_end(&mut Vec::new()).is_ok()));
        let ended = ended.recv_timeout(Duration::from_secs(4));
        assert!(child.try_wait().unwrap().is_none(), "it runs on");
        assert_eq!(ended, Ok(true), "the pipe ends without it");
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::io::{BufRead, BufReader, Write};

    use super::*;

    /// `ask` with a Koil that reads the request from the other end of a
    /// socket and answers `answer` (nothing: it quit).
    fn asked(start: &Start, answer: &'static str) -> (io::Result<Asked>, Start) {
        let (ours, theirs) = Stream::pair().unwrap();
        let koil = thread::spawn(move || {
            let mut line = String::new();
            BufReader::new(&theirs).read_line(&mut line).unwrap();
            (&theirs).write_all(answer.as_bytes()).unwrap();
            serde_json::from_str::<Start>(&line).unwrap()
        });
        let answer = ask(ours, start);
        (answer, koil.join().unwrap())
    }

    #[test]
    fn test_ask() {
        let start = Start {
            path: "/tmp/a b\n.txt".to_string(),
            text: Some("one\ntwo".to_string()),
            commands: vec!["set nu".to_string()],
            line: 3,
            print: true,
            wait: true,
            ..Start::default()
        };
        let answered = |answer: io::Result<Asked>| match answer.unwrap() {
            Asked::Answered(answer) => answer,
            Asked::NotTaken => panic!("not taken"),
        };
        let (answer, got) = asked(&start, "{\"taken\":true}\n{\"text\":\"one\\ntwo!\"}\n");
        assert_eq!(got, start);
        assert_eq!(answered(answer).text.as_deref(), Some("one\ntwo!"));
        let answer = answered(asked(&start, "{}\n").0);
        assert!(answer.text.is_none() && answer.error.is_none());
        let answer = answered(asked(&start, "{\"error\":\"no\"}\n").0);
        assert_eq!(answer.error.as_deref(), Some("no"));
        // one that quit before it took it, and one after
        let (answer, _) = asked(&start, "");
        assert!(matches!(answer.unwrap(), Asked::NotTaken));
        let (answer, _) = asked(&start, "{\"taken\":true}\n");
        assert_eq!(answer.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        // one that's gone before it's asked
        let (ours, theirs) = Stream::pair().unwrap();
        drop(theirs);
        assert!(matches!(ask(ours, &start).unwrap(), Asked::NotTaken));
    }

    #[test]
    fn test_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lock");
        let place = Place::at(&path).expect("no one has it");
        assert!(Place::at(&path).is_none());
        // until the Koil that has it stops listening
        drop(place);
        assert!(Place::at(&path).is_some());
        // a lock that can't be had keeps no one from listening
        let place = Place::at(&dir.path().join("none/lock"));
        assert!(matches!(place, Some(Place(None))));
    }

    #[test]
    fn test_name() {
        let name = name();
        let file = if cfg!(debug_assertions) {
            "/koil-dev-"
        } else {
            "/koil-"
        };
        assert!(name.ends_with(".sock") && name.contains(file), "{name}");
        assert!(std::path::Path::new(&name).is_absolute(), "{name}");
    }
}
