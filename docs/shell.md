# Shell commands

- **Shell commands** (shell.rs, `runShell` in main.qml, vim's
  `shellRequested`; Tab completes a path in one, see Command-line
  completion): `:!cmd` runs `cmd` in the shell (`:set shell`, a vim
  setting the Settings window saves; empty for `System.defaultShell`:
  `$SHELL`, or `%ComSpec%` on Windows, as vim's) in the dir koil has open
  (`Koil.currentDir`, also while a file is, as vim's cwd; `shellDir`: the
  file's own dir if Koil has none open yet, as with one opened from the
  command line, where every command failed), with nothing on
  its stdin. `%` in it is, as in vim, the file (relative to that dir if
  it's in it), but in the listing the entry on the cursor's line, where
  its ID is on disk, as for Space r (`listing::paths_on_lines`; a new
  entry or a copy is an error). From the path field, it's the open dir, `.`, or if
  a pattern is open, every line's entry, as `:%` gives them
  (`listing::paths_in_field`), so `wc -l %` with `src/**/*.rs` counts
  what it matches, as a shell's glob would, not fail on `src`. And in the
  scratchpad a file of its text (`Document.writeScratchpad`, written
  before the command runs: `scratchpad.txt` in a dir of Koil's own in the
  temp dir, made new, so on Linux's shared `/tmp` no one else's can be in
  its place, and taken away when Koil quits; with a line break after its
  last line, as vim writes one, so `echo hi >> %` writes a line of its
  own, which reading it back takes off). Once a command that isn't a
  filter or `:_!` is done, what's in the file goes in the scratchpad
  (`afterShell`, if its size or time changed), as a change `u` takes back
  (`Vim.replaceTextKeeping`: a line that stays keeps its hidden text,
  wherever it goes, as the file has the icons alone). `<cfile>`, as in
  vim, is the file name under the cursor as gf takes it, in a file or the
  scratchpad (`listing::links_on_lines`, `link::link_at`: the URL or path
  Cmd+click underlines, or else vim's file name there or after it; a path
  as `link::target` reads it, from the file's dir, then the open dir, and
  must be on disk, E447, and a URL as it opens; on a line with an entry
  pasted with its ID, where that is on disk; none is vim's E446), and in
  the listing the entry, as `%`. With a range, it's each line's first
  link, or else its first file name (`link::first_link`: `git status
  --short`'s ` M src/a.rs` is `src/a.rs`, not `M`). Both take vim's
  modifiers (`%:p`, `:h`, `:t`, `:r`,
  `:e`); `\%` is a `%` (`date +\%F`), and `\<cfile>` a `<cfile>`, as in
  vim, also in quotes. A path is quoted as the shell's kind needs
  (`shell::Kind`, by its name: cmd.exe, PowerShell, csh, fish, else sh),
  only if it must be, and escaped instead where the `%` is in quotes
  (`"%"` works; `in_quote`). It must be exact, as a name can be anyone's (a
  zip's): quoted as sh's, one with `\'` in it ended its quotes in fish,
  which has a `\` escape them, and the rest of it ran as a command. csh
  reads an `!` and a line break in quotes too, and PowerShell takes a curly
  quote for a straight one, as in `John’s notes.txt`. `test_shells` tries
  hard names in each Unix shell there is.
  cmd.exe fills in variables in quotes too, where nothing escapes a `%`:
  `del /q "%CD%"`, on a file called that, deleted all of the dir's. So a
  name with more than one `%` has them written as a variable that holds
  one (`PERCENT`, `%KOIL_PERCENT%`), as cmd fills them in only once.
  Windows drops a dot or a space at a name's end, so `del %` on `a.`
  deleted `a` in cmd, for good, and `type %` and PowerShell's
  `Get-Content %` showed it. So for those two a path with such a name in it
  (or `aux`: `names::misread`) is written whole and verbatim,
  `\\?\C:\dir\a.`, which is read as it is (`word`). Some programs may not
  take one, and then say so. `%:t` stays the name alone, and Git Bash
  reads the name right. A name typed by hand, or by Tab, is the shell's to
  read: `del a.` deletes `a` in any cmd.
  PowerShell's own commands also take a path as a pattern, quoted or not:
  `Remove-Item 'a[1].txt'` deleted `a1.txt`, beside it. So a name with
  brackets is written as PowerShell's own Tab does (``'a`[1`].txt'``,
  `in_quote`). That alone isn't the file for all of them (`Set-Content`
  still wrote to `a1.txt`, and in 5.1 `Rename-Item` found none), nor for a
  program. So a line with such a name is run by `src/shell/names.ps1`
  (`powershell_script`), which has PowerShell parse it and say which
  parameter each name is given to (`StaticParameterBinder`): a `-Path` it
  makes a `-LiteralPath`, and anything else (`-Destination`, a program's)
  the name as it is. A name it can't tell of (`> 'a'`, `$x = 'a'`) stays a
  pattern of only itself. Any other line runs as written. A file called
  `~`, which is the home dir in quotes too, is `./~` (`is_home`). Several
  names are a list for them, `Remove-Item a, b` (`runs_own`, by the
  command's name), which take no more than one argument for a path, where
  a program gets each as one of its own. Tried in
  5.1 and 7 with 26 names in 10 commands, each beside the files a pattern
  of it would be; one called ``` `` ``` isn't found.
  Tab completes to a name as it's on disk, not as the listing and the path
  field show some (`listing::complete_for_shell`; a screenshot's no-break
  space, a line break), with a space at its end in quotes, as the command
  line loses one there;
  one starting with `-` gets `./`, and so does one that starts with a blank
  in PowerShell, which drops it there, also escaped. For cmd.exe it writes
  `\`, also for a `/` typed before it, as `type`, `del` and `dir` read a
  `/` as an option, or don't find the file, also in quotes. With a range (`:.,+2!`, `:'<,'>!`),
  it's vim's filter, the same everywhere: the lines go to its stdin, and
  its stdout replaces them (`Vim.filterLines`, one undo step; no output,
  which a blank line isn't (`Ran::nothing`),
  deletes them; a failure, or the text changed meanwhile, leaves them;
  marked lines go to it together, and its output goes where the first
  one was), without the empty line after a file's last line break, which
  `:%!sort` would sort first. In the listing, they go to it without their
  prefixes (`Vim.filterInput`), and its lines get one each
  (`prefixLines`): new entries, as its output has no IDs. But a command
  with `<cfile>`, or in the listing with `%` (not escaped), is run on the
  entries (or paths) of the range's lines instead, which they stand for
  (blank lines left out; `paths_on_lines` and `links_on_lines` take
  spans of lines, as `'<,'>` after marked lines is only those: see
  Marked lines). `!` everywhere is one of `commandKeys` (`bangLines`),
  typing `:! %` with the command line's cursor before the ` %`
  (`Vim.openBang`), so the command goes there; with a count, the range
  of its lines (`3!`: `:.,.+2!`), and in visual mode or on marked lines
  `:'<,'>!` (`:` types `'<,'>` too, leaving visual mode, as in vim),
  each with ` %` after it in the listing (`Vim.bangEntries`), so it's on
  their entries, in the scratchpad with ` <cfile>`, for the entries
  pasted there, but none in a file, where it's vim's filter. `g!` is vim's `!` operator (`g!{motion}`,
  `g!!`, typing the range of the lines it covers, or in visual mode and
  on marked lines `:'<,'>!`), for the filter where `!` isn't; Vim.qml's
  own `!` operator is the same, which Koil's key takes the place of
  (only the tests have it). Ex commands take vim's ranges (`exRange`: numbers,
  `.`, `$`, `'<`, `'>`, `+N`, `-N`, `%`): one alone goes to its last line,
  and commands other than `!`, `:s` and `:normal` (`takesRange` in
  `exCommands`) refuse one (E481). A `!` first is the last
  command (`:!!`). `:_!cmd` (Koil's, after the scratchpad's key; `:%_!`
  with a range) puts what it writes in the scratchpad (`showInScratch`),
  in place of its text, as a change `u` takes back (`Vim.replaceWhole`):
  stdout and stderr as for `:!`, but all of it (up to `FILTER_BYTES`) and
  with its tabs (`Request::scratchpad`). A range's lines go to its stdin,
  and stay, or with `<cfile>`, or `%` in the listing, it's on their
  entries, as for `:!`. It shows the
  scratchpad as `_` does: from the listing, updating before the command
  runs (after which the listing might not read: an entry it deleted), but
  not running it if that fails, where `_` keeps the listing as it is (see
  Scratchpad), as the command could change what its edits are about; and
  from a file over the file, which keeps its unsaved changes. If it writes nothing,
  nothing changes. A macro running it goes on in the scratchpad:
  `endWait`'s `done` shows it as a step of the run (`inChunk`), which
  `vim.reset` would otherwise interrupt. It runs on a thread
  (`System.runShell`, one at a time), in the environment the user's shell
  sets up (`environment`): on macOS, an app opened from Finder has only
  launchd's (the system's PATH, not Homebrew's), so unless Koil was
  started from a terminal (`TERM` set), it's read once, as VS Code and
  Zed do, from `$SHELL -l -i -c`, interactive so it reads `.zshrc` too
  (where Homebrew's PATH often is; `-l` alone, as MacVim's, missed it).
  Running every command that way took 200 ms each, and the rc file
  printed into the output, so it runs once (`read_environment`, started
  on a thread from main.qml's `onCompleted`, or as the setting is turned
  on: `System.loadShellEnvironment`; the first command waits for it),
  prints the environment between marks (`env -0`), is killed after 10 s,
  and has `KOIL_RESOLVING_ENVIRONMENT` set, for an rc file to skip what's
  slow. Commands then get it (`env_clear`, so its PATH finds the shell
  too) and no `-l`, which would run `path_helper` again and put
  `/usr/bin` first. If it can't be read, or the Settings window's Shell
  environment (`shellEnvironment`, off at first, macOS
  only; `:set shellenv` for a while; `Request::environment`) is off, which doesn't run the user's shell
  at all, those in `LOGIN_SHELLS` get `-l`, as before. Its note then names
  the files that login shell reads (`environmentNote`, by the shell's
  name: zsh's `.zprofile`, not `.zshrc`), and says to turn it on if a
  command isn't found, like Homebrew's. Sh and the like run
  with `-c`, cmd.exe
  with `/d /s /c "…"` as a raw argument, PowerShell with
  `-Command`, quoted (given it encoded, `-EncodedCommand`, it wrote its
  errors and warnings as XML, `#< CLIXML`, as they go to no console; and a
  script block of it lost the exit code, and `$input |` before that a
  program's stdin), and Git Bash with its command line always quoted (its
  runtime globs an argument that isn't), in a process group of its own
  (a session, with a terminal; no console window on Windows, where it
  runs through cmd.exe, for UTF-8, as below). It runs once the copies applying would
  make are made (`copyFirst` with no path, see Files), as it could change
  what they copy; not before a filter of the listing's lines, which only
  edits them, and whose lines making them would show again (`:%!sort`
  with its output rejected, as the text changed). Meanwhile vim waits (`Vim.waiting`,
  "Running (Esc to stop)"): keys do nothing but Esc and Ctrl-C, which stop
  it (`Running::stop`: SIGINT to the group, SIGKILL a second later; on
  Windows a command runs in a job, `shell/job.rs`, which ends at once with
  all that was started in it: `taskkill /T` goes by each process's parent,
  so it left what Git Bash's own programs were, as in `:!sleep 100; echo`,
  whose parent is gone once they run, and froze the window for 0.3 s. Git
  Bash has them leave a job that lets it, so this one doesn't), a macro running it waits too (`runChunk`
  stops; `endWait` goes on), and `boxOpen` keeps the menu, drops and syncs
  from changing anything. Its stdout and stderr go to a terminal of
  Koil's (see Terminal below), or else through one pipe (`io::pipe`), in
  order, shown as a terminal would show them (`shell::Screen`, see
  Terminal), its last `SHOWN_LINES`
  (1000, as a terminal keeps the last, or fewer if they're long,
  `SHOWN_BYTES`;
  `Ran::cut` is how many came before, which the box says over them), each
  up to `SHOWN_COLUMNS` (2000 characters: it ends with how many more it
  has, dim, `Row::past`; `"!` and `:_!` have all of it). Laying them out
  is what takes long: `grep` over minified files, with lines of 60,000,
  froze Koil for 5 s each time it was told more, Esc too, when a line
  could have 65,536, and now for 0.4 s. A
  line that fits goes in the status line (`StatusLine.fits`), more in
  the output box (`help.showText`, see Output box, where `/` searches it,
  and Enter closes it, as vim's "Press ENTER"). A `Screen` is given what's
  written as it comes (`write`), so an escape, a character or a BOM cut
  in two by a read waits for the rest (`Escape`, `Decoder`: UTF-8, or
  UTF-16 after its BOM, as `stored::decode_lossy` reads all of it), and
  what it costs is by what's written, not by all of it each time;
  `as_shown` is one given everything (a filter's stderr is one too, but
  its stdout and `:_!`'s are kept as written, `Kept`, and go in the text as
  a file's do, `stored::held`: a U+2028 broke its line in two). While the command
  runs, `Started::finish` tells what's new (`Live::due`, a
  `shell::Output`, at most every `LIVE_EVERY`, 100 ms, and all of it
  before it returns; `System.shellOutput`): how many of the lines told
  before aren't kept any more (`drop`, or `reset` for all, once more was
  written between two tells than is kept), how many of the others stay
  as they are (`kept`), and the lines after those (`lines`), which take
  the place of the others: the line being written as it is now (a
  progress bar, as `\r` wrote it last), the rows the cursor went back up
  to, and the new ones. So Koil changes only what changed of what it
  shows, rather than taking it all again. `Live` keeps the lines it told
  that were on the screen (`told_tail`), the only ones that can change,
  and finds the first that did by them. Blank lines at the end are told
  only once something follows them, as they're left out in the end.
  It's told more only once Koil showed what it was told before, and had as
  long again for anything else (`Pace`, which `System.runShell` tells when
  that is): told every 100 ms whatever Koil did, `cat` on a 109 MB log
  (1000 new lines each time) left it frozen for 12 s in a debug build, and
  on a 150 MB zip for a minute, as each took longer than that to lay out
  and all of them waited in line, with Esc after them. What isn't text
  (`Binary`: over one byte in 50 of 4 KB is a control character no text
  has; not a NUL, which `find -print0` and UTF-16 write, nor what isn't
  UTF-8, as text in another encoding isn't either) isn't shown, from where
  it's found on, but for a line that says so and how much it was ("Binary
  data, which isn't shown: 150 MB"): as text it's 1000 lines of nothing,
  each odd character looked for in every font. It isn't put in by a filter
  or `:_!` either (an error), nor kept in `"!` (`Written::Binary`). Less
  than 4 KB is shown as it is, whatever it is.
  Until the box shows it, `shellOutput` in main.qml keeps it
  (`shellRun.lines`, as the box would) and the status line shows its
  last line that isn't blank, in place of the command, on one row (see
  Long messages), as it does all the while for `:_!`; and again once the box is closed while it runs,
  from what the box showed. Once the command wrote something and
  has run for `liveDelay` (400 ms: `showLive`, from `shellOutput` and
  `liveTimer`), the box opens on what it wrote so far, and takes what
  comes from then on (`help.addOutput`) until `shellDone` says how it
  ended (`help.endOutput`), after which it stays open; a command done
  sooner shows its output as before, so a quick one opens no box for a
  line. Not a filter's, whose output is its lines. Its colors (`Style`:
  SGR's color and background, of the 16, the 256 or as red, green and
  blue, also after `:`s, and bold, dim, italic, underlined, struck
  through and reversed; a private one, `\e[>4;2m`, sets nothing) are the
  `Span`s of each line (`[start, length, color, background, look]`, in
  UTF-16 units, as Qt counts them, only those not in the default style),
  in `Ran::colors` and `Output::colors` beside the text, an empty list if
  no line has any (most outputs). Blanks at a line's end are still left
  out, but not those that show (a background: `git diff`'s red trailing
  spaces), and a tab doesn't draw the background, as it writes nothing
  in a terminal. The status line shows none, nor `:_!`'s scratchpad nor
  a filter's output, which are text (`as_shown`); a filter's stderr in
  the box has them. A failure
  ("shell returned 1") is an error, which stops a macro. What it starts
  with `&` keeps its output open, which is read only `AFTER_EXIT` longer,
  counted from when it's being read, if the command was done before (a
  quick one showed nothing on a busy computer, as its thread started
  later than that: `test_read_late`).
  Koil quitting stops it, or its window closing (`SystemRust`'s `Drop`,
  `Running::hang_up`), with a terminal's SIGHUP too, as Koil may be gone
  by the time it would kill one that ignores SIGINT. The Settings window's
  list is `shell::shells`: `/etc/shells`, or cmd.exe, both PowerShells and
  Git Bash where it installs or by git on the PATH. Windows' kinds were
  tried with cmd.exe, Windows PowerShell and Git Bash: `%` quoted as each
  reads it, `&`, `;` and pipes, and Tab's names from the PATH (`notep`
  to `notepad`, by `PATHEXT`) and paths (`sub\ dir/` for Git Bash).
  On Windows, a command runs in a console whose code page is UTF-8
  (`in_utf8_console`): the console a shell gets (hidden) has the OEM
  code page (437, 866), which cmd.exe and PowerShell write to a pipe in,
  and PowerShell reads its stdin in, so what isn't ASCII in their output
  showed as `�` (it's read as UTF-8, `decode_lossy`) or `?` (what the
  code page hasn't, lost before), and a filter gave PowerShell `zé` as
  three characters; Git Bash's was right. Setting PowerShell's
  `[Console]` encodings in its script fixes its output but not its stdin,
  which it has read by then (`zé` came out `z├⌐`), and `chcp 65001 & …`
  in cmd's line does nothing, as cmd takes up the code page only from its
  next line. So the shell is started by a cmd.exe that runs chcp first,
  with the shell's command line in `KOIL_COMMAND_LINE` (`COMMAND_LINE`,
  which the command sees too), which cmd expands after it has read its own
  line (`/v:on`, `!…!`), so it reads nothing of the shell's: its quotes,
  `%`, `!`, `^` and `&` reach the shell as they were, as does stdin, and
  the exit code comes back (tried with `if`, `for`, `exit /b 3` and
  filters; it takes some 30 ms more). chcp and the shell go by their
  paths (`found`, as Command looks a program up), as cmd would look in
  the dir it runs in first. cmd runs nothing past its 8191 characters and
  exits with 0 (one of 8155 ran, one of 8355 didn't), so a command line
  over `UTF8_CONSOLE_LINE` (8000) runs as before, in the OEM code page.
  PowerShell also pipes to a program in UTF-8 (`$OutputEncoding`, ASCII
  in Windows PowerShell: `?`), with no BOM, which Windows PowerShell
  took from `[Console]::InputEncoding`, so that's set too (see
  `powershell_script`). Tried with cmd's `dir` and `echo`, PowerShell's
  `Get-ChildItem`, a filter and `| findstr`, on names with accents,
  Cyrillic and CJK. cmd.exe can't be in a share, nor in a `\\?\` path, as
  a dir called `x.` has: it said so, went to `C:\Windows`, and ran the
  shell, any shell, there. And Windows starts no program in a dir whose
  path is over 258 characters. So in such a dir a command runs on a drive
  letter of Koil's that stands for the share, or for the dir up to that
  name, or as much of a long path as leaves at most 100 characters
  (`shell/drive.rs`, `Drive`: the last free letter, as `subst` makes
  one, which Explorer isn't told of), taken away once the command is done,
  or its window closes: `:!cd` says `Z:\dir`. If no letter is free, the
  command doesn't run. PowerShell and Git Bash could be in a share by
  themselves, but not in `x.`, nor in a console in UTF-8. Tried in all
  three, with git and Python.
- **Terminal**: a command whose output is shown (not a filter's, nor
  `:_!`'s, whose output is text, nor on Windows or in the browser:
  `TERMINALS`) writes to a pseudo-terminal of Koil's (`open_terminal`,
  `spawn_in_terminal`, as vim's GUI does: its `guipty`, which turns it
  off, as the Settings window's Terminal row does, `shellTerminal`, on at
  first, `Request::terminal`; its note, `terminalNote`, says what `:!`
  shows, on or off), its stdout and stderr both. On a pipe,
  a program shows no progress bar (cargo, pip, npm), most write no colors
  (but with `--color=always`, or `CLICOLOR_FORCE=1` for those that read
  it), and most buffer their stdout, which came in bursts, and out of
  order with stderr; `script -q /dev/null cmd` gave colors, but no bars,
  as its terminal is 0 by 0 without one of its own on its stdin. The
  terminal is as big as the box at its tallest (`help.outputSize`, from
  its width and its font's: `Request::columns` and `rows`, which programs
  read with `TIOCGWINSZ`, and `COLUMNS` and `LINES`), so what fits there
  fits in the box. It's xterm's (`TERM=xterm-256color`,
  `COLORTERM=truecolor`), and `PAGER`, `GIT_PAGER`, `MANPAGER` and
  `GH_PAGER` are `cat` (`terminal_environment`): on a terminal, `git log`
  and `man` would open `less`, which would wait for keys forever. Its
  stdin is still nothing, so what reads it gets nothing at once (`cat`),
  and the command runs in a session of its own (`setsid`, in place of
  the process group), which the terminal isn't the controlling one of:
  what asks through `/dev/tty` (sudo's or ssh's password) fails rather
  than waiting for what nothing can type, as it did with no terminal (but
  in the one Koil was started from, if it was). Both ends are `CLOEXEC`,
  and Koil drops the command's once it started, so reading ends (EIO on
  Linux) once it and what it started are done. What it writes goes
  through `Screen`, as a terminal shows it: no escapes but what they do;
  the colors an SGR sets (see the colors above); `\r`, a backspace and
  a tab moving the cursor (a tab without writing), by columns as a
  terminal counts them (`columns_of`: two for a Chinese character or an
  emoji, none for an accent of its own, on the one before it; `ls -C` on
  such names was out of line, though the box's font may still draw them
  narrower than two columns); and the cursor's
  moves and erasing (`Screen::csi`: up, down and to a row or column,
  `\e[K` and `\e[J`, characters erased, deleted and inserted, the cursor
  saved and gone back to, `\e7` and `\e8` too, and `\eM`, `\eD`, `\eE`),
  which cargo's bar (`\r\e[K` erases it), pip's and docker's bars of many
  lines (`\e[2A\e[2K`) and npm's spinner use. Its last `height` lines
  (the terminal's rows, `ROWS` when not known) are its screen (`rows`),
  which the cursor goes up and down on (down to rows not written to yet,
  as a terminal's are below the cursor, up to `height`); those before went
  up past its top and stay as they are (`lines`), as in a terminal. Its
  lines aren't as wide as the terminal (the box wraps them), so one
  longer than that is one, where a terminal has two rows, and a program
  that counts on that (rare: bars are cut to the width) draws over the
  wrong rows. The cursor stops at the terminal's last column all the same
  (`columns`), as in a terminal (`\e[999C` goes there): a count too big
  for any screen (a file's bytes, taken for an escape) had what was
  written there filled up with blanks before it, more than there's memory
  for, which ended the thread that reads the output, and vim waited for
  good, keeping the unsaved changes. If that thread panics now, the
  command is killed, and said to have failed (`Started::finish`). `\e[2J` erases the screen's rows as xterm does, but what
  went past its top stays, also for `\e[3J`, as Koil keeps what was
  written. An escape this doesn't know does nothing, nor do ESC and
  intermediates (`\e(B`, which `tput sgr0` writes before `\e[m`, and
  which was a `B` in the output), DCS, SOS, PM and APC strings. One that
  switches to the alternate screen (`\e[?1049h`, `?47`, `?1047`: vim,
  less, htop), which only a terminal can show, is stopped
  (`Screen::full_screen`, `FULL_SCREEN`, an error, not "Interrupted", as
  the user didn't stop it), and what it drew after is left out; vim waits
  2 s, as its input isn't a terminal, and doesn't stop for Ctrl-C's
  signal, so it's killed a second later.
- **Output box** (Output in HelpPanel.qml): what a shell command wrote
  is the help's box in another look (`output`), as a terminal's: the
  command in the editor's font over it (not the help's big title), how
  it ended on its right after a dot in its color (`outputStatus`: Done
  green, `Exit 2` red, Stopped yellow, with how long it ran, or Running,
  whose dot pulses and time counts by a `Timer`, not an animation), its
  text on the editor's background in a frame, as a question's list, and
  the keys under it. The text is one plain `TextEdit` (`outputText`), not
  a section's rich text: `addOutput` takes its first lines off, and puts
  the lines told in place of those after the ones that stay (from the
  line break after the last that stays, found by the lengths of those
  after it, `outputLengths`, so the text isn't read to find where),
  which lays out only those; setting 1000 lines of rich text again at
  every tell took too long. Search goes through it as through the help's texts
  (`searchTexts`, its key "output"), and it draws its matches in view
  itself (`marks`: a part a row, with the matched text again in black
  over the highlight, as plain text can't color it). While the command
  runs (`running`), Esc and Ctrl-C emit `stopRequested` (Ctrl+C copies a
  selection first, where it's Copy), and nothing closes the box (`q`,
  Enter, a click outside), but something else taking the keys (see Help;
  main.qml then shows the last line in the status line again,
  `shellRun.closed`). The view stays at the end as more is written
  (`following`) until it's scrolled off it, and again once it's scrolled
  back; that's told from the scrolls themselves (`scrolled`: keys, the
  wheel, the scroll bar, a search), as the view's place also changes
  when the box grows, which Qt tells before `maxY` follows. A box opened
  while the command ran (`live`) isn't in the middle: its top is where
  it would be at its tallest, and it grows down, so the lines stay where
  they are as more come (in the middle, each new line moved them all).
  The command's room in the header leaves a fixed width for the status,
  or its middle was cut elsewhere as the seconds counted.
  Once the command is done, `_` (the footer says so; `scratchRequested`,
  main.qml's `outputToScratch`) puts what it wrote in the scratchpad,
  as `:_!` would have, for a command the user ran without it: `"!`, all
  of it with its tabs (see Output register), not the lines the box
  shows, which are its last `SHOWN_LINES` with tabs as spaces; but a
  filter's stderr as the box shows it (`boxShowsWritten`), as `"!`
  isn't a filter's. If it was too long to keep, that's said and the box
  stays. Not while it runs, which keeps the box's keys to Esc and
  Ctrl-C. From the listing, Koil takes its edits first, as `_` does, or
  it's kept as it is if they don't read (an entry the command deleted:
  see Scratchpad).
- **Output register**: `"!` (Koil's; vim has none) is what the last
  shell command wrote, `:!`'s or `:_!`'s, not a filter's, which leaves
  it as it was: all of it, as `:_!` puts it in the scratchpad (its tabs
  kept, its colors left out, a progress bar as drawn last), where the box
  shows the last lines. A part of it, pasted, would be taken for all of
  it (a list of files to act on). `Started::finish` keeps what's written
  (`Kept`) for it too, up to `REGISTER_BYTES` (16 MB, less than a
  filter's 256, as it stays until the next command, used or not), and
  makes it text once it's done, on its thread (`Ran::written`, a
  `shell::Written`, not given to QML with the rest), on a screen of the
  terminal's rows (`shown_on`); System keeps it (`written`), before
  `shell_done`, and `System.lastOutput` gives it to vim
  (`Vim.lastOutput`, `getRegister`) as `{ text }`, or `{ tooLong }` past
  that: then it holds nothing, rather than a part, and reading it says
  why (`outputTooLong`, "run it with `:_!`"), but not in `:reg`'s list
  (`quiet`). A line of it is characters (`:!git rev-parse HEAD`, then
  `"!p` in a line), more are lines. `:_put !` puts it at the
  scratchpad's end, without showing it, as `:_put` does any register.
  It's read-only (`readOnlyRegisters`). A window's own, as its System
  is.
  Its colors (see Shell commands) are a `QSyntaxHighlighter` on the
  text's document (`OutputHighlighter` in native.cpp,
  `System.setOutputColors`), so the text stays plain, for search and
  copy, and only what's added is laid out. It keeps the spans by line,
  and `colorOutput` gives it those of the lines from where they change
  before the edit that puts them in, which colors them as it does (the
  first lines' go as theirs do, `drop`; a line is told again also when
  only its colors changed), all in one layout. It's made
  as the box opens, with no text: one made for a document with text
  colors that only once the event loop runs, and none of the edits
  until then. The 16 colors are the theme's (`theme.terminalColors()`,
  One Dark's and One Light's, but readable on the editor's background),
  and the default ones the text's and `theme.base` (`outputPalette`), for
  what's reversed; dim is halfway to the background. A new theme colors
  all of it again (`onBaseChanged`). Bold shows as bold only in a font
  that has a bold face: the Nerd Font Koil has is Regular alone. 1000
  colored lines of 5 spans each took 90 ms to put in, to 60 ms plain
  (debug build): it's the layout of lines in many formats, as making
  each span's format once, not at each line, changed nothing.
