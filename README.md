# Koil

Koil edits a directory as text, like [oil.nvim](https://github.com/stevearc/oil.nvim),
in an editor with vim's keys. Each entry is a line: its icon and its name. Edit
a name to rename it, delete lines to delete, copy lines to copy, and write new
ones to create (`notes.txt`, `docs/` for a dir, `a/b/c.txt` with its dirs).
Cut a line, go to another dir and paste it to move. Nothing changes on disk
until you apply, and your edits stay while you go through other dirs.

| Key            | Does                                                                            |
| -------------- | ------------------------------------------------------------------------------- |
| `Cmd+S` `:w`   | Update: read your edits and show the listing again (doesn't change anything)    |
| `Space Space`  | Apply (deletes go to the trash). In a file, save                                |
| `u`            | Undo                                                                            |
| `Space d`      | Permanently delete the entry, after asking (`dd` and apply use the trash)       |
| `Enter`        | Open the dir or file on the line                                                |
| `-`            | The dir above (`3-`: three up). In a file, back to the listing                  |
| `g-`           | The dir the entry is in, like that of a file you found with `Space F`           |
| `[` `]`        | Back and forward through the dirs you stopped in (`Cmd+[` `Cmd+]` on macOS too) |
| `Tab`          | Go between the listing and the path field over it                               |
| `g.` `gi` `gr` | Toggle hidden files, hiding what git ignores, and reading the path as a regex   |
| `gs`           | Change the sort order (by size, size on disk, items inside, last modified, and more) |
| `_`            | The scratchpad                                                                  |
| `Space f`      | Find files by words in their names, as you type (`Space F`: in your home folder) |
| `Space r`      | Show the entry (in a file, the file) in Finder or Explorer                      |
| `Space o`      | Open the entry (in a file, the file) in its default app                         |
| `Space O`      | Open it with an app picked from those that can (`:openwith app`: with any app)  |
| `K`            | Show info about the entry: size, times, permissions, symlink's target, and more |
| `Space q`      | Your shortcuts: run one, edit them or make one                                  |
| `Space ,`      | Settings (`Cmd+,` too)                                                          |
| `!`            | Run a shell command on the entry (`!git add`). `:!cmd` runs any command         |
| `m`            | Mark lines anywhere, then `d`, `y`, `!` or `A` act on all of them at once       |
| `:h`           | Show the help (`:h g`: the keys starting with `g`; `:h gJ`: a key)              |

`Cmd` is `Ctrl` on Windows.

## Good to know

### In short

- In the path field's regex mode (`gr`), `,` is any character but `/`.
- In a glob, `*` matches only files and `*/` only dirs (`*{,/}` both).
- Vim-surround keys work, like `dsb` or `ysiw)`.
- `Cmd+click` a path or URL to open it.
- `!` runs a shell command on the entry on the line (`g!` is vim's `!`).
- `:h` lists what there's help for (`Enter` unfolds a section), and with
  a key or a word shows its help, like `:h g` or `:h gJ`.
- The `koil` command opens Koil from a terminal, which is useful for
  automation (especially `-c`: see Command line).

### In detail

- **The path field** takes a path relative to the open dir (`src`,
  `../docs`), `~`, one pasted from a terminal (`"my dir"`, `my\ dir`), or a
  glob (`**/*.rs`). Write `/`, also on Windows. `Tab` while typing completes
  a dir like a shell (and like zsh, `myt` gives `my_tools` if no dir starts
  with `myt`), and `k` and `j` go through the dirs you listed before.
- **Finding files** (`Space f`): type words, like `koil list` (`list` in the
  name, `koil` before it in the name or path), `bob/` (folders), `*.rs`, or
  `-target` to leave out what has that name and what's in it. The best
  matches come first, as you type, with the words highlighted. `Enter`
  lists them, to open, or to rename, delete or copy all at once as in any
  listing, and `Esc` goes back. `gr` turns the words into a regex. Settings
  has names to always leave out, and a button that lists the ones worth it
  in your home folder, by how much is in their folders. `:skips` lists those
  of the folder you're in, and `:set findskip+=node_modules` adds one, both
  until Koil quits.
  `:find koil *.rs` lists what words find at once (in a shortcut too), and
  so does `koil ~/src --find '*.rs'`.
- **Drives on Windows**: `-` in a drive's root (`C:/`) lists the drives, at
  `/` in the path field, where `Enter` opens one. `Tab` completes a drive
  too: `t` gives `T:/`.
- **Globs match a dir with its `/`**, as it's listed, so unlike in a shell,
  `*` shows only files, `*/` only dirs, and `{*,*/}` both. As in a shell,
  `*` skips names starting with `.`, but `.*` or `**/.env` shows them even
  while hidden entries are off (`g.`).
- **`~/Library` on macOS** is skipped like a hidden folder by a pattern that
  starts above it (`~/**/*.txt`), which the status line says. To search it,
  show hidden entries (`g.`), name it (`~/Lib*/*`) or start in it
  (`~/Library/**/*.plist`).
- **Regex paths** (`gr`) must match the whole path below the dir they start
  in. For convenience, `,` is the same as `.` except it doesn't match `/`,
  which is useful to list things without going into subdirectories
  (`dir/,*` matches `dir/file.txt` but not `dir/subdir/file.txt`). One that
  starts with `(?!…)` leaves things out, and doesn't search the folders it
  rules out: `~/(?!(.*/)?(node_modules|target)/).*\.rs`.
- **Smart case**: search, `:s`, patterns in the path field and `Tab`
  completion ignore case unless you type an uppercase letter, so
  `~/**/*readme*` finds `README.md` (a regex with `(?-i)` in it doesn't).
  Search takes Perl's regexes (`\d{3}`, `\bword\b`, `(?<!a)b`), not vim's.
- **Replace** with vim's `:s`: `:%s/old/new/g`, or in visual mode `:s` in
  only the selection. As you type it, the text shows what it would become,
  and `Esc` puts it back. In the listing a line starts at its name, so
  `:%s/^/old_/` renames every entry.
- **Numbering**: `g Ctrl-A` on selected lines adds 1 to the first number on
  the first line, 2 on the next, and so on. To number a folder of photos,
  `:%s/.*\./trip_00./` names them all `trip_00.jpg`, then `ggVG` and
  `g Ctrl-A` make them `trip_01.jpg`, `trip_02.jpg`, `trip_03.jpg`.
- **Surround**, as vim-surround: `ysiw)` puts `(`…`)` around a word, `yss"`
  quotes the line, `ds(` deletes the brackets around the cursor, `cs"'`
  changes `"` to `'`, and `S)` in visual mode surrounds the selection.
  `ysiw<em>` puts a tag around it (`dst`, `cst<` for tags).
- **Reindent** with `=`: `==` the line, `gg=G` the file. A line in
  brackets (or HTML tags) goes a level deeper than the line they open on;
  lines in none keep their indent, so Python and YAML don't break.
- **Brackets and quotes close themselves** as you type, where that isn't
  in the way: not before a word, nor for an apostrophe. Typing the closing
  one steps over it, Backspace between the two deletes both, and Enter in
  `{}` opens a line between. In the listing, only brackets.
  `:set noautopairs` (or Settings) turns it off.
- **Auto-indent**: a new line (`Enter`, `o`, `O`) starts with the indent of
  the one above it, or in code a level deeper after an open bracket, an
  `if (…)` with no `{` or Python's `:`, and back once it closes.
  `Backspace` takes a level away, and an indent you type nothing after
  goes by itself. `:set noautoindent` (or Settings) turns it off.
- **Read-only mode** (`:set readonly`, or `:set ro`): files and the listing
  can't be edited by accident, until `:set noro`. Moving, searching and
  yanking still work, and the scratchpad can still be edited.
- **Guessed indent** with `g=`, for Python and YAML: a line goes where
  the lines around it say (a level deeper after a `:`), and a pasted
  block moves to fit, keeping its own levels.
- **Neovim's defaults**: `Y` yanks to the line's end, `&` keeps `:s`'s
  flags, `G`, `gg` and `dd` keep the cursor's column, `*` in visual mode
  searches for the selection, `@q` in visual mode runs the macro on each
  line, and `Q` runs the one recorded last.
- **IDs**: each icon hides its entry's ID, which goes with the line wherever
  it's pasted, so a pasted line is a copy or a move, never a new empty file.
  `gh` (or hovering the mouse on the icon) shows the path an ID stands for.
  `Backspace` at the start of a name drops its ID, making the entry new.
- **Pasting files from Finder or Explorer**: copy them there, then paste in
  the listing (`Cmd+V`, or `"+p`). They're lines like those yanked in another
  dir, so you can rename them, and applying copies them here. To move them
  instead, paste with `Cmd+Option+V`, as in Finder, or on Windows cut them
  (`Ctrl+X`) in Explorer. If you delete a line you pasted so, its file stays
  where it was.
- **Marked lines**: `m` marks a line (in visual mode, the selected lines),
  and the cursor moves on as usual, so lines far apart can be marked. Then
  the keys of visual mode act on all of them, as if they were together:
  `d` or `y` takes them in one register (`p` in another dir then moves or
  copies them there), `!git add` runs on all of them, `A.bak<Esc>` types
  after each, and `:s` changes only them. `Esc` unmarks them.
- **Deleting permanently** (`Space d`, or `:rm`): deletes the entry on the
  line (or the marked or selected ones), not to the trash, once you
  answer `y` (not `Enter`). It's done at once, your other changes stay
  pending, and nothing can undo it. `Esc` stops it, which keeps what isn't
  deleted yet. What a pending change still has to copy or move out of there
  has to be applied first.
- **The scratchpad** (`_`, or `koil -s`) is a text that's never saved, kept
  until Koil quits. `_` opens it from a file too, and `_` again goes back
  to the file, unsaved changes and all, or to a listing with its errors.
  Lines pasted there keep their IDs, so you can put entries aside and
  paste them into a listing later, and look and work as in the listing
  meanwhile, with the dir each is in after its line: `Enter`, `gh`, `K`, `Space r`, `Space o`, `Space O` and `!` take
  the one on the line, and `Vj!` runs a command on those selected.
  `:_put` puts what `p` would paste after its last line without showing
  it (a shortcut of `:_pu<CR>` puts lines aside from anywhere), and `:_`
  shows it, or stays in it, where `_` would leave it.
- **Colors in a file** (and the scratchpad) suit any file rather than its
  language: strings, numbers, comments, paths and URLs, and the bracket
  that matches the one at the cursor. `:syntax off` (or Settings) turns
  them off.
- **Spell checking** (`:set spell`, or Settings) underlines misspelled
  words in text and in code, where a name is checked by its parts
  (`work_with_this`, `AndThisCase`), and knows programming's own words.
  `z=` lists what a word could be, and replaces it there or everywhere,
  `zj` goes to the next one, `zg` saves it as right, and `zw` a word as
  always wrong (`form`, where you mean `from`). A regex can be
  left unchecked: `:spellgood /[A-Z]+-\d+/`. `:set nospellcode` checks
  only code's comments, and `:set spellnames` file names too.
- **Links**: in a file, `gf` opens the file or dir under the cursor in Koil
  (a relative path is looked for next to the file, then in the open dir),
  or a URL in the browser, and `gx` opens it in its default app. Hold
  `Cmd` and click a path or URL to open it as `gf` does. In the listing,
  they open the entry on the line.
- **Word wrap** (_View → Word Wrap_, `⌥Z`, or `:set wrap`; Settings turns
  it on for good): a line too long for the window goes on in rows under
  it, at a word's start in a file, and anywhere in the listing, where a
  long name goes on under itself. `gj` and `gk` go a row down or up.
- **Changes on disk** show in the listing as they happen, keeping your
  edits. While you type, select or are halfway through a command, nothing
  moves: they show once you're done. If one goes against your edits (a
  file you deleted was renamed), Koil asks. A file that changes is read
  again, as a change `u` takes back (if you changed it too, Koil asks
  first).
- **A long apply** (a big copy, or a move to another disk) shows how far it
  is, like `Applying 3 of 12: 1.2 of 2.7 GB`, and `Esc` stops it. A file it
  was copying isn't left half copied, what was done stays, and the list
  comes back with the rest, to go on (`y`) or to undo what was done (`u`).
- **Problems**, like a name written twice or one Windows can't use, are
  underlined as you type. Errors block applying.
- **Sizes**: sorted by size, each line shows its entry's, and dirs' are
  counted in the background (the `...` animation), then sorted. So is how
  many files and folders each dir has in it (`gsi`), which tells what to
  leave out of finding.
- **Shell commands** run in the open dir, in the shell from Settings (Git
  Bash, say, on Windows). `%` is the entry on the line (or the open file),
  quoted, like vim's: `:!mv % old/`, and `!` types `:! %` for it. `!` in
  visual mode (or with lines marked) runs one on every selected entry,
  and `g!` is vim's `!`, which puts the lines through a command (`g!ip`,
  then `fmt`). `<cfile>` is the path or URL under the cursor, as `gf`
  opens it. A command that takes a while shows what it writes as it
  comes, like its progress, in a box that `Esc` stops it from.
  `:_!cmd` puts what it writes in the scratchpad, like `:_!git log`, where
  `%` is a file of its text (`!echo hi >> %` adds a line).
- **Shortcuts** (`Space q`, _Koil → Shortcuts…_, or Settings): keys of
  yours, like `Space c` or `gc`, run keys as a macro does, like
  `:!echo %:p | pbcopy<CR>` to copy the entry's path. Type the keys, or take
  a macro you recorded with `q`. A click in the list runs one, also one with
  no keys, and dragging one (or `⌥↑` and `⌥↓`) moves it. Built-in shortcuts
  can't be changed or taken; the lock button shows them under yours.
- **Settings** (`Cmd+,` or `Space ,`): rest the pointer on a setting's
  name to see what it does. `:set` changes one for now, like
  `:set theme=dark confirm=never`; `:settings` sets them as `:set` does,
  but saved for the next start: `:settings fs=15 nowrap theme=dark`.

## Install

Download the installer from the
[latest release](https://github.com/Barni228/koil/releases/latest).

**macOS** (13 or newer, on Apple silicon): open the `.dmg` and drag Koil
to Applications. The app isn't signed with an Apple developer
certificate, so macOS blocks it the first time. To allow it, open Koil
once and close the warning (_Done_, not _Move to Trash_), then go to
_System Settings → Privacy & Security_, scroll down to _Security_ and
click _Open Anyway_ next to the message about Koil.

Or, instead, clear the quarantine flag in a terminal:

```sh
xattr -cr "/Applications/Koil.app"
```

**Windows**: run the setup `.exe`. If SmartScreen blocks it, choose
_More info → Run anyway_.

**In a browser**: [barni228.github.io/koil](https://barni228.github.io/koil/)
runs Koil with nothing to install. Its files stay in the browser: File >
Import File… and Import Folder… bring in yours, and File > Export… downloads
a file, or a folder as a `.zip`. A browser runs no other programs, so shell
commands and opening files in other apps are the desktop app's alone.

## Open a folder from Finder or Explorer

**macOS**: in Finder, right-click a folder and choose _Services → Open in
Koil_, or select it and press `⌃⇧K`. On a file, it opens the folder the
file is in, with the cursor on it. To change the shortcut,
open _System Settings → Keyboard → Keyboard Shortcuts... → Services →
Files and Folders_ (Koil's Settings window has a button for it),
double-click the one next to _Open in Koil_ and press the
new shortcut (or backspace for no shortcut at all).

**Windows**: right-click a folder, the background of a folder's window, or
a drive, and choose _Open in Koil_ (on Windows 11, under _Show more
options_), or press `K` once that menu is open. The installer adds it
unless you untick that option.

For a shortcut, turn on _Open from Explorer_ in Koil's Settings: then
`Ctrl+Shift+K` in Explorer, or on the desktop, opens the selected folder
(with nothing selected, the one you're in), even if Koil isn't open. On a
file, it opens the folder the file is in, with the cursor on it. To change
the shortcut, click it in Settings and press another. A small program,
`koil-shortcut.exe`, waits for it, and starts when you sign in.

## Command line

```sh
koil                  # lists the Start in setting's directory, or your home
koil ~/src            # a directory, a glob ('src/**/*.rs'), or a file
koil +42 notes.txt    # the file, with the cursor on line 42
koil -r notes.txt     # the directory it's in, with the cursor on notes.txt
koil -s               # the scratchpad
git diff | koil       # what's piped in opens in the scratchpad
ls | koil -p | sort   # prints the scratchpad's text when its window closes
koil --help           # all the options
```

Like `code` and `zed`, `koil` opens a new window in the Koil that's
running (starting it if it isn't) and gives you the terminal back at once.
`-e` opens it in the window you used last instead, and `-w` waits until
the window closes (`:q`), which makes Koil an editor for git:

```sh
koil -e ~/src                              # in the window used last
git config --global core.editor 'koil -w'  # commit messages in Koil
koil --foreground ~/src                    # a Koil of its own, in this terminal
```

`-c` runs a command once Koil has opened, as if typed after `:`, so
anything Koil does can be done from the command line. Each `-c` runs in
turn, and `:normal` presses keys:

```sh
koil ~/src -c 'set sort=size wrap' -c 'set gfn=Menlo fs=16'
koil ~/src -c 'norm G'
```

The keys starting with `Space` are commands too, for `-c` or a shortcut:
`:apply` (`Space Space`), `:confirm apply` (`Space a`), `:undolist`
(`Space u`), `:reveal`, `:open`, `:openwith` (`:openwith code` opens the
entry with VS Code), `:shortcuts` and `:settings`.

To have `koil` in your terminal:

**macOS**: choose _Koil → Settings… → Command line → Install “koil”
Command_. It puts `koil` in `/usr/local/bin`, so macOS asks for your
password. The same button removes it: do that before you delete Koil, as
nothing else does (after, `sudo rm /usr/local/bin/koil`).

**Windows**: the installer adds Koil to `PATH` unless you untick that
option. Terminals opened after that have `koil`.

## Build

Needs Rust and Qt 6 with `qmake` on `PATH` (macOS: `brew install qtbase qtdeclarative`;
Windows: Visual Studio's Build Tools with the C++ workload, and Qt for MSVC, like
`aqt install-qt windows desktop 6.10.3 win64_msvc2022_64`, with its `bin` on `PATH`).

```sh
cargo run                    # lists your home directory
cargo run -- path            # a directory, a pattern, or a file to edit
cargo test                   # the listing's tests
QT_QPA_PLATFORM=offscreen qmltestrunner -input tests   # the editor's tests, without windows
```

`scripts/build-web.sh` builds the web version, with Qt for WebAssembly and
Emscripten (the script says which).

## License

[MIT](LICENSE). The English dictionary is SCOWL's, under
[its own license](dictionaries/en_US.license.txt), as is the
[font](fonts/OFL.txt).
