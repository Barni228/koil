//! The command line's options, as `parse` reads them, apart from what Koil
//! does with them (cli.rs, instance.rs). Without Qt, or anything else of
//! Koil's: the `koil` command on Windows (src/bin/koil-cli.rs) reads them
//! too, compiling this file on its own, as Koil's library would bring Qt
//! with it.

use std::ffi::OsString;

use clap::error::ErrorKind;
use clap::{Arg, ArgAction, ArgMatches, Command, arg, command};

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
    /// Words to find in the path, as Space f finds them (`--find`), which
    /// `:find` lists before `-c`'s commands run.
    pub find: Option<String>,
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
    /// Whether the `koil` command started this one, and waits for it
    /// (`--from-cli`, hidden; see src/bin/koil-cli.rs): it hands what it's
    /// asked for to a Koil, as from a terminal, and doesn't run as Koil.
    pub from_cli: bool,
}

/// command line options, which `parse` reads. clap fills the positionals in
/// order, but `+N` and `-` can come before the path or after it, so they're
/// told apart by what they are; `[+N]` is only there for the help. After
/// `--`, every one is a path (`escaped`), as in vim, even `-` or `+N`.
pub fn command() -> Command {
    command!()
        .about("Koil edits a directory as text, with vim's keys.")
        // One given again is as given once (`alias koil='koil -w'`), but
        // `-c`, which has each one's.
        .args_override_self(true)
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
        .arg(Arg::new("from-cli").long("from-cli").action(ArgAction::SetTrue).hide(true))
        .arg(
            arg!(-c --command <COMMAND> "Run an Ex command once PATH is shown, like 'set sort=size'")
                .action(ArgAction::Append),
        )
        .arg(
            arg!(-f --find <WORDS> "List what WORDS find in PATH, as Space f does, like 'main *.rs -target'")
                .conflicts_with_all(["reveal", "scratchpad", "print"]),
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
             If one command fails, the rest don't run.\n\
             \n\
             `--find` lists what words find in PATH (or the `Start in` folder), as Space f does:\n\
             \x20 koil ~/src --find 'api test -target'\n\
             lists what has `test` in its name, after `api` in its path, without `target`.",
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
        find: matches.get_one::<String>("find").cloned(),
        existing: matches.get_flag("existing"),
        wait: matches.get_flag("wait"),
        foreground: matches.get_flag("foreground"),
        serve: matches.get_flag("serve"),
        from_cli: matches.get_flag("from-cli"),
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
