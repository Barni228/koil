use std::ffi::OsString;
use std::io::{self, IsTerminal, Read, Stdin, Write};
use std::sync::Mutex;

use clap::error::ErrorKind;
use clap::{Arg, ArgAction, ArgMatches, Command, arg, command};
use serde::{Deserialize, Serialize};

use crate::document;

/// What Koil starts with, as the command line says.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// The dir, pattern or file to open, as written.
    pub path: Option<String>,
    /// Whether Koil starts in the scratchpad: `-s` (`-t`), `-p`, or text
    /// from stdin.
    pub scratchpad: bool,
    /// Whether Koil prints the scratchpad's text as it quits (`-p`, see
    /// `print_scratchpad`).
    pub print: bool,
    /// Whether to read stdin even if it's a terminal (`-`).
    pub stdin: bool,
    /// Whether to list the dir the path is in, on its entry, rather than
    /// the path itself (`-r`).
    pub reveal: bool,
    /// The line to put the cursor on (`+N`), 0 for the last one (`+`).
    pub line: Option<u32>,
    /// The Ex commands to run once what's shown is (`-c`), in order.
    pub commands: Vec<String>,
    /// The scratchpad's text, from stdin (see `read_stdin`).
    pub text: Option<String>,
    /// Whether a Koil running already opens the path in the window used
    /// last, rather than a new one (`-e`, see instance.rs).
    pub existing: bool,
    /// Whether to wait until the window closes (`-w`; `-p` waits too).
    pub wait: bool,
    /// Whether Koil runs in this process, apart from one running already,
    /// until it quits (`--foreground`).
    pub foreground: bool,
    /// Whether another Koil's command line started this one, to open what
    /// it asks for: with no window until then (`--serve`, hidden; see
    /// instance.rs).
    pub serve: bool,
}

/// What a window shows as it opens (main.qml's `startUp`), as JSON: what
/// the command line asks for, with the path absolute from the dir it was
/// given in, so another Koil can open it (see instance.rs), and how.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    /// The dir, pattern or file; empty for none.
    pub path: String,
    pub scratchpad: bool,
    pub reveal: bool,
    /// `+N`'s line: 0 for the last, -1 for none.
    pub line: i32,
    pub commands: Vec<String>,
    /// The scratchpad's text from stdin, if any.
    pub text: Option<String>,
    /// Whether the scratchpad's text goes back as the window closes (`-p`).
    pub print: bool,
    /// Whether the command line waits until the window closes.
    pub wait: bool,
    /// Whether it opens in the window used last.
    pub existing: bool,
}

impl Args {
    /// What the window shows (see `Start`).
    pub fn start(&self) -> Start {
        Start {
            path: self
                .path
                .clone()
                .and_then(document::given_path)
                .unwrap_or_default(),
            scratchpad: self.scratchpad,
            reveal: self.reveal,
            line: self
                .line
                .map_or(-1, |line| i32::try_from(line).unwrap_or(i32::MAX)),
            commands: self.commands.clone(),
            text: self.text.clone(),
            print: self.print,
            wait: self.wait || self.print,
            existing: self.existing,
        }
    }
}

/// The command line Koil was started with, for the Document to give QML:
/// `main` sets it before the app runs.
pub static ARGS: Mutex<Args> = Mutex::new(Args {
    path: None,
    scratchpad: false,
    print: false,
    stdin: false,
    reveal: false,
    line: None,
    commands: Vec::new(),
    text: None,
    existing: false,
    wait: false,
    foreground: false,
    serve: false,
});

/// command line options, which `parse` reads. clap fills the positionals in
/// order, but `+N` and `-` can come before the path or after it, so they're
/// told apart by what they are; `[+N]` is only there for the help. After
/// `--`, every one is a path (`escaped`), as in vim, even `-` or `+N`.
pub fn command() -> Command {
    command!()
        .about("Koil edits a directory as text, with vim's keys.")
        .arg(
            arg!(-s --scratchpad "Start in the scratchpad, over PATH's listing")
                .visible_short_alias('t')
                .visible_alias("temp"),
        )
        .arg(arg!(-p --print "Print the scratchpad's text when the window closes (starts in it)"))
        .arg(arg!(-r --reveal "List the directory PATH is in, with the cursor on PATH"))
        .arg(
            arg!(-e --existing "Open PATH in the Koil window used last, not in a new one")
                .visible_alias("reuse-window"),
        )
        .arg(arg!(-w --wait "Wait until the window closes"))
        .arg(arg!(--foreground "Run a Koil of its own in this process, until it quits"))
        .arg(Arg::new("serve").long("serve").action(ArgAction::SetTrue).hide(true))
        .arg(
            arg!(-c --command <COMMAND> "Run an Ex command once PATH is shown, like 'set sort=size'")
                .action(ArgAction::Append),
        )
        .arg(arg!([PATH] "A directory, or a glob or regex of files, to list, or a file to edit"))
        .arg(arg!([line] "Put the cursor on line N (+ alone: the last line)").value_name("+N"))
        .arg(Arg::new("more").num_args(0..).hide(true))
        .arg(Arg::new("escaped").num_args(0..).last(true).hide(true))
        .after_long_help(
            "Koil opens PATH in a new window of the Koil running (starting one if none is)\n\
             and returns at once. `-e` opens it in the window used last instead, and `-w`\n\
             waits until the window closes, as an editor for git:\n\
             \x20 git config --global core.editor 'koil -w'\n\
             \n\
             Without a PATH, Koil lists the folder from the `Start in` setting.\n\
             `-` as a PATH puts the text read from stdin in the scratchpad.\n\
             Piped text also goes to the scratchpad, `git diff | koil`.\n\
             `-p` prints the scratchpad once its window closes, so text can be edited in a pipe:\n\
             \x20 ls | koil -p | sort\n\
             `-r` shows a file or directory where it is, as Space r shows one in the file manager:\n\
             \x20 koil -r ~/src/main.rs\n\
             \n\
             Each `-c` runs a command as if typed after `:` (after `+N`), for example:\n\
             \x20 koil ~/src -c 'set sort=size wrap' -c 'norm G'\n\
             opens ~/src, sorting by size, wrap enabled, cursor on last line.\n\
             If one command fails, the rest don't run.",
        )
}

/// Reads the command line `args`, the program's name first. Qt is given
/// them too (cxx-qt passes it all of them), so options it reads
/// (`-platform`, `-style`, `-reverse`) can't be Koil's, and here they're
/// unknown: Qt's environment variables (`QT_QPA_PLATFORM`) still work. The
/// error is clap's, `--help` and `--version` too, which `exit` prints.
pub fn parse(args: impl IntoIterator<Item = impl Into<OsString>>) -> Result<Args, clap::Error> {
    // The process serial number older macOS gives an app it launches, which
    // clap would read as -p, -s, -n and so on.
    let args = args
        .into_iter()
        .map(Into::into)
        .filter(|arg| !arg.to_string_lossy().starts_with("-psn_"));
    let mut command = command();
    let matches = command.try_get_matches_from_mut(args)?;
    let print = matches.get_flag("print");
    let mut parsed = Args {
        scratchpad: matches.get_flag("scratchpad") || print,
        print,
        reveal: matches.get_flag("reveal"),
        commands: values(&matches, "command"),
        existing: matches.get_flag("existing"),
        wait: matches.get_flag("wait"),
        foreground: matches.get_flag("foreground"),
        serve: matches.get_flag("serve"),
        ..Args::default()
    };
    let mut paths = values(&matches, "escaped");
    for arg in ["PATH", "line", "more"]
        .into_iter()
        .flat_map(|id| values(&matches, id))
    {
        if arg == "-" {
            parsed.stdin = true;
        } else if let Some(n) = arg.strip_prefix('+') {
            let line = line(n).ok_or_else(|| {
                let message = format!("'{arg}' isn't a line number, like +42");
                command.error(ErrorKind::ValueValidation, message)
            })?;
            parsed.line = Some(line);
        } else {
            paths.push(arg);
        }
    }
    if paths.len() > 1 {
        // Most likely a pattern the shell expanded.
        let message = format!(
            "one PATH at a time, not {}\n\n  \
             tip: quote a pattern, like '*.rs', for Koil to read it, not the shell",
            paths.len()
        );
        return Err(command.error(ErrorKind::TooManyValues, message));
    }
    parsed.path = paths.pop();
    // Not clap's `requires`: `+N` fills PATH there, and a path after `--`
    // doesn't.
    if parsed.reveal && parsed.path.is_none() {
        let message = "-r shows a PATH where it is, but none was given";
        return Err(command.error(ErrorKind::MissingRequiredArgument, message));
    }
    Ok(parsed)
}

/// The values the command line gave the argument `id`.
fn values(matches: &ArgMatches, id: &str) -> Vec<String> {
    matches
        .get_many::<String>(id)
        .map_or_else(Vec::new, |values| values.cloned().collect())
}

/// The line `+N` stands for, `n` being what's after the `+`, as vim reads
/// it: 0 (the last line) for none, and the first line for 0.
fn line(n: &str) -> Option<u32> {
    match n {
        "" => Some(0),
        n => n.parse::<u32>().ok().map(|n| n.max(1)),
    }
}

/// Puts what's read from stdin in `args.text` if it's asked for (`-`), from
/// a terminal until Ctrl-D, or else if it's a pipe or a file (`< notes.txt`)
/// and has something in it; either way, Koil then starts in the scratchpad.
/// It's read to its end before the window opens, as vim's `-` does.
pub fn read_stdin(args: &mut Args) {
    // The web has no stdin: Emscripten would ask for it with a prompt.
    if cfg!(target_os = "emscripten") {
        return;
    }
    let stdin = std::io::stdin();
    if !args.stdin && !piped(&stdin) {
        return;
    }
    if stdin.is_terminal() {
        let end = if cfg!(windows) {
            "Ctrl-Z, Enter"
        } else {
            "Ctrl-D"
        };
        eprintln!("koil: reading the scratchpad's text from stdin, until {end}");
    }
    let mut bytes = Vec::new();
    // What it could read, if something went wrong after.
    let _ = stdin.lock().read_to_end(&mut bytes);
    if args.stdin || !bytes.is_empty() {
        args.text = Some(document::decode_lossy(bytes));
        args.scratchpad = true;
    }
}

/// Whether stdin is a pipe or a file. Not a terminal, nor `/dev/null`,
/// which an app launched from Finder or the Dock has, nor a device that
/// never ends, like `/dev/zero`.
#[cfg(unix)]
fn piped(stdin: &Stdin) -> bool {
    use std::fs::File;
    use std::os::fd::AsFd;
    use std::os::unix::fs::FileTypeExt;

    let Ok(fd) = stdin.as_fd().try_clone_to_owned() else {
        return false;
    };
    File::from(fd)
        .metadata()
        .is_ok_and(|meta| meta.file_type().is_fifo() || meta.is_file())
}

/// Whether stdin is a pipe or a file: not a console. An app launched from
/// Explorer has none, which reads as empty.
#[cfg(windows)]
fn piped(stdin: &Stdin) -> bool {
    !stdin.is_terminal()
}

/// Prints `text`, the scratchpad's as Koil quits, for `-p` (see
/// `write_scratchpad`). Nothing else Koil does writes to stdout, nor starts
/// what could (shell commands' goes to a pipe of their own), so a pipe
/// reading it gets the text alone.
pub fn print_scratchpad(text: &str) {
    attach_console();
    // A reader that's gone (`| head -1`) isn't Koil's error.
    let _ = write_scratchpad(&mut io::stdout().lock(), text);
}

/// Writes `text` to `out` as it is, with no line break added, so `hi`
/// prints `hi`.
fn write_scratchpad(out: &mut impl Write, text: &str) -> io::Result<()> {
    out.write_all(text.as_bytes())?;
    out.flush()
}

/// Has what's printed next show in the console Koil was started from, on
/// Windows, where a release build is a GUI app, which has none of its own:
/// `--help` would show nothing. Not if its output goes somewhere already
/// (`koil --help > help.txt`). Untried.
pub fn attach_console() {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;

        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        unsafe extern "system" {
            fn AttachConsole(process_id: u32) -> i32;
        }
        if std::io::stdout().as_raw_handle().is_null() {
            // SAFETY: it only fails if there's no console to attach to.
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::error::ErrorKind;

    use super::*;

    fn parse(args: &[&str]) -> Result<Args, clap::Error> {
        super::parse(std::iter::once("koil").chain(args.iter().copied()))
    }

    fn run(args: &[&str]) -> Args {
        parse(args).unwrap_or_else(|err| panic!("{args:?} gave {err}"))
    }

    fn error(args: &[&str]) -> ErrorKind {
        parse(args).expect_err("an error").kind()
    }

    #[test]
    fn test_command() {
        command().debug_assert();
    }

    #[test]
    fn test_parse() {
        assert_eq!(run(&[]), Args::default());
        assert_eq!(run(&["src"]).path.as_deref(), Some("src"));
        for flag in ["-s", "--scratchpad", "-t", "--temp"] {
            let args = run(&[flag, "src"]);
            assert!(args.scratchpad);
            assert_eq!(args.path.as_deref(), Some("src"));
        }
        let args = run(&["-"]);
        assert!(args.stdin && !args.scratchpad && args.path.is_none());
        let args = run(&["src", "-"]);
        assert!(args.stdin);
        assert_eq!(args.path.as_deref(), Some("src"));
        for flag in ["-p", "--print"] {
            let args = run(&[flag]);
            assert!(args.print && args.scratchpad);
        }
        assert!(!run(&["-s"]).print);
        assert_eq!(run(&["-psn_0_1234"]), Args::default());
        assert_eq!(error(&["-s", "--help", "--bogus"]), ErrorKind::DisplayHelp);
        assert_eq!(error(&["-h"]), ErrorKind::DisplayHelp);
        assert_eq!(error(&["-V"]), ErrorKind::DisplayVersion);
        assert_eq!(error(&["--bogus", "--help"]), ErrorKind::UnknownArgument);
        assert_eq!(
            error(&["-platform", "offscreen"]),
            ErrorKind::UnknownArgument
        );
        assert_eq!(error(&["a.rs", "b.rs"]), ErrorKind::TooManyValues);
        assert_eq!(error(&["a.rs", "b.rs", "c.rs"]), ErrorKind::TooManyValues);
        let message = parse(&["a.rs", "b.rs"]).unwrap_err().to_string();
        assert!(message.contains("one PATH at a time, not 2"), "{message}");
    }

    #[test]
    fn test_parse_windows() {
        for flag in ["-e", "--existing", "--reuse-window"] {
            let args = run(&[flag, "src"]);
            assert!(args.existing && !args.wait);
            assert_eq!(args.path.as_deref(), Some("src"));
        }
        for flag in ["-w", "--wait"] {
            assert!(run(&[flag]).wait);
        }
        assert!(run(&["--foreground"]).foreground);
        assert!(run(&["--serve"]).serve);
        assert!(!run(&["src"]).start().wait);
        // -p waits for the text.
        let start = run(&["-p"]).start();
        assert!(start.wait && start.print && start.scratchpad);
    }

    #[test]
    fn test_start() {
        let mut args = run(&["+3", "-c", "set nu", "-r", "-e", "src/main.rs"]);
        args.text = Some("piped".to_string());
        let start = args.start();
        assert_eq!(
            Some(start.path.clone()),
            document::given_path("src/main.rs".to_string())
        );
        assert!(start.reveal && start.existing && !start.wait && !start.print);
        assert_eq!(start.line, 3);
        assert_eq!(start.commands, ["set nu"]);
        assert_eq!(start.text.as_deref(), Some("piped"));
        let start = run(&[]).start();
        assert_eq!((start.path.as_str(), start.line), ("", -1));
        assert_eq!(run(&["+"]).start().line, 0);
        // As QML reads it, and the Koil running.
        let json = serde_json::to_string(&args.start()).unwrap();
        assert_eq!(serde_json::from_str::<Start>(&json).unwrap(), args.start());
    }

    #[test]
    fn test_write_scratchpad() {
        let written = |text: &str| {
            let mut out = Vec::new();
            write_scratchpad(&mut out, text).unwrap();
            String::from_utf8(out).unwrap()
        };
        assert_eq!(written(""), "");
        assert_eq!(written("a\nb"), "a\nb");
        assert_eq!(written("a\nb\n"), "a\nb\n");
        assert_eq!(written("\n"), "\n");
    }

    #[test]
    fn test_parse_after_dashes() {
        let args = run(&["-s", "--", "-s"]);
        assert!(args.scratchpad);
        assert_eq!(args.path.as_deref(), Some("-s"));
        let args = run(&["--", "-"]);
        assert!(!args.stdin);
        assert_eq!(args.path.as_deref(), Some("-"));
        let args = run(&["--", "+3"]);
        assert_eq!(args.line, None);
        assert_eq!(args.path.as_deref(), Some("+3"));
        assert_eq!(run(&["--", "--"]).path.as_deref(), Some("--"));
        assert_eq!(run(&["+3", "--", "a"]).line, Some(3));
        assert_eq!(error(&["--", "a", "b"]), ErrorKind::TooManyValues);
        assert_eq!(error(&["a", "--", "b"]), ErrorKind::TooManyValues);
    }

    #[test]
    fn test_parse_line() {
        let args = run(&["+42", "notes.txt"]);
        assert_eq!(args.line, Some(42));
        assert_eq!(args.path.as_deref(), Some("notes.txt"));
        let args = run(&["notes.txt", "+42"]);
        assert_eq!(args.line, Some(42));
        assert_eq!(args.path.as_deref(), Some("notes.txt"));
        let args = run(&["-", "+3", "src"]);
        assert!(args.stdin);
        assert_eq!(args.line, Some(3));
        assert_eq!(args.path.as_deref(), Some("src"));
        assert_eq!(run(&["+"]).line, Some(0));
        assert_eq!(run(&["+0"]).line, Some(1));
        assert_eq!(run(&["+1", "+7"]).line, Some(7));
        assert_eq!(error(&["+x"]), ErrorKind::ValueValidation);
        assert_eq!(error(&["+-1"]), ErrorKind::ValueValidation);
    }

    #[test]
    fn test_parse_reveal() {
        for flag in ["-r", "--reveal"] {
            let args = run(&[flag, "src/main.rs"]);
            assert!(args.reveal);
            assert_eq!(args.path.as_deref(), Some("src/main.rs"));
        }
        assert!(!run(&["src"]).reveal);
        assert!(run(&["src", "-r", "+3"]).reveal);
        assert_eq!(run(&["-r", "--", "-s"]).path.as_deref(), Some("-s"));
        // `+N` and `-` aren't paths
        for args in [&["-r"][..], &["-r", "+3"], &["-r", "-"]] {
            assert_eq!(error(args), ErrorKind::MissingRequiredArgument, "{args:?}");
        }
    }

    #[test]
    fn test_parse_commands() {
        let args = run(&[
            "-c",
            "set sort=size",
            "src",
            "--command",
            "normal G",
            "-c=set wrap",
        ]);
        assert_eq!(args.commands, ["set sort=size", "normal G", "set wrap"]);
        assert_eq!(args.path.as_deref(), Some("src"));
        assert_eq!(run(&["+3", "-c", "set nu"]).line, Some(3));
        assert_eq!(run(&["--", "-c"]).path.as_deref(), Some("-c"));
        assert_eq!(error(&["-c"]), ErrorKind::InvalidValue);
    }
}
