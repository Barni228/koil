# Layout

- `src/lib.rs`: the crate's modules, and `run`, the startup: reads the
  command line (cli.rs), creates the app, installs the "Settings…"
  translator, the Nerd Font and the window icon, sets the Windows style,
  gives the engine the preview pane's thumbnails, loads `qml/main.qml`, and
  closes QuickLook's window as Koil quits (Windows). Koil is a library so the web build (`web/`) can
  link it as a static one (see Web).
- `src/main.rs`: the desktop app, which calls `koil::run`.
- `src/args.rs`: the command line's options, with clap's builder and
  `arg!` (`Args`, `command`, `parse`), without Qt or anything else of
  Koil's, as the `koil` command compiles it too (see Command line).
- `src/cli.rs`: what Koil does with the command line: the scratchpad's
  text from stdin (`read_stdin`), `-p`'s output (`print_scratchpad`),
  and `ARGS`, which `Document` gives QML as a `Start`, what a window
  shows (see Command line). Its tests are `parse`'s too.
- `src/instance.rs`: one Koil at a time: handing the command line's
  `Start` to the Koil running, or one started apart, on a local socket
  (`hand_over`, `name`), and the lock that says which Koil listens
  (`Place`; see Running Koil). Its tests use a socket pair and a temp dir.
- `src/bin/koil-cli.rs`: the `koil` command on Windows, a console program
  that runs Koil's and waits for it, with args.rs and Rust's std alone,
  not Koil's library, which brings Qt (see The koil command). Its test
  finds Koil's program in a temp dir.
- `src/bin/koil-shortcut.rs`: on Windows, the program that waits for the
  shortcut that opens in Koil what's selected in Explorer, and finds what
  is (see Explorer's shortcut), with hotkey.rs, not Koil's library. Its
  tests run it, and one, ignored, opens Explorer.
- `src/hotkey.rs`: that shortcut's keys (`Hotkey`), and how the program is
  found and ended (`running`), which both it and Koil compile.
- `src/explorer.rs`: how the Settings window turns it on and off, and
  changes it: the program, and the registry's value that starts it. Its
  tests use a registry key of their own.
- `src/install.rs`: the `koil` command on macOS, which the Settings window
  installs and removes (see The koil command). Its tests use a temp dir.
- `src/listing.rs`: the listing as text, without Qt: `render`, `parse`
  (and `read`, through koil-core's `read_shown`), `check` (its problems,
  and how many changes are pending), `update` (read
  it into koil, then navigate), a path as QML takes it (`unicode`), the confirmations'
  lines (`actions`, `history`), the path field's regex parts
  (`path_syntax`), what Tab completes in it (`complete`), the file `:e`
  opens (`file_at`), what Enter opens (`target_on_line`), where `-` and
  `g-` go (`up`, `folder_on_line`), which lines are
  copies (`copies`, read into a copy of the Koil: `with_listing`) and the
  copies of a file to make before it changes (`copies_of`), what's shown after
  each line when sorted by size, items or a date (`notes`), and whatever it's
  sorted by, a link's target and the files that can be run (`looks`), what changed on
  disk as edits to the text and questions (`sync`, `resolve`, `merge`),
  what the scratchpad shows of the entries pasted in it (`pasted_looks`),
  the lines files copied in another app paste as (`copy_lines`), and those
  that move what they're of (`moving_lines`),
  and the entries a shell command runs on (`paths_on_lines`, or from the
  path field `paths_in_field`), or what `<cfile>` stands for on a file's
  lines (`links_on_lines`). Its tests (`src/listing/tests.rs`) use a temp
  dir. `src/listing/steps.rs`: vim's undo steps of it, as `sync`, or
  `changed_since`, finds what changed on disk (`follow`, see Edits from
  outside).
- `src/history.rs`: `History`, the undo history kept in a file across
  sessions (see Undo history), and where Koil keeps its data
  (`data_dir`). Its tests (`src/history/tests.rs`) use a temp dir.
- `src/saved_settings.rs`: a test alone, that the settings main.qml saves
  are those of their format's sample (see Format samples).
- `src/qml_words.rs`: a test alone, that no name in the QML is a word
  Windows' Qt takes for a keyword (see QML's JavaScript in CLAUDE.md).
- `src/recent.rs`: `Recent`, the recent folders kept in a file across
  sessions, how they rank (`visit`, `score`, `ranked`) and which `:z`
  goes to (`matches`, `listed`; see Recent folders). Its tests
  (`src/recent/tests.rs`) take lists and use a temp dir.
- `src/info.rs`: what `K` shows of an entry (`read`, then `Entry::show`
  with a dir's size as `Sizes` knows it then; see Info). Its tests
  (`src/info/tests.rs`) use a temp dir.
- `src/shell.rs`: shell commands (see Shell commands): the shell's kind
  (`Kind`), `%` in a command (`expand`), running one (`start`, then
  `Started::finish` on a thread) and stopping it (`Running::stop`), the
  environment it runs in (`environment`) and on Windows the console's
  code page (`in_utf8_console`), its output as shown, as it
  comes (`Screen`, `as_shown`, and `Live`, which tells what's new of it
  while it runs), with the colors its escapes set (`Style`, `Span`) and
  the cursor's moves, the terminal it writes to (`open_terminal`), and
  the shells installed (`shells`). Its
  tests (`src/shell/tests.rs`) run sh on Unix (and each shell there is,
  for names that are hard to quote), and cmd.exe and PowerShell on
  Windows. `src/shell/names.ps1` runs a PowerShell command that has names
  with brackets, and Windows only are `src/shell/drive.rs`, the drive
  letter of a dir that commands can't run in (`Drive`), and
  `src/shell/job.rs`, what stops all a command started (`Job`).
- `src/sizes.rs`: `Sizes`, which counts the sizes of dirs on its own
  threads and keeps them (see Kept sizes). Its tests
  (`src/sizes/tests.rs`) use a temp dir.
- `src/index.rs`: `Indexes`, the walk of the dir words are found in, made
  on a thread of its own once words are about to be typed (`prepare`), and
  kept, which finding them as they're typed waits for (`get`; see
  Finding). Its tests (`src/index/tests.rs`) use a temp dir.
- `src/skips.rs`: `skips`, the names that finding could leave out, with
  how much is in their folders, which the Settings window and `:skips` list
  (see Skipping in Finding). Its tests (`src/skips/tests.rs`) are of `suggest`,
  which takes the dirs as koil-core gives them, and one of a temp dir.
- `src/cloud.rs`: what iCloud, Google Drive or OneDrive keeps online
  only, which reading would download: telling it (`not_downloaded`), and
  having a thread never do it (`never_download`; see Preview), or not
  while it reads something (`without_download`, for `K`; see Info).
- `src/remote.rs`: folders on another computer (see Shares): whether a
  path is on one (`is_network`), and which (`share_of`), a share written as a URL and where it's
  mounted, mounting it (`share_path`), and watching a share's dirs on
  macOS (`DirWatch`, kqueue). Its tests (`src/remote/tests.rs`) take
  URLs and use a temp dir, and `KOIL_TEST_SHARE`, if set.
- `src/watch.rs`: on Windows, what watches the disk for changes in place of
  `notify` (see Changes on disk): `DirWatch`, which opens no dir that others
  may want to rename.
- `src/work.rs`: what may take long, on a thread of its own while the
  window draws (`run`, see Waiting), with what Esc does to it (`OnEsc`,
  see Stopping an apply), and what nobody waits for, of which
  only the newest matters (`Newest`: the previews, what's asked of the
  disk as the user types, and the listing's syncs).
- `src/allocated.rs`: on Windows, the space the files in a dir take on
  disk (`allocated_in`), as the dir has it (see Dir sizes).
- `src/archive.rs`: what a zip has, from its index (`Archive`), and what
  Koil shows at a place in it (`view`, see Zips), for `Document`'s
  `openZip` and the preview pane; and unpacking what's in it, for a
  command (`unpack`) or a copy (`unpack_entry`), from zips opened once
  for all of it (`Zips`). Its tests
  (`src/archive/tests.rs`) make zips in a temp dir.
- `src/pasted.rs`: entries yanked in a zip and pasted in a listing,
  unpacked and given IDs before `Koil.update` reads them (see Zips), and
  the dir what a command gets of a zip goes in (`for_command`). And the
  paths of files copied in Finder or Explorer as koil has them
  (`as_on_disk`, see Pasted files), and whether an apply moved them all
  (`all_moved`, see Moved files).
- `src/stored.rs`: how a file's text is stored, its encoding and line
  ends (`Stored`, `decode`, `encode`), and what stands in the editor for
  the characters Qt's text can't have (`HELD`; see Line ends). Its tests
  are in `src/stored/tests.rs`.
- `src/save.rs`: writing a file so that a save that fails leaves it as it
  was (`write`, see Saving). Its tests (`src/save/tests.rs`) use a temp
  dir.
- `src/names.rs`: names Windows can't have or reads as another, and the
  path that reaches a file called so (`can_be`, `exact`, `can_save`; see
  Names Windows reads as another). Its tests are in `src/names/tests.rs`.
- `src/temp.rs`: a window's dirs in the temp dir (`TempDir`), taken away
  as it closes: the scratchpad's file and what's unpacked of zips; and
  those that other Koils left (`take_leftovers`, and `is_leftover`, which
  save.rs asks too). Its tests are in `src/temp/tests.rs`.
- `src/preview.rs`: what the preview pane shows of a path (`read`, see
  Preview): a text file's first lines, a folder's entries as its listing
  would have them, what a zip has (`archive`), or that its picture shows
  it, with its `details` if it has none (or is a sound or an app), an
  app's size counted (`with_size`). Its tests
  (`src/preview/tests.rs`) use a temp dir.
- `src/syntax.rs`: a file's colors, found without knowing its language
  (`spans`, see Syntax), which native.cpp's `TextColors` asks for a line
  at a time through ffi.rs, and the URL or path at a place (`link_at`). Its
  tests (`src/syntax/tests.rs`) take lines.
- `src/spell.rs`: spell checking, without Qt (see Spelling): the
  misspelled words of some lines (`misspelled`, `next_misspelled`), what
  one could be (`suggestions`), and the user's own words and regular
  expressions, kept in a file (`Words`). Its tests (`src/spell/tests.rs`)
  take lines and use a temp dir.
- `src/link.rs`: what gf, gx and Cmd+click open (see Links): the link at a
  place in a line (`link_at`), or a line's first (`first_link`, for
  `<cfile>`), and what its text stands for (`target`). Its tests
  (`src/link/tests.rs`) use a temp dir.
- `src/convert.rs`: what the QML elements share: JSON in and out of
  QML's strings (`to_json`, `from_json`), paths (`path_string`, `paths`),
  and a signal a watcher's thread emits once a burst (`Coalesced`).
- `src/koil.rs`: `Koil` (QML element): wraps `koil_core::Koil` and calls
  listing.rs, taking and giving JSON. `showHidden`, `gitignore`, `regex`,
  `sort` and `sortReverse` (and `findSort`, `findSortReverse` and
  `findSkip`) are properties, bound to vim's `:set` options. It finds what
  words being typed find (`find`, `found`, `stopFind`, `findRegex`; see
  Finding), and the names that could skip (`findSkips`, `skipsFound`,
  `stopSkips`, and `skips`, which waits for them).
  It also watches the disk (`watch`, `changedOnDisk`; see Changes on disk),
  counts dirs' sizes (`sizes`, `dirSizes`; see Sorting), applies and
  reads the disk on a thread of its own (`waiting`, `with_koil`,
  `reading`, `ask_koil`; see Waiting), or while the user goes on (`sync`,
  `synced`, `takeSync`; see Changes on disk), mounts a share (`mount`, see Shares), and keeps the
  recent folders (`visited`, `recentFolders`, `recentMatches`,
  `forgetFolders`, `bringBackFolders`; see Recent folders).
- `src/document.rs`: `Document` (QML element): reading and writing files,
  watching the one shown (`watchFile`, see Files changed on disk) and
  telling what else changed it (`Known`), also one kept under the words'
  file (`Kept`, see Spelling), the
  scratchpad's file (`writeScratchpad`, see Shell commands), the files
  of shortcuts exported and imported (`writeText`, `readText`, apart from
  the file shown), the command line, and installing the `koil` command
  (on a thread).
- `src/system.rs`: `System` (QML element): the system clipboard, the
  installed monospaced fonts and the Nerd Font's family, the editor's
  text, line format and colors, showing a path in Finder or Explorer
  (`reveal`) or opening it in its default app (`openInApp`) or another
  that can (`appsToOpen`, `openWith`, with `sorted_apps` and `named`,
  see Keys; tests in `src/system/tests.rs`), whether Shift is down
  (`shiftHeld`, see Questions), links
  (`linkAt`, `linkTarget`), the search's regular expressions
  (`regexMatches`, see Regular expressions), spell checking
  (`misspelled`, `changeWords`, see Spelling), running shell commands
  (`runShell`, `stopShell`, `shellDone`), and Koil's other windows
  (`openWindow`, `callWindows`, `deleteWhenClosed`, see New windows).
  Its methods that only hand a QML item to native.cpp are made by
  `forward!`. Space P's full preview (`quickLook`: Quick Look on macOS,
  through native.h, PowerToys' Peek or QuickLook on Windows,
  `previewer`, whichever `peek_first` says, and QuickLook's window, which
  follows the cursor, through its pipe, `show_in_quicklook`).
- `src/ffi.rs` + `cpp/native.{h,cpp}`: the C++ helpers behind `System` and
  `lib.rs` (menu title translator, Controls style, clipboard, fonts, the
  Nerd Font, the window icon, files macOS asks to open, Cmd+Backspace in
  text fields, clicks on a popup window kept from the window under it
  (`keepPopupClicks`, see Windows), Koil's text layout (`TextLayout`: `setLineFormat`, see
  Text layout, Long lines and Wrapping),
  `setText`, the listing's and path field's `QSyntaxHighlighter`, a
  file's colors (`TextColors`: `setTextColors`, with syntax.rs) and
  `K`'s (`setSpanColors`), a shell command's output's
  (`OutputHighlighter`: `setOutputColors`, see Output box), `redrawText`,
  what changed in
  a text (`TextChanges`, see Long texts), PCRE2's regular expressions
  (`regexMatches`, see Regular expressions), the event loop that
  waits for work (`waitForWork`, see Waiting), Koil's windows
  (`openWindow`, `RequestServer` for the command line's requests, see
  New windows and Running Koil), and the preview pane's thumbnails and
  icons (`ThumbnailProvider`, `useThumbnails`, and `makeThumbnail` and
  `fileProperties` but on macOS and Windows, see Preview)).
- `cpp/finder_mac.mm`: the "Open in Koil" service on macOS (see Open in
  Koil), what Finder says is available on a volume
  (`importantCapacity`, see Info), the apps its Open With lists
  (`appsToOpen`, see Keys), mounting a share (`mountShare`, NetFS,
  see Shares), and the preview pane's thumbnails and icons
  (`makeThumbnail`, Quick Look's, see Preview), a file's type as Finder
  calls it, a sound's tags and an app's version (`fileProperties`),
  Quick Look's panel (`quickLook`, Space P), and the dot in a window's
  close button (`setUnsaved`, see Closing the window),
  Objective-C++, which `build.rs` adds only there (native.cpp has what
  the others get).
- `cpp/apps_win.cpp`: the apps Explorer's Open With lists and opening a
  file with one (`appsToOpen`, `openWithApp`, see Keys), and the preview
  pane's thumbnails, icons (`makeThumbnail`) and details
  (`fileProperties`, see Preview), through the shell's
  COM interfaces, and what has Windows wait with shutting down
  (`askBeforeSessionEnds`, see Quitting), which `build.rs` adds only on
  Windows.
- `qml/main.qml`: the window: settings, menus (`MacMenuBar.qml`, and
  `WindowMenuBar.qml` elsewhere, which run its functions), dialogs, the
  status line (`StatusLine.qml`), the path field and its option buttons,
  the command-line window (`openCommandWindow`), and Koil's listing (`showListing`,
  `updateListing`, `applyChanges`, `undoApply`), a file (`loadFile`) or
  the scratchpad (`openScratch`, and `showHeld`, back to a listing it
  couldn't read), and which of the editors vim edits (`activate`). It wires the pieces
  together; no editing logic lives here.
- `qml/Editor.qml`: the `TextArea` in a `ScrollView`, and everything drawn
  with it: cursors, selections (see Multiple selections), the marked
  lines (see Marked lines), the
  find bar's scope and what was just yanked (each a `SpanShade`), the
  selection's whitespace (`whitespace`, see Whitespace in the
  selection), search highlights, the misspelled words' waves
  (`misspelled`, see Spelling), the
  bracket matching the cursor's (`brackets`), the notes after lines (`infos`, see Sorting),
  warnings and errors, line numbers, the link under the pointer with Cmd
  held (`link`, see Links), the long lines Qt doesn't draw (`longText`,
  see Long lines), the `HoverBox` and the
  `CompletionList`, each in a part a row while lines wrap (`rowSpans`, see
  Wrapping). The listing (or file), the path field (`pathField`) and
  the command-line window (`commandWindow`) are each one.
- `qml/CodeLabel.qml`: text with `code` in backquotes, each in the
  editor's font on a shade, as the help shows them, for `Tip` and the
  Settings window's notes (see Theme); `qml/HelpLink.qml`, a `:h topic`
  in one, or in the help, as a link (see Help links).
- `qml/HoverBox.qml`: the VS Code-style box that shows what an icon hides (an
  ID, as its path), or a warning's or error's message.
- `qml/InfoBox.qml`: what `K` shows of an entry, in the middle of the
  window, without the keys (see Info).
- `qml/PreviewPane.qml`: the pane right of the listing (`Space p`) with
  what the entry on the cursor's line is: a text's first lines, a
  folder's entries, a picture of the file, or why there's none (see
  Preview).
- `qml/CompletionList.qml`: the dirs Tab can complete the path field to, in
  a box under it, like VS Code's suggestions (see Completion), the
  words Ctrl-N and Ctrl-P go through (see Word completion), or what Tab
  completes in the command line, over the status line (see Command-line
  completion).
- `qml/SortMenu.qml`: what `gs` and a key sort the listing by, in a box
  under the sort button (see Sorting).
- `qml/Vim.qml`: the vim emulation (modes, motions, operators, registers,
  undo, macros, visual block, multiple cursors and selections, `gn`,
  `ga` and `gA`, marked lines, auto pairs, auto-indent, hidden text, the
  listing's prefixes, `:` and its ranges, `/`, `:s`, `:g`, surround, buffers). It drives the
  `TextArea` through `insert`/`remove`/`select`.
- `qml/text.js`: pure text helpers (lines, characters, words, text objects
  and the tags `it` and `at` find, `tagPair`, `=`'s indents, `reindent`,
  and `g=`'s, `guessIndents`, the lines they read, `codeScanner`,
  what closes a bracket or quote typed, `closerOf`, a new line's indent,
  `indentAfter`,
  `:s`'s arguments and replacement, the regular expressions a search
  looks for (`regExp`), `code` in the help and tips), imported
  as `Txt` by Vim.qml and the views. The only state it keeps is
  where the lines of the last two long texts start (`lineIndex`), so
  `lineOf`, `lineToPos` and `countLines` (the status line, line numbers,
  highlights) don't go through the text each time.
- `qml/FindBar.qml`: the find and replace bar (Cmd+F, Cmd+Option+F).
- `qml/HelpPanel.qml`: `:help` (`:h topic`, `:h key`), a box listing what
  isn't obvious (`qml/help.js`'s `sections`), each section folded to its
  title (see Help folds); it can show a list of rows
  too (`showList`, which only the tests use now), and `:!` what a command
  wrote (`showText`), also as it runs (`showRunning`; see Output box). `/` and `?` search it (see
  Help).
- `qml/HelpWindow.qml`: the help in a window of its own, which a
  question's ? opens beside it (see Help window).
- `qml/ConfirmDialog.qml`: every question's box, with Yes, No and Cancel
  as buttons, named by what they do (Apply, Don't Save), that show their
  keys, and a list under the question:
  `:confirm q`, applying and undoing (lists to pick from, a row with a
  checkbox each), and what changed on disk against the user's edits (see
  Questions).
- `qml/PickList.qml`: a list to pick from, without a look: its lines,
  picks, cursor, selection, groups and search, and the keys for them,
  which every such list shares, however it's drawn (a question's, the
  shortcuts to export); `ListSearch.qml`, the line its search is typed on
  (see Lists to pick from).
- `qml/SettingsWindow.qml`: the Settings window (Cmd+,, Space ,), which scrolls,
  and shows what a setting does with the pointer on it (see Settings).
- `qml/ShortcutsWindow.qml`: the user's shortcuts, listed, edited,
  exported and imported (see Shortcuts).
- `qml/PathDialog.qml`: Qt's dialog for a file to open or save to, or a
  folder (File > Open…, Open Folder…, Save As…, Settings' Start in,
  the shortcuts' Export and Import), which makes the dialog itself
  (`QtDialogs.qml`, the one file that imports QtQuick.Dialogs) only as it
  first opens: the web loads neither (see docs/platform.md, Web).
- `qml/Theme.qml`, `Panel.qml`, `Tip.qml`, `Icon.qml`, `IconButton.qml`,
  `KeyCap.qml`: the look the app's own controls share (see Theme);
  `ModalBox.qml` (:help's and the questions' box), `WheelFlickable.qml`
  (see Scrolling boxes) and `SelectableText.qml`, the boxes'; and
  `TextButton.qml`, `Segmented.qml` and `DropList.qml` (with
  `DropOption.qml`, a row of it), the buttons and lists the Settings and
  Shortcuts windows share (a question's buttons are `TextButton`s too,
  with the key that clicks each after its label, `keys`), `Toggle.qml`, the switch of a setting that's
  on or off, and `Check.qml`, a checkbox, for one of two that are each on
  or off (line numbers' Absolute and Relative, a shortcut's Normal and
  Visual), rather than a choice of neither, one or both, and
  `ColoredInput.qml`, a field whose text has a pattern's colors (the
  find bar's, the help's search, a list's), with `FieldCaret.qml`, the
  cursor of a field whose own text is clear, as another draws it in
  colors over it (those, and a shortcut's keys). A delegate other
  files use is a file of its own: an inline component of a file with
  `ComponentBehavior: Bound` is bound to it, and Qt makes none from
  another file (the lists were empty).
- `tests/tst_vim.qml`: qmltestrunner tests for Vim.qml, the find bar and the
  help's search; `tests/tst_shortcuts.qml`, the Shortcuts window with the
  keys alone; `tests/tst_settings.qml`, the Settings window's Restore
  Defaults; `tests/tst_menus.qml`, the menu bar's keys (those with Alt
  only on Windows, with windows: Qt gives it to menus where the
  platform's do; and none on macOS with windows, where Qt puts a
  `MenuBar`'s menus in the system's, which no click in the window
  opens).
- `scripts/`: `bundle-macos.sh` (makes the `.app`), `package-macos.sh` (the
  `.dmg`), `package-windows.ps1` (windeployqt, then the Inno Setup
  installer), `make-icons.sh` (the icons, from `packaging/icon.png`),
  `qml-tests.sh` (the QML tests as CI runs them, a failed one again),
  `build-web.sh` (the web version, into `target/web/`) and
  `web-smoke.mjs` (which checks it in headless Chrome; see Web).
- `web/`: the web version's build (see Web): `CMakeLists.txt` (Qt for
  WebAssembly links Koil into `koil.wasm`), the `koil_web` crate
  (`Cargo.toml`, `build.rs`, `lib.rs`: Koil as a static library, whose
  `koil_main` starts it), `main.cpp` (the page's `main`, which calls
  that), `cpp_exception_tag.S`, and `index.html`, the page, which loads
  it with Qt's `qtloader.js` and says when Koil stopped.
- `packaging/`: `icon.png` (the app's icon, as macOS draws it) and the
  icons made from it (committed, so building needs no ImageMagick):
  `macos/Koil.icns`, `windows/koil.ico` (in the exe through `koil.rc`,
  which `build.rs` compiles with `embed-resource`) and `window-icon.png`
  (see App icon); `macos/Info.plist` (with a `@VERSION@` placeholder) and
  `windows/installer.iss`.
- `fonts/`: the Nerd Font Koil ships (see Icon font) and its license.
- `dictionaries/`: Hunspell's English (`en_US.aff`, `en_US.dic`) and its
  license, and the words of programming it hasn't (`programming.dic`),
  which spell.rs has in the program (see Spelling).
