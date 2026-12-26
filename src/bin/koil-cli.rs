//! The `koil` command on Windows: `bin\koil.exe` where Koil is installed,
//! which the installer puts on the PATH (see docs/launch.md, The koil
//! command). Koil's own program is a GUI app, which cmd and PowerShell
//! don't wait for, so there `koil -w` didn't wait, and `-p`'s text came
//! after the prompt; this is a console program, which every shell waits
//! for. It runs Koil's program with what it's given, and `--from-cli`, and
//! waits for it: that hands what's asked for to the Koil running, or to one
//! it starts apart, and returns once that answers, at once or as the window
//! closes (see instance.rs), and so does this, with its exit code.
//!
//! Not Koil's library, whose cxx-qt initializers are linked whole, which
//! would bring Qt: only args.rs, compiled here on its own, so `bin\` needs
//! no Qt DLLs, and the PATH has none.

// Koil's program reads the options; here only what's needed.
#[allow(dead_code)]
#[path = "../args.rs"]
mod args;

use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::thread;

fn main() {
    // `--help`, `--version` and a mistake are told here, at once, as Koil's
    // program would (args.rs is the same).
    let given = args::given();
    let parsed = args::parse(&given).unwrap_or_else(|err| err.exit());
    let Some(program) = env::current_exe().ok().and_then(|me| koil_beside(&me)) else {
        eprintln!("koil: Koil isn't in the folder above this command, nor beside it");
        process::exit(1);
    };
    // What Koil reads from stdin (see cli::read_stdin), read here, as Koil's
    // program, a GUI app, can't read this console: it reads it from a pipe.
    let stdin = io::stdin();
    let text = (parsed.stdin || !stdin.is_terminal()).then(|| {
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
        bytes
    });
    let mut command = Command::new(&program);
    command.arg("--from-cli").args(given.iter().skip(1));
    command.stdin(match text {
        Some(_) => Stdio::piped(),
        None => Stdio::null(),
    });
    // A console's output goes through here, as Koil's program has no console
    // to write to; a pipe or a file (`koil -p | sort`) is its own.
    let output = |console: bool| match console {
        true => Stdio::piped(),
        false => Stdio::inherit(),
    };
    command.stdout(output(io::stdout().is_terminal()));
    command.stderr(output(io::stderr().is_terminal()));
    #[cfg(windows)]
    keep_handles();
    let mut child = command.spawn().unwrap_or_else(|err| {
        eprintln!("koil: couldn't start {}: {err}", program.display());
        process::exit(1);
    });
    // On threads: Koil reads stdin as it's written, all of it before it
    // writes anything, and writes stdout and stderr as it likes.
    let writer = child.stdin.take().zip(text).map(|(mut input, bytes)| {
        thread::spawn(move || {
            let _ = input.write_all(&bytes);
        })
    });
    let relays = [
        (child.stdout.take()).map(|out| thread::spawn(move || relay(out, io::stdout()))),
        (child.stderr.take()).map(|err| thread::spawn(move || relay(err, io::stderr()))),
    ];
    let status = child.wait();
    // All it wrote: the pipes end with it, as Koil keeps them from what it
    // starts (instance.rs's `keep_handles`).
    for thread in relays.into_iter().flatten().chain(writer) {
        let _ = thread.join();
    }
    process::exit(status.ok().and_then(|status| status.code()).unwrap_or(1));
}

/// Koil's program, for this command at `me`: in the folder above (Koil's,
/// as installed, with this in its `bin\`), or else beside it (cargo builds
/// both in `target\debug`), never this one.
fn koil_beside(me: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) { "koil.exe" } else { "koil" };
    let dir = me.parent()?;
    let itself = fs::canonicalize(me).ok();
    [dir.parent().map(|up| up.join(name)), Some(dir.join(name))]
        .into_iter()
        .flatten()
        .find(|program| program.is_file() && fs::canonicalize(program).ok() != itself)
}

/// Keeps this command's own stdin, stdout and stderr from Koil's program,
/// which gets copies of them (as Command makes them) as its own. Windows
/// gives a program every handle that can be inherited, so it got these
/// too, apart from its own, which it keeps from what it starts
/// (instance.rs's `keep_handles`), and so the Koil it started apart had
/// them: `koil dir | cat` waited until that Koil quit.
#[cfg(windows)]
fn keep_handles() {
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };

    for kind in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: only the handle's flag changes, and for none it fails.
        unsafe { SetHandleInformation(GetStdHandle(kind), HANDLE_FLAG_INHERIT, 0) };
    }
}

/// Copies what Koil's program writes to `from` on to `to` (this console's)
/// as it comes, to its end, also if the console takes no more.
fn relay(mut from: impl Read, mut to: impl Write) {
    let mut buffer = [0; 8192];
    while let Ok(read @ 1..) = from.read(&mut buffer) {
        let _ = to.write_all(&buffer[..read]).and_then(|()| to.flush());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Koil's program for the command: in the folder above, as installed
    /// (`Koil\bin\koil.exe` runs `Koil\koil.exe`), or beside it, as cargo
    /// builds them; never the command itself.
    #[test]
    fn test_koil_beside() {
        let name = if cfg!(windows) { "koil.exe" } else { "koil" };
        let touch = |path: &Path| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
            path.to_path_buf()
        };
        let dir = tempfile::tempdir().unwrap();
        let installed = dir.path().join("Koil");
        let command = touch(&installed.join("bin").join(name));
        assert_eq!(koil_beside(&command), None);
        let koil = touch(&installed.join(name));
        assert_eq!(koil_beside(&command), Some(koil));
        let built = dir.path().join("target").join("debug");
        let command = touch(&built.join("koil-cli.exe"));
        assert_eq!(koil_beside(&command), None);
        let koil = touch(&built.join(name));
        assert_eq!(koil_beside(&command), Some(koil));
    }
}
