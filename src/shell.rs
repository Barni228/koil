//! Shell commands, as vim's `:!`: `:!cmd` runs `cmd` in the dir Koil has
//! open, with `%` in it for the entries (or the file) it's run on, and a
//! filter (`:{range}!cmd`) puts lines through it, and `:_!cmd` puts what
//! it writes in the scratchpad (see `Request`).
//! It runs in the shell the `shell` setting names, else the system's (see
//! `default_shell`), whose kind says how the command line is passed and how
//! a path is quoted in it (see `Kind`). One runs at a time, on another
//! thread, while Koil waits for it; `Running::stop` ends it.

use std::collections::{BTreeMap, VecDeque};
use std::env;
use std::ffi::{OsStr, OsString};
use std::io::{self, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use unicode_width::UnicodeWidthChar;

#[cfg(windows)]
mod drive;
#[cfg(windows)]
mod job;

use crate::{listing, names, stored};

/// How much of a command's output (stdout and stderr together) is kept to
/// show, its last lines: how many of them, of how many bytes together, and
/// how long a line may be, in characters, after which it says how many more
/// it has (see `Screen::last`). Laying them out takes Qt long by how much
/// text they have: with 2.5 MB of it, of lines of 60,000 characters (as
/// `grep` finds in minified files), Koil was frozen for 5 s each time it
/// was told more. This much takes 0.4 s, and lines of 160 on average, as
/// long as any that's read, are all shown.
const SHOWN_LINES: usize = 1000;
const SHOWN_BYTES: usize = 160_000;
const SHOWN_COLUMNS: usize = 2000;
/// How many rows and columns a terminal has, as most do, when the room
/// for a command's output isn't known (the scratchpad's, a test's): what
/// the cursor can go back up to of what it wrote, and how far to the right
/// (see `Screen`).
const ROWS: u16 = 24;
const COLUMNS: u16 = 80;
/// How much of a filter's output (or one for the scratchpad) is kept: past
/// that, it isn't put in, as the lines would be lost (or the rest of it).
const FILTER_BYTES: usize = 256 << 20;
/// How much of what a command whose output is shown wrote is kept for the
/// "! register (see `Written`), as written: less than a filter's, as it's
/// kept until the next command, whether it's used or not.
const REGISTER_BYTES: usize = 16 << 20;
/// How often a command that's running is checked for having ended.
const POLL: Duration = Duration::from_millis(50);
/// How long what a command started (`&`) may keep its output open after
/// it ended, before Koil stops reading it.
const AFTER_EXIT: Duration = Duration::from_millis(500);
/// How long a command `stop` sent Ctrl-C's signal has to end, before it's
/// killed.
const KILL_AFTER: Duration = Duration::from_secs(1);
/// How often what a running command wrote is told at most (see `Live`).
const LIVE_EVERY: Duration = Duration::from_millis(100);

/// The shells whose environment can be read (see `environment`), and that
/// get `-l` if it couldn't be, so they read the profile at least, as
/// MacVim's do. csh and tcsh take `-l` only on its own.
const LOGIN_SHELLS: [&str; 6] = ["sh", "bash", "zsh", "fish", "dash", "ksh"];
/// How long reading the user's shell's environment may take (as long as
/// VS Code gives it), after which it's stopped.
const ENVIRONMENT_TIMEOUT: Duration = Duration::from_secs(10);
/// What the environment is printed between, as a shell's profile may
/// print something of its own.
const MARK: &str = "__KOIL_ENVIRONMENT__";
/// Set while the environment is read, so a profile can leave out what
/// takes long, as VS Code's `VSCODE_RESOLVING_ENVIRONMENT`.
const READING: &str = "KOIL_RESOLVING_ENVIRONMENT";
/// What a shell prints that's its own, not the environment it sets up
/// (where it was, how deep it is), or this read's.
const NOT_ENVIRONMENT: [&str; 5] = ["PWD", "OLDPWD", "SHLVL", "_", READING];

/// How a shell reads its command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// sh, bash, zsh, Git Bash and the like: `-c`, and single quotes.
    Sh,
    /// csh and tcsh: sh's, but an `!` is an earlier command's, and a line
    /// break ends the command, in quotes too, unless a `\` is before them;
    /// and in double quotes nothing else can be escaped.
    Csh,
    /// fish: sh's, but in single quotes a `\` escapes a `'` and itself.
    Fish,
    /// cmd.exe: `/s /c`, and double quotes.
    Cmd,
    /// Windows PowerShell and PowerShell 7: `-Command`, and single quotes,
    /// which curly ones (`’`) are too.
    PowerShell,
}

/// What PowerShell takes for a `'`, and for a `"`.
const SINGLE_QUOTES: [char; 5] = ['\'', '‘', '’', '‚', '‛'];
const DOUBLE_QUOTES: [char; 4] = ['"', '“', '”', '„'];

impl Kind {
    /// The kind of `shell` (a path, or a name on the PATH), by its name:
    /// sh's, unless it's cmd's or PowerShell's.
    pub fn of(shell: &str) -> Kind {
        match program_name(shell).as_str() {
            "cmd" => Kind::Cmd,
            "powershell" | "pwsh" => Kind::PowerShell,
            "csh" | "tcsh" => Kind::Csh,
            "fish" => Kind::Fish,
            _ => Kind::Sh,
        }
    }

    /// Whether it's a Unix shell: `-c`, and `/` in its paths.
    fn is_unix(self) -> bool {
        matches!(self, Kind::Sh | Kind::Csh | Kind::Fish)
    }

    /// What it takes for `c`, where a curly quote may be a straight one.
    fn quote_of(self, c: char) -> char {
        match self {
            Kind::PowerShell if SINGLE_QUOTES.contains(&c) => '\'',
            Kind::PowerShell if DOUBLE_QUOTES.contains(&c) => '"',
            _ => c,
        }
    }
}

/// The name of the program `shell`, in lowercase, without its dir or
/// `.exe`: `bash` for `C:\Program Files\Git\bin\bash.exe`, also on Unix.
fn program_name(shell: &str) -> String {
    let name = shell.rsplit(['/', '\\']).next().unwrap_or(shell);
    let name = name.to_lowercase();
    match name.strip_suffix(".exe") {
        Some(stem) => stem.to_string(),
        None => name,
    }
}

/// The shell commands run in when the setting names none: `$SHELL` (else
/// `/bin/sh`), or on Windows cmd.exe (`%ComSpec%`), as in vim.
pub fn default_shell() -> String {
    let (var, fallback) = match cfg!(windows) {
        true => ("ComSpec", "cmd.exe"),
        false => ("SHELL", "/bin/sh"),
    };
    (env::var(var).ok())
        .filter(|shell| !shell.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// A shell the Settings window offers.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Found {
    /// What it's called: `zsh`, `Git Bash`.
    pub name: String,
    pub path: String,
}

/// The shells installed: those in `/etc/shells`, or on Windows cmd.exe,
/// both PowerShells and Git Bash, if they're there.
pub fn shells() -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    let mut add = |name: &str, path: PathBuf| {
        let path = path.to_string_lossy().into_owned();
        let known = |f: &Found| f.path.eq_ignore_ascii_case(&path);
        if Path::new(&path).is_file() && !found.iter().any(known) {
            let name = name.to_string();
            found.push(Found { name, path });
        }
    };
    #[cfg(not(windows))]
    {
        let list = std::fs::read_to_string("/etc/shells").unwrap_or_default();
        for line in list.lines().map(str::trim) {
            if line.starts_with('/') {
                add(&program_name(line), PathBuf::from(line));
            }
        }
        add(&program_name(&default_shell()), default_shell().into());
    }
    #[cfg(windows)]
    {
        let under =
            |var: &str, rest: &str| env::var_os(var).map(|dir| PathBuf::from(dir).join(rest));
        let candidates = [
            ("Command Prompt", env::var_os("ComSpec").map(PathBuf::from)),
            (
                "Windows PowerShell",
                under(
                    "SystemRoot",
                    r"System32\WindowsPowerShell\v1.0\powershell.exe",
                ),
            ),
            (
                "PowerShell 7",
                under("ProgramFiles", r"PowerShell\7\pwsh.exe"),
            ),
            ("PowerShell 7", on_path("pwsh.exe")),
            ("Git Bash", under("ProgramFiles", r"Git\bin\bash.exe")),
            ("Git Bash", under("ProgramFiles(x86)", r"Git\bin\bash.exe")),
            (
                "Git Bash",
                under("LOCALAPPDATA", r"Programs\Git\bin\bash.exe"),
            ),
            ("Git Bash", git_bash()),
        ];
        for (name, path) in candidates {
            if let Some(path) = path {
                add(name, path);
            }
        }
    }
    found
}

/// Where `program` is on the PATH.
#[cfg(windows)]
fn on_path(program: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|dir| dir.join(program))
        .find(|file| file.is_file())
}

/// Git Bash, from where git is on the PATH: Git's `bin\bash.exe`, which
/// sets up its PATH (not `usr\bin\bash.exe`), with git in its `cmd` (or
/// `mingw64\bin`).
#[cfg(windows)]
fn git_bash() -> Option<PathBuf> {
    let git = on_path("git.exe")?;
    (git.ancestors().skip(1).take(3))
        .map(|dir| dir.join(r"bin\bash.exe"))
        .find(|bash| bash.is_file())
}

/// A command to run, as QML gives it (as JSON).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Request {
    /// The shell, as the setting names it: a path, or a name on the PATH.
    pub shell: String,
    /// As typed after `:!`.
    pub command: String,
    /// The dir it runs in: the one Koil has open, or the home dir while
    /// that's the drives (see [`Request::dir`]).
    pub cwd: PathBuf,
    /// What `%` stands for: the entries on the lines it's run on (in the
    /// listing), or the file (the scratchpad's own, see
    /// `Document::write_scratchpad`).
    pub file: Paths,
    /// What `<cfile>` stands for: the paths written on the lines it's run
    /// on (in the listing, their entries).
    pub cfile: Paths,
    /// The lines a filter (or one for the scratchpad) puts through it,
    /// which it gets on its stdin; none for a command whose output is
    /// shown, which gets nothing there.
    pub input: Option<String>,
    /// Whether what it writes goes in the scratchpad (`:_!`): stdout and
    /// stderr together, as for one whose output is shown, but all of it,
    /// and with its tabs.
    pub scratchpad: bool,
    /// Whether it runs in the environment read from the user's shell (see
    /// `environment`), as the Settings window says; else, in Koil's, in a
    /// login shell on macOS.
    pub environment: bool,
    /// Whether one whose output is shown writes it to a terminal of Koil's
    /// (a pseudo-terminal, see `open_terminal`), as vim's GUI does (its
    /// `guipty`), but on Windows; else to a pipe, as a filter does, and
    /// one for the scratchpad.
    pub terminal: bool,
    /// How many columns and rows the box that shows what it writes has
    /// room for, which that terminal has, and the screen that's shown on
    /// (see `Screen`); none for a terminal's usual (`COLUMNS`, `ROWS`).
    pub columns: u16,
    pub rows: u16,
}

/// The paths `%` or `<cfile>` stands for in a command, each absolute, or
/// else why there are none, as Koil gives them (`{ paths, message }`).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Paths {
    pub paths: Vec<PathBuf>,
    pub message: String,
}

impl Request {
    /// How many columns and rows its output has room for.
    fn size(&self) -> (u16, u16) {
        let or = |n: u16, usual: u16| if n == 0 { usual } else { n };
        (or(self.columns, COLUMNS), or(self.rows, ROWS))
    }

    /// The dir it runs in: `cwd`, but the home dir for the drives (see
    /// `Koil::shows_drives`), `/`, which is no dir on disk, though Windows
    /// would run it in its current drive's root.
    fn dir(&self) -> PathBuf {
        match koil_core::in_drives(&self.cwd) {
            true => env::home_dir().unwrap_or_else(|| self.cwd.clone()),
            false => self.cwd.clone(),
        }
    }
}

impl Paths {
    /// `paths`, or if there are none, why: `message`, or else `why`.
    fn or(&self, why: &str) -> Result<&[PathBuf], String> {
        match (self.paths.is_empty(), self.message.as_str()) {
            (false, _) => Ok(&self.paths),
            (true, "") => Err(why.to_string()),
            (true, message) => Err(message.to_string()),
        }
    }
}

/// What a command did.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Ran {
    /// What it wrote: a filter's stdout as it is (but `\r\n`, and the line
    /// break at its end), or else stdout and stderr together, as shown (see
    /// `as_shown`; all of it, with its tabs, for the scratchpad, as the
    /// editor can have it, see `stored::held`).
    pub output: String,
    /// Whether a filter wrote nothing to stdout, so its lines go: `output`
    /// is empty for a blank line too.
    pub nothing: bool,
    /// What a filter wrote to stderr, as shown.
    pub errors: String,
    /// The colors of what's shown, `output` or a filter's `errors`: the
    /// spans of each of its lines, or none if it has none.
    pub colors: Vec<Vec<Span>>,
    /// How many lines of what's shown were left out, as it was too long:
    /// its first ones, as a terminal keeps the last.
    pub cut: usize,
    /// Its exit code; none if a signal ended it.
    pub code: Option<i32>,
    /// Whether `Running::stop` ended it.
    pub stopped: bool,
    /// Why a filter's output (or the scratchpad's) can't be put in, or why
    /// waiting failed.
    pub error: String,
    /// What the "! register holds from now on; none for a filter, which
    /// leaves it as it was. Not given to QML, which asks for it.
    #[serde(skip)]
    pub written: Option<Written>,
}

/// What the "! register holds: all the last shell command but a filter
/// wrote, as `:_!` puts it in the scratchpad (see `as_shown`: its tabs
/// kept, its colors left out, a progress bar as it was drawn last), not
/// only the last lines the box shows (see `SHOWN_LINES`): as a part of it,
/// pasted, would be taken for all of it. Unless that's more than
/// `REGISTER_BYTES`, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    Text(String),
    TooLong,
    /// It wrote bytes, not text (see `Binary`).
    Binary,
}

/// How fast Koil takes what a running command writes (see
/// `Started::finish`): it's told more only once it showed what it was told
/// before, and has had as long again for anything else (keys, like Esc to
/// stop the command). Laying out 1000 lines can take longer than
/// `LIVE_EVERY`, and then what was told before it was done waited in line,
/// more of it the longer the command ran, with Koil frozen until all of it
/// was shown.
#[derive(Debug, Default, Clone)]
pub struct Pace(Arc<Mutex<Turn>>);

#[derive(Debug, Default, Clone, Copy)]
enum Turn {
    /// It can be told more.
    #[default]
    Ready,
    /// It was told something, then, which it hasn't shown yet.
    Told(Instant),
    /// It showed it, and is left alone until then.
    Resting(Instant),
}

impl Pace {
    fn set(&self, turn: Turn) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = turn;
    }

    /// Koil is told something.
    pub fn told(&self) {
        self.told_at(Instant::now());
    }

    /// It showed what it was told.
    pub fn shown(&self) {
        self.shown_at(Instant::now());
    }

    fn is_ready(&self) -> bool {
        self.is_ready_at(Instant::now())
    }

    // As above, at a time the tests can give: how long a sleep takes is up
    // to the system.

    fn told_at(&self, now: Instant) {
        self.set(Turn::Told(now));
    }

    fn shown_at(&self, now: Instant) {
        let turn = *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Turn::Told(at) = turn {
            self.set(Turn::Resting(now + now.duration_since(at)));
        }
    }

    fn is_ready_at(&self, now: Instant) -> bool {
        match *self.0.lock().unwrap_or_else(PoisonError::into_inner) {
            Turn::Ready => true,
            Turn::Told(_) => false,
            Turn::Resting(until) => now >= until,
        }
    }
}

/// The command running, if any, which `stop` ends.
#[derive(Debug, Default, Clone)]
pub struct Running(Arc<Mutex<Option<Process>>>);

#[derive(Debug)]
struct Process {
    pid: u32,
    stopped: bool,
    /// What it runs on, if it can't run in its dir (see `Drive`), until it's
    /// done.
    #[cfg(windows)]
    drive: Option<drive::Drive>,
    #[cfg_attr(not(windows), allow(dead_code))]
    group: Group,
}

impl Process {
    /// Sends the command and what it started (its process group, see
    /// `command`) `signal`. On Windows, ends them (see `Job`), at once.
    fn signal(&self, signal: Signal) {
        #[cfg(unix)]
        send(self.pid, signal);
        #[cfg(windows)]
        if signal != Signal::HangUp {
            self.group.end();
        }
    }
}

impl Running {
    pub fn is_running(&self) -> bool {
        self.lock().is_some()
    }

    fn lock(&self) -> MutexGuard<'_, Option<Process>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, process: Process) {
        *self.lock() = Some(process);
    }

    /// The command ended: whether `stop` ended it.
    fn end(&self) -> bool {
        self.lock().take().is_some_and(|p| p.stopped)
    }

    /// Ends the command running, and what it started: sends them Ctrl-C's
    /// signal, and kills them if they're still there a moment later (on
    /// Windows, kills them at once).
    pub fn stop(&self) {
        let pid = match self.lock().as_mut() {
            Some(process) => {
                process.stopped = true;
                process.signal(Signal::Interrupt);
                process.pid
            }
            None => return,
        };
        let running = self.clone();
        thread::spawn(move || {
            thread::sleep(KILL_AFTER);
            if let Some(process) = running.lock().as_ref().filter(|p| p.pid == pid) {
                process.signal(Signal::Kill);
            }
        });
    }

    /// Kills the command running, which nothing waits for any more.
    fn kill(&self) {
        if let Some(process) = self.lock().take() {
            process.signal(Signal::Kill);
        }
    }

    /// `stop`, as the window closes: it's told so too, as when a terminal
    /// closes. Koil may be gone before it's killed, and one that ignores
    /// Ctrl-C (as a shell has what `&` starts do) went on without it.
    pub fn hang_up(&self) {
        self.stop();
        if let Some(process) = self.lock().as_mut() {
            process.signal(Signal::HangUp);
            // Koil may be gone before it's done.
            #[cfg(windows)]
            drop(process.drive.take());
        }
    }
}

/// What `Process::signal` sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Signal {
    /// Ctrl-C's.
    Interrupt,
    /// A terminal's that closes.
    HangUp,
    Kill,
}

/// Sends the process group `pid` leads `signal`.
#[cfg(unix)]
fn send(pid: u32, signal: Signal) {
    let Ok(group) = libc::pid_t::try_from(pid) else {
        return;
    };
    let signal = match signal {
        Signal::Interrupt => libc::SIGINT,
        Signal::HangUp => libc::SIGHUP,
        Signal::Kill => libc::SIGKILL,
    };
    // SAFETY: kill only sends a signal; a group that's gone is an error it
    // returns, which doesn't matter here.
    unsafe { libc::kill(-group, signal) };
}

/// Whether commands can write to a terminal of Koil's (see
/// `Request::terminal`): not on Windows, whose ConPTY draws the console's
/// whole screen again as it changes, which `Screen` can't follow, nor in
/// the browser.
const TERMINALS: bool = cfg!(all(unix, not(target_os = "emscripten")));

/// What a command that writes to a terminal of Koil's has in its
/// environment: which terminal it is (xterm's escapes are those `Screen`
/// takes), its size, and `cat` as the pager, as nothing types into one:
/// `git log` would wait for keys forever. `GIT_PAGER` comes before git's
/// `core.pager`, and `MANPAGER` and `GH_PAGER` before `PAGER`.
fn terminal_environment(columns: u16, rows: u16) -> Vec<(&'static str, String)> {
    let mut vars = vec![
        ("TERM", "xterm-256color".to_string()),
        ("COLORTERM", "truecolor".to_string()),
        ("COLUMNS", columns.to_string()),
        ("LINES", rows.to_string()),
    ];
    for pager in ["PAGER", "GIT_PAGER", "MANPAGER", "GH_PAGER"] {
        vars.push((pager, "cat".to_string()));
    }
    vars
}

/// What holds a command and all it starts: on Windows a job, elsewhere its
/// process group, which goes by its ID.
#[cfg(windows)]
type Group = job::Job;
#[cfg(not(windows))]
type Group = ();

/// Starts `command`, and what holds it.
fn spawn(command: &mut Command) -> io::Result<(Child, Group)> {
    #[cfg(windows)]
    return job::Job::spawn(command);
    #[cfg(not(windows))]
    Ok((command.spawn()?, ()))
}

/// Starts `command` with a terminal of Koil's of `columns` by `rows` as
/// its stdout and stderr (see `open_terminal`), and sends what it writes
/// there to `sender` (see `read`).
#[cfg(all(unix, not(target_os = "emscripten")))]
fn spawn_in_terminal(
    mut command: Command,
    (columns, rows): (u16, u16),
    sender: SyncSender<(usize, Option<Vec<u8>>)>,
) -> io::Result<(Child, Group)> {
    let (ours, theirs) = open_terminal(columns, rows)?;
    command.stdout(theirs.try_clone()?).stderr(theirs);
    let child = spawn(&mut command)?;
    // Its end, without which reading would never end.
    drop(command);
    read(Some(std::fs::File::from(ours)), 0, sender);
    Ok(child)
}

#[cfg(not(all(unix, not(target_os = "emscripten"))))]
fn spawn_in_terminal(
    _command: Command,
    _size: (u16, u16),
    _sender: SyncSender<(usize, Option<Vec<u8>>)>,
) -> io::Result<(Child, Group)> {
    Err(io::ErrorKind::Unsupported.into())
}

/// A pseudo-terminal of `columns` by `rows`, for a command whose output is
/// shown to write to (see `Request::terminal`): the end Koil reads, and the
/// command's. Neither goes to what it starts but as its stdout and stderr.
#[cfg(all(unix, not(target_os = "emscripten")))]
fn open_terminal(
    columns: u16,
    rows: u16,
) -> io::Result<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let size = libc::winsize {
        ws_row: rows,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let (mut ours, mut theirs) = (-1, -1);
    // SAFETY: openpty only writes the descriptors it opens, which are then
    // owned here, and reads the size.
    let opened = unsafe {
        libc::openpty(
            &mut ours,
            &mut theirs,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            (&raw const size).cast_mut(),
        )
    };
    if opened != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openpty opened them, and nothing else owns them.
    let ends = unsafe { (OwnedFd::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs)) };
    for end in [&ends.0, &ends.1] {
        // SAFETY: it only sets a flag of a descriptor that's open.
        unsafe { libc::fcntl(end.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
    }
    Ok(ends)
}

/// A command started (see `start`), whose output is being read.
pub struct Started {
    child: Child,
    /// What it writes, as it comes: from stdout (0; stderr too, unless it's
    /// a filter) or stderr (1), and `None` once that's closed.
    output: Receiver<(usize, Option<Vec<u8>>)>,
    filter: bool,
    /// Whether the lines a filter was given end in `\r\n`, but not all of
    /// their file's: what it writes then keeps its `\r`s (see stored.rs).
    keep_cr: bool,
    scratchpad: bool,
    /// How many columns and rows the screen it's shown on has (see
    /// `Screen`).
    size: (u16, u16),
    /// How fast what it writes is told (see `finish`), for who's told.
    pub pace: Pace,
}

/// Why a command was stopped that switched to the alternate screen (see
/// `Screen::full_screen`).
const FULL_SCREEN: &str = "It takes over the screen, as vim does, which only a terminal can show";

/// Starts `request`'s command: returns the command line as it runs, with
/// the files `%` and `<cfile>` stand for, and the command, to `finish`
/// (on another thread); or else why it can't run.
pub fn start(request: &Request, running: &Running) -> Result<(String, Started), String> {
    if running.is_running() {
        return Err("A command is still running".to_string());
    }
    let kind = Kind::of(&request.shell);
    let file = request.file.or("E499: Empty file name for '%'");
    let cfile = request.cfile.or("E446: No file name under cursor");
    let cwd = request.dir();
    let line = expand(&request.command, kind, &cwd, file, cfile)?;
    if !cwd.is_dir() {
        let shown = listing::show_path(&cwd);
        return Err(format!("“{shown}” isn't there any more"));
    }
    let cant = |err: io::Error| format!("Can't run {}: {err}", request.shell);
    let filter = request.input.is_some() && !request.scratchpad;
    let size = request.size();
    let terminal =
        (request.terminal && !filter && !request.scratchpad && TERMINALS).then_some(size);
    #[cfg(windows)]
    let (cwd, drive) = drive::place(&cwd).map_err(cant)?;
    let mut command = command(&request.shell, &line, &cwd, request.environment, terminal);
    let (sender, output) = mpsc::sync_channel(16);
    let (mut child, group);
    command.stdin(if request.input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    if filter {
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        (child, group) = spawn(&mut command).map_err(cant)?;
        read(child.stdout.take(), 0, sender.clone());
        read(child.stderr.take(), 1, sender);
    } else if let Some(size) = terminal {
        (child, group) = spawn_in_terminal(command, size, sender).map_err(cant)?;
    } else {
        // Both through one pipe, so they're in the order they were written.
        let (reader, writer) = io::pipe().map_err(cant)?;
        command
            .stdout(writer.try_clone().map_err(cant)?)
            .stderr(writer);
        (child, group) = spawn(&mut command).map_err(cant)?;
        // Its ends of the pipe, without which reading would never end.
        drop(command);
        read(Some(reader), 0, sender);
    }
    running.start(Process {
        pid: child.id(),
        stopped: false,
        #[cfg(windows)]
        drive,
        group,
    });
    if let (Some(input), Some(mut stdin)) = (request.input.clone(), child.stdin.take()) {
        // A command that ends without reading all of it makes this fail,
        // which doesn't matter.
        thread::spawn(move || stdin.write_all(stored::unheld(&input).as_bytes()));
    }
    let started = Started {
        child,
        output,
        filter,
        keep_cr: request.input.as_deref().is_some_and(stored::has_cr),
        scratchpad: request.scratchpad,
        size,
        pace: Pace::default(),
    };
    Ok((line, started))
}

/// Sends what `reader` reads to `sender`, as `stream`'s, from another
/// thread: nothing first, as it starts to read (see `read_to_end`), and
/// `None` once it's done.
fn read(
    reader: Option<impl Read + Send + 'static>,
    stream: usize,
    sender: SyncSender<(usize, Option<Vec<u8>>)>,
) {
    thread::spawn(move || {
        if sender.send((stream, Some(Vec::new()))).is_err() {
            return;
        }
        if let Some(mut reader) = reader {
            let mut buffer = vec![0; 64 << 10];
            while let Ok(n @ 1..) = reader.read(&mut buffer) {
                if sender.send((stream, Some(buffer[..n].to_vec()))).is_err() {
                    return;
                }
            }
        }
        let _ = sender.send((stream, None));
    });
}

impl Started {
    /// Waits for the command to end, keeping what it writes, and a moment
    /// longer for what it started (`&`), if that still has its output open.
    /// Meanwhile `tell` gets what it wrote since, as shown (see `Live`),
    /// as fast as it's shown (see `Pace`),
    /// and all of it has been told once this returns; not a filter's, whose
    /// output is the lines it gives back. What isn't text (see `Binary`) is
    /// left out, but for how much there was of it. If this panics, a bug,
    /// the command is killed, and Koil told so: it would wait for good,
    /// taking no keys, with the unsaved changes it has.
    pub fn finish(self, running: &Running, tell: impl FnMut(Output)) -> Ran {
        let read = AssertUnwindSafe(|| self.read_to_end(running, tell));
        catch_unwind(read).unwrap_or_else(|_| {
            running.kill();
            Ran {
                error: "Koil can't read what it writes (a bug in Koil)".to_string(),
                ..Ran::default()
            }
        })
    }

    fn read_to_end(mut self, running: &Running, mut tell: impl FnMut(Output)) -> Ran {
        // What it writes is kept as written, for a filter's lines, the
        // scratchpad, or else the "! register (less of it); what's shown,
        // as shown (the scratchpad's too, while it runs).
        let mut kept = Kept::new(match self.filter || self.scratchpad {
            true => FILTER_BYTES,
            false => REGISTER_BYTES,
        });
        let mut live = Live::new(self.size);
        let mut errors = Screen::last(self.size);
        let mut binary = Binary::default();
        let mut full_screen = false;
        let mut open = if self.filter { 2 } else { 1 };
        // How many of them aren't being read yet. On a busy computer, the
        // thread that reads one can start over AFTER_EXIT later than the
        // command ends, so until then it isn't looked at for having ended:
        // what it wrote was lost.
        let mut unread = open;
        let mut ended: Option<Instant> = None;
        let mut status = None;
        while open > 0 {
            // Also if there's always more to read (`yes &`).
            if ended.is_some_and(|at| at.elapsed() >= AFTER_EXIT) {
                break;
            }
            let wait = match ended {
                Some(at) => AFTER_EXIT.saturating_sub(at.elapsed()),
                None => POLL,
            };
            match self.output.recv_timeout(wait) {
                Ok((_, Some(bytes))) if bytes.is_empty() => unread -= 1,
                Ok((0, Some(bytes))) => {
                    let was = binary.found;
                    binary.add(&bytes);
                    if !binary.found {
                        kept.add(&bytes);
                        if !self.filter {
                            live.add(&bytes);
                        }
                    } else if !was {
                        kept.bytes = Vec::new();
                        // On a line of its own, after the text it wrote.
                        let line = if live.screen.column > 0 { "\r\n" } else { "" };
                        live.add(format!("{line}\x1b[m{BINARY}").as_bytes());
                    }
                }
                Ok((_, Some(bytes))) => errors.write(&bytes),
                Ok((_, None)) => open -= 1,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if self.pace.is_ready()
                && let Some(output) = live.due(false)
            {
                tell(output);
            }
            if live.screen.full_screen && !full_screen {
                full_screen = true;
                running.stop();
            }
            if ended.is_none()
                && unread == 0
                && let Ok(Some(s)) = self.child.try_wait()
            {
                status = Some(s);
                ended = Some(Instant::now());
            }
        }
        // It closed its output, but may still run.
        let status = match status {
            Some(status) => Ok(status),
            None => self.child.wait(),
        };
        let stopped = running.end();
        if binary.found {
            live.add(format!(": {}", listing::show_size(binary.written)).as_bytes());
        }
        live.screen.end();
        errors.end();
        if let Some(output) = live.due(true) {
            tell(output);
        }
        let mut ran = Ran {
            code: status.as_ref().ok().and_then(|s| s.code()),
            stopped,
            error: status.err().map(|e| e.to_string()).unwrap_or_default(),
            ..Ran::default()
        };
        if kept.over && (self.filter || self.scratchpad) {
            ran.error = "The output is too long to put in".to_string();
        }
        if binary.found && (self.filter || self.scratchpad) {
            ran.error = "The output is binary data, not text to put in".to_string();
        }
        // Koil stopped it, not the user.
        if full_screen {
            ran.stopped = false;
            ran.error = FULL_SCREEN.to_string();
        }
        if self.filter {
            ran.nothing = kept.bytes.is_empty();
            let output = stored::decode_for_editor(kept.bytes, self.keep_cr);
            ran.output = match output.strip_suffix('\n') {
                Some(output) => output.to_string(),
                None => output,
            };
            let shown = errors.shown();
            (ran.errors, ran.colors, ran.cut) = (text_of(&shown), colors_of(&shown), errors.cut());
        } else if self.scratchpad {
            ran.output = stored::held(as_shown(kept.bytes, true));
            ran.written = Some(match kept.over || ran.output.len() > REGISTER_BYTES {
                _ if binary.found => Written::Binary,
                true => Written::TooLong,
                false => Written::Text(ran.output.clone()),
            });
        } else {
            let shown = live.screen.shown();
            ran.colors = colors_of(&shown);
            (ran.output, ran.cut) = (text_of(&shown), live.screen.cut());
            ran.written = Some(match kept.over {
                _ if binary.found => Written::Binary,
                true => Written::TooLong,
                false => Written::Text(stored::held(shown_on(kept.bytes, true, self.size))),
            });
        }
        ran
    }
}

/// What's shown in place of what a command writes that isn't text, before
/// how much it was.
const BINARY: &str = "Binary data, which isn't shown";

/// Whether what a command writes isn't text, but a file's bytes (`cat` on a
/// zip): shown as text, it's 1000 lines of nothing, which take Qt seconds to
/// lay out (a font looked for, for each odd character).
#[derive(Default)]
struct Binary {
    /// How many bytes it wrote in all.
    written: u64,
    /// Those of the last `BINARY_WINDOW` looked at so far, and how many of
    /// them are control characters no text has.
    looked: usize,
    odd: usize,
    /// Whether it was found to be, from where nothing of it is shown.
    found: bool,
    /// Whether it's UTF-16, by its BOM, half of whose bytes can be any.
    utf16: bool,
}

/// How many bytes `Binary` goes by at a time: a short output is shown as it
/// is, whatever it is.
const BINARY_WINDOW: usize = 4096;

impl Binary {
    fn add(&mut self, bytes: &[u8]) {
        if self.written == 0 {
            self.utf16 = bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]);
        }
        self.written += bytes.len() as u64;
        for &byte in bytes {
            if self.found || self.utf16 {
                return;
            }
            // Not those a terminal takes (a backspace, an escape), nor a
            // NUL, which `find -print0` writes, and UTF-16 (`wsl --list`).
            // Text in another encoding has none either, so it isn't told by
            // what isn't UTF-8.
            self.odd += usize::from(matches!(byte, 1..=6 | 14..=26 | 28..=31));
            self.looked += 1;
            if self.looked == BINARY_WINDOW {
                // A byte in 50: packed data has one in 11.
                self.found = self.odd * 50 > BINARY_WINDOW;
                (self.looked, self.odd) = (0, 0);
            }
        }
    }
}

/// What's kept of what a command wrote, as written: up to `limit` bytes.
struct Kept {
    bytes: Vec<u8>,
    limit: usize,
    over: bool,
}

impl Kept {
    fn new(limit: usize) -> Kept {
        Kept {
            bytes: Vec::new(),
            limit,
            over: false,
        }
    }

    fn add(&mut self, bytes: &[u8]) {
        let room = self.limit.saturating_sub(self.bytes.len());
        let (kept, rest) = bytes.split_at(room.min(bytes.len()));
        self.bytes.extend_from_slice(kept);
        self.over |= !rest.is_empty();
    }
}

/// What a running command wrote since it was last told, as shown (see
/// `Screen`), for Koil to show it as it comes: the lines it has are those
/// told so far, less the first `drop` of them, then the first `kept` of
/// those, then `lines`, in place of the others.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Output {
    /// Whether none of the lines told before are kept any more: so much
    /// was written since that lines between them and `lines` are gone too.
    pub reset: bool,
    /// How many of the lines told before, from the first, aren't kept any
    /// more (see `SHOWN_LINES`).
    pub drop: usize,
    /// How many of the lines told before stay as they are after those:
    /// the others changed (the line being written, a progress bar, or the
    /// rows the cursor went back up to), and `lines` take their place.
    pub kept: usize,
    /// The lines after those, to the last.
    pub lines: Vec<String>,
    /// The colors of `lines`: the spans of each, or none if none of them
    /// has any.
    pub colors: Vec<Vec<Span>>,
    /// How many lines aren't kept in all (see `Ran::cut`).
    pub cut: usize,
}

/// What a running command wrote so far, as shown, which `due` tells as it
/// changes (see `Output`), at most every `LIVE_EVERY`. Blank lines at the
/// end aren't told until something comes after them, as `Screen::shown`
/// leaves them out, so what's been told is what that gives in the end.
#[derive(Default)]
struct Live {
    screen: Screen,
    /// Whether more was written since `due` last looked, and when it did.
    changed: bool,
    looked: Option<Instant>,
    /// Of the lines told (counted from the first ever), the first one
    /// that's still kept, and the one after the last.
    from: usize,
    told: usize,
    /// The lines told from line `tail` on, as told: those that were on the
    /// screen, which the cursor can still go back to. Those before can't
    /// change.
    tail: usize,
    told_tail: Vec<Line>,
}

impl Live {
    /// What's written on a screen of `size`, its columns and rows.
    fn new(size: (u16, u16)) -> Live {
        Live {
            screen: Screen::last(size),
            ..Live::default()
        }
    }

    fn add(&mut self, bytes: &[u8]) {
        self.screen.write(bytes);
        self.changed = true;
    }

    /// What changed since it last told, if anything did and it's time to
    /// tell it (or `now`).
    fn due(&mut self, now: bool) -> Option<Output> {
        if !self.changed || !now && self.looked.is_some_and(|at| at.elapsed() < LIVE_EVERY) {
            return None;
        }
        self.changed = false;
        self.looked = Some(Instant::now());
        let first = self.screen.cut();
        let top = self.screen.ended;
        // The lines from the first that could have changed, and how many
        // of them are as they were told.
        let start = self.tail.max(first);
        let lines = self.screen.lines_from(start);
        let before = self.told_tail.get(start - self.tail..).unwrap_or(&[]);
        let same = lines.iter().zip(before).take_while(|(a, b)| a == b).count();
        let (changed, end) = (start + same, start + lines.len());
        let drop = first.min(self.told).saturating_sub(self.from);
        if drop == 0 && changed == self.told && end == self.told {
            return None;
        }
        let output = Output {
            reset: first > self.told,
            drop,
            kept: changed.saturating_sub(first.max(self.from)),
            lines: lines[same..].iter().map(|line| line.text.clone()).collect(),
            colors: colors_of(&lines[same..]),
            cut: first,
        };
        self.from = self.from.max(first);
        self.told = end;
        self.tail = top.min(end);
        self.told_tail = lines[self.tail - start..].to_vec();
        Some(output)
    }
}

/// How two bytes make a unit of UTF-16.
type Unit = fn([u8; 2]) -> u16;

/// Reads what a command writes as text, as it comes, as
/// `stored::decode_lossy` reads all of it: UTF-8, or UTF-16 after its
/// BOM, with what isn't text as `�`. A character whose bytes haven't all
/// come waits for the rest.
#[derive(Default)]
struct Decoder {
    /// Whether the first bytes said how it's stored: as UTF-16, whose
    /// units two bytes make so, or else as UTF-8.
    started: bool,
    utf16: Option<Unit>,
    /// The bytes not read yet: a character's first ones, or a BOM's.
    rest: Vec<u8>,
}

impl Decoder {
    fn read(&mut self, bytes: &[u8]) -> String {
        self.rest.extend_from_slice(bytes);
        if !self.started {
            let boms: [(&[u8], Option<Unit>); 3] = [
                (&[0xef, 0xbb, 0xbf], None),
                (&[0xff, 0xfe], Some(u16::from_le_bytes)),
                (&[0xfe, 0xff], Some(u16::from_be_bytes)),
            ];
            // It may still be one, once the rest of it comes.
            let rest = &self.rest;
            if boms
                .iter()
                .any(|(bom, _)| bom.len() > rest.len() && bom.starts_with(rest))
            {
                return String::new();
            }
            if let Some((bom, utf16)) = boms.iter().find(|(bom, _)| rest.starts_with(bom)) {
                self.utf16 = *utf16;
                self.rest.drain(..bom.len());
            }
            self.started = true;
        }
        let bytes = std::mem::take(&mut self.rest);
        match self.utf16 {
            None => self.utf8(&bytes),
            Some(unit) => self.utf16(&bytes, unit),
        }
    }

    fn utf8(&mut self, bytes: &[u8]) -> String {
        let mut text = String::new();
        let mut chunks = bytes.utf8_chunks().peekable();
        while let Some(chunk) = chunks.next() {
            text.push_str(chunk.valid());
            let invalid = chunk.invalid();
            // A character's first bytes at the end: the rest may come.
            let cut_off = chunks.peek().is_none()
                && std::str::from_utf8(invalid).is_err_and(|e| e.error_len().is_none());
            if cut_off {
                self.rest = invalid.to_vec();
            } else if !invalid.is_empty() {
                text.push(char::REPLACEMENT_CHARACTER);
            }
        }
        text
    }

    fn utf16(&mut self, bytes: &[u8], unit: Unit) -> String {
        let (pairs, odd) = bytes.as_chunks();
        let mut units: Vec<u16> = pairs.iter().map(|&pair| unit(pair)).collect();
        let mut read = bytes.len() - odd.len();
        // Half a character at the end: the other half may come.
        if units.last().is_some_and(|u| (0xd800..0xdc00).contains(u)) {
            units.pop();
            read -= 2;
        }
        self.rest = bytes[read..].to_vec();
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    }

    /// What the bytes still waiting are, as nothing more comes: `�`, or
    /// nothing (a BOM alone, or half a unit of UTF-16, which
    /// `decode_lossy` drops too).
    fn end(&mut self) -> String {
        let rest = std::mem::take(&mut self.rest);
        let lost = self.utf16.is_none() || rest.len() >= 2;
        self.started = true;
        match lost && !rest.is_empty() {
            true => char::REPLACEMENT_CHARACTER.to_string(),
            false => String::new(),
        }
    }
}

/// An escape sequence a `Screen` is in, which is left out, but for what it
/// does to the screen: the colors an SGR sets (`\e[1;31m`, see
/// `Style::set`), and the cursor's moves and erasing (see `Screen::csi`).
#[derive(Clone, Copy, Default)]
enum Escape {
    #[default]
    None,
    /// After ESC.
    Started,
    /// CSI: parameters and intermediates (`Screen::csi`), then its final
    /// byte.
    Csi,
    /// An OSC (a title, a link), or a DCS, SOS, PM or APC: up to BEL or
    /// ESC \.
    Osc,
    /// After an ESC in an OSC.
    OscEnd,
    /// ESC, then intermediates (0x20 to 0x2f), up to their final byte:
    /// `\e(B`, which picks a character set.
    Intermediate,
}

/// How long a CSI's parameters may be for what it sets to be taken: one
/// longer is left out all the same, but sets nothing.
const CSI_LENGTH: usize = 64;

/// The bits of `Style::look`.
const BOLD: u8 = 1;
const DIM: u8 = 2;
const ITALIC: u8 = 4;
const UNDERLINE: u8 = 8;
const STRUCK: u8 = 16;
/// Its color and background swapped.
const REVERSED: u8 = 32;

/// How a part of what a command wrote looks, as its escapes set it (SGR,
/// as a terminal takes it): its color, its background, and its `look`,
/// the bits `BOLD`, `DIM`, `ITALIC`, `UNDERLINE`, `STRUCK` and `REVERSED`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Style {
    pub color: Color,
    pub background: Color,
    pub look: u8,
}

/// A color a command's escapes ask for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Color {
    /// The text's, or the background's.
    #[default]
    Default,
    /// One of a terminal's 16 (0 to 7, then their bright ones), which the
    /// theme has.
    Named(u8),
    Rgb(u8, u8, u8),
}

impl Color {
    /// Color `n` of a terminal's 256 (`\e[38;5;nm`): the 16 named ones,
    /// then xterm's 6×6×6 cube and its 24 grays.
    fn indexed(n: u16) -> Option<Color> {
        let n = u8::try_from(n).ok()?;
        let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
        Some(match n {
            0..16 => Color::Named(n),
            16..232 => {
                let n = n - 16;
                Color::Rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
            }
            _ => {
                let gray = 8 + (n - 232) * 10;
                Color::Rgb(gray, gray, gray)
            }
        })
    }

    /// As Koil is given it: "" (the default), "0" to "15", or "#rrggbb".
    fn name(self) -> String {
        match self {
            Color::Default => String::new(),
            Color::Named(n) => n.to_string(),
            Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        }
    }
}

/// A parameter of an SGR: 0 if it's empty, and none of the codes if it's
/// too big to be one.
fn parameter(text: &str) -> u16 {
    match text {
        "" => 0,
        _ => text.parse().unwrap_or(u16::MAX),
    }
}

impl Style {
    /// Whether a blank in it shows: with a background, or reversed,
    /// underlined or struck through. Those that don't are left out at the
    /// end of a line.
    fn shows_blank(self) -> bool {
        self.background != Color::Default || self.look & (REVERSED | UNDERLINE | STRUCK) != 0
    }

    /// Takes what an SGR (`\e[…m`) sets, as `params`: `1;31`, `38;5;208`,
    /// `38;2;255;0;0` or `38:2::255:0:0`. None, or an empty one, is 0,
    /// which resets it. A private one (`\e[>4;2m`) sets nothing.
    fn set(&mut self, params: &str) {
        if !params
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b';' || b == b':')
        {
            return;
        }
        let mut groups = params.split(';');
        while let Some(group) = groups.next() {
            let parts: Vec<u16> = group.split(':').map(parameter).collect();
            match parts[0] {
                0 => *self = Style::default(),
                1 => self.look |= BOLD,
                2 => self.look |= DIM,
                3 => self.look |= ITALIC,
                // 4:0 is none, 4:3 a wavy one.
                4 if parts.get(1) == Some(&0) => self.look &= !UNDERLINE,
                4 | 21 => self.look |= UNDERLINE,
                7 => self.look |= REVERSED,
                9 => self.look |= STRUCK,
                22 => self.look &= !(BOLD | DIM),
                23 => self.look &= !ITALIC,
                24 => self.look &= !UNDERLINE,
                27 => self.look &= !REVERSED,
                29 => self.look &= !STRUCK,
                code @ 30..38 => self.color = Color::Named((code - 30) as u8),
                39 => self.color = Color::Default,
                code @ 40..48 => self.background = Color::Named((code - 40) as u8),
                49 => self.background = Color::Default,
                code @ 90..98 => self.color = Color::Named((code - 90 + 8) as u8),
                code @ 100..108 => self.background = Color::Named((code - 100 + 8) as u8),
                // A color of the 256 (`5;n`) or as red, green and blue
                // (`2;r;g;b`): after `:`s, with a color space before the
                // red one (perhaps empty), or else in the groups after it.
                // 58 is the underline's, which isn't shown.
                code @ (38 | 48 | 58) => {
                    let (kind, values): (u16, Vec<u16>) = match parts.get(1) {
                        Some(&kind) => {
                            let values = &parts[2..];
                            let space = kind == 2 && values.len() > 3;
                            (kind, values[usize::from(space)..].to_vec())
                        }
                        None => {
                            let kind = groups.next().map_or(0, parameter);
                            let count = match kind {
                                5 => 1,
                                2 => 3,
                                _ => 0,
                            };
                            (kind, groups.by_ref().take(count).map(parameter).collect())
                        }
                    };
                    let rgb = |v: &[u16]| {
                        let byte = |i: usize| v.get(i).and_then(|&v| u8::try_from(v).ok());
                        Some(Color::Rgb(byte(0)?, byte(1)?, byte(2)?))
                    };
                    let color = match kind {
                        5 => values.first().and_then(|&n| Color::indexed(n)),
                        2 => rgb(&values),
                        _ => None,
                    };
                    match (code, color) {
                        (38, Some(color)) => self.color = color,
                        (48, Some(color)) => self.background = color,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

/// A part of a line in a style of its own (not the default), from `start`,
/// of `length`, both in UTF-16 units, as Qt counts them. Koil is given it
/// as `[start, length, color, background, look]`, with the colors as
/// `Color::name` names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub length: usize,
    pub style: Style,
}

impl Serialize for Span {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Style {
            color,
            background,
            look,
        } = self.style;
        let span = (
            self.start,
            self.length,
            color.name(),
            background.name(),
            look,
        );
        span.serialize(serializer)
    }
}

/// A line of what a command wrote, as shown, and the parts of it in a
/// style of their own.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Line {
    text: String,
    spans: Vec<Span>,
}

impl Line {
    /// `row`, without the blanks at the end that don't show, and with how
    /// much of it is left out, if any is.
    fn new(row: &Row) -> Line {
        let cells = &row.cells;
        let end = cells
            .iter()
            .rposition(|cell| {
                !cell.c.is_whitespace() || cell.style.shows_blank() || cell.marks.is_some()
            })
            .map_or(0, |i| i + 1);
        let mut line = Line::default();
        let mut at = 0;
        for Cell { c, style, marks } in &cells[..end] {
            let (c, style) = (*c, *style);
            if c == WIDE {
                continue;
            }
            let marks = marks.as_deref().map_or("", String::as_str);
            let length = c.len_utf16() + listing::utf16_len(marks);
            if style != Style::default() {
                match line.spans.last_mut() {
                    Some(span) if span.style == style && span.start + span.length == at => {
                        span.length += length;
                    }
                    _ => line.spans.push(Span {
                        start: at,
                        length,
                        style,
                    }),
                }
            }
            line.text.push(c);
            line.text.push_str(marks);
            at += length;
        }
        if row.past > 0 {
            let more = match row.past {
                1 => " … 1 more character".to_string(),
                n => format!(" … {n} more characters"),
            };
            line.spans.push(Span {
                start: at,
                length: listing::utf16_len(&more),
                style: Style {
                    look: DIM,
                    ..Style::default()
                },
            });
            line.text.push_str(&more);
        }
        line
    }

    /// How long Qt takes to lay it out, in bytes of text: a span takes
    /// about as long as 10.
    fn size(&self) -> usize {
        self.text.len() + self.spans.len() * 10
    }
}

/// A column of a `Row`: the character there, in its style, with the marks
/// on it (accents of their own, which take no column).
#[derive(Debug, Clone)]
struct Cell {
    c: char,
    style: Style,
    /// Boxed, as few have any, and a long line has many of these.
    #[allow(clippy::box_collection)]
    marks: Option<Box<String>>,
}

/// A blank, which a line is erased with.
const BLANK: Cell = Cell {
    c: ' ',
    style: Style {
        color: Color::Default,
        background: Color::Default,
        look: 0,
    },
    marks: None,
};

/// What the second column of a character that takes two has (which no text
/// has, as the screen leaves it out).
const WIDE: char = '\0';

/// How many columns a terminal gives `c`: none to an accent of its own, two
/// to one of Chinese, Japanese or Korean, or an emoji.
fn columns_of(c: char) -> usize {
    match c {
        // Most of what's written, at once.
        ..'\u{300}' => 1,
        c => c.width().unwrap_or(1),
    }
}

/// A row of a `Screen`: its columns, up to the screen's `width`, and how
/// many it has past that, which are left out.
#[derive(Debug, Default, Clone)]
struct Row {
    cells: Vec<Cell>,
    past: usize,
}

impl Row {
    /// Takes what's from `column` on, on a screen of `width`.
    fn truncate(&mut self, column: usize, width: usize) {
        self.part(column);
        self.cells.truncate(column);
        self.past = self.past.min(column.saturating_sub(width));
    }

    /// Before what's on one side of `column` changes: a character that's on
    /// both goes, as in a terminal.
    fn part(&mut self, column: usize) {
        if self.cells.get(column).is_some_and(|cell| cell.c == WIDE) {
            self.cells[column - 1..=column].fill(BLANK);
        }
    }

    /// Puts the mark `c` on the character before `column`; false if there's
    /// none.
    fn mark(&mut self, column: usize, c: char) -> bool {
        let wide = |cells: &[Cell], i: usize| cells.get(i).is_some_and(|cell| cell.c == WIDE);
        let Some(mut at) = column.checked_sub(1) else {
            return false;
        };
        if wide(&self.cells, at) {
            at -= 1;
        }
        let Some(cell) = self.cells.get_mut(at) else {
            return false;
        };
        cell.marks.get_or_insert_default().push(c);
        true
    }
}

/// `lines`' texts, a line each.
fn text_of(lines: &[Line]) -> String {
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    texts.join("\n")
}

/// The spans of each of `lines`, or none if none of them has any.
fn colors_of<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Vec<Vec<Span>> {
    let colors: Vec<Vec<Span>> = lines.into_iter().map(|line| line.spans.clone()).collect();
    match colors.iter().all(Vec::is_empty) {
        true => Vec::new(),
        false => colors,
    }
}

/// What a command wrote as a terminal would show it, given as it comes
/// (`write`): its text, without what's for the terminal (escapes, the
/// control characters), and the colors its escapes set (see `Style`), with
/// what `\r`, a backspace or the cursor going back (`\e[2A`) wrote over
/// written over (a progress bar, a man page's bold, the bars of many
/// lines pip draws), tabs to every 8th column (with `tabs`, kept, each a
/// column; a wide character takes two, see `columns_of`), and no blanks at
/// the ends of lines.
/// Its last `height` lines are a terminal's screen, its `rows`, which the
/// cursor goes up and down on, and writes over; those before went up past
/// its top, and stay as they are (`lines`). Its lines aren't as wide as a
/// terminal's (the box wraps them), so one longer than that is one, where
/// a terminal has two rows.
struct Screen {
    tabs: bool,
    /// How many lines are kept at most, the last ones, besides the one the
    /// cursor is on, and bytes of those that went past the top (but the
    /// screen's always), and how long a line may be, in characters: what's
    /// written past that is only counted (see `Row::past`).
    keep: usize,
    room: usize,
    width: usize,
    /// How many rows the screen has, and columns, of which the cursor stops
    /// at the last one as it's moved (what's written goes on past it).
    height: usize,
    columns: usize,
    decoder: Decoder,
    escape: Escape,
    /// The parameters of the CSI being read, unless they're too long (see
    /// `CSI_LENGTH`).
    csi: Option<String>,
    /// The style what's written is in.
    pen: Style,
    /// The lines that went up past the screen's top, those kept, with how
    /// many bytes they take (see `Line::size`), and how many went in all,
    /// which is where the screen's top is, counted from the first line.
    lines: VecDeque<Line>,
    bytes: usize,
    ended: usize,
    /// The screen's rows, as many as were gone to (one at least), and where
    /// the cursor is on them.
    rows: VecDeque<Row>,
    row: usize,
    column: usize,
    /// Where `\e7` (or `\e[s`) put the cursor, its row counted from the
    /// first line, with the style then, for `\e8` to go back to.
    saved: (usize, usize, Style),
    /// Whether it switched to the alternate screen, as vim and less do,
    /// which only a terminal can show: what's written after is left out.
    full_screen: bool,
}

impl Default for Screen {
    fn default() -> Screen {
        Screen::last((COLUMNS, ROWS))
    }
}

impl Screen {
    /// All of it.
    fn all(tabs: bool) -> Screen {
        Screen {
            tabs,
            keep: usize::MAX,
            room: usize::MAX,
            width: usize::MAX,
            height: ROWS.into(),
            columns: COLUMNS.into(),
            decoder: Decoder::default(),
            escape: Escape::None,
            csi: None,
            pen: Style::default(),
            lines: VecDeque::new(),
            bytes: 0,
            ended: 0,
            rows: VecDeque::from([Row::default()]),
            row: 0,
            column: 0,
            saved: (0, 0, Style::default()),
            full_screen: false,
        }
    }

    /// As much as Koil shows of a command's output: its last lines, on a
    /// screen of `size`, its columns and rows.
    fn last(size: (u16, u16)) -> Screen {
        Screen {
            keep: SHOWN_LINES,
            room: SHOWN_BYTES,
            width: SHOWN_COLUMNS,
            ..Screen::all(false)
        }
        .sized(size)
    }

    fn sized(mut self, (columns, rows): (u16, u16)) -> Screen {
        self.height = usize::from(rows).max(1);
        self.columns = usize::from(columns).max(1);
        self
    }

    fn write(&mut self, bytes: &[u8]) {
        let text = self.decoder.read(bytes);
        self.write_text(&text);
    }

    /// Nothing more comes.
    fn end(&mut self) {
        let text = self.decoder.end();
        self.write_text(&text);
    }

    fn write_text(&mut self, text: &str) {
        for c in text.chars() {
            if self.full_screen {
                return;
            }
            // An escape that's going on takes it, or ends before it.
            match self.escape {
                Escape::None => {}
                Escape::Started => {
                    self.escape = Escape::None;
                    match c {
                        '[' => {
                            self.csi = Some(String::new());
                            self.escape = Escape::Csi;
                        }
                        ']' | 'P' | 'X' | '^' | '_' => self.escape = Escape::Osc,
                        '\x20'..'\x30' => self.escape = Escape::Intermediate,
                        '7' => self.save(),
                        '8' => self.restore(),
                        'M' => self.up(1),
                        'D' => self.line_feed(),
                        'E' => {
                            self.line_feed();
                            self.column = 0;
                        }
                        _ => {}
                    }
                    continue;
                }
                Escape::Csi => {
                    if ('\x20'..'\x40').contains(&c) {
                        match &mut self.csi {
                            Some(params) if params.len() < CSI_LENGTH => params.push(c),
                            _ => self.csi = None,
                        }
                        continue;
                    }
                    self.escape = Escape::None;
                    if ('\x40'..'\x7f').contains(&c) {
                        if let Some(params) = self.csi.take() {
                            self.csi(&params, c);
                        }
                        continue;
                    }
                }
                Escape::Osc | Escape::OscEnd => {
                    self.escape = match c {
                        '\\' if matches!(self.escape, Escape::OscEnd) => Escape::None,
                        '\x07' => Escape::None,
                        '\x1b' => Escape::OscEnd,
                        _ => Escape::Osc,
                    };
                    continue;
                }
                Escape::Intermediate => {
                    if !('\x20'..'\x30').contains(&c) {
                        self.escape = Escape::None;
                    }
                    continue;
                }
            }
            match c {
                // As a terminal's `\n` is, which writes `\r\n`.
                '\n' => {
                    self.line_feed();
                    self.column = 0;
                }
                '\r' => self.column = 0,
                '\x08' => self.column = self.column.saturating_sub(1),
                // A terminal's tab moves past what it doesn't write.
                '\t' if !self.tabs => self.column = (self.column / 8 + 1) * 8,
                '\x1b' => self.escape = Escape::Started,
                c if c.is_control() && c != '\t' => {}
                c => self.put(c, self.pen),
            }
        }
    }

    /// Does what CSI `params` and `end` do (`\e[2A`): sets the colors
    /// (`m`), moves the cursor, erases, or switches to the alternate screen
    /// (`\e[?1049h`). A count that's missing, or 0, is 1, and a row or a
    /// column counts from 1; one this doesn't know does nothing, as one
    /// with intermediates (`\e[2 q`) or another private one does. A count
    /// can be too big for the screen (`\e[999C` goes to its right), or to
    /// be a number: what's written there would fill all the memory with
    /// blanks before it.
    fn csi(&mut self, params: &str, end: char) {
        if end == 'm' {
            self.pen.set(params);
            return;
        }
        if let Some(modes) = params.strip_prefix('?') {
            let alternate = |mode: &str| matches!(mode, "47" | "1047" | "1049");
            self.full_screen |= end == 'h' && modes.split(';').any(alternate);
            return;
        }
        if !params.bytes().all(|b| b.is_ascii_digit() || b == b';') {
            return;
        }
        let mut numbers = params.split(';').map(|p| match p {
            "" => 0,
            p => p.parse::<usize>().unwrap_or(usize::MAX),
        });
        let first = numbers.next().unwrap_or(0);
        let n = first.max(1);
        match end {
            'A' => self.up(n),
            'B' | 'e' => self.down(n),
            // A line longer than the screen has several of a terminal's rows.
            'C' | 'a' => {
                let end = (self.column / self.columns + 1) * self.columns - 1;
                self.column = self.column.saturating_add(n).min(end);
            }
            'D' => self.column = self.column.saturating_sub(n),
            'E' => {
                self.down(n);
                self.column = 0;
            }
            'F' => {
                self.up(n);
                self.column = 0;
            }
            'G' | '`' => self.column = n.min(self.columns) - 1,
            'd' => self.go_to_row(n - 1),
            'H' | 'f' => {
                self.go_to_row(n - 1);
                self.column = numbers.next().unwrap_or(0).clamp(1, self.columns) - 1;
            }
            'J' => self.erase_screen(first),
            'K' => self.erase_line(first),
            // Erases, deletes or inserts characters where the cursor is.
            'X' | 'P' | '@' => {
                let column = self.column;
                self.rows[self.row].part(column);
                if end != '@' {
                    self.rows[self.row].part(column.saturating_add(n));
                }
                let Row { cells: row, past } = &mut self.rows[self.row];
                let to = column.saturating_add(n).min(row.len());
                if column < row.len() {
                    match end {
                        'X' => row[column..to].fill(BLANK),
                        'P' => drop(row.drain(column..to)),
                        _ => {
                            let blanks = std::iter::repeat_n(BLANK, n.min(self.columns));
                            row.splice(column..column, blanks);
                            *past += row.len().saturating_sub(self.width);
                            row.truncate(self.width);
                        }
                    }
                }
            }
            's' if params.is_empty() => self.save(),
            'u' if params.is_empty() => self.restore(),
            _ => {}
        }
    }

    /// Writes `c` in `style` over what's there, as a terminal does, with
    /// blanks before it if the cursor is past the line's end.
    fn put(&mut self, c: char, style: Style) {
        let columns = columns_of(c);
        let row = &mut self.rows[self.row];
        if columns == 0 && (self.column > self.width || row.mark(self.column, c)) {
            return;
        }
        let (from, to) = (self.column, self.column + columns.max(1));
        self.column = to;
        if from >= self.width {
            row.past = row.past.max(to - self.width);
            return;
        }
        row.part(from);
        row.part(to);
        if row.cells.len() < to {
            row.cells.resize(to, BLANK);
        }
        for (i, cell) in row.cells[from..to].iter_mut().enumerate() {
            *cell = Cell {
                c: if i == 0 { c } else { WIDE },
                style,
                marks: None,
            };
        }
    }

    /// Goes a row down, to a new one at the bottom, where the screen's top
    /// row goes up past it once it has `height`.
    fn line_feed(&mut self) {
        if self.row + 1 < self.rows.len() {
            self.row += 1;
            return;
        }
        self.rows.push_back(Row::default());
        self.row += 1;
        if self.rows.len() > self.height {
            let row = self.rows.pop_front().unwrap_or_default();
            self.row -= 1;
            let line = Line::new(&row);
            self.bytes += line.size();
            self.lines.push_back(line);
            self.ended += 1;
            while self.lines.len() + self.rows.len() - 1 > self.keep
                || self.bytes > self.room && !self.lines.is_empty()
            {
                self.bytes -= self.lines.pop_front().map_or(0, |line| line.size());
            }
        }
    }

    fn up(&mut self, n: usize) {
        self.row = self.row.saturating_sub(n);
    }

    fn down(&mut self, n: usize) {
        self.go_to_row(self.row.saturating_add(n));
    }

    /// Goes to row `row` of the screen, from its top, or its last.
    fn go_to_row(&mut self, row: usize) {
        let row = row.min(self.height - 1);
        while self.rows.len() <= row {
            self.rows.push_back(Row::default());
        }
        self.row = row;
    }

    fn save(&mut self) {
        self.saved = (self.ended + self.row, self.column, self.pen);
    }

    /// Goes back to where `save` was, or the screen's top row, if that
    /// went up past it.
    fn restore(&mut self) {
        let (row, column, pen) = self.saved;
        self.go_to_row(row.saturating_sub(self.ended));
        self.column = column;
        self.pen = pen;
    }

    /// Erases the line the cursor is on from it to its end (0), from its
    /// start to it (1) or all of it (2).
    fn erase_line(&mut self, part: usize) {
        let row = &mut self.rows[self.row];
        match part {
            0 => row.truncate(self.column, self.width),
            1 => {
                let to = self.column.saturating_add(1).min(row.cells.len());
                row.part(to);
                row.cells[..to].fill(BLANK);
            }
            2 => *row = Row::default(),
            _ => {}
        }
    }

    /// Erases the screen from the cursor to its end (0), from its start to
    /// the cursor (1) or all of it (2), as xterm does: what went up past
    /// its top stays, as it does for 3, which erases that in a terminal.
    fn erase_screen(&mut self, part: usize) {
        match part {
            0 => {
                self.erase_line(0);
                self.rows.truncate(self.row + 1);
            }
            1 => {
                (self.rows.iter_mut().take(self.row)).for_each(|row| *row = Row::default());
                self.erase_line(1);
            }
            2 => (self.rows.iter_mut()).for_each(|row| *row = Row::default()),
            _ => {}
        }
    }

    /// How many lines went up past the screen that aren't kept any more.
    fn cut(&self) -> usize {
        self.ended - self.lines.len()
    }

    /// The lines from `start` (counted from the first, or the first kept)
    /// to the last, without the blank lines at the end.
    fn lines_from(&self, start: usize) -> Vec<Line> {
        let start = start.max(self.cut());
        let past = self.lines.iter().skip(start - self.cut()).cloned();
        let rows = self.rows.iter().skip(start.saturating_sub(self.ended));
        let mut lines: Vec<Line> = past.chain(rows.map(Line::new)).collect();
        while lines.last().is_some_and(|line| line.text.is_empty()) {
            lines.pop();
        }
        lines
    }

    /// The lines kept, without the blank lines at the end.
    fn shown(&self) -> Vec<Line> {
        self.lines_from(0)
    }

    /// The text of what's `shown`.
    fn text(&self) -> String {
        text_of(&self.shown())
    }
}

/// All of `bytes` as a terminal would show it (see `Screen`), without the
/// blank lines at the end, nor its colors.
pub fn as_shown(bytes: Vec<u8>, tabs: bool) -> String {
    shown_on(bytes, tabs, (COLUMNS, ROWS))
}

/// `as_shown`, on a screen of `size`, its columns and rows, which the
/// cursor could go to: the terminal's it was written to.
fn shown_on(bytes: Vec<u8>, tabs: bool, size: (u16, u16)) -> String {
    let mut screen = Screen::all(tabs).sized(size);
    screen.write_text(&stored::decode_lossy(bytes));
    screen.text()
}

/// The environment commands run in (see `environment`).
#[derive(Debug)]
enum Environment {
    /// Koil's own: it was started from a terminal (or isn't on macOS), so
    /// it has what the user's shell set up.
    Inherited,
    /// What the user's shell set up, as `read_environment` read it.
    Read(Vec<(OsString, OsString)>),
    /// It couldn't be read (or the setting is off), so on macOS commands
    /// run in a login shell, which reads the profile at least.
    Unread,
}

static ENVIRONMENT: OnceLock<Environment> = OnceLock::new();

/// Reads the environment commands run in, on another thread, so the first
/// one needn't wait for it. Only while the setting is on, as it runs the
/// user's shell.
pub fn load_environment() {
    // The web runs no commands, nor has threads.
    if cfg!(target_os = "emscripten") {
        return;
    }
    thread::spawn(|| {
        environment();
    });
}

/// The environment commands run in. On macOS, an app opened from Finder
/// (or the Dock, or `open`) has launchd's, whose PATH is the system's
/// (`/usr/bin:/bin:…`), without what the user's shell adds (Homebrew's),
/// so it's read from `$SHELL` once, as VS Code and Zed do. Not when Koil
/// was started from a terminal (`TERM` is set), as it has it then, with
/// what was set for it alone.
fn environment() -> &'static Environment {
    ENVIRONMENT.get_or_init(|| {
        if !cfg!(target_os = "macos") || cfg!(test) || env::var_os("TERM").is_some() {
            return Environment::Inherited;
        }
        let home = env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
        match read_environment(&default_shell(), &home, ENVIRONMENT_TIMEOUT) {
            Some(vars) => Environment::Read(vars),
            None => Environment::Unread,
        }
    })
}

/// The environment `shell` (one of `LOGIN_SHELLS`) sets up, as in a
/// terminal: a login shell that's interactive too, so it reads the rc file
/// (`.zshrc`, where Homebrew's PATH often is) as well as the profile, run
/// in `home`. What the rc file prints goes around it, so the environment
/// is printed between `MARK`s (by `env -0`, as a value may have a line
/// break). None if it can't run, has no PATH, or isn't done in `timeout`
/// (then it's killed, with what it started).
fn read_environment(
    shell: &str,
    home: &Path,
    timeout: Duration,
) -> Option<Vec<(OsString, OsString)>> {
    if !LOGIN_SHELLS.contains(&program_name(shell).as_str()) {
        return None;
    }
    let line = format!("printf {MARK}; /usr/bin/env -0; printf {MARK}");
    let mut command = Command::new(shell);
    command
        .args(["-l", "-i", "-c", &line])
        .current_dir(home)
        .env(READING, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().ok()?;
    let (sender, output) = mpsc::sync_channel(16);
    read(child.stdout.take(), 0, sender);
    let deadline = Instant::now() + timeout;
    let mut bytes = Vec::new();
    let vars = loop {
        if let Some(vars) = between_marks(&bytes) {
            break Some(vars);
        }
        match output.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok((_, Some(chunk))) => bytes.extend(chunk),
            Ok((_, None)) | Err(RecvTimeoutError::Disconnected) => break None,
            Err(RecvTimeoutError::Timeout) => {
                #[cfg(unix)]
                send(child.id(), Signal::Kill);
                #[cfg(not(unix))]
                let _ = child.kill();
                break None;
            }
        }
    };
    // It ends once it has printed them (unless it hangs), not waited for.
    thread::spawn(move || child.wait());
    vars.filter(|vars| vars.iter().any(|(name, _)| name == "PATH"))
}

/// The variables printed between two `MARK`s in `output`, once both are
/// there, as `env -0` prints them, but `NOT_ENVIRONMENT`.
fn between_marks(output: &[u8]) -> Option<Vec<(OsString, OsString)>> {
    let mark = MARK.as_bytes();
    let find = |from: usize| {
        (output[from..].windows(mark.len()))
            .position(|bytes| bytes == mark)
            .map(|at| from + at)
    };
    let start = find(0)? + mark.len();
    let end = find(start)?;
    let vars = (output[start..end].split(|&b| b == 0))
        .filter_map(|var| {
            let eq = var.iter().position(|&b| b == b'=')?;
            let (name, value) = (&var[..eq], &var[eq + 1..]);
            let shells = NOT_ENVIRONMENT.iter().any(|n| n.as_bytes() == name);
            (!name.is_empty() && !shells).then(|| (os_string(name), os_string(value)))
        })
        .collect();
    Some(vars)
}

/// `bytes` as an OsString: as they are on Unix, where it's bytes.
fn os_string(bytes: &[u8]) -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::OsStr::from_bytes(bytes).to_os_string()
    }
    #[cfg(not(unix))]
    {
        String::from_utf8_lossy(bytes).into_owned().into()
    }
}

/// The process that runs `line` in `shell` (of its kind), in `cwd`, with
/// `read`, in the environment the user's shell sets up (see
/// `environment`). It leads a process group of its own, so `stop` ends
/// what it starts too.
fn command(
    shell: &str,
    line: &str,
    cwd: &Path,
    read: bool,
    terminal: Option<(u16, u16)>,
) -> Command {
    let environment = match read {
        true => environment(),
        false => &Environment::Unread,
    };
    #[cfg(windows)]
    let arguments = windows_arguments(shell, line);
    #[cfg(windows)]
    let console = in_utf8_console(shell, &arguments);
    #[cfg(windows)]
    let program = (console.as_ref()).map_or(OsStr::new(shell), |console| console.cmd.as_os_str());
    #[cfg(not(windows))]
    let program = shell;
    let mut command = Command::new(program);
    // Its PATH finds `shell` too.
    if let Environment::Read(vars) = environment {
        command.env_clear();
        command.envs(vars.iter().map(|(name, value)| (name, value)));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        match console {
            Some(console) => (command.env(COMMAND_LINE, console.line)).raw_arg(console.arguments),
            None => command.raw_arg(arguments),
        };
    }
    #[cfg(not(windows))]
    match Kind::of(shell) {
        Kind::Sh | Kind::Csh | Kind::Fish => {
            if cfg!(target_os = "macos")
                && matches!(environment, Environment::Unread)
                && LOGIN_SHELLS.contains(&program_name(shell).as_str())
            {
                command.arg("-l");
            }
            command.arg("-c").arg(line);
        }
        Kind::Cmd => {
            command.args(["/d", "/s", "/c", line]);
        }
        Kind::PowerShell => {
            command.args(POWERSHELL_FLAGS).arg(powershell_script(line));
        }
    }
    match Kind::of(shell) {
        Kind::PowerShell if has_pattern_escape(line) => {
            command.env(POWERSHELL_LINE, line);
        }
        Kind::Cmd if line.contains(PERCENT) => {
            command.env(PERCENT.trim_matches('%'), "%");
        }
        _ => {}
    }
    command.current_dir(cwd);
    if let Some((columns, rows)) = terminal {
        command.envs(terminal_environment(columns, rows));
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        match terminal {
            // A session of its own, also a process group: not the
            // terminal's, which isn't its controlling one, so what reads
            // /dev/tty (sudo's password) fails, as nothing could type in
            // it, rather than waiting forever; nor that of the terminal
            // Koil was started from, which it would ask in.
            // SAFETY: setsid is safe to call between fork and exec.
            Some(_) => unsafe {
                command.pre_exec(|| match libc::setsid() {
                    -1 => Err(io::Error::last_os_error()),
                    _ => Ok(()),
                })
            },
            None => command.process_group(0),
        };
    }
    command
}

/// The variable PowerShell is given a command line in that has names with
/// brackets in it (see `powershell_script`).
const POWERSHELL_LINE: &str = "KOIL_POWERSHELL_LINE";

/// What PowerShell is started with, before its command (see
/// `powershell_script`).
const POWERSHELL_FLAGS: [&str; 4] = ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"];

/// `line` as PowerShell is given it: as text, not encoded, with which it
/// writes its errors and warnings as XML when stderr isn't a console;
/// without the progress records it writes there; and piping text
/// to a program in UTF-8, as the console's code page is (see
/// `in_utf8_console`), where Windows PowerShell's is ASCII, `?` for the
/// rest. Its BOM, which Windows PowerShell writes before it, comes from
/// the console's input encoding (the code page's), so that's one without.
///
/// A name with brackets is a pattern to PowerShell's commands (see
/// `is_pattern`), and escaped (`'a`[1`].txt'`), as `in_quote` writes it,
/// it's the file's name for most of them, but not all (`Set-Content`
/// writes to `a1.txt` then too), nor for programs. So a line with one is in
/// `POWERSHELL_LINE`, for names.ps1 to run: it has PowerShell say what each
/// is given to, and writes it as `-LiteralPath`, or as it is.
fn powershell_script(line: &str) -> String {
    let run = match has_pattern_escape(line) {
        true => include_str!("shell/names.ps1"),
        false => line,
    };
    format!(
        "$ProgressPreference = 'SilentlyContinue'\n\
         $OutputEncoding = [Console]::InputEncoding = [Text.UTF8Encoding]::new()\n{run}"
    )
}

/// Whether `c` is one of a pattern's characters to PowerShell's commands,
/// which take a path as a pattern, also in quotes: `Remove-Item 'a[1].txt'`
/// deletes `a1.txt`.
fn is_pattern(c: char) -> bool {
    "[]*?".contains(c)
}

/// Whether PowerShell's `line` has a pattern's character escaped.
fn has_pattern_escape(line: &str) -> bool {
    line.split('`')
        .skip(1)
        .any(|rest| rest.starts_with(is_pattern))
}

/// What `shell`'s command line has after the program on Windows, to run
/// `line`, as its kind reads it.
#[cfg(windows)]
fn windows_arguments(shell: &str, line: &str) -> String {
    match Kind::of(shell) {
        // Quoted, always: Git Bash's runtime reads its command line itself,
        // and expands a glob in an argument that isn't quoted, which
        // Command leaves one without a space.
        Kind::Sh | Kind::Csh | Kind::Fish => format!("-c {}", msvc_quoted(line)),
        // /d: not cmd's AutoRun commands. With /s /c, cmd takes off the
        // first and last quote, and runs what's between as it is (as in
        // vim).
        Kind::Cmd => format!("/d /s /c \"{line}\""),
        Kind::PowerShell => {
            // Quoted, as it would drop the quotes in it otherwise.
            let script = msvc_quoted(&powershell_script(line));
            format!("{} {script}", POWERSHELL_FLAGS.join(" "))
        }
    }
}

/// The variable `in_utf8_console` gives cmd the command line in.
#[cfg(windows)]
const COMMAND_LINE: &str = "KOIL_COMMAND_LINE";

/// How long a command line `in_utf8_console` runs may be, in UTF-16 units:
/// cmd runs none past its 8191 characters, and doesn't say so (one of 8155
/// ran, one of 8355 didn't, and cmd exited with 0).
#[cfg(windows)]
const UTF8_CONSOLE_LINE: usize = 8000;

/// cmd.exe, to start a shell in a console whose code page is UTF-8 (see
/// `in_utf8_console`).
#[cfg(windows)]
#[derive(Debug)]
struct Utf8Console {
    cmd: PathBuf,
    arguments: OsString,
    /// The shell's command line, which cmd runs from `COMMAND_LINE`.
    line: OsString,
}

/// How `shell` runs with `arguments` in a console whose code page is UTF-8.
/// It gets a console of its own, hidden (`CREATE_NO_WINDOW`), in the
/// system's OEM code page (437, 866), which cmd and PowerShell write to a
/// pipe in, and PowerShell reads its stdin in: what that hasn't was `?`,
/// and the rest wasn't UTF-8. Setting PowerShell's encodings in its script
/// is too late for its stdin, which it has read by then. So cmd sets the
/// code page first (chcp 65001), then starts the shell, which takes it up:
/// cmd itself does only from its next line. The shell's command line is in
/// `COMMAND_LINE`, which cmd expands after it has read its own (`/v:on`), so
/// it doesn't read the shell's, nor its `%`, `!`, `&` or quotes. chcp and
/// the shell are given by their paths, as cmd would look for them in the dir
/// it runs in first. None, so the shell runs itself, if it isn't found, or
/// its line is too long (see `UTF8_CONSOLE_LINE`).
#[cfg(windows)]
fn in_utf8_console(shell: &str, arguments: &str) -> Option<Utf8Console> {
    use std::os::windows::ffi::OsStrExt;
    let system = PathBuf::from(env::var_os("SystemRoot")?).join("System32");
    let mut line = OsString::from("\"");
    line.push(found(shell)?);
    line.push("\" ");
    line.push(arguments);
    if line.encode_wide().count() > UTF8_CONSOLE_LINE {
        return None;
    }
    let mut cmd_arguments = OsString::from("/d /v:on /s /c \"\"");
    cmd_arguments.push(system.join("chcp.com"));
    cmd_arguments.push(format!("\" 65001>nul & !{COMMAND_LINE}!\""));
    Some(Utf8Console {
        cmd: system.join("cmd.exe"),
        arguments: cmd_arguments,
        line,
    })
}

/// Where the program `shell` is, as Command looks for it: with `.exe` if
/// it has no extension, there if it's a full path, or else on the PATH.
#[cfg(windows)]
fn found(shell: &str) -> Option<PathBuf> {
    let mut path = PathBuf::from(shell);
    if path.extension().is_none() {
        path.set_extension("exe");
    }
    let bare = path.parent().is_some_and(|dir| dir.as_os_str().is_empty());
    match path.is_absolute() {
        true => path.is_file().then_some(path),
        false if bare => on_path(path.to_str()?),
        false => None,
    }
}

/// `arg` quoted as a Windows program reads its command line (MSVC's
/// rules): always, unlike Command, which quotes only what has a space.
#[cfg(any(windows, test))]
fn msvc_quoted(arg: &str) -> String {
    let mut quoted = String::from('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', 2 * backslashes + 1));
                quoted.push('"');
                backslashes = 0;
            }
            c => {
                quoted.extend(std::iter::repeat_n('\\', backslashes));
                quoted.push(c);
                backslashes = 0;
            }
        }
    }
    quoted.extend(std::iter::repeat_n('\\', 2 * backslashes));
    quoted.push('"');
    quoted
}

/// Which quote a place in a command line is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quote {
    None,
    Single,
    Double,
}

/// What stands for the paths written on the cursor's line in a command,
/// as in vim (see `expand`).
const CFILE: &str = "<cfile>";

/// Whether `chars` start with it.
fn is_cfile(chars: &[char]) -> bool {
    (chars.get(..CFILE.len())).is_some_and(|s| s.iter().copied().eq(CFILE.chars()))
}

/// The command line `command` (as typed after `:!`) is in `kind`'s shell,
/// run in `cwd`: each `%` is `file`, and each `<cfile>` is `cfile` (as
/// `written` has them, see `word`), with vim's modifiers after it (`%:p`),
/// quoted as they must be where it is (so `"%"` works too); if one has
/// none, the error is why. `\%` is a `%`, and `\<cfile>` a `<cfile>`.
pub fn expand(
    command: &str,
    kind: Kind,
    cwd: &Path,
    file: Result<&[PathBuf], String>,
    cfile: Result<&[PathBuf], String>,
) -> Result<String, String> {
    let words = |paths: &Result<&[PathBuf], String>, modifiers: &[char]| match paths {
        Ok(paths) => Ok((paths.iter())
            .map(|path| word(path, cwd, kind, modifiers))
            .collect::<Vec<_>>()),
        Err(why) => Err(why.clone()),
    };
    let chars: Vec<char> = command.chars().collect();
    let cfile_at = |i: usize| chars.get(i..).is_some_and(is_cfile);
    let mut line = String::new();
    let mut quote = Quote::None;
    // where the quote that's open starts in `line`
    let mut open = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '\\' && next == Some('%') {
            line.push('%');
            i += 2;
            continue;
        }
        if c == '\\' && cfile_at(i + 1) {
            line.push_str(CFILE);
            i += 1 + CFILE.len();
            continue;
        }
        let paths = if c == '%' {
            i += 1;
            Some(&file)
        } else if cfile_at(i) {
            i += CFILE.len();
            Some(&cfile)
        } else {
            None
        };
        if let Some(paths) = paths {
            let modifiers = modifiers(&chars, &mut i);
            let words = words(paths, &modifiers)?;
            let closes = |&c: &char| quote_after(c, kind, quote) == Quote::None;
            // Several with nothing else in the quotes, `"%"`, don't need them.
            if quote != Quote::None
                && words.len() > 1
                && line[open..].chars().count() == 1
                && chars.get(i).is_some_and(closes)
            {
                line.truncate(open);
                quote = Quote::None;
                i += 1;
            }
            let list = kind == Kind::PowerShell && runs_own(&line);
            line.push_str(&inserted(
                &words,
                kind,
                quote,
                if list { ", " } else { " " },
            ));
            continue;
        }
        let escape = match (kind, quote) {
            (Kind::Sh, Quote::None | Quote::Double) => c == '\\',
            _ => escapes(c, next, kind, quote),
        };
        line.push(c);
        i += 1;
        if escape {
            if let Some(next) = next.filter(|&n| n != '%' && !cfile_at(i)) {
                line.push(next);
                i += 1;
            }
            continue;
        }
        let after = quote_after(c, kind, quote);
        if quote == Quote::None && after != quote {
            open = line.len() - c.len_utf8();
        }
        quote = after;
    }
    Ok(line)
}

/// Whether `c` escapes the character after it in `kind`'s command line,
/// where `quote` is open, as `expand` reads it (the one after it is
/// `next`).
fn escapes(c: char, next: Option<char>, kind: Kind, quote: Quote) -> bool {
    match (kind, quote) {
        (Kind::Sh, Quote::None) => c == '\\',
        // in double quotes, a `\` before anything else is itself
        (Kind::Sh, Quote::Double) => c == '\\' && next.is_some_and(|n| r#"\"$`"#.contains(n)),
        (Kind::Csh | Kind::Fish, Quote::None) => c == '\\',
        (Kind::Csh, _) => c == '\\' && next.is_some_and(|n| "!\n".contains(n)),
        (Kind::Fish, Quote::Double) => c == '\\' && next.is_some_and(|n| r#"\"$"#.contains(n)),
        (Kind::Fish, Quote::Single) => c == '\\' && next.is_some_and(|n| r"\'".contains(n)),
        (Kind::Cmd, Quote::None) => c == '^',
        (Kind::PowerShell, Quote::None | Quote::Double) => c == '`',
        // As `in_quote` writes a name's, not PowerShell's.
        (Kind::PowerShell, Quote::Single) => c == '`' && next.is_some_and(is_pattern),
        _ => false,
    }
}

/// The quote that's open after `c`, where `quote` was, in `kind`'s
/// command line.
fn quote_after(c: char, kind: Kind, quote: Quote) -> Quote {
    // PowerShell's '' in single quotes (cmd's "" in double ones) goes out
    // and back in, which comes to the same.
    match (kind, quote, kind.quote_of(c)) {
        (Kind::Cmd, quote, '\'') => quote,
        (_, Quote::None, '\'') => Quote::Single,
        (_, Quote::Single, '\'') => Quote::None,
        (_, Quote::None, '"') => Quote::Double,
        (_, Quote::Double, '"') => Quote::None,
        (_, quote, _) => quote,
    }
}

/// A character of the word being written (see `word_before`): itself,
/// where it's written in the command (in UTF-16; an escaped one, at its
/// escape) and the quote it's in.
type Typed = (char, usize, Quote);

/// The word at the end of `command` (as typed after `:!`, up to the
/// cursor), as `kind`'s shell reads it: its characters, without the
/// quotes and escapes around them (see `Typed`), the quote still open at
/// its end, and whether it's a command's name, the first word of the
/// command line or after a `|`, `&`, `;` or `(`. A blank or an operator
/// (those, `<`, `>` and `)`) out of quotes starts a new one, and `\%` is a
/// `%`, and `\<cfile>` a `<cfile>`, as `expand` reads them.
fn word_before(command: &str, kind: Kind) -> (Vec<Typed>, Quote, bool) {
    let chars: Vec<char> = command.chars().collect();
    let mut word = Vec::new();
    let mut quote = Quote::None;
    let mut first = true;
    // where chars[i] is written, in UTF-16
    let mut at = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        // A pattern's character of a name, in double quotes (see `in_quote`).
        let pattern = chars.get(i + 2).copied().filter(|&c| is_pattern(c));
        if (kind, quote, c, next) == (Kind::PowerShell, Quote::Double, '`', Some('`'))
            && let Some(pattern) = pattern
        {
            word.push((pattern, at, quote));
            at += 3;
            i += 3;
            continue;
        }
        if c == '\\' && (next == Some('%') || is_cfile(&chars[i + 1..]))
            || escapes(c, next, kind, quote)
        {
            // a lone escape at the end escapes what's typed next
            if let Some(next) = next {
                word.push((next, at, quote));
                at += next.len_utf16();
            }
            at += 1;
            i += 2;
            continue;
        }
        let after = quote_after(c, kind, quote);
        if after != quote {
            quote = after;
        } else if quote == Quote::None && (c.is_whitespace() || "|&;<>()".contains(c)) {
            // a redirection's word is a file's
            if "|&;(".contains(c) {
                first = true;
            } else if !word.is_empty() || "<>)".contains(c) {
                first = false;
            }
            word.clear();
        } else {
            word.push((c, at, quote));
        }
        at += c.len_utf16();
        i += 1;
    }
    // A name's `%`, as `typed` writes it for cmd.
    let is_percent = |part: &[Typed]| part.iter().map(|&(c, _, _)| c).eq(PERCENT.chars());
    while let Some(at) = word.windows(PERCENT.len()).position(is_percent) {
        word.drain(at + 1..at + PERCENT.len());
    }
    (word, quote, first)
}

/// How a `%` of a name that cmd could take for a variable (`%CD%`) is
/// written: as a variable that holds one, as cmd fills them in in quotes
/// too, where nothing escapes a `%`, but only once.
const PERCENT: &str = "%KOIL_PERCENT%";

/// Whether `kind`'s shell could take a part of `name` for a variable, so
/// its `%`s are written as `PERCENT`.
fn has_variable(name: &str, kind: Kind) -> bool {
    kind == Kind::Cmd && name.matches('%').count() > 1
}

/// `name` (one Tab completes to) written where `quote` is open in `kind`'s
/// command line, so the shell reads it as it is: escaped as it must be
/// there, or for cmd.exe, which can't escape a blank, in a double quote it
/// opens (and leaves open, as what's typed next goes in it too); a line
/// break in quotes of its own, as after an escape it's left out, and so a
/// space that ends it, which the end of the command line loses; and each
/// `%` as `\%`, and a `<cfile>` as `\<cfile>`, which `expand` reads as
/// themselves. The home dir's `~/` stays, for the shell to expand. For
/// cmd, a `/` is a `\`, as its own commands read a `/` as an option (`type`,
/// `del`, `dir`: "The syntax of the command is incorrect").
fn typed(name: &str, kind: Kind, quote: Quote) -> String {
    typed_start(name, kind, quote, true)
}

/// `typed`, of what may be only the start of a name (not `whole`), which
/// more is typed after.
fn typed_start(name: &str, kind: Kind, quote: Quote, whole: bool) -> String {
    if name == "~/" {
        return name.to_string();
    }
    // PowerShell drops a blank a word starts with, also escaped.
    let blank =
        kind == Kind::PowerShell && quote == Quote::None && name.starts_with(char::is_whitespace);
    if is_home(name, kind) || blank {
        return format!("./{}", typed_in(name, kind, quote, whole));
    }
    typed_in(name, kind, quote, whole)
}

/// `typed_start`, of a name that's read as one from its start.
fn typed_in(name: &str, kind: Kind, quote: Quote, whole: bool) -> String {
    let plain = |c: char| c == '%' || is_plain(c, kind);
    let mut typed = String::new();
    let mut quote = quote;
    if kind == Kind::Cmd && quote == Quote::None && !name.chars().all(plain) {
        typed.push('"');
        quote = Quote::Double;
    }
    let variable = has_variable(name, kind);
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        match (kind, quote, c) {
            (Kind::Cmd, _, '/') => {
                typed.push('\\');
                continue;
            }
            (_, _, '%') if variable => {
                typed.push_str(&PERCENT.replace('%', r"\%"));
                continue;
            }
            (_, _, '%') => typed.push('\\'),
            (_, Quote::Single | Quote::Double, '<') if is_cfile(&chars[i..]) => typed.push('\\'),
            (_, Quote::None, c)
                if c == '\n' || whole && c.is_whitespace() && i + 1 == chars.len() =>
            {
                typed.push_str(&quoted(&c.to_string(), kind));
                continue;
            }
            (Kind::PowerShell, Quote::None, c) if !plain(c) => typed.push('`'),
            (Kind::Sh | Kind::Csh | Kind::Fish, Quote::None, c) if !plain(c) => typed.push('\\'),
            (_, Quote::None, _) => {}
            _ => {
                typed.push_str(&in_quote(c, kind, quote));
                continue;
            }
        }
        typed.push(c);
    }
    typed
}

/// Whether `kind`'s shell takes the relative path `path` for the home dir,
/// or one in it, also in quotes: PowerShell does a file called `~`.
fn is_home(path: &str, kind: Kind) -> bool {
    kind == Kind::PowerShell && (path == "~" || path.starts_with("~/"))
}

/// Whether `c` is nothing special in `kind`'s command line, so a word of
/// only such needs no quotes.
fn is_plain(c: char, kind: Kind) -> bool {
    let plain = match kind {
        Kind::Sh | Kind::Csh | Kind::Fish => "_-./:+,@",
        Kind::Cmd => r"_-.\/:+@~#",
        Kind::PowerShell => r"_-.\/:+~",
    };
    c.is_alphanumeric() || plain.contains(c)
}

/// How `c`, a character of a path, is written where `quote` is open (a
/// `Quote::Single` or `Double`) in `kind`'s command line, to be itself.
fn in_quote(c: char, kind: Kind, quote: Quote) -> String {
    let special = match (kind, quote) {
        (Kind::Sh, Quote::Double) => r#"\"$`"#.contains(c),
        // Out of them, in single ones, and in again.
        (Kind::Csh, Quote::Double) if "\"$`".contains(c) => return format!("\"'{c}'\""),
        (Kind::Csh, _) if "!\n".contains(c) => true,
        // Out of them, escaped, and in again.
        (Kind::Sh | Kind::Csh, Quote::Single) if c == '\'' => return r"'\''".to_string(),
        (Kind::Fish, Quote::Double) => r#"\"$"#.contains(c),
        (Kind::Fish, Quote::Single) => r"\'".contains(c),
        // A pattern's character, escaped for the pattern, which names.ps1
        // then takes for the name's.
        (Kind::PowerShell, Quote::Double) if is_pattern(c) => return format!("``{c}"),
        (Kind::PowerShell, Quote::Single) if is_pattern(c) => true,
        (Kind::PowerShell, Quote::Double) => "`$".contains(c) || kind.quote_of(c) == '"',
        // Twice.
        (Kind::PowerShell, Quote::Single) if kind.quote_of(c) == '\'' => return format!("{c}{c}"),
        // cmd's `"`, which a path on Windows can't have.
        _ => false,
    };
    match (special, kind) {
        (false, _) => c.to_string(),
        (true, Kind::PowerShell) => format!("`{c}"),
        (true, _) => format!("\\{c}"),
    }
}

/// What Tab completes at the end of `command` (as typed after `:!`, up to
/// the cursor) for `kind`'s shell: the word being written there (see
/// `word_before`), as a command's name the commands on `path` (a PATH, see
/// `commands_for`), or else as `complete_path` completes it as a path (to
/// dirs and files, from the open dir, where the command runs: see
/// `listing::complete`), as is a command's that's a path (with a `/`, or
/// starting with `.` or `~`); each written as the shell reads it (see
/// `typed`) from where its part is written in `command` (in UTF-16), with
/// the name as it is for the options to show (`label`).
pub fn complete(
    command: &str,
    kind: Kind,
    path: &OsStr,
    complete_path: impl FnOnce(&str) -> listing::Completion,
) -> listing::Completion {
    let (word, open, first) = word_before(command, kind);
    let text: String = word.iter().map(|&(c, _, _)| c).collect();
    let path = match first && !text.starts_with(['.', '~']) && !text.contains(['/', '\\']) {
        true => commands_for(&text, path),
        // cmd's `\` too, as a path has it here.
        false if kind == Kind::Cmd => complete_path(&text.replace('\\', "/")),
        false => complete_path(&text),
    };
    // the character the part starts at (its start is in UTF-16)
    let mut units = 0;
    let first = word.iter().position(|&(c, _, _)| {
        let here = units >= path.start;
        units += c.len_utf16();
        here
    });
    let (mut start, mut quote) = match first.map(|k| word[k]) {
        Some((_, at, quote)) => (at, quote),
        None => (listing::utf16_len(command), open),
    };
    // What's before the part is written again if cmd wouldn't read it as a
    // path: with a `/`, which starts an option (`dir only/a` is `dir only`
    // with one), but one at its start may be one.
    let before: String = word
        .iter()
        .take(first.unwrap_or(word.len()))
        .map(|&(c, _, _)| c)
        .collect();
    let option = before.starts_with('/') && !before.starts_with("//");
    let again = match kind == Kind::Cmd && before.contains('/') && !option {
        true => before.as_str(),
        false => "",
    };
    if let (false, Some(&(_, at, open))) = (again.is_empty(), word.first()) {
        (start, quote) = (at, open);
    }
    // the one it can be, if there's only one
    let name = match path.options.as_slice() {
        [option] => option.name.clone(),
        _ => String::new(),
    };
    let options = (path.options.into_iter())
        .map(|choice| listing::Choice {
            name: typed(&format!("{again}{}", choice.name), kind, quote),
            label: match choice.label.is_empty() {
                true => choice.name,
                false => choice.label,
            },
            ..choice
        })
        .collect();
    let fill = match path.fill.is_empty() {
        true => String::new(),
        false => typed_start(
            &format!("{again}{}", path.fill),
            kind,
            quote,
            path.fill == name,
        ),
    };
    listing::Completion {
        start,
        fill,
        options,
    }
}

/// The commands on `path` (a PATH's dirs) that `part` can be the start of
/// (or that have its characters in order, if none is), as Tab completes a
/// path (see `listing::complete`, smart case too): the files that can run
/// (on Windows, by their extension, which `PATHEXT` has, and which their
/// names leave out, as the shell does), each once, as the first dir with
/// it has it.
fn commands_for(part: &str, path: &OsStr) -> listing::Completion {
    let mut found: BTreeMap<String, PathBuf> = BTreeMap::new();
    for dir in env::split_paths(path) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if let Some(name) = name.to_str().and_then(command_name) {
                found.entry(name).or_insert_with(|| entry.path());
            }
        }
    }
    let ignore_case = !part.chars().any(char::is_uppercase);
    let starts = |name: &str| match ignore_case {
        true => name.to_lowercase().starts_with(&part.to_lowercase()),
        false => name.starts_with(part),
    };
    // Only those that match are asked whether they can run, a stat each.
    let names_where = |matches: &dyn Fn(&str) -> bool| -> Vec<String> {
        (found.iter())
            .filter(|(name, file)| matches(name) && runs(file))
            .map(|(name, _)| name.clone())
            .collect()
    };
    let mut names = names_where(&starts);
    if names.is_empty() {
        names = names_where(&|name| listing::has_in_order(name, part));
    }
    listing::completion_of(&names, part, 0)
}

/// The command a file in PATH named `name` is: itself, but on Windows only
/// one with an extension `PATHEXT` has, without it.
fn command_name(name: &str) -> Option<String> {
    if !cfg!(windows) {
        return Some(name.to_string());
    }
    let extensions = env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
    let (stem, extension) = name.rsplit_once('.')?;
    (extensions.split(';'))
        .any(|e| {
            e.strip_prefix('.')
                .is_some_and(|e| e.eq_ignore_ascii_case(extension))
        })
        .then(|| stem.to_string())
}

/// Whether `file` (in PATH) is a file that can run: on Unix, one with an
/// `x` (a link's, the file it links to).
fn runs(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        file.is_file()
    }
}

/// The PATH `:!` runs commands with (see `command`): with `read`, the one
/// read from the user's shell (see `environment`), once it has been, else
/// Koil's own.
pub fn search_path(read: bool) -> OsString {
    let vars = match ENVIRONMENT.get() {
        Some(Environment::Read(vars)) if read => Some(vars),
        _ => None,
    };
    let read_path = vars.and_then(|vars| vars.iter().find(|(name, _)| name == "PATH"));
    match read_path {
        Some((_, path)) => path.clone(),
        None => env::var_os("PATH").unwrap_or_default(),
    }
}

/// vim's file name modifiers (`:p:h`) at `chars[*i..]`, which `i` goes
/// past.
fn modifiers(chars: &[char], i: &mut usize) -> Vec<char> {
    let mut modifiers = Vec::new();
    while chars.get(*i) == Some(&':') && chars.get(*i + 1).is_some_and(|m| "phtre".contains(*m)) {
        modifiers.push(chars[*i + 1]);
        *i += 2;
    }
    modifiers
}

/// The verbs of PowerShell's commands that files are given to
/// (`Get-Content`), which are of a set it has, so a program's name with a
/// `-` in it isn't taken for one (`git-lfs`).
const VERBS: &str = "add clear compress convert copy expand export format get import invoke join \
                     measure move new out push remove rename resolve select set split start test \
                     unblock update write";

/// What PowerShell calls some of them for short, but not where it's not on
/// Windows those that are programs there.
const ALIASES: &str = "ac chdir clc cli copy cpi cvpa del dir echo erase fhx gc gci gi gp ii ipcsv \
                       ipmo mi move ni pushd rd ren ri rni rvpa sc sl sls type";
const WINDOWS_ALIASES: &str = "cat cd cp ls mv rm rmdir";

/// Whether the command at the end of PowerShell's `line` is one of its own,
/// which takes several paths as a list (`a, b`), not a program.
fn runs_own(line: &str) -> bool {
    let mut name = String::new();
    let mut named = false;
    let mut quote = Quote::None;
    for c in line.chars() {
        let after = quote_after(c, Kind::PowerShell, quote);
        let is = |also: &str| quote == Quote::None && also.contains(c);
        // Another command, also one whose output a variable gets.
        if is("|&;({") || is("=") && name.starts_with('$') {
            name.clear();
            named = false;
        } else if quote == Quote::None && c.is_whitespace() {
            named = !name.is_empty();
        } else if !named {
            name.push(c);
        }
        quote = after;
    }
    let name = name.to_ascii_lowercase();
    let among = |names: &str, name: &str| names.split_whitespace().any(|one| one == name);
    match name.split_once('-') {
        Some((verb, noun)) => among(VERBS, verb) && noun.chars().all(char::is_alphanumeric),
        None => among(ALIASES, &name) || cfg!(windows) && among(WINDOWS_ALIASES, &name),
    }
}

/// `words` (paths) put in a command line of `kind`'s, where `quote` is
/// open, with `between` them: each quoted if it must be. One in quotes is escaped as they need;
/// several close them, to be words of their own, and open them again
/// after: apart from those, but in Unix's shells, as elsewhere a quote right
/// after one that closes is a character (`'''a b'` is `'a b` to PowerShell,
/// and three `"` do the same to a program cmd runs).
fn inserted(words: &[String], kind: Kind, quote: Quote, between: &str) -> String {
    let apart = || (words.iter().map(|w| quoted(w, kind)).collect::<Vec<_>>()).join(between);
    let mark = match quote {
        Quote::Single => '\'',
        _ => '"',
    };
    let blank = if kind.is_unix() { "" } else { " " };
    match (quote, words) {
        (Quote::None, _) => apart(),
        (_, [word]) => written(word, kind, quote),
        _ => format!("{mark}{blank}{}{blank}{mark}", apart()),
    }
}

/// `word` as one word of `kind`'s command line: as it is if nothing in it
/// is special there, else quoted.
pub fn quoted(word: &str, kind: Kind) -> String {
    if !word.is_empty() && word.chars().all(|c| is_plain(c, kind)) {
        return word.to_string();
    }
    let (mark, quote) = match kind {
        Kind::Cmd => ('"', Quote::Double),
        _ => ('\'', Quote::Single),
    };
    format!("{mark}{}{mark}", written(word, kind, quote))
}

/// `word` where `quote` is open (a `Quote::Single` or `Double`) in `kind`'s
/// command line, to be itself.
fn written(word: &str, kind: Kind, quote: Quote) -> String {
    let written: String = word.chars().map(|c| in_quote(c, kind, quote)).collect();
    match has_variable(word, kind) {
        true => written.replace('%', PERCENT),
        false => written,
    }
}

/// How `%` writes `file` (an absolute path, or a URL for `<cfile>`) in a
/// command run in `cwd`: relative to it if it's in it (`.` for itself),
/// else as it is, with vim's `modifiers` (see `modified`), and with `/`
/// between its parts, but for cmd.exe and PowerShell on Windows, `\`. A
/// relative path that starts with `-` starts with `./`, so it isn't read
/// as an option, as does one that would be the home dir (see `is_home`).
/// For those two, one that Windows reads as another is whole and verbatim
/// (`\\?\C:\dir\a.`): `del a.` deleted `a`. Not only a name (`%:t`), or an
/// extension.
fn word(file: &Path, cwd: &Path, kind: Kind, modifiers: &[char]) -> String {
    let slashes = |path: &Path| match cfg!(windows) {
        true => path.to_string_lossy().replace('\\', "/"),
        false => path.to_string_lossy().into_owned(),
    };
    let full = slashes(file);
    let mut word = match file.strip_prefix(cwd) {
        Ok(rest) if rest.as_os_str().is_empty() => ".".to_string(),
        Ok(rest) => slashes(rest),
        Err(_) => full.clone(),
    };
    for &modifier in modifiers {
        word = modified(&word, &full, modifier);
    }
    if word.starts_with('-') || is_home(&word, kind) {
        word = format!("./{word}");
    }
    // A URL (`<cfile>` on one) keeps its `/`s.
    if !cfg!(windows) || kind.is_unix() || full.contains("://") {
        return word;
    }
    let word = word.replace('/', "\\");
    let is_path = !matches!(modifiers.last(), Some('t' | 'e'));
    match is_path && names::misread(Path::new(&word)) {
        true => names::exact(&cwd.join(&word))
            .to_string_lossy()
            .into_owned(),
        false => word,
    }
}

/// `path` (with `/` between its parts) with one of vim's file name
/// modifiers: `p` is `full` (the absolute path), `h` the dir it's in (`.`
/// if it's relative and has none), `t` its name, `r` it without its
/// extension, and `e` its extension.
fn modified(path: &str, full: &str, modifier: char) -> String {
    let (dir, name) = match path.rfind('/') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    };
    let dot = name.rfind('.').filter(|&i| i > 0);
    match modifier {
        'p' => full.to_string(),
        'h' if path.rfind('/').is_none() => ".".to_string(),
        // a root (`/`, `C:/`) keeps its slash
        'h' if dir.is_empty() || dir.ends_with(':') => format!("{dir}/"),
        'h' => dir.to_string(),
        't' => name.to_string(),
        'r' => match dot {
            Some(i) => path[..path.len() - name.len() + i].to_string(),
            None => path.to_string(),
        },
        'e' => dot.map(|i| name[i + 1..].to_string()).unwrap_or_default(),
        _ => path.to_string(),
    }
}

#[cfg(test)]
mod tests;
