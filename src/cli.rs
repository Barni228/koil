//! What Koil does with its command line (read by args.rs): what the window
//! starts with, stdin's text, and `-p`'s output.

use std::io::{self, IsTerminal, Read, Stdin, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

pub use crate::args::{Args, parse};
use crate::{document, stored};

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

/// The dir Koil is in while it runs: none that it would be in the way of.
pub fn away() -> PathBuf {
    match cfg!(windows) {
        true => std::env::home_dir().unwrap_or_else(std::env::temp_dir),
        false => "/".into(),
    }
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
            // `:find`, before the rest, so they run in what it lists.
            commands: (self.find.iter())
                .map(|words| format!("find {words}"))
                .chain(self.commands.iter().cloned())
                .collect(),
            text: self.text.clone(),
            print: self.print,
            wait: self.wait || self.print,
            existing: self.existing,
        }
    }

    /// Has Koil leave the dir it was started in, which Explorer starts it in
    /// for a file there: on Windows, a dir a program is in can't be renamed
    /// or deleted, nor its disk ejected, whatever Koil shows by then. What
    /// it was given is from there, so that's made whole first.
    pub fn leave_dir(&mut self) {
        self.path = self.path.take().and_then(document::given_path);
        // If it can't, it stays there.
        let _ = std::env::set_current_dir(away());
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
    find: None,
    text: None,
    existing: false,
    wait: false,
    foreground: false,
    serve: false,
    from_cli: false,
});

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
        args.text = Some(stored::decode_for_editor(bytes, false));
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
    out.write_all(stored::unheld(text).as_bytes())?;
    out.flush()
}

/// Has what's printed next show in the console Koil was started from, on
/// Windows, where a release build is a GUI app, which has none of its own:
/// `--help` would show nothing. Not if its output goes somewhere already
/// (`koil --help > help.txt`), as when the `koil` command started it.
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
    use crate::args::command;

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
        // Given again, as an alias has it too, it's as given once.
        assert!(run(&["-w", "-w", "src"]).wait);
        assert!(run(&["-r", "src", "--reveal"]).reveal);
        assert_eq!(run(&["-f", "a", "-f", "b"]).find.as_deref(), Some("b"));
        assert_eq!(run(&["-c", "a", "-c", "b"]).commands, ["a", "b"]);
        assert!(run(&["--foreground"]).foreground);
        assert!(run(&["--serve"]).serve);
        assert!(run(&["--from-cli", "src"]).from_cli && !run(&["src"]).from_cli);
        let help = command().render_long_help().to_string();
        assert!(
            !help.contains("--from-cli") && !help.contains("--serve"),
            "{help}"
        );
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
    fn test_parse_find() {
        for flag in ["-f", "--find"] {
            let args = run(&[flag, "koil *.rs", "src", "-c", "norm G"]);
            assert_eq!(args.find.as_deref(), Some("koil *.rs"));
            assert_eq!(args.path.as_deref(), Some("src"));
            assert_eq!(args.start().commands, ["find koil *.rs", "norm G"]);
        }
        assert_eq!(run(&["src"]).start().commands, Vec::<String>::new());
        assert_eq!(error(&["--find"]), ErrorKind::InvalidValue);
        for flag in ["-r", "-s", "-p"] {
            assert_eq!(
                error(&["--find", "x", flag, "src"]),
                ErrorKind::ArgumentConflict
            );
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

    /// Koil isn't in the dir it was started in any more, which couldn't be
    /// renamed or deleted on Windows until it quit; and what it was given
    /// is still from there. In a process of its own, as the dir is the
    /// process's.
    #[test]
    fn test_leave_dir() {
        const DIR: &str = "KOIL_TEST_LEAVE_DIR";
        if let Some(dir) = std::env::var_os(DIR) {
            let dir = PathBuf::from(dir);
            assert_eq!(std::env::current_dir().unwrap(), dir);
            for path in ["a.txt", "../b"] {
                std::env::set_current_dir(&dir).unwrap();
                let mut args = run(&[path]);
                let start = args.start();
                args.leave_dir();
                assert!(!std::env::current_dir().unwrap().starts_with(&dir));
                assert_eq!(args.start(), start);
            }
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().canonicalize().unwrap();
        // Not verbatim, as a dir a program is started in isn't.
        let shown = dir
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string();
        let tried = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "cli::tests::test_leave_dir"])
            .current_dir(&shown)
            .env(DIR, &shown)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&tried.stdout);
        assert!(
            tried.status.success() && said.contains("1 passed"),
            "{said}"
        );
    }
}
