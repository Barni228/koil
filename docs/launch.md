# Starting Koil

- **Command line** (args.rs, which the `koil` command on Windows compiles
  too, and cli.rs, read in `main` before the app, so `--help`
  doesn't show it in the Dock): `koil [OPTIONS] [PATH] [+N]`, parsed by
  clap's builder (`arg!`, not derive), its help and errors clap's (exit
  2), printed by `clap::Error::exit` once `attach_console` ran. On
  Windows, a `\"` in the command line is a quote, so `koil "my dir\" +5`,
  as cmd's and PowerShell's Tab write a dir, came as the one argument
  `my dir" +5`; `args::given` splits such a line itself, where what's
  before the `\"` is a dir. The path
  is as under Files (one: more is most likely a pattern the shell
  expanded, which the error's tip says to quote). `-s` (`--scratchpad`,
  aliases `-t`, `--temp`) starts in the scratchpad, over the file or the
  listing of the path (`startUp` in main.qml, `startScratch`; over a
  file that can't be read, its dir's listing, on its entry). What the
  window shows is a `cli::Start` (`Args::start`, as JSON: the first
  window's from `Document.startup`, another's from its `startWith`, see
  Running Koil), with the path made absolute (`document::given_path`).
  Text from stdin goes in the scratchpad too (`Start.text`, which
  `Document.startup` gives once), read to its end
  before the window opens, as vim's `-`: with `-` (from a terminal too,
  until Ctrl-D), or else if stdin is a pipe or a file (`piped`: not
  `/dev/null`, which an app launched from Finder or the Dock has, nor a
  device that never ends, like `/dev/zero`) and has something in it.
  Unlike a file, it's shown whatever it is, with what isn't text as `�`
  (`stored::decode_lossy`). `-p` (`--print`) starts in the scratchpad
  too, and prints its text to stdout as its window closes, however it
  closes (`onClosing`, or `onAboutToQuit` in main.qml: `scratchText`,
  shown or kept, without a `:s` preview; `Document.printScratchpad`,
  `cli::print_scratchpad`; from another Koil, see Running Koil),
  as it is, with no line break added (`hi` prints `hi`), so Koil can
  edit text in a pipe (`ls | koil -p | sort`, as `vipe`). Nothing else
  Koil does writes to stdout, and what it starts that could (Space r,
  Space o's `xdg-open`) gets a null one: an app given Koil's would keep
  the pipe open after Koil quits. `-r` (`--reveal`, `Start.reveal`)
  lists the dir the path is in, on its entry (`showFileDir`, as Open in
  Koil does a file; a dir's too, as Space r shows one in the file
  manager, and the letter is Space r's), so a shortcut of the system's
  can show a file where it is, without opening it (as Explorer's shortcut
  does). Only a path on disk: another opens as without it (a
  pattern is listed, and one that isn't there says so), also one written
  otherwise than on disk, where that's the same file (`koil -r readme`
  for `ReadMe`, or a Mac app's `é`: `Txt.indexOfName`), and with no path
  it's an error of `parse`'s (not clap's `requires`, which `+N` fills,
  and a path after `--` doesn't). A hidden one turns hidden entries on
  (`:set hidden`, which isn't saved), as nothing would list it otherwise:
  `listing::hidden`, which is koil-core's walk's rule (the `ignore`
  crate's: a name that starts with a `.`, or on Windows one its attributes
  hide), as koil-core doesn't give it, and `test_hidden` checks against
  what koil-core lists. `+N` puts the cursor on line N of what's
  shown (`+` the last one), in the middle of the view, as vim's
  (`goToLine` types `NGzz`). Then each `-c` (`--command`, `Args::commands`,
  `Start.commands`) runs, in order, as typed after a `:`
  (`shown` in main.qml, `Vim.runCommands`: all of them one run, the keys
  `:`, the command's characters and `<CR>` each, as `@:` types it), so
  anything Koil does can be done at startup without an option of its own
  (`-c 'set sort=size wrap'`, and keys with `-c 'norm G'`). As a macro's,
  a command that fails stops the rest (keys that fail in `:normal` too),
  and they go in the command line's history. Keys run one after another
  in the run, and what `_` shows is shown before its key is done
  (`keyCommand` goes through `outside`), so `-c 'norm _ihi'` types in the
  scratchpad, however long the listing took to show. They
  run after the file can't be read too, over its dir's listing. `-f`
  (`--find`, `Args::find`) is `:find` with its words, first of them
  (`Args::start`), as words to find aren't part of a path (see Finding),
  so not with `-r`, `-s` nor `-p`, which list no dir to find them in. clap has no `+` options and fills
  positionals in order, so `[PATH]`, `[+N]` and a hidden `more` only
  collect them, and `parse` tells `-`, `+N` and the path apart by what
  they are; after `--` they're all paths (`escaped`, a `last`
  positional), as in vim. An option given again is as given once
  (`args_override_self`; `alias koil='koil -w'`), but for `-c`. `-psn_…`, which older macOS passes, is taken
  out before clap, which would read it as `-p -s -n`. Qt is given every
  argument too (cxx-qt passes them all), so Koil's mustn't be options Qt
  reads (`-platform`, `-style`, `-reverse`), which are errors here (Qt's
  environment variables still work). The scratchpad opens once the
  editor is done, as a file does (so a long text is laid out once); a
  path that can't be opened lists the home dir under it, with why only
  in the status line, since back from the scratchpad the field shows the
  listing's path. A Windows release build is a GUI app, which has no
  console, so `--help` (and an error) attaches to the one it was started
  from (`attach_console`; tried in PowerShell's console: `--version`,
  `-h`, and an unknown option, which exits with 2), as does `-p`'s text.
- **Running Koil**: one Koil runs at a time, as VS Code and Zed do (one
  process, its windows), and the command line hands what it asks for to
  it (instance.rs, `hand_over`, in `run` before the app): a `cli::Start`
  as a line of JSON, on a local socket (`instance::name`: on Unix a
  socket file in a dir of the user's, macOS's temp dir for the user
  from `confstr`, as the shell's `TMPDIR` may differ, else
  `XDG_RUNTIME_DIR`, with the user's ID; on Windows a named pipe with
  the user's name; QLocalServer's `UserAccessOption` keeps other users
  out; a debug build has one of its own, `koil-dev`, so `cargo run`
  doesn't reach the Koil installed). The app listens (native.cpp's
  `RequestServer`, `listenForRequests`, set up in `run` before the first
  window; QtNetwork, which Qt Qml links anyway, so the bundles have it;
  not on the web) and opens each in a new window, with the Start as its
  `startWith` (`loadWindow`: beside the window used last, as New Window
  does; `commandLine` is false there, so `-p` doesn't print to the app's
  stdout), which comes to the front (`raise`, `requestActivate`: macOS
  left a window that only opened behind the terminal, and Windows lets
  only the program in front do that, or one it started, so the command
  line lets the Koil it asks: `let_to_front`). With `-e`
  (`--existing`, or `--reuse-window`, VS Code's; not `-r`, which is
  `--reveal`), it opens in the window used last instead (`takeRequests`,
  from each window's `onActiveChanged` and as it opens, or if that one
  closed, another; its `takeRequest`): as Open in Koil does (`askToSave` first, then
  `showRequest`: the path as a dropped one (so a file that can't be opened
  is shown in its dir's listing, without `+N`), `-r` as `showFileDir`, the
  text from stdin put after the scratchpad's with `putInScratch`, as
  `:_put` does, rather than over it, `-s` showing the scratchpad, then
  `+N` and `-c`), or in a new window while that one is busy (a question
  or box open, a run, a wait). The command line is answered at once
  (`{}`, just before the window opens), and returns; with `-w` (`--wait`) or `-p`, as the window
  closes (`Start.wait`: the server keeps the socket under an ID, the
  window's `request`, which `waitFor` keeps in `requests`, and
  `answerRequests`, from `onClosing`, which Cmd+Q also gets, answers
  each, with the scratchpad's text for `-p`, `{ text }`, which the
  command line prints). An answer is written all out before Koil goes
  on (`waitForBytesWritten`), as it may be quitting. A command line that
  waits is first told that it was taken (`{"taken":true}`), so one that
  hears nothing at all before the socket closes knows that nothing came of
  it, and asks again (`ask`, `Asked::NotTaken`): a Koil whose last window
  closed took 30 to 65 ms to quit, still connecting who asked, and what
  they asked for went with it. So `koil -w` run again at once (git's
  editor, in a rebase that rewords) failed now and then, `koil -p | koil
  -p` every time, with its text lost. A request that comes before Qt's
  posted `Quit` instead cancels it (`RequestServer::take`), as Qt does
  when a window shows, and opens in that Koil; none is taken after it
  (`quitting`), and Koil stops listening as the app is done
  (`aboutToQuit`). With none running,
  the command line starts Koil apart and hands it the request
  (`start_apart`: the same exe with a hidden `--serve`, no window until a
  request, in a session of its own (`setsid`) or a detached process on
  Windows, in `/` (the home dir on Windows) rather than the terminal's
  dir, whose disk couldn't be ejected until Koil quit, with null stdin, stdout and stderr, which would keep a pipe,
  `koil -p | sort`, or the terminal waiting, and on Windows with none of
  this one's handles (`spawn_apart`, see The koil command); `reach` waits up to
  15 s for it to listen, and a `--serve` Koil asked nothing in 30 s
  quits), so the terminal is free at once, and `-w` waits for one
  window, not for a Koil that more windows keep running; but only when
  something waits for it, `-w`, `-p`, the `koil` command on Windows
  (`--from-cli`, see The koil command), or a terminal (stdin, stdout or
  stderr, `from_terminal`; on Windows also a program that started Koil
  with a console, `parent_console`, as a release build is a GUI app,
  whose handles are no terminal's even there: so from a terminal with
  none running Koil ran in the command's process, and bash, which waits
  for any program, waited until it quit; told by attaching to that
  console for a moment, then putting stdin, stdout and stderr back):
  from Finder, the Dock or Explorer, which
  wait for nothing, Koil runs in that process, and listens. It leaves the
  dir it was started in then too (`Args::leave_dir`, once its path is
  whole): Explorer starts it in the dir of the file it opens, which on
  Windows couldn't be renamed, deleted or ejected until Koil quit. A Koil that
  can't start apart runs there too, saying so. `--foreground` (Zed's)
  runs a Koil of its own in the process, as before, which listens only
  if no other does. `-e` and `-w` mean nothing there. Which Koil listens
  is a lock's to say (`Place`: a file beside the socket, `File::try_lock`,
  which the system frees with the process), held from before it listens
  until it stops, and only its holder calls `removeServer`, which takes
  away what a Koil that crashed left. Without it, two started at once
  both listened, the second taking the socket from the first, and as the
  first quit, its QLocalServer deleted the second's, which `koil -e` then
  didn't find. So a command line that can't connect takes a second lock
  (`starting`), one at a time: the others wait for the Koil it starts,
  where 40 at once started 40. And while the first lock is held, Koil is
  starting, quitting, or has more asking than the system keeps waiting
  (128, `listenBacklogSize`: more are refused, as if no Koil ran), so it
  tries again rather than starting another. Tried on macOS: from a pipe, `-w`
  and `-p` with `-c q` (the window closes itself), `-e`, from a pty,
  with none running, `--foreground` beside another, 3 and 40 at once with
  none running, 75 with one, 25 one after another, and which app is in
  front (System Events' `frontmost`). Tried on Windows: a new window, `-e`,
  `-w` and `-p` (with stdin from a pipe) on the pipe, paths with spaces
  and accents, `-w` with none running (the `--serve` Koil started apart
  listens, the command line returns as the window closes, and the
  `--serve` Koil quits with it), and Koil started as Explorer would
  (running in its own process, which the next one hands its path to).
- **The koil command**: on macOS, the Settings window's Command line
  button (`Document.changeCommand`) puts a script at `/usr/local/bin/koil`
  (`install::COMMAND`: on the PATH every shell gets, from `/etc/paths`)
  that `exec`s Koil's binary where it is (`install::script`), or takes it
  away. Nothing else takes it away (macOS runs nothing for an app dragged
  to the Trash), so if the binary isn't there any more, the script says
  so and how to remove it (exit 127), rather than `exec`'s error. A script, not a link to the binary, so the binary runs from its
  bundle as when it's opened: through a link, `current_exe` is the link,
  so `in_bundle` would be false (a window icon over the bundle's). The
  dir is root's, so it's written
  as the user if they can (a Homebrew `/usr/local` on Intel), or else as
  root through `osascript`'s `do shell script … with administrator
  privileges` (`as_admin`), which shows macOS's password dialog: on a
  thread, so the windows don't hang meanwhile, then `commandChanged`
  with why it failed (nothing if the dialog was cancelled). It's
  installed for the Koil that runs (`this_exe`), but not from the disk
  image or a translocated copy, which go away. `commandStatus` says
  what's there, which the window reads whenever it's active: this
  Koil's script, another Koil's (by `MARK`, the line after `#!`: one
  moved, or another copy; Replace makes it this one's), another program,
  or nothing. On Windows, the command is a program of its own,
  `bin\koil.exe` where Koil is installed (src/bin/koil-cli.rs, cargo's
  `koil-cli`, which package-windows.ps1 copies there, with the
  `vcruntime` it uses): Koil's program is a GUI app, which cmd and
  PowerShell don't wait for, so `koil -w` didn't wait there, and `-p`'s
  text came after the prompt; this one is a console program, which every
  shell waits for, as Zed's `bin\Zed.exe` and VS Code's `bin\code.cmd`
  are. It reads the command line with args.rs (so `--help`, `--version`
  and a mistake are told at once), runs Koil's program (`..\koil.exe`, or
  beside it as cargo builds them: `koil_beside`) with it and a hidden
  `--from-cli`, and returns when that does, with its exit code: it hands
  what's asked for over, starting Koil apart even with none running, as
  from a terminal, and never runs as Koil (see Running Koil). Koil's
  program can't read this console, nor write to it: so the command reads
  stdin itself (`-`, or piped text, as `read_stdin` would) and hands it
  on in a pipe, and relays the output to its console (a pipe or a file,
  `koil -p | sort`, is given on as it is). Not a `.cmd`, as VS Code's:
  cmd reads `%`, `^`, `&` and `!` in its arguments, which `-c` has
  (`-c 's/%/x/'`). It's Rust's std and args.rs alone, compiled in, not
  Koil's library, which would bring Qt with it (cxx-qt's initializers are
  linked whole, `+whole-archive`): so the installer's `addtopath` task
  puts Koil's `bin` folder on the PATH, last (the user's, or the
  machine's for all users), with no Qt DLLs, which mustn't come before
  another Qt's, and takes out Koil's own folder, which earlier versions
  put there; in `[Code]` (`SetPath`), which takes it out when
  uninstalled or reinstalled without the task (untried: CI's ISCC
  compiles the code; the staged install was tried with only Windows' own
  folders and `bin` on the PATH). Windows gives a program every handle
  that can be inherited, not only the stdin, stdout and stderr it's
  given, so the command keeps its own from Koil's program, which keeps
  its own from what it starts (`keep_handles` in each): else the Koil
  started apart had the command's output pipe, and `koil dir | cat`
  waited until that Koil quit. Those three weren't all: PowerShell gives
  what it runs its own handles too, so whoever read the output of
  `powershell -Command "koil dir"` (a script, an editor's task) waited
  until Koil quit, as cmd's and Git Bash's readers didn't. So the Koil
  started apart is given no handle at all (`spawn_apart`, by
  `CreateProcessW`, as `Command` always gives them;
  `test_apart_has_no_handles`). Tried in a console's PowerShell and Git
  Bash: `--version`, a mistake (exit 2), `koil dir` with none running
  (returns at once), `-w` (waits until the window closes), `-p` with
  piped text and to the console (before the prompt, accents and CJK
  right), and `koil dir | cat` (returns at once, Koil running on).
- **Open in Koil**: on macOS, a service (`NSServices` in Info.plist) on
  what's selected in Finder, only there (`NSRequiredContext`, without
  which macOS also has a service off at first): in its right-click menu
  (Services) and the Services menu. It takes anything (`public.item` in
  `NSSendFileTypes`; it took only folders, `public.folder`, at first,
  and its message is still `openFolder`, as the shortcut the user set is
  kept by it), which is what puts it in right-click menus and
  under Files and Folders in System Settings; one that takes nothing (as
  it did, asking Finder through `osascript` which folder its front window
  showed) is under General, and macOS ignores `NSServiceCategory` (tried
  with a test bundle; `_NSCopyServiceActions` lists each service's
  category, as System Settings does). The cost: with nothing selected,
  macOS turns it off, shortcut and all. macOS handles its shortcut,
  launching Koil if it isn't running, so Koil needn't run to listen. It's
  ⌃⇧K at first (`^$k`), which Finder doesn't use, nor text fields (not
  ⌃K, their delete to the line's end, which a service's shortcut would
  take first, as in Finder's rename field), but Keka's "Send to Keka" does
  (the README says how to change it). `NSKeyEquivalent` is a letter, with Command (and Shift if it's
  uppercase), or modifiers and a key as pbs keeps them (`^$K` is ⌃⇧K, as
  Keka's are; `_NSCopyServiceActions` shows the shortcut macOS takes). The files come on the pasteboard (finder_mac.mm), and
  Koil comes to the front (macOS doesn't bring it for a service that
  gives it nothing back) and opens the first (`Document`'s
  `folderRequested`, in the window the user was in last, see New windows;
  not while a dialog is open): a folder as a dropped
  one (`openDropped`), anything else (a file, or an app or another
  package, which Finder shows as a file: `file`) as the dir it's in, on
  its entry (`showFileDir`, through `openFolder`, so the listing's edits
  stay; a hidden one turns hidden entries on, as `-r` does). Its provider is set from the Document's `onCompleted`, before
  the app runs, so the request that launched Koil comes. The user changes
  the shortcut in System Settings (Keyboard Shortcuts > Services > Files
  and Folders), which keeps it in `pbs`'s preferences (`NSServicesStatus`,
  by the bundle ID, menu item and message); the Settings window shows it
  from there (`finderServiceShortcut`), read whenever it's active, and its
  button opens Keyboard Shortcuts on Spotlight, the row under Services: no
  anchor goes to Services (`?Shortcuts` lands on Modifier Keys, the last
  row; the anchors are `name of every anchor of pane id
  "com.apple.Keyboard-Settings.extension"`). It works only from an app
  bundle Launch Services knows (`lsregister -f`, then `pbs -update` to
  have macOS read its services), not `cargo run`. On
  Windows, the installer adds "Open in Koil" to the right-click menu of
  folders, a folder window's background and drives (a task, on at
  first), which starts Koil with the folder; on Windows 11 it's under
  "Show more options" (its own menu takes only commands of apps with a
  package signed by a certificate Windows trusts, which Koil hasn't), where
  K picks it (the `&` in its name). A drive's root comes quoted, `"C:\"`,
  which reads as `C:"` (`command_line_path`). For a shortcut, see
  Explorer's shortcut. Nothing on Linux.
- **Explorer's shortcut**: on Windows, Ctrl+Shift+K (or the keys the user
  presses in Settings, Open from Explorer) opens in Koil what's selected in
  Explorer, whether or not Koil runs. Off at first, as Windows has no such
  thing itself: a program has to run all the time to wait for it. That's
  `koil-shortcut.exe` (src/bin/koil-shortcut.rs), beside Koil's, not Koil,
  which would keep Qt in memory for it, and quits with its last window. It's
  Rust's std, windows-sys and the `windows` crate (for Explorer's COM
  interfaces), with hotkey.rs compiled in, not Koil's library, which would
  bring Qt (as the `koil` command).
  - *The keys* are Ctrl or Alt (and Shift), and a letter, a digit or a
    function key (hotkey.rs, `Hotkey`; not F12, which Windows keeps for
    debuggers, nor the Windows key, whose shortcuts are the system's), and
    none that Explorer has itself (`is_explorers`). They're `RegisterHotKey`'s,
    which gives them to one program for all of Windows, so the program has
    them only while Explorer (or the desktop) is in front (`follow`, told by
    `SetWinEventHook` as the window in front changes): VS Code has
    Ctrl+Shift+K too. Not a keyboard hook, which would see every key typed,
    as a keylogger does. If another program has them, it asks again each
    time Explorer comes to the front. A program that does hook the keyboard
    (AutoHotkey, for a shortcut with a condition) gets them first, and
    nothing can tell.
  - *What's selected* comes from Explorer (`Explorer::selected`): its windows
    (`IShellWindows`), the one whose handle is the window's in front, and of
    its tabs, which all have that handle, the one whose own
    (`IShellBrowser::GetWindow`) is the window's first `ShellTabWindowClass`;
    then its view's selection, or with nothing selected, its folder
    (`IFolderView2::GetSelection`). A folder opens as "Open in Koil"
    there does, in a new window, and a file with `-r`; what has no path (This
    PC, with nothing selected) opens Koil as with no path. Koil gets the user's
    environment as it is by then (`CreateEnvironmentBlock`), not the
    program's, which is from when they signed in, so `:!` finds what's on the
    PATH since; and the right to come to the front
    (`AllowSetForegroundWindow`), which the one who pressed it has.
  - *On or off* is the registry's to say (explorer.rs): the user's `Run` key,
    "Koil shortcut", has the program and the keys as its command line, which
    Windows runs as they sign in. It's on if that's this Koil's program, it
    runs (it has a message-only window, by whose class it's found and ended:
    `running`), and Task Manager's Startup apps don't have it turned off
    (`StartupApproved`), which turning it on again clears. The setting
    `explorerShortcut` is only the keys, for when it's off. Changing it ends the
    program and starts it with the new keys, on a thread
    (`changeExplorerShortcut`), once they can be had (`problem`: another
    program's can't). A debug build has a value and a window class of its
    own, and needs `cargo build`, as `cargo run` builds only Koil. Settings'
    box takes a key by where it is (`nativeScanCode`, `key_of`), as a
    Cyrillic layout gives Л for K, which Windows still takes as K.
  - *The installer* ends the program before it replaces its file, starts it
    again if it ran, and takes the value away as Koil is uninstalled, for each
    user signed in (`SignedIn`; another's runs nothing then, as the file's
    gone). Not by `HKEY_CURRENT_USER`: where the user isn't an administrator,
    the one whose password was given runs it, so it's that one's, and the
    user's value stayed.
  - Tried on Windows 11 with a debug build beside Qt's DLLs, as installed:
    turned on and off as Settings does, and pressed in Explorer with a file
    selected, a folder, and nothing. The installer's part too, installed
    for one user: updated, it ran again with its keys, and uninstalled, it
    and its value were gone. Not tried: that for all users, with another
    account's password, and Windows starting it as the user signs in.
    `cargo test --bin koil-shortcut -- --ignored` checks what's selected in
    a real Explorer window, which it opens. Its window's class
    (`WNDCLASSW`) is in the `windows` crate only with the feature
    `Win32_Graphics_Gdi`, without which nothing of Koil built on Windows.
- **Open With**: Koil offers to open text files but isn't made the default
  app of a type another app opens. On macOS, `Info.plist` claims, at the
  `Alternate` rank (`None` isn't in Open With at all), `public.text`
  (which source code macOS knows conforms to) and `public.data`, which
  matches only a file of that type itself: one with no extension (empty
  too) or a dotfile (`.envrc`), not a picture or an archive. A file
  whose extension macOS doesn't know (`.toml`) has a `dyn.*` type, which
  no claim on a type it conforms to matches (not `public.data`,
  `public.item`, nor a `*` extension), so a second document type claims a
  list of text and source code extensions by name
  (`CFBundleTypeExtensions`, as VS Code and Zed do; a dict with
  `LSItemContentTypes` ignores them), the same as Windows' `Exts`. It
  has their `'****'` OS type too (`CFBundleTypeOSTypes`,
  `legacy-wildcard` in `lsregister -dump`), which adds no other files:
  Launch Services puts a claim with it after every claim without it,
  whatever their ranks, so without it Koil was the default of `.rs` and
  `.toml` over their `Default` claims. Koil is the default of one only if
  no other app claims it. Launch Services ignores a bundle in `/tmp`, so
  trying claims out takes one elsewhere (`lsregister -f`, then `-u`),
  with a Mach-O executable, launched once (`open -g -j`): before, Koil
  wasn't the default of anything another app claims. Finder
  gives the file as a `QFileOpenEvent`, not on the command line (also to
  Koil already running): `Document.watchFileOpens` has native.cpp's filter
  call `document::file_opened` (C++ can't emit a cxx-qt signal, and the
  bridge allows no `#[allow(dead_code)]` for a signal only C++ uses), and
  main.qml opens it as a dropped file (`openDropped`, so one that isn't
  text is shown in its dir's listing), in the window the
  user was in last (see New windows). A cold start shows
  the home dir (or Start in) first, as the event comes once the event loop runs. On
  Windows, the installer does as vim-edit's: a `Koil.Text` ProgID, in the
  `OpenWithProgids` of a list of text and source code extensions (`Exts` in
  `installer.iss`; what the Open With menu shows), and those extensions as
  `Applications\koil.exe`'s `SupportedTypes` (so "Choose another app" offers
  it only for them). Its first is `.`, the key Windows looks up for a file
  with no extension (tried on Windows 11, installed: the apps the shell
  binds a `README` to for its Open With menu, `BHID_EnumAssocHandlers`,
  were Koil alone, from `.`'s `OpenWithProgids`); uninstalling takes away
  the keys that leaves empty (some 480), but none another app has
  something in; a dotfile's name
  (`.gitignore`) is its extension there. Both give it the path on the
  command line, without taking any extension.
- **New windows**: File > New Window (Cmd+N on macOS; Ctrl+Shift+N
  elsewhere, VS Code's, as vim's Ctrl-N completes a word; not on the
  web, whose page is its window, and whose browser keeps Cmd+N) opens
  another main.qml (`newWindow`, native.cpp's `openWindow`): the engine
  that loaded the window (`qmlEngine`, a `QQmlApplicationEngine`) loads
  it again, after the menu's JavaScript (queued), with initial
  properties: as big as the window it's from, a title bar lower and to
  the right of it, as macOS cascades a document's windows (or at the
  screen's top left, if that would leave it), and `startWith`, what it
  copies of that window, as JSON (a `cli::Start` with `options`, so
  `commandLine` is false: none of the command line's file, `-s`, `+N` or
  `-c`). That's the window's `:set`
  options in use (every one of `vim.options` but `fileformat`, the file's, zoom too: `startUp` sets
  those that differ, so the others still follow the saved settings, as
  they did there), then the dir or pattern it lists (`location`, also
  while it shows a file or the scratchpad over the listing), as if it
  was given on the command line, read from disk, so the window's changes
  aren't in it; with no listing shown (a file opened at startup), the
  file's dir, on it, as `-r` does (the scratchpad keeps a file it's over
  in `scratchFromFile`); with neither, Start in. Recent folders picked
  together open the same way, each listing its own (`newWindow(dir)`,
  with `jump`, so it counts as a visit: see Recent folders). Each window is then a
  Koil of its own, as another Koil running would be: its listing and its
  changes, file, scratchpad (and that file), registers (the clipboard's
  `session` is the Vim's, so lines pasted from another window are new
  entries), `:set` options, zoom and histories, which last until it
  closes (what these docs say lasts "until Koil quits" lasts that long),
  but for `:set theme`, as the theme is the app's (see Settings).
  The undo history is shared through its file, as between Koils. But
  it's one process, with one Dock icon, and the saved settings are the
  same in all: a change in one (Settings, `:settings`, the shortcuts) is
  used at once in every window (`changeSetting`, then `System.callWindows`,
  which calls `takeSetting` on each top-level window with the same
  objectName, `koilWindow`), as each has its own `Settings`, which reads
  them only as it starts. Each has its own menu bar (see Menus). `:q` and
  its kin (`:wq`, `ZZ`, `:qa!`, a question's Quit) close the window
  (`closeWindow`), as MacVim's do, and Koil quits with the last (Qt's
  `quitOnLastWindowClosed`); File > Quit quits them all (`quitKoil`:
  `Qt.quit`, which closes each window first), once those with unsaved
  changes asked about them (see Closing the window). A window closed is deleted
  (`deleteWhenClosed`, as its `visible` turns false: closing hides it,
  which nothing else does to Koil's windows; minimized it's visible),
  else the engine would keep it, its timers polling the disk, until it
  went itself; the engine forgets one deleted. `-p` prints the first
  window's scratchpad (the `commandLine` one) as it closes, or Koil
  quits, whichever comes first (`onClosing`, `onAboutToQuit`), once:
  `print_scratchpad` takes `ARGS.print`. Finder's Open With and Open in
  Koil go to the window the user was in last, as `koil -e` does (see
  Running Koil): each takes them as it's activated (`onActiveChanged`:
  `watchFileOpens`, whose one filter of the app's has a Document at a
  time, `watchFinderService` and `takeRequests`), and as it opens. While the Shortcuts window has the keys, New Window is off
  (`canOpenWindow`): there Cmd+N is New Shortcut, which a menu item with
  the key would take first (Qt hands a native menu's key to the window
  only when the item with the keys takes it as a `ShortcutOverride`, as a
  `Shortcut` doesn't; untried). Only the menu bar of the Shortcuts
  window's own window knows: gone back to from another window, the
  Shortcuts window keeps that one's menu bar (see Menus), whose New
  Window is on.
