# Files and the scratchpad

- **Files**: Enter on a file, File > Open (and a file on the command line)
  leave the listing (updating it first, so its edits stay in koil) for a
  plain editor: no colors or problems, only `-`, `g-`, `_`, `!`, `Space r`,
  `Space o`, `Space O` and `Space Space` (a save) of `commandKeys`, and `:w` saves. `-` goes back to what's still open in koil, on `openedFrom` (the
  entry Enter was on), with the column and view it had (`fileSpot`), or
  for a file opened otherwise, opens its dir. Enter
  on a new file (`createFile`) updates, then asks to create it, listing the
  new dirs it's in (`Koil.createSteps`, koil-core's `Koil::create_steps`),
  and Yes creates them (`Koil.create`, `Koil::create_now`: an undo step like
  an apply's, keeping the other changes; on the work's thread, as a copy
  can be of a big folder, see Waiting) and opens it. The listing starts
  over first, as after an apply: undo mustn't bring back its line without
  its ID, which koil would read as new again. One that needs other changes
  (a new `a` where `a` is moved away, or in a renamed dir) isn't created,
  and the status line says to apply them. Enter on a copy (a line with
  an ID whose file stays, or goes to another line: `Target::Copy`, which
  `listing::copies` finds by reading the listing into a copy of the Koil,
  koil-core's `Koil::copied_from`) is the same: it isn't the file it
  copies, which opening would change, and the copy then get too (what
  `yyp` and Enter did), so it asks "“b.txt” doesn't exist yet. Copy
  “a.txt” to it?", and Yes copies it on its own (`create_now` takes copies
  too), as a file of its own, with an ID of its own, and opens it, or
  lists it, a dir. And as a copy is of what's on disk when it's made,
  whatever Koil does that lets a file that applying copies, or a dir
  it's in, change (koil-core's `Koil::copies_of`: `yyp` of a file to keep
  it as it is, then Enter on the file) makes those copies first
  (`copyFirst`): opening it (`readFile`, so also `:e`, File > Open, gf
  and a drop), Space o, Space O and gx (another app could change it),
  and Save As
  over it; and before any shell command (see Shell commands), every copy
  applying would make (`listing::copies_of` with no path). They're asked
  about as the confirmChanges setting says, as a create is ("Applying
  the changes makes a copy of “a.txt”, which would get your changes to
  it too. Make it now?"), where No does nothing (there's no opening it
  as it is: the copy mustn't get its changes); not asking, they're made
  at once, and the status line says so. In the listing, they're found as
  koil will have them once it reads it (a copy of the Koil reads it,
  only if a line isn't at its ID's path or koil has copies), and made
  after an update, then the listing is shown from scratch, as for a
  create. One that can't be made before the other changes (where a file
  is moved away) stops it, and the status line says to apply them. Edits
  from other apps (one opened outside Koil) still reach the copies. What changes
  inside a dir in the listing, a copy of it never gets either: koil-core
  copies a dir before the changes inside it. Unsaved
  changes are asked about first (save, drop, or stay: `askToSave`;
  saved unasked with autosave, see Autosave), there
  and before File > Open, Open Folder or a drop opens something else
  (after the pick, so a dialog cancelled asks nothing). While the listing has
  pending changes, every quit command in a file (`quitApp`) goes back to the
  listing instead, once the file is saved or dropped as the command says
  (`:q` still fails on its unsaved changes); `:confirm q` and `ZZ` then ask
  about applying them. `:qa!` and Cmd+Q still quit. File > Open Folder
  (Cmd+Shift+O) and a dir or pattern on the command line list it; with no
  argument Koil lists the Start in setting's dir (see Settings), else the
  home dir. A file or dir dropped on the window
  opens as those would (`openDropped`; the first local one of several),
  but a file that can't be opened (a picture) is shown in its dir's
  listing instead, on its entry (`showFileDir`, as `readFile`'s `failed`),
  and the status line says why: a drop of one can only mean "show me where
  it is". A text file still opens, as in any editor, and `-` then goes to
  its entry. So do Finder's Open With and `koil -e file` (`showRequest`,
  whose `+N` is then left out, as it's the file's line), as a `koil file`
  that starts Koil did already; not `gf`, `:e` nor File > Open, which leave
  what's shown as it is. `dropArea` is in the overlay, so the status line
  takes drops too, and opens it with `Qt.callLater`, so the app it came
  from isn't kept waiting while a long file or listing opens. On the web a
  drop is an
  import instead (see Web files). `:sav path` (`:saveas`, `saveAsPath`,
  vim's `saveAsRequested`) is Save As to a typed path (`saveTo`, what the
  dialog's accept runs too), from the open dir with `~` the home dir, as
  written (`Koil.pathFrom`, `listing::written_path`: no pattern, unlike
  `:e`), and not over a file but with `:sav!` (`E13`, as vim); not in the
  listing, which applying saves. On the web, File > Open…, Open Folder…
  and Save As… type `:e ` and `:sav ` (`typeExCommand`), see docs/platform.md, Web. A file is UTF-8, or UTF-16
  after a BOM (what Windows PowerShell 5 writes), and saving writes it
  back as it was, BOM and all (`Document`'s `stored`; Save As too), and
  with its line ends (see Line ends).
  Other encodings aren't opened: without a BOM they can't be told apart,
  and a Latin-1 fallback (vim's) would open a picture as text. Nor is a
  folder (`stored::open`), of which Windows only says that it denies access,
  nor a pipe or a device, which was read on the GUI thread and
  kept Koil waiting for good, or read without an end, nor a file too big
  for Qt, whose positions are ints (`BIGGEST`); and a pipe isn't written
  to (save.rs). A file that
  can't be read (one that isn't text, like a picture) isn't opened, and
  the status line says why,
  as for a save that fails (no `MessageDialog`, whose macOS style can't
  be themed), naming only the file, as the title or the listing shows
  where it is; one on the command line or dropped lists its dir instead,
  on its entry (see `openDropped` above).
  A message too long for the status line is shown whole (see Long
  messages); folded, it loses its middle, not its end.
- **Line ends** (stored.rs, `Txt.asEdited`): Qt's text can't have a `\r`,
  U+2028, U+2029, U+FDD0 or U+FDD1: it makes a line break of each (one of
  a `\r\n`), and its text gives a no-break space as a space. So any save
  rewrote a Windows file's every line, silently, and took the no-break
  spaces out of any file. Now a file whose lines all end in `\r\n` (or
  `\r`, an old Mac's) has `\n`s in the editor, as vim's `fileformat`, and
  is saved as it was, new lines too (`Stored`'s `ends`; `stored::decode`
  and `encode`). In one with both kinds, as in vim, each `\r` is a
  character of its own, and so are the other four anywhere: a
  noncharacter stands for each in the editor (`HELD`, U+FDD2 to U+FDD6,
  which no text has; a file that does isn't opened, as it'd be saved
  otherwise), shown as the font's box, a column wide, and as vim's `^M` by
  `:reg`. What leaves the editor has the real ones: a save, the clipboard,
  what a command gets (`stored::unheld`). A search's `\r` finds the one
  that stands for it (`Txt.findingHeld`), so `:%s/\r$//` makes such a file
  a Unix one. A no-break space Qt's document keeps, and only its text
  doesn't, so what's read of it has them (`plainText` in native.cpp), but
  not the listing's nor the path field's (`Editor.keepsNbsp`,
  `Vim.keepsNbsp`), where a name with one has a `␣` (see Names a line
  can't have in docs/listing.md). What comes in otherwise is made what Qt
  would make of it before vim has it (`Txt.asEdited`: a paste of the
  clipboard in `getRegister`, and in `replaceRange`, for any other): with
  its `\r\n`s in vim's text, all after them was a character further there
  than in the editor for each, so names pasted in the listing from a
  Windows file left the entries after them without their IDs, deleted and
  made anew, empty, by the next apply, and `u` took away too much. And
  text read again was compared with the editor's with its `\r`s, so a
  `\r` went in alone, as an empty line.
  `:set fileformat` (`ff`: `unix`, `dos` or `mac`, `Ends`' names) is how
  to change them, as in vim. It's the file's, not the window's as Koil's
  other options (`file: true` in vim's `options`, so a new window doesn't
  take it): `load` sets `vim.fileFormat` to what `Document.lineEnds` says
  of the file shown, also one shown again from under another, and what
  the user sets goes to `Document.setLineEnds` (`setLineEnds` in
  main.qml). The text stays as it is, so the file is modified by it
  (`unedited.ends`), saved by `:w` or autosave, and `u` doesn't take it
  back, as in vim. But a file read again with other ends (another program
  added a line with `\n` to one with `\r\n`) has its undo step keep both
  (`ends`, from `replaceText` in Vim.qml), as `u` brings back text without
  the `\r`s, which the next save then wrote with `\n` alone, all of it.
  Refused where there's no file (the listing, the
  scratchpad, which has `\n`), and in a zip or with `:set ro`, as any
  edit. In a file with both kinds, the `\r`s in the text stay whatever it's
  set to (`dos` would save `\r\r\n`), so it says how to take them out.
- **Saving** (save.rs): a save that fails (the disk is full) leaves the
  file as it was. `fs::write` empties it first, so it was left with
  nothing, and its text only in Koil. On macOS a new file is written next
  to it (`.koil-<pid>-…`) and renamed over it (`replace`), so a Koil
  killed halfway leaves the old one whole too (and the new one, which the
  next save in that dir takes away, `take_leftovers`, once it's an hour
  old and no Koil with its pid runs). It starts as a copy of the
  old one, which there keeps all it has (permissions, ACLs, tags,
  creation date, flags) and on APFS takes no room; its group is set
  after, as a new file's is its dir's. It's written in place, as before,
  where that isn't the same: a file with hard links (which would keep the
  old text), another's whose owner can't be kept, or a dir that takes no
  new file; and a file that can't be written fails, though its dir would
  let it be replaced. A link stays one: what it links to is replaced.
  Another window listing the dir syncs after a save, as a file came and
  went. On Windows it's a new file too, put in place by `ReplaceFileW`,
  which gives it all the old one has (permissions, attributes, creation
  date, other streams), and gets the old one's permissions before any text
  (`copy_permissions`), as those of its dir can let others read it: in
  place, a Koil ended while it saved 42 MB left nothing of the file in 6
  of 100 tries, and now a whole one in 200 of 200 (NTFS; exFAT, FAT32 and
  a share were tried for saving alone). It takes some 3 ms more for a small
  file, as it waits until it's on disk. In place there still: a file with
  hard links, one that OneDrive keeps elsewhere, one another program has
  open without letting it be replaced (it can let it be written), and any
  that fails otherwise, also for want of room, as in place there's the old
  text's. Elsewhere (Linux) it's always in place, as Rust's `fs::copy`
  leaves a file's ACLs. In place, a write that fails puts
  back what the file had, read before: on APFS that can fail too, as even
  writing over a file takes new room there. On Windows a program can lock
  what a file has (`LockFileEx`), though it lets others open it: that
  refuses the write, and often the read, but not emptying the file, so
  `:w` said it failed and left nothing. So there it isn't emptied first,
  but written over and then cut (`write_over`), and a file that can't be
  read, to put it back, isn't written. Tried on full APFS and HFS+
  images, and exFAT for what it keeps. The file of shortcuts exported is
  saved so too.
- **Names Windows reads as another** (names.rs): it takes `nul` for a
  device, `a:b` for a hidden stream of `a`, and drops the dots and spaces at
  a name's end. So `:sav nul` said it saved, and kept nothing, `:sav 12:30`
  made an empty `12`, and a file called `x.` (WSL, Git and zips make them)
  opened the `x` beside it, which `:w` then wrote over. A file is read,
  written and checked by a verbatim path (`\\?\C:\dir\x.`, `names::exact`)
  if one of its path's names can't be a file's (`can_be`), in what does it
  (`stored::open`, `save::write`, `Stamp::of`), so all else has its path as
  it's shown. A save to such a name is refused, as the listing refuses it
  (koil-core's `WindowsName`), unless there's a file called so already
  (`can_save`). The shell takes no verbatim path, so the preview pane's
  picture of `x.` is still `x`'s. And `PathBuf::push` takes `C:a` for a path
  on another drive, and puts it in place of all before it: `names::push`
  doesn't.
- **`:e`** (`edit` in main.qml, vim's `editRequested`): `:e path` opens a
  file, or lists a dir or pattern, from anywhere (the listing, the path
  field, a file, the scratchpad), so a shortcut of `:e ~/src<CR>` is a
  favorite dir that works wherever it's run (a macro of Tab and the path
  went from the path field to the listing). The path is read as the path
  field reads it (quotes, `\`, `~`, patterns), from the open dir
  (`Koil.currentDir`, vim's cwd, also in a file). One that's a file on
  disk opens (`listing::file_at`: as written first, as a dir is, so
  `a[1].txt` isn't a pattern, then as koil-core's `read_location` reads
  it, as a glob, so `main.rs` isn't a regex with `:set regex`); anything
  else goes to `openFolder`, whose error says why it can't be opened.
  Vim then edits the listing, from the path field too, as Enter there
  does. Unsaved changes are asked about first (`askToSave`), as for a
  drop, and `:e!` drops them. A share's URL (`smb://host/share`) is
  reached first (see Shares), so a file on one opens too. `:e` alone
  reads what's shown again: the listing updates (keeping its edits, as
  Koil keeps them as changes, so `:e!` has nothing to drop there), then
  reads the open dir from disk again (`rereadListing`, see Shares), a
  file is read again in place
  (`reloadFile`, `reloading`: `vim.replaceText`, one change `u` takes
  back, with the cursor on its line and column), unless it has unsaved
  changes (E37, which `:e!` drops), and the scratchpad has no file (E32).
- **Files changed on disk** (`checkFile` in main.qml): `Document.watchFile`
  watches the file shown (`filePath`) through its dir, as an app may save
  one by renaming another over it, and `fileChanged` has `fileTimer`
  check it 100 ms later: `Document.fileChange` compares its size and the
  time it was modified with what Koil last read or wrote (`Known`, with
  its `Stamp`), so Koil's own saves aren't changes, until the user is told
  (`changeTold`), so each change is told once. FAT32 and exFAT, which USB
  sticks have, keep the time in steps of 2 s, so what something else wrote
  in the same step, as long as what was there, wasn't seen, and the next
  save wrote over it unasked: with a time of the last few seconds that's a
  whole one, Koil also keeps a hash of what it read or wrote (`Seen`), and
  each check reads the file again. A file
  without unsaved changes is read again as `:e` reads it (`reloadFile`:
  one change `u` takes back, after which it's modified, as its text
  isn't the disk's), and the status line says it changed on disk; with
  unsaved changes, `ConfirmDialog` asks first (Yes reads it, and `u`
  brings them back, as Koil never drops them unasked). A file gone from
  disk is modified (`unedited` null), as its text is nowhere else, and so is
  one that can't be read any more (a dir or a program is in its place). It
  waits while the user is halfway through something (insert or visual
  mode, the command line, a box, a run: `fileTimer` polls), and while
  the command-line window is open (whose text vim would replace), but
  not after
  a shell command (`afterShell`, through `endWait`'s `done`), so a macro
  that ran `!echo hi >> %` goes on with what it wrote, and one `u` takes
  that back; unsaved changes are asked about once it's done.
- **Saving over a change** (`saveText` in main.qml): as that waits while
  the user types, a quick `Esc :w` came first, and wrote over what
  something else had written, without a word. So `Document.saveFile` itself
  refuses a file that changed since ("changed", `Known::save`), whoever
  asks and whether or not the user was told, unless it's forced, and then
  Koil asks, as vim does: Overwrite, Reload (as the question above does,
  `u` bringing the user's back; only for the file shown) or Cancel, which
  leaves both, and the next save asks again (not `checkFile`, as the user
  was told). Keep Mine in the question above is an answer already, so a
  save after it doesn't ask, unless the file changed again; Esc or Cancel
  isn't: the question comes as insert mode ends, so the second Esc of
  those who press it twice closed it unseen, and `:w` then wrote over the
  change. `:w`, Cmd+S,
  `Space Space`, `:wq`, `:x`, `ZZ`, and Save in the question on leaving a
  file (also one kept under the scratchpad) go through it. `:w!`, `:wq!`
  and `:x!` don't ask (vim's `writeRequested`, `force`). In a run (a
  macro, `-c`) it fails instead, which stops the run, as its next keys
  would go on behind the question. `:sav` is refused over any file (E13),
  and `:sav!` and the Save As dialog, which asked, are forced. A file
  that's gone is made again unasked, as there's nothing to lose.
- **Autosave** (`:set autosave`, `as`, which the Autosave setting and
  `:settings autosave` save, off at first; `root.autoSave` follows
  `vim.autoSave`): a file is saved as `:w` saves it (`autoSaveFile`), a
  second after its last edit (`onEdited` restarts `autoSaveTimer`), as
  VS Code's and auto-save.nvim's do, but not while the user types: in
  insert mode, while a macro runs, a box has the keys or Koil waits,
  the timer checks again each second (`autoSaveLater`), so a save comes
  a second or less after Esc, and half a word isn't written (a watcher
  that builds on each save would build it), unless the window is left
  (see below). The command line and visual
  mode don't hold it back: a change made, then `:` typed, is saved while
  the command is typed. It's also saved, unasked, wherever it's left or
  something else reads it, as vim's `autowrite` and `autowriteall` do:
  where `askToSave` would ask (`-`, `:e`, File > Open, a drop, Open in
  Koil), as `_` leaves it for the scratchpad (`showScratch`, so the
  file it keeps there has nothing unsaved, and `:!` from there reads
  it), at `:q`, `:confirm q` and `ZZ` (`quitCommand`, but `:q!` and
  `:qa!`, which drop it), as the window closes otherwise (its close
  button, Cmd+Q: `onClosing`, and `onAboutToQuit` in case Qt quits
  without closing it; `closedByCommand` tells these from a quit command,
  which said what to do), before a shell command runs (`runShell`, also
  a filter), as Space o or Space O gives it to another app, and as
  another app or Koil window takes the keys (`onActiveChanged`:
  switching to a terminal to build), in insert mode too, as VS Code's
  `onWindowChange` does: the user has left it, and what they went to
  may read it. Not for Koil's windows of this one (Settings, the help's
  window, a file dialog): Qt takes a window as active while one it's
  the transient parent of has the keys, and its popups (completion,
  questions) are in it. Not as a quit command closes it either, which
  makes it lose the keys (`closedByCommand`: `:q!` saved so). Turning
  it on saves what's unsaved a second later. A box with the keys holds
  it back everywhere (a question may be about the file, and a `:s`'s
  preview isn't the user's text), and so does a change on disk Koil
  hasn't dealt with (`fileChange`, which it has `fileTimer` ask about;
  and `saveFile` refuses to write over one the user was told of and
  didn't answer, see Saving over a change), and a file gone from disk isn't made again (an app
  may have moved it away), until `:w` (or Save, asked) does: what isn't
  saved is asked about as without the setting. A save that fails says
  why in the status line, as `:w`'s does, and is tried again after the
  next edit. Only files: the listing is saved by applying it, which
  moves and deletes files, so it waits for Space Space as ever, and the
  scratchpad is never saved.
- **Scratchpad** (`openScratch`): `_` in the listing (or the path field)
  or a file shows a text of the user's that's never saved, kept until
  Koil quits (`koil -s` starts in it, text piped in starts it, and `koil
  -p` prints it as Koil quits: see Command line).
  It leaves the listing as a file does (updating it first, `fileSpot`),
  and `_` or `-` there goes back (`leaveFile`) to where the cursor was,
  in the path field if it was there (`scratchFromPath`), which is a
  level, as from a file, so `3-` is `-` twice more from there (`_` takes
  no count). A listing Koil can't read (its errors, or a path in the
  field that can't be opened) doesn't stop `_`, as it does Enter on a
  file, whose line Koil must read to know what it opens: an error (two
  entries with a name) is often why a line is put aside. The listing is
  kept as it is instead (`heldListing`, `listingState`: its text, hidden text, cursor,
  undo history and view), without a word (`takeForScratch`), as a file's
  unsaved changes are: nothing is lost, and what can't be done until the
  errors are fixed says so then. It's shown again as it was
  (`showHeld`), errors and all, with the path field, which nothing
  changes meanwhile. What changed on disk then goes in it
  as in any listing with errors (see Changes on disk). Koil has none of
  its edits, so opening anything over it would lose them: `readFile`,
  `openFolder` and `toListing` go back to it first, and open from there,
  which fails on its errors as it does there (or works, for a folder,
  if only the path was wrong). So does a quit command (`unsaved`,
  `quitApp`), and Save As writes the file but stays in the scratchpad.
  Only the words' file (`:spellwords`) opens over it, as `-` there comes
  back to the scratchpad. If Koil didn't get to read the listing (Esc
  while it waits for a share, or a share that can't be reached), `_`
  still stays in it. From a file, it
  keeps the file as it is (`scratchFromFile`: its text, unsaved changes
  and all, but what autosave saves first, cursor, undo history, view and
  `openedFrom`), and `_` or `-` gives it back (`backToFile`), then reads
  what changed on disk meanwhile (`checkFile`), as it wasn't watched: so
  the scratchpad's own file (see Shell commands) has a `Known` of its own
  in Document (`scratch_known`), as writing it made `fileChange` forget
  the file's.
  Anything else shown from the scratchpad asks about the file's unsaved
  changes first (`askToSave`, which saves the kept text), as from the
  file, and leaves it (`keepScratch`); a quit command goes back to the
  file first (`quitCommand`), so `:q` fails there on them (E37), and
  `ZZ` asks. In a shell
  command there, `%` is a file of its text, which goes back in it after,
  and `<cfile>` the path under the cursor (see Shell commands), and `:_!`
  puts a command's output in it. `:_` (Koil's, vim's `scratchRequested`)
  shows it, or stays in it, where `_` would leave it, so a shortcut can
  end up there wherever it's run. `:_put` (`:_pu`, `:_pu a`; vim's
  `scratchPutRequested`, `putInScratch` in main.qml) puts a register
  after its last line (in place of an empty text), as lines whatever it
  holds, as vim's `:put`, with its hidden text, and always says how many
  lines went ("3 lines put in the scratchpad"), as it isn't shown for
  it: going there and back (`_Gp_`) would update the listing first,
  start its undo history over, and clear the message. Shown, it's
  `Vim.putAtEnd`; else `Vim.putInState` makes the kept text and state (`scratchState`) what that would have, with an
  undo step of its own, so `u` there takes it back. It's the
  listing's editor, so whatever shows something else in it saves the
  scratchpad's text, cursor, undo history and view first (`keepScratch`,
  from `showListing` and `load`, as anything shown goes through those),
  and `openScratch` gives them back (`vim.enterBuffer`). Its hidden text
  comes back too, on purpose: entries pasted there keep their IDs, as in
  a register, so they can be put aside and pasted back into a listing,
  and meanwhile work as in the listing, by the ID of the icon their
  line starts with (`listing::pasted_entry`), wherever the cursor is on
  it: `gh` shows its path, `K`, `g-`, `Space r`, `Space o` and `Space O` take it
  (`entryOnDisk`, and K's box follows the cursor's column too,
  `infoSpot`, as a path written is the one under it), gf opens it, and
  `!` with a count, in visual mode or on marked lines types a `<cfile>`
  for a command on them (`Vim.bangEntries`, a `%` in the listing), where
  `g!` is the filter, as in the listing; `!` alone types `:! <cfile>` on
  such a line (`pastedEntryAt`), and else `:! %`, the scratchpad's file.
  Enter opens it as gf does (`openPasted`; vim's Enter on a line without
  one). Its icon and the blanks after it are indentation
  (`Vim.firstNonBlank`, outside the listing, for an icon that hides
  text, `pastIndent`, which `:_put` puts the cursor after too): `^`,
  `I`, `gg`, `NG`, `+`, `-`, `yss` and where `p` and the commands on
  lines leave the cursor go to the name, and the word motions (`w`, `b`,
  `e`, `ge`, and `cw` on it) take the icon as a blank (`iconBlanks`,
  `Txt.classAt`, as `wordStep` does a prefix), so the cursor is
  seldom on the icon, though `0`, `h` and a click still put it there
  (it's no prefix: see Prefixes, which also keep new lines and searches
  out of one). What goes at a line's blanks (`indentEnd`: surround's
  new lines) doesn't take the icon. Their lines look as the listing's (`setTextColors`'
  `iconColors`, which Editor.qml gives only with no `filePath`: the
  lines of `setTextEntryLines`, those whose icon is indentation, by
  `Vim.indentIcons`, get the listing's colors in place of a file's,
  also with `:set nosyntax`: its icon, its dirs, and the names of those
  of files that can be run green). A line that only starts with a
  listing's icon (`eza --icons` written there, or lines from another
  Koil, whose IDs a paste drops) is a file's, as it's no entry. After each
  line, as the listing's notes (`Editor.infos` and `links`, by ID), is
  where a symlink points, and for an entry that isn't in the open dir,
  the dir it's in, as gh shows a path (`listing::pasted_looks`,
  `scratchLooks`, `updateScratchLooks` in main.qml): two `main.rs` put
  aside from two dirs read the same otherwise, and the line's text
  can't say, as it's the name the entry gets where it's pasted (a path
  written there would move it to that path). They're read from disk as
  the scratchpad is shown, after a shell command, and after an edit
  that brings other IDs (a paste), not watched; from a share, on a thread
  (see Waiting). An ID means the same path all session, so
  one pasted back after its file is gone is an error (`NotOnDisk` in
  koil-core), not another file. Edits don't make it modified, `:w`,
  `Space Space` and Cmd+S only say it isn't saved, `:wq` and `ZZ` quit as
  `:q` and `:confirm q` do (`quitApp`: back to the listing while it has
  changes). Save As
  (`saveScratch`) writes its text to a file, as UTF-8
  (`Document.saveNewFile`: `saveFile` would store it as the file opened
  last was), and opens that in its place as File > Open does (asking
  about the unsaved changes of a file it's over first), with the
  cursor and the view where they were; the scratchpad keeps its text, as
  it does when anything else is shown.
- **Syntax** (syntax.rs, `setTextColors` in native.cpp): a file (and the
  scratchpad) is colored by what most files share, not by its language
  (unless `:set nosyntax`, a vim setting, `vim.syntax`, which `:syntax
  off` and `on` set too; the Settings window saves it; off, `applyColors`
  gives no colors, which takes the highlighter away):
  strings (`"`, `` ` ``, and `'` only where no word goes on from its end,
  so neither `it's` nor Rust's `&'a` starts one; Python's `f'…'` does),
  with their escapes; numbers (not a unit after them, `10px`, nor a hash,
  `3f2a`); comments (`//`, `/* */`, `<!-- -->`, and `#` before a blank,
  more `#`s, a line of `-`s or a shebang, but not `#include`, `#[derive]`,
  `#fff` or `#123`); and over those, URLs (underlined) and paths (in
  `theme.directory`, as in the listing): `/abs`, `~/`, `./`, `C:\`, or a
  relative one that looks like one (`src/main.rs`, `a/b/c`, `docs/`, but
  not `and/or`, `km/h`, `1/2`). Strings and comments are found as their
  starts come, left to right, so a `#` in a string isn't a comment. A `/*
  */` or `<!-- -->` goes on to the next line as the block's state. But a
  glob's isn't one (`/*.lib`, a regex's `[/*]`, with no `*/` on the line),
  and the kinds of files that have no such comments start none
  (`State::first`, by the name: a `.gitignore`, a shell script, Python,
  YAML…; their first line starts in `NoBlocks`, which goes on from line to
  line as a comment does), as a `/*` there is a glob that nothing closes,
  and all the rest of the file was a comment. Else every
  file has every comment, whatever its name, as it knows no language: a
  Markdown heading (`# Title`) is colored as one, and so is what follows
  a Python division (`a // b`), but for one whose line goes on to close a
  bracket opened before it (`range(n // 2)`, `closes_before`). Only a
  line's first `MAX_LENGTH` (3000) characters are colored, as with vim's
  `synmaxcol`. native.cpp's
  `TextColors` asks Rust for each line's spans (`syntaxSpans`, in UTF-16,
  as Qt has it, of the line's first `coloredLength` characters) and gives
  them to the line's layout, apart (`syntax::apart`: Qt Quick drops the
  end of a format that starts in another, so a path in a string lost its
  last character and the string's closing quote), as a
  `QSyntaxHighlighter` would, but without
  its format for each character of the line (5 ms for a line of a
  megabyte), and not again when only the text's format changed
  (`FormatOnly`: the colors, or a new layout, see Text layout), which
  had it color every line again; in the scratchpad a line of an entry
  pasted with its ID is colored as the listing's highlighter colors it
  instead (`entryColors`, see Scratchpad), and with no syntax colors,
  only those are colored; a line's state (in a `/* */`) is its
  block's user state, as a highlighter's. Only one highlighter may color a
  document (each would take the other's colors away), so Editor.qml takes
  the listing's
  away before giving a file's, and the file's before the listing's. Which
  it gives follows `listing` only as the text is replaced
  (`listingColors`, set in `setText` with no text in, as the line format
  is): `listing` comes before the text, and the listing's highlighter
  went through every character of a gigabyte's file (QSyntaxHighlighter
  makes a format for each) before the listing replaced it, 4 s of `-`. A new
  one colors at once (else Qt colors it all again once the event loop
  runs, without `recolor`'s batching, and colors no edit until then); new
  colors or comments color again a moment later (`stale`), which `setText`
  drops, as the text it puts in is colored as it goes in: so main.qml's
  `load` sets `filePath` before the text, and a `.md` opened after a `.rs`
  isn't colored as the old text first. What colors cost is Qt's layout,
  which splits lines where the colors change: a 105,000-line file opened
  in 4.4 s rather than 3.5 (the Rust took 60 ms of that).
- **Spelling** (spell.rs, `misspelled` in Editor.qml, `spell` in main.qml;
  `:h spelling`): `:set spell` (off by default, as a file full of names
  Koil doesn't know yet is all waves) underlines the misspelled words of
  the lines in view, which takes no edit nor layout: they're a `Layer`
  over the text (see Overlays), not formats, which split a line where they
  change (see Syntax).
  - What's checked is `Editor.spelling`, a `spell::Text` by the text's name
    (`Txt.isProse`): all of prose; of code its names, strings and comments,
    or with `nospellcode` only its comments; and with `spellnames` the
    listing's names (and those of the entries pasted in the scratchpad),
    which aren't by default: most aren't the user's, nor words, the
    listing's own waves are for problems, and a fix there is a rename. In
    Markdown, blocks between lines of ``` or ~~~ are code, by CommonMark's
    rules, from the text's start (`Fence`): with any such line opening or
    closing one, a line that starts with ```` ```code``` ```` had prose
    checked as code from there on, and code as prose. Never the path field, the command-line window, nor a
    folder in a zip, whose names can't be fixed.
  - A token (letters, digits, `_`, an apostrophe between letters) is
    checked whole if it's a word, else split into a name's parts
    (`Line::split`): at `_`, digits and capitals (`HTTPServer` is `HTTP`
    and `Server`). Most of code's false alarms are what's cut short, so a
    name's parts and code's words need 4 letters (`SHORTEST_IN_CODE`), and
    only words alone in prose and comments 3, so `teh` is found. Left out
    too: what's all in capitals, links and paths (syntax.rs's spans), what
    has a dot in it in prose (`main.rs`, `e.g.`), code between backquotes
    in prose and comments, what's after a `\` or an `@`, hashes, colors,
    base64 (`is_data`), and any word with a letter that isn't Latin, which
    an English dictionary can't tell. Of a line, only what's colored (its
    first 3000 characters, but not the word they end in), and with `nosyntax` a line in the middle of a
    `/* */` isn't known for a comment (`lineState`, the block's state).
  - The dictionary is Hunspell's `en_US`, whose words have no accents, so one
    is right too if it is without its own (`without_accents`: `café`), read by the crate `spellbook`
    (Rust alone, so it's the same on every system and the web, which the
    systems' own checkers aren't), with `programming.dic` added: what
    programs are full of, in the same format. Its words come from sweeping
    the code of crates, Python's library, npm's packages and Qt's QML with
    spell.rs for what was flagged in the most of them, less what could be
    a typo of a common word. With it and the rules above, Rust's crates
    went from 360,000 waves to 75,000 in 1.25 million lines, and Koil's
    own code has few but "koil". It's read as it's first asked for (20
    ms), and a view takes far less than a millisecond; a word's
    suggestions take 10 to 30, so only `z=` asks for them.
  - The user's words are `words.txt` where Koil keeps its data
    (`data_dir`), a word or a `/regex/` a line, made to be edited by hand
    (`:spellwords`), so `zg` and `zug` change only their own lines. Every
    ask looks whether the file changed (`Words::read`), so another Koil's
    words, or an editor's, count at once; a window looks again as it's
    given the keys, and all of them after `zg` (`takeWords`). A word is
    right in any capitals, with or without an `'s`: saved once, it's done.
    `zg` saves only the part underlined (`koil` of `koil_thing`), but a
    name written whole in the file isn't split (`Line::is_whole`). One
    that's right without it isn't saved (`is_known`: in the dictionary as
    it's written, so `english` is), which the status line says, rather
    than marked in the file: a wave there would read as a misspelling, and
    a line too many does no harm. Until there's a file, the words are
    `DEFAULT`, what it starts with: how it's written, and `koil`, for an
    example that counts, as Koil's name isn't in the dictionary.
  - `:spellwords` opens that file over what's shown (`openWords`), and `-`,
    `[` and quitting go back to it as it was (`under`, `backUnder`): the
    listing (or the path field), a file with its unsaved changes, cursor
    and undo history (`fileState`, as the scratchpad keeps one), or the
    scratchpad, with the file under that. It's a command's file, not one
    gone to, so its dir (Koil's data) is seldom what `-` is for; Space r
    shows it. Document keeps what it knows of the file under it apart
    (`keep_file`: how it's stored, and how it was on disk, `Kept`), or a
    save would write a UTF-16 file as UTF-8, or over what something else
    wrote meanwhile. What shows something else from there asks about the
    words' changes, then the kept file's (`askToSave`, `keptFiles`).
  - `zw` saves one as always wrong, `word/!` as in vim's spellfile, in
    place of its other line (`Entry`). It goes before all that would leave
    the word out (`Line::split`: the dictionary, how short it is, capitals,
    a dot beside it, another script), but for where nothing's checked
    (links, code in prose, data) and the user's regexes. Only that word,
    not `forms` for `form`, and `z=` doesn't offer it. `zug` and `zuw` both
    take back whichever was saved, as vim's do; those and `zw` are on the
    word under the cursor (`word_at`), which needn't be underlined.
  - A regex is PCRE2's, as the user's others, so spell.rs, which has no Qt,
    is given what finds its matches (`Matches`). It's matched against each
    line with a word that's wrong, and a word any match touches isn't. One
    that isn't valid is left out and said why (`wordsError`), and so is one
    that matches every word of a plain sentence (`/.*/`), which would turn
    all of it off without a sign (`why_no_pattern`).
  - `z=` is a list to pick one from (`single`, see Questions), with Replace
    All where the text has the word, or the name it's in, more than once
    (`Txt.sameWords`): a name changed in one place breaks the code. It
    isn't a rename: another scope's or file's name is the user's to see.
    Vim's `]s` and `[s` are `zj` and `zk` (its folds', which Koil hasn't),
    as `[` leaves a file. The word being typed isn't underlined until the
    cursor leaves it.
  - The waves are one `Shape`'s path: with one each, as the warnings have,
    150 took 6 ms a change rather than 4, and they're made again at each
    scroll. It starts at the view's top, as a path's numbers are floats,
    too coarse for a 3-pixel wave a million pixels down.
- **Zips** (archive.rs, `showZip` in main.qml; `:h zips`): opening a zip
  (Enter, `:e`, File > Open, a drop, the command line: `readFile` and
  `openFileOrZip`), which was an error, as it isn't text, shows what it
  has as a folder that can't be changed, without unpacking it. Which is
  one is told by how it starts, not its name (`is_zip`), so a `.jar` or a
  `.mcpack` is, but not documents and drawings that are zips inside
  (`DOCUMENTS`: a `.docx`), which nobody opens as one, as in the preview
  pane, which reads them with the same code (see Preview).
  - It's a file to the rest of Koil: `filePath` is the zip's, so `Space
    r`, `Space o` and `K` are about the zip, its changes on
    disk are watched (`checkFile`, which shows it again, where it was if
    that's still there, else its top), and from its top `-` goes back to
    the listing, as `[` does from anywhere in it. `zip` (main.qml) says
    what's shown of it: `at`, a folder's path in it (with a `/` after it)
    or a file's. Not koil-core's: its listing is of dirs on disk, whose
    entries have IDs and are changed, and here neither is so.
  - A `%` in `:!` (and `!`, which types it) isn't the zip, but the entry on
    the line, as in the listing (or those on a range's lines, or the file
    shown): `!rm` on a file in it would have deleted all of it. They
    aren't on disk, so it's copies of them (`zipPaths`,
    `Koil.unpackZip`, `archive::unpack`), a folder with all it has, up
    to 100 MB together, in a dir of its own for each command (an app one
    opened may still have the last one's) in Koil's temp dir, where what's
    pasted is, taken away as the window closes. What can't be then (Windows
    deletes no file a program still has open), and what a Koil that was
    killed left, the next Koil takes away as it starts
    (`temp::take_leftovers`), once it's an hour old and no Koil with its pid
    runs. It's on the work's thread
    ("Unpacking… (Esc to stop)", see Waiting); stopped, or failing, it
    leaves nothing, and the command doesn't run. What a command
    does to them stays there. A name that goes out of that dir (`../a`,
    `C:a`), or that no file here can have (`names::can_be`), also as it's
    too long, is an error (`path_of`).
  - A folder in it looks like the listing (Editor's `listing`,
    `linePrefixes`), by the listing's order of names, dirs first as `:set
    dirsfirst` says, but always all of it, also hidden entries, as `g.`
    isn't a key here. Over it, where the path field is, `zipBar` has where
    it is (`~/a.zip/src/`); not a field, as koil opens no
    path in a zip. Each folder keeps where its cursor was (`zip.spots`),
    and `-` goes to the one it came from (`leaveInZip`), or back to the
    listing, if the zip is gone or broken since.
  - The zip is read again for each, from its index, so nothing is kept
    that could be stale; one file is unpacked into memory to be shown, up
    to 100 MB (`BIGGEST`), as a small zip can have one of any size. A zip
    in it is a folder too (a `.mcaddon` has `.mcpack`s), read from memory,
    up to 8 deep. What isn't text can't be shown, as outside a zip; one
    with a password, or packed in a way the `zip` crate's features here
    don't have (only deflate), says so. Reading is on the GUI thread, as a
    file's is.
  - `vim.locked` ("it's in a zip") keeps the text as it is: what would
    change it is E21 before it does anything (`refusesChange`, in
    `execute`, `startInsert`, `externalEdit`, `:s`, `:d`, a filter before
    its command runs), and `replaceRange`, which every edit goes through,
    refuses too. Moving, searching, marking, yanking and visual mode work.
    Not while vim edits the command-line window over it. The status line
    says `READ-ONLY`, as in a file the user has so (see Read-only).
  - A line yanked there and pasted in a listing is copied out of the zip
    (pasted.rs), as a line from another dir is copied. Its icon hides where
    it is (`listing::IN_ZIP`, `zip:`, and its path, like
    `~/a.zip/src/main.rs`: the zip is the first file on that way,
    `archive::place_of`), not an ID, so to koil it's a new entry
    (`Parsed::zipped`) until the next update. That one (`Koil.update`)
    unpacks it into a dir of its own in Koil's temp dir (temp.rs), has
    koil-core give it an ID there (`Koil::ids_for`), and gives koil the
    listing with that ID, so it's a copy like any other from then on: it
    can be renamed, applied in part, undone, and Enter makes it first.
    Unpacked then rather than when it's applied, as everything that asks
    about an entry (its size, whether it can be run, a copy's question)
    finds it on disk, and the zip can be changed or deleted meanwhile, also
    by the same apply; and not when it's yanked or pasted, which would
    unpack what's never used.
    - It's on the work's thread ("Unpacking… (Esc to stop)", see Waiting)
      and written as it's read, so it can be of any size, unlike what's
      shown or given to a command; but a zip in the zip it's in is still
      read into memory. Esc stops the unpacking too (`stop`), not only the
      wait, as it would go on filling the disk.
    - If one can't be unpacked (its zip is gone, a file in a folder has a
      name that goes out of it), it's an error on its line, and the update
      changes nothing. A single entry's own name is never why, as the line
      can give it another.
    - A zip is opened once for all that's pasted of it, or given to a
      command, and so is a zip in it (`archive::Zips`, which keeps the last
      one open, as they come in order), until it changes: each entry opened
      it again, and read its whole index (1.4 ms with 10,000 entries, so
      14 s for all of them), or unpacked the zip in it again. So an
      `Archive` has its entries by name, and finds one without going
      through them all.
    - A file is modified when its zip says it was (`modified`: in
      seconds, or else in the local time), as `unzip` and Finder leave it,
      which the copy koil makes of it keeps as any copy does.
    - Each is unpacked once (`Pasted::known`, by its hidden text), also
      pasted twice or read again after `u`, unless the zip changed since
      (its `Stamp`); one whose zip is gone is as it was. They stay until
      the window closes, as `u` in the apply's question can have the copy
      pending again.
    - Everything Koil shows of it says where it was in the zip, not where
      it is in the temp dir (`archive::came_from`, which `shown_in` asks):
      `COPY   ~/a.zip/src/main.rs -> main.rs`, the hover, an error. It's
      in a `static`, as the functions that show paths have only koil's.
    - `listing::sync` doesn't give koil the ones not unpacked yet: a file
      that appeared with the name of one would have been taken for it
      (a new entry that's on disk now), and the paste lost without a word.
      The two lines of one name are an error instead.
    - It works between windows (and Koils) too, through `"+`: a hidden text
      with `zip:` means the same in each, where an ID doesn't (see
      Clipboard).
    - `:sav` in a file in a zip saves it elsewhere, and shows that one.
- **Links** (link.rs, `openLink` in main.qml): in a file or the
  scratchpad, gf (vim's `linkRequested`) opens the link under the cursor
  in Koil, as a drop does (`openFileOrDir`: a dir is listed, a file opened,
  unsaved changes asked about first; but one that can't be opened leaves
  what's shown, as a drop doesn't), gx in its default app
  (`System.openInApp`), and either a URL in the browser
  (`Qt.openUrlExternally`; `www.` gets `https://`). The link is a URL or a
  path as syntax.rs colors them (`syntax::link_at`), or else the file name
  there or the first one after it on the line, as vim's `<cfile>` (its
  default `isfname`, `\ ` going on, a sentence's `.` or `,` off its end:
  `Cargo.toml` works, which isn't colored as a path). In visual mode it's
  what's selected. `link::target` reads its text: a `file://` URL is its
  file (on Windows, with a share's server as its host, as in
  `file://server/share/a`, the share's), `~` the home dir, `\ ` a space (not on Windows), and a relative
  path is looked for in the file's dir, then in Koil's (`currentDir`), as
  vim's `path` (`.,,`), and must be on disk (vim's E447 otherwise); its
  `..`s are taken away as written (`normalized`), so the title shows
  `README.md`, not `src/../README.md`. On a line with an entry pasted with
  its ID (see Scratchpad), wherever the cursor is, it's that entry, where
  its ID is on disk, as `<cfile>` takes it (`linkTargetAt`,
  `listing::pasted_entry`), not its name read from the open dir, as in the
  listing. In the listing, gf opens the entry
  on the cursor's line as Enter does (`openEntry`, but with no vim's Enter
  on a line without one), gx as Space o, and from the path field gf opens
  the path and gx the open dir. Cmd (Ctrl elsewhere) held with the pointer
  on a link (Editor's `link`: in the listing, and on a line with a pasted
  entry, the name on the line; not the path field) underlines it in `theme.directory` and makes the pointer
  a hand; a press there and a release on the same link moves the cursor
  to the character clicked (`vim.jumpTo`) and opens it as gf does
  (`linkClicked`, `clickLink`; not while `boxOpen`). Whether Cmd is held
  comes from the `HoverHandler`'s `point.modifiers` as the pointer moves,
  and from Cmd's own key events (`Qt.Key_Control`, which is Cmd on macOS)
  for one pressed while the pointer rests; the editor losing the keys
  takes it as let go, as one let go after Cmd+Tab never comes. A scroll
  drops the link until the pointer moves, as its place in the editor
  changed.
- **Matching brackets** (`brackets` in Editor.qml, `Txt.bracketPair`): as
  vim's matchparen does, the bracket at the cursor (or before it, in
  insert mode) and the one it matches are boxed, in every buffer, but
  only when both are in view, which is as far as it looks (vim's `%`,
  `matchPair`, goes through all the text). Brackets in strings and
  comments count.
- **Web files** (web.rs, web.cpp, `web/pre.js`): the web version's home
  dir (where Koil starts, `run` making it the current dir, as
  Emscripten's is `/`, which the welcome file's open dir was, so `:e
  name` and `:sav name` went outside it) is kept in the browser's
  storage: Emscripten's IndexedDB file
  system (IDBFS), which `pre.js` mounts at the home dir before Koil
  starts, and reads in first (a run dependency holds back `main` until
  it's read). It's saved to IndexedDB a moment (300 ms) after Koil writes
  it (`web::disk_changed`, after an apply, undo or create, `Koil.history`'s
  merge, a file saved, a word learned, a folder visited and an import),
  one save at a time, and as the page is hidden or closed. What's outside
  the home dir is in memory alone:
  `/tmp` (the scratchpad's file, which desktop never keeps either, what an
  import picked before it's in place, a folder's `.zip` before it
  downloads) and Qt's caches (`XDG_CACHE_HOME` is `/tmp/cache`, set in
  lib.rs, as QML's compiled code went in `~/.cache` and would have been
  saved). The undo history, the trash (`~/.local/share/Trash`, a
  freedesktop trash, which koil-core keeps itself there, see
  docs/platform.md, Web) and `visited` are in the home dir, so they're
  kept. The first visit (no `~/.local/share/koil/visited`) writes
  `~/welcome.txt`, unless there's one, and opens it, as if it were on the
  command line (`web::first_visit`, in `run`). It says it's a demo, with
  a link to the full app's latest release (as About does). `Space i` and `Space I`
  (`:import`, `:import!`, File > Import File… and Import Folder…, in the
  listing) open the browser's list of files to pick (an `<input
  type="file">`, `webkitdirectory` for a folder, which every browser has
  as a one-time copy): `Document.importFiles` remembers the open dir, and
  web.cpp's `pickWebFiles` writes what's picked into `/tmp/koil-import`
  (each file, or the folder with its files, by their
  `webkitRelativePath`, without parts that could climb out), then calls
  back `web_files_picked`, where `web::import` copies each into the dir
  (`/tmp` is another file system, which `rename` can't move from), a name
  that's taken getting ` (2)` (` (3)`…) before its extension, as browsers
  name downloads: an import never replaces anything. A browser gives a
  folder's files alone, so its empty dirs don't come. Then `imported`
  shows them in the listing, keeping its edits (`syncListing`, as a change
  on disk does), opens a file alone and lists a folder alone. A browser
  opens its list only right after a key or click, which these are. A name
  over 255 bytes (macOS and Windows count characters, and a Japanese one
  has 3 bytes) is cut to that before it's written (`koilShortNames` in
  `pre.js`): Emscripten cuts it as it's read, so it could be neither copied
  nor deleted, and failed every import after it too. `Space
  e` (`:export`, `:export path`, File > Export…) downloads the entry on
  the line (the file, in one) or a path from the open dir: a file as it
  is, a dir as a `.zip` that `web::zip_dir` makes in `/tmp` (deflated by
  `zip` with flate2's miniz_oxide, Rust alone, which builds for the web),
  named as the dir (`home.zip`, and a `home` folder in it, for the home
  dir, which is `web_user`), with what's hidden in it but Koil's own (its
  undo history and the trash, in `~/.local/share`), each entry with the
  time it was modified (zip's are local times; without one it's 1980);
  links are followed to files and left out to dirs, and one that can't be
  read fails it, by its name. web.cpp's
  `downloadWebFile` hands it to the browser as a `Blob` and an `<a
  download>`, deleting the `.zip`; of no known kind (`octet-stream`), or
  Chrome names a `Makefile` `Makefile.txt`. On desktop the keys and
  commands do nothing (they aren't Koil's keys there), and the menu items
  are hidden.
  Files and folders dropped on the page are imported into the open dir,
  as `Space i` does (`webDropped`, then `imported`): browsers give Qt no
  paths of them, so web.cpp's `watchWebDrops` (`Document.watchWebDrops`,
  at startup) takes the drag first (capturing on the window, which Qt
  then never sees; one of anything but files still goes to Qt), writes
  each into `/tmp/koil-drop` (`web::DROPPED`; a folder with what's in it,
  its empty folders too, through `webkitGetAsEntry`), and emits
  `filesDropped`; `Document.importDropped` brings it in, or
  `forgetDropped` drops it while a dialog is open (as the DropArea is
  off then). Meanwhile `webDragChanged` has the DropArea's highlight show
  "Import into ~/dir" (`webDragging`): a drag is taken to have left once
  `dragover` stops coming (a browser sends one every few hundred ms at
  most), or the pointer leaves the window. `:emptytrash` (File > Empty
  Trash…, `emptyTrash`, vim's `emptyTrashRequested`) deletes what's in the
  trash for good, once a question says how many items and how much space
  (`Document.trashContents`, `web::trash_contents`; `web::empty_trash`
  removes `~/.local/share/Trash`): nothing else on the web can, as a
  delete there trashes it again; undoing what put it there then says
  it's no longer in the trash. On desktop it says the system empties its
  trash. Koil runs in one tab at a time, and keeps its files only as it
  can (see docs/platform.md, Web).
