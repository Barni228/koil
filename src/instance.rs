//! One Koil at a time (see docs/launch.md, Running Koil): the command line
//! hands what it asks for (a `cli::Start`, as a line of JSON) to the Koil
//! running already, on a local socket only the user's processes reach,
//! which opens it in a window (native.cpp's `RequestServer`) and answers,
//! at once, or as the window closes if the command line waits (`-w`,
//! `-p`). With none running, it starts one apart first, unless this
//! process should be the app itself.

use std::io::{self, BufRead, BufReader, IsTerminal, Write};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::cli::{self, Args, Start};

/// What the Koil running answers: for `-p`, the scratchpad's text as the
/// window closed; or why it couldn't open what was asked.
#[derive(Debug, Default, Deserialize)]
struct Answer {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

/// How long a Koil started apart has to listen.
const STARTING: Duration = Duration::from_secs(15);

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

/// Whether a Koil runs already, which takes the requests (a Koil with
/// `--foreground` then leaves them to it).
pub fn running() -> bool {
    connect().is_some()
}

/// Asks the Koil at the other end of `stream` to open `start`, and waits
/// for its answer: at once, or as the window closes.
fn ask(mut stream: Stream, start: &Start) -> io::Result<Answer> {
    let mut line = serde_json::to_vec(start)?;
    line.push(b'\n');
    stream.write_all(&line)?;
    stream.flush()?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    if answer.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Koil quit before it answered",
        ));
    }
    Ok(serde_json::from_str(&answer)?)
}

/// Hands what the command line `args` asks for to the Koil running, or to
/// one it starts apart, and prints `-p`'s text; true if it did, and this
/// process is done. False if this process should be Koil: with
/// `--foreground` (or `--serve`, which the command line started), or with
/// none running when nothing waits for it to return, as when Finder, the
/// Dock or Explorer start Koil (not from a terminal, nor the `koil` command,
/// nor `-w` or `-p`), or if the one started apart didn't answer. It exits
/// if the Koil asked says it can't.
pub fn hand_over(args: &Args) -> bool {
    #[cfg(windows)]
    if args.from_cli {
        keep_handles();
    }
    if args.foreground || args.serve {
        return false;
    }
    let start = args.start();
    if let Some(stream) = connect() {
        finish(ask(stream, &start), &start);
        return true;
    }
    if !start.wait && !args.from_cli && !from_terminal() {
        return false;
    }
    match start_apart().and_then(listening) {
        Ok(stream) => {
            finish(ask(stream, &start), &start);
            true
        }
        Err(err) => {
            cli::attach_console();
            eprintln!("koil: couldn't start Koil apart ({err}), so it runs here");
            false
        }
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
/// starts (Koil started apart, or `:!` commands, in a Koil the `koil`
/// command started). Windows gives a program every handle that can be
/// inherited, not only the stdin, stdout and stderr it's given, and a
/// pipe (the `koil` command's, or `| sort`'s) isn't done until every
/// program that has it ends: so that command, or sort, waited until the
/// Koil started apart quit.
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

/// Starts Koil apart (`--serve`: with a window only for what it's asked),
/// in a process that outlives this one, with none of its stdin, stdout and
/// stderr: it would keep a pipe (`koil -p | sort`) open, or the terminal
/// waiting.
fn start_apart() -> io::Result<Child> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--serve")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;

        // A session of its own, which the terminal's hangup doesn't reach.
        // SAFETY: setsid is async-signal-safe.
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        const DETACHED_PROCESS: u32 = 0x8;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        // nor the handles of them (see `keep_handles`)
        keep_handles();
    }
    command.spawn()
}

/// The Koil started apart (`child`), once it listens.
fn listening(mut child: Child) -> io::Result<Stream> {
    let until = Instant::now() + STARTING;
    loop {
        if let Some(stream) = connect() {
            return Ok(stream);
        }
        if let Some(status) = child.try_wait()? {
            return Err(io::Error::other(format!("it quit, {status}")));
        }
        if Instant::now() > until {
            return Err(io::Error::other("it didn't listen"));
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::io::{BufRead, BufReader, Write};

    use super::*;

    /// `ask` with a Koil that reads the request from the other end of a
    /// socket and answers `answer` (nothing: it quit).
    fn asked(start: &Start, answer: &'static str) -> (io::Result<Answer>, Start) {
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
        let (answer, got) = asked(&start, "{\"text\":\"one\\ntwo!\"}\n");
        assert_eq!(got, start);
        assert_eq!(answer.unwrap().text.as_deref(), Some("one\ntwo!"));
        let (answer, _) = asked(&start, "{}\n");
        let answer = answer.unwrap();
        assert!(answer.text.is_none() && answer.error.is_none());
        let (answer, _) = asked(&start, "{\"error\":\"no\"}\n");
        assert_eq!(answer.unwrap().error.as_deref(), Some("no"));
        let (answer, _) = asked(&start, "");
        assert_eq!(answer.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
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
