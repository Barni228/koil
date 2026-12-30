# The listing and the path field

- **The listing** (listing.rs): per entry its devicons icon, two spaces and
  its name (`/` after a dir's), one per line, as `koil_core::shown_name`
  gives it (see Names a line can't have). The location (`~` for the home
  dir) is apart, in the path field over it (`Rendered.path`), which `update`
  takes as `path`. Users write only `/`, also on Windows: koil opens a
  plain path with `\` (a pasted one), but in a pattern `\` is an escape, and
  a pattern's base dir ends only at a `/`. So every path Koil shows has `/`
  (`koil_core::with_slashes`: `show_path`, the confirmations, the hover;
  koil gives names and the paths in its messages with `/` itself, and only
  those, so a pattern an error quotes keeps its `\`), and once a pasted
  `C:\src` opens, the field shows `C:/src`, after which a pattern can be
  typed. `show_location` is `Koil::location` (the dir, a `/` and the pattern
  as it is) with `~` written only at the start, as text (`with_tilde`), so a
  pattern's `\` is never touched. koil-core reads a `~` back
  (`Koil::read_location`). The icon hides the entry's ID
  (`Id.0`, as text) as vim's hidden text, so it yanks, pastes and undoes
  with its line. `parse` reads a
  line as an existing entry if its first character is an icon with a hidden
  entry, else as a new one; a Private Use Area character first (the icon
  `render` gives a new entry) is dropped, and names are trimmed. An icon
  hiding something that isn't a number is an error, and so is an empty path;
  both block an update like koil's own. devicons' default file icon is `*`
  (a glob character), so `FILE_ICON` replaces it. A dir has devicons'
  folder icon (`DIR_ICON`), whatever its name but `node_modules`, which has
  one of its own: devicons looks a dir's name up in one table with files'
  names and extensions, so `sub/`, `lib/` and `go/` had a file type's. An
  icon goes by the name
  alone (`icon`): devicons asks the disk whether a path without a `/` at
  its end is a dir, a stat for each file (twice, for both themes), so it's
  given one with a NUL in it, which Rust refuses before asking (see Big
  dirs). The hover shows an ID as
  the path it stands for, relative to the open dir like the confirmations
  (`listing::id_path`, given to the editor as `describeHidden`), even on a
  line that renames it, so it says whose ID it is; hidden text that isn't
  an ID koil knows shows as it is.
- **Prefixes** (Prefixes in Vim.qml, `linePrefixes`, on while vim edits the
  listing): a line's icon and the two spaces after it (or three spaces, on
  a new line) are its prefix, which the cursor never goes into, as if the
  name started the line. `setCursor`, vim's `clampNormal` and `motion()`
  move a position out of one (word motions step over it like blanks,
  `wordStep`; an `f`/`t` target in one isn't found), and `syncFromEditor`
  does for clicks and the editor's own arrow keys (not while typing:
  `cursorPositionChanged` comes before `text` has the typed character, so
  it checks `length`). Lines get one where they start: `o`, `O` and Enter
  (`lineBreak`), typing on an empty line (`prefixEmptyLine`), and pasted
  lines that have none (`prefixLines`), so in normal mode the cursor on
  an empty line (an empty dir's listing) is drawn where its name would
  start (`spotAt`), not under the icons; `J`, `gJ` and Delete at a line's
  end drop the next line's with the line break, and so does whatever else
  takes a line break away but no whole line (`v$d`, `:s/\n//`, the find
  bar: `withPrefixes`), which had left the next entry's icon in the middle
  of a name; a name taken whole, from its start on, goes with its own, so
  the next entry stays as it is. In insert mode vim types
  Enter and the keys that would delete into a prefix (`prefixKey`, like
  Alt+Backspace at a name's start), as `typedEdit` says: Backspace at a
  name's start clears the icon (the ID goes, so the entry is new), then
  joins the line to the one above (`X` and `dh` there only clear the icon,
  as vim's don't join lines, and leave the registers alone); Enter there
  puts the new line above, so the name keeps its ID. Enter over what's
  selected takes its place, as elsewhere (`breakSelected`), and if that goes
  over lines, the one it ends in keeps its prefix, as a line break is still
  before it: what's left of its name is a rename, not a new file. Whole lines (`dd`, `yy`, `V`) keep their
  prefixes, `cc` keeps its line's (a rename), `>>` indents after it, and
  text that starts with an icon and two spaces pastes as lines
  (`pastesLines`; above the cursor's line in insert mode). Search and the
  find bar go through the text without its prefixes (`withoutPrefixes`,
  kept while the text and hidden text stay), so a line starts at its name
  (`^a`), and a match on to the next line covers its prefix (one ending
  with the line break doesn't); a replacement's new lines get one
  (`prefixLines`). The status line's columns
  (and `|`) count from its end. A line without one (that doesn't start
  with an icon or a space, then two spaces) is plain.
- **Problems**: `Koil::check` runs 200 ms after the last edit
  (`checkTimer`; on a thread, see Waiting), and gives `{ line, column,
  severity, message }` of each, and what's pending (see Pending changes in
  docs/apply.md); Editor.qml
  draws each from `column` (where the name starts) to the line's end.
  Everything else (squiggles, the message after the line, the hover, `gh`)
  works as before. A failed update gives the path's problems apart
  (`pathProblems`: none, or it can't be opened), which the path field shows
  until the path is edited or an update works. koil's `open` fails on a
  path that isn't there or is a file (`OpenError::NotFound`,
  `NotADirectory`, naming its first part that isn't a dir, which
  `listing::describe_open` shows with `~`), rather than opening its closest
  parent, so it can be fixed. A path on the command line (or the Start in
  setting, see Settings) that can't be opened lists the home dir, with it
  in the path field and its problem
  (`document::given_path` makes it absolute from the dir Koil started in,
  since the field is read relative to the open dir, by writing it after that
  dir and a `/`: `std::path::absolute` would make a pattern's `/` a `\`, and
  `join` would put a `\` before it).
- **Messages**: what koil-core says (an error, a warning, why a step can't
  be undone) is worded there alone, and Koil gives its `message` how to
  show the paths in it: `listing::relative` (or `shown_in`, for an apply's
  dir) as the confirmations do, or `show_path`, with `~`. Koil had its own
  copy of most of them for that, each to change twice. What caused an
  error follows it (`with_causes`); a path in that (an `io::Error`'s text)
  is in full.
- **Long messages** (`messageView` in StatusLine.qml): a message too
  long for the status line, an error or not, is shown whole, wrapped at
  its words, its last row on the status line and the others over the
  editor's last lines, as a long command line's are (see Long command
  lines, which says why the editor isn't moved up). It lost its middle
  before, which often named the path. Only errors were, at first, but a
  message can be as long (that `~/Library` isn't searched), and could
  neither be read whole nor selected. The next key clears it, but in
  insert and visual mode, which keep a message: there it folds to one
  row, losing its middle (`Vim.messageRead`), as its rows could hide the
  line being typed, until another is shown. A click doesn't fold it, as
  one that only drops a selection would too, with no way back; nor does
  it go to the text under the rows. A message that changes as it comes
  keeps to one row (`Vim.liveMessage`, `showMessage`'s `live`): a running
  shell command's last line (and the command, until that comes), which
  would move over the editor with it. Parts of one can be in colors of
  their own (`Vim.messageLook`, `StatusLine.messageHtml`: rich text with
  `white-space: pre-wrap`, which keeps its spaces and wraps as plain text
  does), as an apply's kinds of change are (see Apply and undo); not
  while it's folded. So are the keys and `:` commands one names, in
  `theme.specialKey`, as in a shortcut's keys: "(u brings it back)" read
  as a letter astray in the sentence. A message marks them (`Txt.key("u")`,
  or in Rust `listing::key`, two control characters around them), and
  `Vim.setMessage`, which every message goes through, takes the marks out
  (`Txt.takeKeys`), so `vim.message` is what's read, copied and compared.
  Marks, as a message's parts are put together before it's shown, where
  the places of the keys aren't known yet, and not backquotes, which a
  message has around paths, and a name can have. Also the mode's
  (`^N^P`), and the one that stops what's waited for, on the right.
  Copy with nothing selected copies the error, all of it, also folded,
  and says "Error copied" (`Vim.copyError`): it did nothing there. Not
  another message, which the mouse selects to copy: Copy pressed by
  habit would put "3 lines yanked" in place of what was copied. A
  modifier alone no longer clears a message, as Cmd did before the C.
  After Copy of a visual selection the error goes, so Copy again doesn't
  take it in place of what was copied. The mouse selects a part of it (a
  `SelectableText`, as K's box), which the editor forwards Copy to
  (`copyElsewhere`, main.qml's `copySelected`) until its cursor moves,
  when what's selected there is what Copy is for. Qt 6.11 keeps whether
  all that takes a press in an item is in its bounds, and doesn't look
  again when what's deeper than its children grows out of it, so after a
  press on the bar while it had no rows over the editor, those that came
  (the command line's too) took none: an unseen item always out of the
  bar keeps it looking.
- **The path field** (`pathView` in main.qml, over the listing): an Editor
  with `pathField` set, one line in a field, with the option buttons (the
  find bar's `IconButton`s) on its right. It's hidden while a file is open.
  One `Vim` edits both it and the listing, one at a time (see
  Buffers): `activeView` is the one it edits, which vim's
  `editor`, `flickable`, `singleLine` and the find bar's `editor` follow.
  Everything that changes the listing (`showListing`) switches vim to it,
  and back to the path field after if it was there, so a setting toggled in
  the field (`g.`, a button) leaves vim in it (insert mode ends, though).
  When the location changes, the field gets a new buffer, with the cursor
  at the end; otherwise it keeps its text and undo history. koil reads it
  as a terminal would (see Patterns in koil-core's CLAUDE.md): a path can
  be quoted (`"my dir"`, `'my dir'`) or escaped (`my\ dir`, not on Windows),
  like one pasted from a terminal, and a quoted character is never special
  in a pattern. A name with quotes in it (`it's`) still opens as it's
  shown. After the update the field shows the location as Koil does, with
  no quotes (`showPath`). koil-core also reads a `~` at the start as the
  home dir, also right after a quote (`"~/x"`, unlike a shell).
- **Searching from `~`**: a pattern over the home dir (`~/**/*readme*`)
  is how to find something whose dir isn't known. koil-core does most of
  it (see Walking and Patterns in its CLAUDE.md): a pattern has smart
  case, and up to a million paths are searched (100,000 was less than a
  home dir has). On macOS, a pattern that starts above `~/Library`
  doesn't search it, unless hidden entries are shown or a part other
  than `**` matches its name: it has as many files as the rest of the
  home dir, nearly all of them apps' own, and macOS asks whether Koil
  can read other apps' data. But iCloud Drive (`~/Library/Mobile
  Documents`) and other clouds' folders (`~/Library/CloudStorage`) are
  in it too. The status line says so when such a pattern (or words to
  find, as they're typed too: koil-core's `Preview::not_searched`) finds
  nothing (`listing::not_searched`, `nothing_found`), where what's looked
  for may be in it: said whenever one was opened, it was in the way at
  every search. Not at each update of the same listing either, where
  "nothing found" would mislead. The watcher skips what isn't searched
  (hidden dirs, `~/Library`, and the dirs a regex rules out with a
  `(?!…)` at its start, which is how to leave some out:
  `~/(?!(.*/)?(node_modules|target)/).*\.rs`), where apps write all the
  time: each sync reads all of it again, on a thread, while the user goes
  on (see Changes on disk). A walk of a home dir of 369,000
  paths took 0.4 s (1.3 the first time), or 0.1 without what git ignores
  (70,000). One that takes over half a second says "Reading…", and Esc
  stops it (see Waiting).
- **Finding** (`startFind` in main.qml; `:h find`): `Space f` (`:find`,
  File > Find Files…, the first of the field's buttons) has the path field
  take words in place of a path, in the open dir, or with `Space F` in
  `~`, and lists what they find, the best first, as `bob` in a pattern's
  listing came after `awordwithbobinside`, and typing a regex with what to
  leave out was more than anyone types. koil-core does the finding
  (`Koil::find`, `Pattern::Find`; see Finding in its CLAUDE.md, which says
  what the words mean and what's best). Words are no part of a path (they
  were, as `~/src/find:koil`, which made a path mean something else than
  it says, and had words typed in the path field rather than as words), so
  `Koil.update` takes them apart (`words`, found in `open`, or the field's
  path), and the field shows them apart (`findIn`, the dir, in a label
  before the words, which alone are its text; `fieldTarget` gives both), so
  editing a search is editing its words. The label has only the dir's
  name (`dirName`; `~`, `/` and a drive whole), cut in the middle past a
  third of the field, and its path is in the window's title and in a tip
  (but for `~` and the like): the whole path took up to half the field,
  and left the words little room. With none typed, the field asks
  for what's listed, so an update then opens nothing. Koil's location is
  then the dir (`listedPath`, as `listing::Finds` has it), so the window's
  `location`, which the visits and the title go by, is the dir and the
  words with a NUL between them (`findKey`), which no path has: a visit
  keeps its `finds` to find them again (`stepVisits`), and a new window
  gets a `find` command. The words found by before are a history of their
  own (`findHistory`), apart from the path history, which has only paths.
  `koil --find words` runs `:find` with them once the path is shown
  (`Args::find`, `Args::start`), and `-c 'find words'` does the same.
  - **As they're typed** (`previewFind`), what they find shows over the
    listing in an Editor of its own (`foundView`), which vim never edits:
    the first 300 (`MOST_FOUND`), as the listing will have them, with how
    many there are in the status line. It's on a background of its own,
    as its text's left the listing's scroll bar showing, under its own:
    macOS puts the bar beside the text, not over it. Putting them in the listing would
    take its edits, undo history and view with each key, and give every
    path an ID. So Esc only has to drop them, and the listing under them
    is read (its edits kept by Koil, or its errors said) once Enter opens
    the words, as any location. `Koil.find` looks for them on a thread,
    in koil as it is (`Current::shared`, which is copied only if it
    changes meanwhile: copying it on the GUI thread at the first key took
    longer the longer Koil ran), and each key stops what the one before
    looks for; what that found stays until the next comes, rather than
    flicker. It looks in a walk of the dir made once (index.rs,
    `Indexes`, koil-core's `FindIndex`), which `Space f` starts on a
    thread of its own (`Koil.prepareFind`), so it's mostly done by the
    first key, which waits for the rest: then a key takes 15 to 40 ms in a
    home dir of 250,000 paths, where walking it at each key took a third
    of a second (twice that for words that find many), and as each key
    stopped the one before, nothing showed until the user stopped typing
    for that long. The walk is what was on disk then: `Space f` walks it
    again, unless it was walked in the last 5 s (`FRESH`) and nothing was
    made, renamed or deleted since, by Koil or as the watcher tells
    (`Indexes::changed`: a file just renamed wasn't found by its new name),
    and the walk before is used until that's done, and then the words are
    found again (`findIndexed`, `findAgain`), where `foundView` was scrolled
    to. Enter walks the dir, as ever. Words about what the walk leaves out (one
    that starts with a `.`, a name of `findskip`) walk the dir at each key,
    as before, and so do words in a dir that can't be walked once
    (`Found::Walk`: one of over 1,000,000 paths, or not a dir, which they
    then say). Whatever the sort, only the first 300 are listed: every
    sort but the best match listed all of them, which took seconds.
    When what they found hasn't shown for 300 ms, the status line says
    "Finding", timed from the first key whose finds didn't show (each key
    put it off, so it never showed while the user typed), its dots coming
    and going as a dir's size being counted does (`findTimer`,
    `sayFinding`, `dotsTimer`), until something else is said. They aren't
    limited to 10,000, as the first letters find more, but opening them
    is, as a pattern is. Why Enter couldn't list them stays said until
    they're edited (`findRefused`), though what they find may only come
    then, or be found again, which said "200,000 found" over it.
  - **Highlights**: what the words are in each name in view is underlined,
    in a color of its own (`theme.matchMark`), as a list's search shows
    what it matched (`Editor.markFound`, its `foundMarks` layer: the text
    drawn again over its own; a search's yellow over every match took the
    names over), and a search's matches show over it, in what's shown as they're
    typed and in the listing of what they found, as the names there are
    long paths, and why one is found isn't always plain. The editor gives
    the names of the lines in view, and koil-core says where the words are
    in each (`Koil.foundMarks`, `Pattern::marks`), so the highlights follow
    the names as they're edited, as a search's do. The field shows no
    placeholder: it was in the way more than it told.
  - **Keys**: Enter opens them and goes to the listing, on the best, and so
    does Tab (`switchView`, `vim.tabIsKey` while typing: there's no dir to
    complete), as going to a listing that isn't one would be of no use;
    once they're open, Tab goes between the words and the listing as
    ever. Shift+Enter stays in the field, and a click on one goes to it
    (`openFound`), by its text: what's listed is found in what the dir has
    now, so by its line's number, the cursor was on another file once one
    more had come. Up and Down are the words found by before (`findHistory`). Esc is vim's,
    to edit the words, and in normal mode cancels (`cancelFind`), and so
    does the first if there are no words (`dropEmptyFind`), as in a list's
    search. `-` goes to where they look (`goUp`), also before they're
    opened. `Space f` with words there goes on with them, and `Space F`
    looks for them in `~`. From a file or the scratchpad it goes to the
    listing first (`toListing`), asking about unsaved changes as `Space j`.
  - **As a regex**: `gr` (or its button) puts the regex that finds the
    same in the field (`findAsRegex`, `Koil.findRegex`), for what words
    can't say. `:set regex` is of no matter to words (`rereads`).
  - **Sort**: what words find has a sort of its own (`vim.findSort`,
    `:set sort` there), the best match, which is in the menu only there,
    until something else is listed: a folder sorted by date would give the
    best match last, and one sorted by the best match means nothing.
  - **Skipping**: `:set findskip` (Settings' Find skips) has the names never
    looked in, between commas, as vim's wildignore. The button in its field
    (`suggestSkips` in SettingsWindow.qml, `Koil.findSkips`, skips.rs) lists
    the ones worth it, a question with a list to pick from, whose Skip adds
    the picked ones to those saved. They're looked for in the home dir, as
    what's saved is skipped everywhere (it was the dir listed at first,
    which had nothing to do with the window), with what finding there goes
    through (`:set hidden` and `gitignore`, but Settings' own names).
    koil-core's `find_dirs` walks it (every dir, and how many entries it
    has, with no limit: over 1,000,000 paths, which `Space f` can't walk
    once, is where it's needed most), on a thread, stopped if the window
    closes: 0.5 s for a home dir of 135,000 paths, both walks.
    - *Which names* (`suggest`): counting every name gave `stuff` and
      `Programing` first, as they hold everything, then `target`, `debug` and
      `deps`, each in the one before. So first those of the dirs that git
      ignores (what a second walk, with `gitignore`, leaves out) and that
      have most of what's in the name's dirs, as something made those, then
      those that two dirs or more have: a name is what's skipped, wherever
      it is, and one dir with a lot in it is what `gsi` shows. One is left
      out if more than half of it is in the dirs of those before it
      (`Folder::left`), and of the second kind, also if another in it has
      most of it (`narrowest`): `site-packages`, not the `lib` it's in,
      which is a name of sources elsewhere. A dir in one of the same name
      isn't counted again.
    - A name is as `findskip` reads it: in lowercase, which ignores case, if
      it's written in several ways, and none with a comma or a `*`.
    - Each says how much is in its dirs, how many they are, and that git
      ignores them, or else where the one with the most is, as `core` or
      `toolchains` says little by itself: under it, and wrapped, as the
      window is narrow, which cut that off on one line.
      None is picked at first: skipped by mistake, a name is quietly not
      found any more. The counts aren't added up as they're picked, as one
      name's dirs can be in another's.
    - *Until Koil quits*: `:skips` (`listSkips` in main.qml, vim's
      `skipsRequested`) is the same list (`Txt.skipLines`) over the listing,
      of the dir `Space f` would look in (`findDir`), which it names, as
      `:set` is to Settings: a find is slow in one dir, where some names are
      worth skipping only for now, and everything in the Settings window
      is saved. So its Skip adds to the names in use (`vim.findSkip`), and it
      leaves out those, not the saved ones. The button apart, Save (to
      Settings, as the question and its tip say), adds to both, each to its
      own, as `changeSetting` alone would have the saved ones take the place
      of those skipped for now. The user waits for it (`Koil.skips`,
      `in_work`), until Esc, as a list that came up later would take the
      keys typed meanwhile. What's found then, listed or as
      it's typed, is found again without them (`onFindSkipChanged`).
      It has no Space key: it's rare, and a shortcut can run it.
    - `:set findskip+=` and `-=` add names and take them out, as vim's do in
      a list between commas (an option's `list`; `Txt.addNames`,
      `Txt.dropNames`), and Tab after `-=` lists those it has. Other texts
      (`shell`) have neither.
  - **Accents**: macOS' apps store an accent apart from its letter (NFD),
    and a key types them as one, so koil-core matches what's typed and the
    names in one form (`koil_core::composed`): words, globs, regexes,
    completions, and recent folders (`recent::matches`). Vim's searches in
    the listing (`/`, `:s`) match the text as it is.
- **Path history** (`pathHistory` in main.qml, `vim.lineHistory`): every
  location the listing shows goes last in the history (`onLocationChanged`,
  so from the field, Enter, `-`, Open Folder, or the open dir renamed on
  disk), once, keeping the newest 100, until Koil quits (it isn't saved).
  It's the location as shown, so not relative to the dir a path was
  typed in. In the field, `k` and `j` (Up and Down, also in insert mode)
  put the one before or after in (`browseLines`), skipping ones that are
  what the field had before browsing (usually the location), and after
  the newest, that again, as the command line's history does. Each is a
  change undo takes back, and a field edited since starts over
  (`lineBrowse.shown`).
- **Back and forward** (`visits` in main.qml, `stepVisits`): apart from
  the path history, the locations the user stopped at, each once, as
  vim's jumplist: `[` (`3[`) goes back through them, `]` forward again.
  Going to another location (`onLocationChanged`) puts the one left
  (`visitAt`) last and then the one gone to, keeping the newest 100, so
  those `]` went forward to stay, before them. They were dropped, as a
  browser's history does (and Neovim's `jumpoptions=stack`), but then
  `[` to the home dir from a dir typed in the path field, and Enter on a
  dir there, lost the typed one, which only the path history had. A
  location that's there already moves last, the same visit, so `[`
  goes back through the stops by when they were last left, each once.
  Not the ones only walked through, so `[` goes
  back to where something was done, not through every dir on the way
  there: a location gone to by Enter on a dir or `-` (`walkTo`, which
  sets `walking`; the visit's `walked`), left the same way, with nothing
  done in it (`used`), is dropped as it's left, and walking back to the
  stop before it (into a dir and out again) is that visit again, not
  another. A visit that's there, other than the one shown, was kept as
  it was left, so it's a stop: going to it again, even by a walk, turns
  its `walked` off, and walking on from it keeps it (else, the only
  visit of its location, it would be lost). Something done (`usedHere`) is the listing edited (checked as
  `showListing` replaces or leaves it, `isEdited`), a file opened from
  it, an entry yanked or marked (vim's `yanked` and `marked`), K, Space
  r, Space o, Space O, a shell command, an apply, an undo or a create. Anything
  else that goes to a location is a jump (the path field, `:e`, Open
  Folder, a drop, startup), which makes both the one left and the one
  gone to stops; so does `[` or `]` itself (`walked` off for the one it
  goes to), so the other key always goes back.
  Each keeps where the cursor was when it was left (`spot`, saved by
  `showListing` as the location changes: `listingSpot`, or `fileSpot`
  from a file), which going back to it gives `showListing` as its `keep`,
  but going back up, the cursor is on the dir it came from, as for `-`
  (`Updated::from`). It's an update (`tryUpdate`) of the location as
  shown, as Enter in the path field reads it; while it runs (`stepping`)
  the location changing adds no visit, nor does the open dir renamed on
  disk, which renames the one shown (`setShownVisit`, which drops another
  visit of the new name, as it does for the one `[` goes to, if it reads
  as another location now: each is there once). One that can't be opened
  any more (no problems in the listing or the field, so `open` failed) is
  dropped (`dropVisit`), so the next `[` goes past it. In a file or the
  scratchpad, `[` is `-` without a count (`leave`), and `]` isn't a key.
  The mouse's back and forward buttons type them (`stepButton`, a
  `TapHandler` in the overlay, as `vim.startCommand` does for the sort
  button), only where they do something (`commandHere`), and not while
  a box has the keys or something runs. So do Cmd+[ and Cmd+] on macOS
  (Finder's back and forward, in `menuShortcuts`, so no shortcut of the
  user's has them), Alt+Left and Alt+Right elsewhere (Explorer's; Ctrl+[
  is vim's Esc), and a keyboard's Back and Forward keys: a `Shortcut` for
  each way, once a press, whatever has the keys in the window. Qt gives
  those as `Key_Back` and `Key_Forward` on Windows (`VK_BROWSER_BACK`)
  and Linux. macOS gives apps no key event for them (its key codes have
  none; Karabiner's EventViewer sees them as the HID's `ac_back` and
  `ac_forward`), so there they do nothing, as in every app: reading them
  from the HID device would need Input Monitoring.
- **Recent folders** (recent.rs, `recentFolders` in main.qml; `:h
  recent`): the dirs the user stopped in, from every session and window,
  best first, to go back to from anywhere: `Space j` (everywhere, as
  `Space q`) lists them, `:z words` goes to the best that has them, and
  File > Open Recent has the first ten (see Menus). A visit counts
  (`Koil.visited`, a visit's `counted`) for a stop of Back and forward,
  once each time it's reached: gone to, not walked to (in
  `onLocationChanged`, `walking` off: the path field, `:e`, Open Folder,
  a drop, a recent folder, Open in Koil), again each time, as zoxide
  counts each `cd`; walked to (Enter on a dir, `-`), once something is
  done there (`usedHere`), as one only walked through was no stop.
  `[` and `]` add none (`stepping`): they go back to a visit counted
  already. Nor does the dir a window opens with (`countVisits` is off
  until `shown`), unless it was asked for: the command line's, Open in
  Koil's, or a recent folder's new window (`jump`), but not Start in,
  nor what Cmd+N copies (`options` without `jump`), which would count at
  every launch and window; something done there counts it, as for one
  walked to. Not a pattern (typed for once), the drives, a path that
  isn't Unicode (which QML can't hold), nor the home dir (`open_dir`),
  which `~` reaches as quickly (zoxide leaves it out too). They rank as
  zoxide's do: a visit adds 1 to the folder's rank, and its score is
  that times 4 if its last visit was in the last hour, 2 in the last day,
  a half in the last week, else a quarter (`score`), a tie going to the
  one visited last. Past `MAX_TOTAL` (1,000, where zoxide has 10,000:
  Koil's stops are fewer than a shell's `cd`s), the ranks are cut to 90%
  of it, and those under 1 go, so the old ones fade. They're kept in
  `recent.json`, beside the undo history's file (`data_dir`), as `{ path,
  rank, last }`, `path` absolute with `/`: each visit and forget reads it,
  changes it and writes it at once (through a file of its own, as the
  undo history's), and the list reads it, so every Koil and window adds
  to one list. One that can't be read is taken as it was read last. Two
  Koils that write at the same moment can lose a visit, which a rank
  doesn't miss, so it isn't merged as the undo history is (which mustn't
  lose an apply). Their format, `Folder`, changes only with a migration
  (see Changing a format). The list is a question with lines to pick from, as
  `:reg`'s (see Registers' list): best first, but not the dir open,
  which there's no going to, each the path as shown, with `~`, its dir
  dimmed (`lead`), so the name stands out, on one line (`cut`). It
  starts with its search typed (`search`, see Questions), which finds
  them as `:z` does (`match`: `Koil.recentMatches`, `matches`), so
  `koil Enter` goes where `:z koil` would. Enter
  (Yes, with `current`) goes to the one the cursor is on; with several
  picked, `y` opens each but the first in a window of its own
  (`newWindow(dir)`; on the web, which has one window, only the first,
  as the question says), and `d` (Forget, `extra`: the picked ones, or
  while none is, the cursor's, as `D`) forgets them, for other Koils
  too, and the rest are asked again (`again`). It doesn't ask first, so
  `u` there (`ask`'s `undo`, `bringBackFolders`) brings back those
  forgotten last, with the rank and time they had, which visiting them
  again wouldn't give them, and puts the cursor on the best of them;
  again, those forgotten before them. `Koil.forgetFolders` gives them as
  they were, which main.qml keeps (`forgotten`) until its window closes,
  not only while the list is open, as the slip can show once it's closed,
  and `Koil.bringBackFolders` puts them back, for other Koils too, adding
  the visits one had since (`recent::bring_back`). With none left to list
  (`a` and `d`), a question in the list's place (`askToBringBack`) asks
  whether to bring them back, which `u` answers too, as does `Space j` after it's closed.
  One forgotten as it can't be opened (see below) isn't kept for `u`,
  which would bring that back before the one the user forgot. A
  double-click goes to
  one, and no row has a box until one is picked (see Questions). `:z
  words` goes to the best that has each word, one after the other, the
  last one's last part in its name (`matches`, as zoxide's `z`: `:z src`
  doesn't go to every dir under a `src`), smart case, and not the dir
  open, so `:z koil` again goes to the next one; none is an error, which
  stops a macro. Going to one (`goToFolder`) is `:e`'s for a dir: unsaved
  changes asked about first, `openFolder`, then vim in the listing; a
  jump for `[`. One that isn't a dir any more is forgotten once it can't
  be opened (`doc.isDir`), as `[` drops a visit: they aren't checked as
  they're listed, as a stat blocks while a share's server is paused (see
  Shares).
- **Completion** (Completion in Vim.qml, `listing::complete`, koil-core's
  `Koil::complete`): Tab while typing in the path field (`vim.completer`,
  set only there; the command line's is Command-line completion, where
  `:e`'s path completes to files too: `files`, koil-core's
  `Koil::complete_with_files`, which gives the files on disk without a `/`,
  in order with the dirs) completes the dir being written, like a shell.
  koil-core reads the path up to the cursor and gives the dirs its last part
  (after its last `/`) can be the start of, or if none, those that have its
  characters in order, as zsh's fuzzy matcher (Zim's `r:|?=**`: `myt` gives
  `my_tools`), in the dir before it, read as `open` reads it: not hidden
  ones unless the part starts with `.` or `:set hidden` is on, not ignored
  ones with `gitignore`, new dirs in the diff too, `..` for `.`, and
  ignoring case unless the part has an uppercase letter (smart case, as
  search does: `k` gives `Koil` too). Tab fills in the only one (with its
  `/`, which steps over a `/` right after the cursor), or else the longest
  start they share, if that's longer than the part and has its characters in
  order (`fill`, `has_in_order`: `myt` fills in `my_t` of `my_tests` and
  `my_tools`, but `ts` nothing, which would lose its `s`). Otherwise vim
  shows them (`vim.completion`, drawn by `CompletionList` in the window's
  overlay, a row per dir as its listing line, the names under the part, ten
  at most, or over it if they don't fit there, or as many as fit on the
  side with more room, so none is past the window's edge): Tab
  and Shift+Tab (`<S-Tab>`, which elsewhere only a shortcut takes, see
  Shortcuts; also Down and Up, Ctrl-N and Ctrl-P, which otherwise complete
  words, see Word completion) pick the next or previous one, Enter takes it
  (so Enter opens the path only once they're closed), Esc closes them but
  stays in insert mode, typing and Backspace narrow them (vim types those
  itself, so the options follow at once; a `/` shows that dir's), and other
  keys close them and then do what they do (but a key with no token, like
  the Ctrl before N, leaves them). Moving the cursor or the mode closes them
  (`onCursorChanged`, which the completion's own edits get past by setting
  them after). Names are written as they are, since koil opens a location
  that's a dir as written before reading its quotes. A completion goes into
  the insert as Backspaces and its text, so `.` and counts repeat it.
- **Drives** (Windows only, koil-core's `Koil::shows_drives`; read Drives
  in its CLAUDE.md): `-` in a drive's root (`listing::up`'s `..`) lists
  the drives, as koil-core opens them for `..` of a root, and for `/`,
  which the path field then shows (so the path history and `[` and `]`
  go back to it from anywhere; `/x` is in them too, so nowhere, not on
  the open dir's drive as Windows has it). A line is a drive's root,
  named as its drive (`C:/`, with `DRIVE_ICON`, by its name: `is_drive`,
  which the completions' icons use too), whose ID Enter (`Target::Dir`
  of `C:`, which koil reads as `C:\`), K, Space r and `%` take as for
  any dir; `update` puts the cursor on the drive it came from (`from`,
  through `Koil::relative`, which names a path there by its drive). It
  only lists them: editing it is an error, but a line left out, which
  stays. `C:` alone is `C:/` anywhere, and Tab completes a drive from a
  letter (`t` gives `T:/`, with the dirs starting with `t`). As `/` is
  no dir on disk, though Windows reads it as its current drive's root,
  what Koil looks up itself there doesn't go through it
  (`koil_core::in_drives`): from the path field, K, Space r, Space o and
  Space O say the drives aren't a folder (`path_on_line`), `%` is every drive
  (`paths_in_field`), a shell command runs in the home dir
  (`Request::dir`), `file_at` and `link::target` don't look in it (joined to
  the open folder, `/x` was in that one's drive, so `:e /Windows/win.ini`
  opened what `:e /Windows` said isn't there, and `:e /` in a share that
  hangs waited for it), and
  `looks` reads nothing (a network drive that can't be reached would
  keep Koil waiting). Sorted by size or date, such a drive is waited for
  0.3 s, and then listed without either, after the others. `slashed` adds no `/` after a root's, which ends
  with one, so the hover and K show `C:/`. Tried on Windows 11, with a
  drive `subst` made (`X:` for a dir): `koil /` listed `C:/` and `X:/`,
  and `X:/`'s line deleted and `:w` left the drive and its files, its
  line back. Tab, `C:` in the path field and a network drive that can't
  be reached weren't; the `#[cfg(windows)]` tests (`test_drives` here,
  and koil-core's) say what they should do. From Git Bash, `koil /` lists
  Git's dir: its runtime makes `/` a Windows path (`MSYS_NO_PATHCONV=1`
  keeps it).
- **Shares** (remote.rs; `:h shares`): a folder on another computer, on a
  share the system mounted (SMB, NFS), is read and changed through the
  system as any other, but some of it differs there (tried on macOS with
  a Samba server in Docker, mounted by `mount_smbfs` and by Finder's
  Connect to Server). `remote::is_network` tells one by the mount it's
  under, as written (the longest mount point it starts with; a link to
  a share isn't followed), from what the system knows without asking
  the server: `getfsstat(MNT_NOWAIT)`'s `MNT_LOCAL` on macOS,
  `/proc/self/mounts`' filesystem type on Linux (NFS, CIFS, …), on
  Windows a `\\host\share` path or a drive `GetDriveTypeW` says is
  `DRIVE_REMOTE`. On Windows a share's path is `\\host\share\dir`
  (shown `//host/share/dir`): Windows' `canonicalize` gives
  `\\?\UNC\host\share\dir`, which dunce, in koil-core's `resolve`, leaves
  as it is, so the path field, the title and the recent folders showed
  that, with `\`, and the shell's thumbnails and Open With failed on it;
  koil-core takes the `\\?\UNC\` off (`plain_unc`) where the path reads
  the same without (tried on Windows with `\\localhost\Users`, also as
  `smb://localhost/Users`). Not `statfs`: with the server paused
  (`docker pause`) it waited too, as `stat` did, and a `readdir` 2
  minutes once the server was gone. So what reads a share runs on a
  thread of its own (see Waiting), and Esc stops waiting; also what a path
  is, as a window opens on it (`Koil.kindAt`: a new window from a share's
  listing froze all of them). A listing nobody edited is left without
  asking the share anything (koil-core's `Koil::is_untouched`), so `:e ~`
  gets out of one that doesn't answer; also what's
  only asked about its entries (`render`'s `looks`, the problems, the path
  field's colors), which smbfs answers itself, but only for a while after
  it read them. It has no trash (see Deleting
  for good). macOS's smbfs shows what a dir had a while ago
  (about 30 s) unless it's watched, and FSEvents tells only what this
  Mac changed there: so on macOS the dirs `watch` asks for that are on a
  share are watched with kqueue instead (`DirWatch`, by
  `DiskWatcher::set_shares`): a vnode each, opened `O_EVTONLY` on its own
  thread (opening one may wait too), which tells the server's changes
  within 0.1 s (the system asks the server for SMB's change notify) and
  has smbfs read the dir again; it tells only that something in the dir
  changed, so it comes to the handler as a `Rescan` of the dir, which
  syncs. Each dir alone: kqueue can't watch what's inside its dirs, so
  the sizes of a share's dirs aren't kept (`set_shares` gives them as
  unwatched, see Stale sizes). Elsewhere `notify` watches as it does any
  dir: Windows' asks the server too, Linux's inotify doesn't. `:e` alone
  in the listing reads it again (`rereadListing`: `diskChanged`, then
  `syncListing`), for what no watcher told. A share written as a URL
  (`smb://[user@]host[:port]/share/path`, `ShareUrl`) is reached first
  in the path field, `:e path` and at startup (`reach` in main.qml,
  `Koil.mount`, `remote::share_path`, on the work's thread:
  "Connecting"), then opened as its path on this computer. macOS mounts
  it as Finder's Connect to Server does (`mountShare` in finder_mac.mm,
  NetFS's `NetFSMountURLSync` with the share's URL alone, which asks for
  a name and password in macOS's own dialog, and mounts it in
  /Volumes); one that's mounted already gives EEXIST, without saying
  where, so `mount_of` finds it with `getfsstat(MNT_NOWAIT)`, by its
  host (and port) and share (`same_share`), whoever mounted it. Windows
  reaches `\\host\share` by itself (a share that wants a password is
  mapped in Explorer first, and a port can't be given); Linux says to
  mount it first.
- **Keys** (`commandKeys` in Vim.qml, only while a listing is shown, in the
  listing and the path field): `Space Space` applies (`Space a` too, but
  always asking first, whatever the setting: see Apply), `Space u` lists
  the applies to undo (see Undo history), `Space d` deletes the entry for
  good (see Deleting now), `Space r` shows the entry on
  the cursor's line in Finder or Explorer, selected (`reveal`: where its
  ID is on disk, as Enter opens it; from the path field, the open dir; a
  new entry or a copy isn't on disk yet, so the status line says so, as
  `Koil.pathOnLine` gives `{ path, message }`; `System.reveal`
  runs `open -R`, or `explorer /select,`, or on Linux opens the dir it's
  in; Explorer takes no path that starts with `\\?\`, as koil-core has one
  of 260 characters or more, and showed the Desktop, or without that the
  folder the file is in selected, so there the shell itself is asked,
  `shell_select`, and for Space o, where it showed Documents,
  `shell_open`), `Space o` opens the same path (`entryPath`) as a
  double-click in Finder or Explorer does, once its copies are asked about, as in Koil
  (`copyFirst`, see Files), a file in its default app (`System.openInApp`:
  `open`, `explorer` or `xdg-open`, waited for on a thread, as `open`
  waits while an app launches; on macOS `openFailed` then says why it
  failed, like "No app opens", which Finder would ask about, while
  Explorer asks itself), `Space O` lists the apps that can open the same
  path, as Finder's or Explorer's Open With does, and opens it with the
  one picked, once its copies are asked about, as Space o (`openWith`: a
  question with a list to pick from, see Questions; `current`, so Enter
  opens it with the app on the cursor's row, and `y` with each one
  picked; `search`, so what's typed searches them at once, and `koil
  Enter` opens it with Koil). The system says which apps (native.h's `appsToOpen`): on macOS
  NSWorkspace's `URLsForApplicationsToOpenURL` (finder_mac.mm), its
  names as Finder shows them (`displayNameAtPath`, without `.app`), and
  `open -a` opens it (`System.openWith`, on a thread, as Space o's
  `open`); on Windows `SHAssocEnumHandlers` for its extension, the
  recommended ones (as Explorer's Open With submenu; apps_win.cpp, a
  file of its own, as `windows.h`'s macros would clash with native.cpp's
  names), and `ShellExecuteEx` opens it with the app's own command, the
  default verb of the handler's entry: by its ProgID
  (`IObjectWithProgID`: `Koil.Text`, `VSCode.txt`, a Store app's
  `AppX…`; `SEE_MASK_CLASSNAME`), or, for one an app's
  `Applications\<exe>` key lists, which has none (Firefox for a `.jpg`),
  by that key (`SEE_MASK_CLASSKEY`). Not the handler's own `Invoke`
  (nor its `CreateInvoker`): on Windows 11 (tried on 10.0.26300) that
  started Windows' "Pick an app" dialog (`OpenWith.exe -Embedding`)
  instead of the app, for any app that isn't the type's default (Zed or
  Koil for a `.txt`, whose default is Notepad), so it's left for a
  handler with neither. The default is the app `AssocQueryString` says
  the type's `open` runs (`ASSOCSTR_EXECUTABLE`): none where that's
  `OpenWith.exe`, as for a type whose chosen app is gone (a Store app
  uninstalled), where Explorer asks too. A folder has none there, as
  Explorer has no Open With for one. Nothing elsewhere: the status line
  says Koil can't tell. `sorted_apps` puts the default first (marked
  `(default)`), then the rest by name, each once, with where it is
  where two have one name (two versions of an app, or two that Finder
  calls the same, as Pages and Pages Creator Studio). `:openwith app`
  (`takesArg`, through `commandKey`, which `keyCommand` gives the
  argument) opens it with the app `named`: the one of that name or path,
  or else whose name starts with it, or else has it, case left out, and
  if there are several, the list has only those, so `:openw code` in a
  shortcut can pick VS Code. If none of them is, it's the name as typed
  (as the `path` too), as an app can open a file of a type it doesn't
  claim: `open -a` looks for it by its name or path (Launch Services:
  the whole name, `Preview`), and on Windows ShellExecute
  runs it with the path as its argument, as the Run dialog finds a
  program (the PATH, or App Paths: `notepad`, `code`). One the system
  doesn't find is "there's no app of that name" (`open`'s "Unable to
  find application named", `ERROR_FILE_NOT_FOUND`), and a listed app's
  path that's gone, that it isn't on disk any more (before `open`, which
  would say it with the whole NSError). So a name that's part of a listed
  app's name opens that one: the unlisted app is reached by its path
  then. `K` shows all about it (see Info), `-` opens `..`
  (`3-`: `../../..`), where a pattern is a level of its own (`Koil.up`,
  `listing::up`): `dir/*` goes to `dir`, on the dir or file there that
  the cursor's entry is in (`src/` of `src/main.rs`), then to the dir
  it's in, `g-` (`:folder`) opens the dir the entry is in, on it (see The
  entry's dir), `[` and `]` back and forward (see Back and forward), `_`
  the scratchpad (see Scratchpad), `!` a shell
  command on the entry (see Shell commands), Tab goes to
  the other editor (`activate`), `g.`,
  `gi` and `gr` toggle `:set hidden`, `gitignore` and `regex` (like the
  buttons), and `gs` and a key sort it (see Sorting). Cmd+S (File > Save,
  named Update in the listing) and `:w` update: only `Space Space` and
  `Space a` apply (`save`), as a `:w` typed out of habit mustn't change
  files.
  Enter in the listing opens the dir or file on its line
  (`listing::target_on_line`: a dir if the name ends with `/`, one named `~`
  as `./~`, as `~` is the home dir, else the file
  its ID points to on disk, even if the line renames it, and so a dir
  renamed or moved here, as it's the same dir, which applying then moves;
  a new file is created first, and a copy made first, see Files); on a
  line without an entry it's vim's Enter.
  Enter in the
  path field (`openPath`, also from insert mode: see `singleLine`) updates
  and goes to the listing, unless the update fails; Shift+Enter there only
  updates, so vim stays in the field. In a file, `Space Space` saves (as
  `:w`: `save`), `!` is Koil's too, and with a path, so are `-`
  (`leaveFile`): back to the listing, on the file's line, a level up, so
  `3-` goes two up from there (`goUp`), `g-`: to its own dir, `_`: the
  scratchpad over the file, and `Space r`, `Space o`, `Space O` and `K`, which take the file,
  as `%` does
  (`entryPath`; in the scratchpad, what `<cfile>` stands for: the entry
  pasted on the cursor's line, or else the path under the cursor, as gf
  takes it, `linkTargetAt`, see Scratchpad). `Space q` lists the user's shortcuts
  (see Shortcuts) everywhere, in visual mode too (`visualCommandKeys`, as
  Space d is in the listing), so
  the list can run one on the selection, and `Space ,` opens Settings
  and `Space j` lists the recent folders (see Recent folders) everywhere
  (normal mode only). Each Space key is an Ex command
  too (in `exCommands`, `Vim.commandKey`), so a shortcut or `-c` can say
  what it does: `:apply` (`:ap`, Space Space), `:confirm apply` (Space a),
  `:undolist` (`:undol`, Space u), `:rm` (Space d), `:reveal` (`:rev`), `:open` (`:o`),
  `:z` (Space j, which takes words: see Recent folders),
  `:shortcuts` (`:sho`), `:settings` (`:sett`, as `:se` is `:set`; with
  arguments, `:set` for the saved settings: see Settings), `:preview`
  (`:pre`, Space p, see Preview), `:quicklook` (`:ql`, Space P), and
  `K`'s, `:info` (`:inf`), and `g-`'s, `:folder` (whole, as `:fo` is
  vim's `:fold`). It looks its keys
  up in `commandKeys` and emits
  `keyCommand` as if they were typed, with no count, so it does what they
  do where vim is (`:apply` in a file saves, and so does `:confirm apply`,
  as Space a isn't a key there), and where they aren't keys it's an error
  ("`:undolist` does nothing here"), which stops a macro or `-c`. They
  take no argument (but `:openwith`'s app and `:z`'s words) and no range
  (but `:rm`), so not from visual mode, where `:` types one. A new Space key gets a command with it. Where Koil's keys aren't
  keys (Space u in a file), or are only normal mode's (Space r in visual
  mode), typing them is an error that says so (see Unknown keys).
  They're only matched at the start of a normal-mode command (so `d-` and
  visual `-` are vim's), with a count; keys that start one and go on
  differently are a bad command (Space l, see Unknown keys), unless they
  go on as a name of vim's (`gg`, `gU`). Shift+Enter is its own token,
  `<S-CR>`, a motion like `<CR>`, and plain `<CR>` everywhere else
  (insert mode, the command line), but in the path field's insert mode,
  which hands it to normal mode.
- **The entry's dir** (`goToEntryDir` in main.qml, `Koil.folderOnLine`,
  `listing::folder_on_line`): `g-` (`:folder`) opens the dir the entry on
  the cursor's line is in, with the cursor on it, as a file found with
  `Space F` had no way to its folder but Finder's: `-` goes to where the
  words looked, on the first dir of the entry's path. So it's for the
  listings with entries of other dirs, what words find and patterns, where
  an entry of the open dir itself goes to that dir's own listing. A dir
  goes to the one it's in too, as Enter opens it. In a dir's listing the
  status line says it's there already: not an error, as a macro or `-c`
  with it is then where it wanted to be.
  - The entry is taken by its name on the line, not where its ID is on
    disk (as Space r does): the update that opens the dir reads the edits,
    so there it's listed as the line has it, renamed, copied, new or moved
    to another dir, and by its name on disk the cursor wouldn't find it.
  - A hidden one turns `:set hidden` on (`Folder::hidden`), as Open in
    Koil does (`showFileDir`), as words that start with a `.` find those
    also while they aren't shown, and its dir's listing would leave it out.
  - From words being typed, it lists them first, as Enter, and takes the
    best, and from the path field it takes the listing's cursor's entry, as
    `-`, but goes to the listing, as the entry is what it's for.
  - It's gone to, not walked to as with Enter and `-` (see Back and
    forward), so `[` always comes back to what was found, and the dir
    counts as a recent folder.
  - In a file it's the file's dir, on it (`showFileDir`), where `-` goes
    back to the listing it was opened from, which can be what words found;
    in a zip, the zip's dir, as Space r shows the zip. In the scratchpad
    it's that of the entry pasted on the line, or of the path under the
    cursor (`entryPath`). Unsaved changes are asked about first
    (`askToSave`), as for a drop.
- **Preview** (`PreviewPane.qml`; `:h preview`): `Space p` (`:preview`,
  View > Preview) shows a pane right of the listing and the scratchpad,
  under the path field, with what the entry on the cursor's line is,
  where it is on disk, as `Space r` takes it (`entryOnDisk`; the open
  dir from the path field), as `Koil.readPreview` reads it (preview.rs),
  on a thread of its own, as a file can be on a share slow to answer, or
  a folder big, which `previewRead` gives (only the answer for the path
  the pane waits for, `previewRequest`: one read before the cursor moved
  on is dropped; what the pane showed stays while it's read, unless that
  takes 300 ms, `previewLoadTimer`, as another entry's would mislead).
  One that nobody waits for any more is stopped (`preview_stop`, which
  `read` looks at between what may take long, and koil-core for each entry
  of a folder, `Koil::open_until`), and of those asked for while
  `PREVIEWS` (4) are read, only the last is (`Newest`), so they don't pile
  up, each share's apart, as what waits for its server can't be stopped:
  24 folders of 40,000 files gone past took 100 threads and 3 s (a debug
  build). It shows:
  - A text file (`Kind::Text`), as Koil would open it (UTF-8, or UTF-16
    after a BOM, see Files; no NUL, which no text has): its first 300
    lines (64 KB read at most, cut short where a character is, which
    isn't taken for a file that isn't text; each line its first 500
    characters, as a minified file's one line would have Qt lay out all
    of it), from the top, in the editor's font a little smaller (85%),
    its tab stops every 4 columns, as the editor's, colored as a file is
    (`setTextColors`, with `:set syntax`), long lines wrapped with `:set
    wrap`. Rather than Quick Look's thumbnail of it, a page whose text
    can't be read at a pane's size (and Windows has none). It doesn't
    scroll: the pane never takes the keys, which are the listing's, and
    opening the file is `Enter`, with `-` back on its line; the wheel
    would scroll only what's read. An SVG, an RTF, a PDF, PostScript or
    Illustrator's file can be text, but its picture shows it better
    (`PICTURES`): its thumbnail, or its text if it has none (an SVG on
    Windows without a provider for it). Empty, it says so.
  - A folder (`Kind::Folder`): its entries as its listing would have
    them, with the listing's settings (hidden entries, what git ignores,
    the sort, see Sorting), from a `koil_core::Koil` of its own, so as on
    disk, without the changes in Koil's listings: its first 300 lines,
    each its icon, two spaces and its name (`listing::icon`, `slashed`),
    colored as the listing (`setListingColors`), and under them how many
    it has ("1,234 items"). Empty, it says so. A link to one is one.
  - A zip (`Kind::Archive`, `archive`, with archive.rs, as Enter on it
    opens it: see Zips), by how it starts rather than its
    name, so a `.jar` or a `.mcpack` too: its entries as a folder's, with
    the listing's dirs first, read from its index alone (the `zip` crate,
    which the web's export has anyway), so nothing is unpacked, however
    big. Those at its top, or if that's only a dir, as many zips have,
    those in the deepest dir all of it is in (`common_dir`), which the
    line under them says, as before each name, a long one left no room
    for the names: "22 files, 268 MB unpacked, in app/". All of them, also
    hidden ones, but not macOS's `__MACOSX/`. A name is shown on one
    line, what can't be seen in it as `\u{fffd}` (`visible`). Not a
    document or a drawing that is a zip inside (`DOCUMENTS`: a `.docx`, an
    `.epub`), which nobody opens as one: its picture, or else its details,
    as one that's broken. Other archives have their details: 7z and RAR
    would each need a reader of its own, and a tar has no index, so a
    `.tar.gz` would be unpacked to be listed.
  - What isn't downloaded (`Preview::online`, cloud.rs), in iCloud Drive,
    Google Drive or OneDrive, as reading it would download it: its
    details, as of a file without a thumbnail, but only what the disk has,
    its type by its extension, its size and when it was modified, and
    "Status: Not downloaded". Told by its flags (macOS's `SF_DATALESS`; on
    Windows the attributes of one that's recalled, tried with OneDrive), also a
    folder's, whose entries would be fetched to be listed (OneDrive has
    them all here, and none of its folders has the attribute; other clouds
    may not, tried with one made for it, by Windows' Cloud Files API).
    Finding still reads them, as it looks for names. The system isn't
    asked about it either, as it reads a sound to say what it knows of it.
    Nor for a thumbnail or an icon, though of the one file tried (a small
    PNG in iCloud Drive) Quick Look gave both without downloading it, the
    thumbnail its real picture, in 60 ms: whether it does of any other, as
    one it never made a thumbnail of, isn't known. So it has the
    listing's icon, and `PreviewPane.show` sets its properties so that no
    picture of it is asked for halfway. And the thread that reads previews
    is one where reading downloads nothing (`never_download`, macOS's
    `setiopolicy_np`), but fails: apps are let to, though the man page says
    that the system's default is off (`getiopolicy_np` says it's on in one
    opened as Finder does, and in a shell). Tried in iCloud Drive: the pane,
    `K` and Space P left a file and a folder not downloaded, a read on such
    a thread failed (`EDEADLK`), and Space o downloaded the file, as it's
    asked to. With `:set gitignore`, koil-core reads a folder's
    `.gitignore` (and those of the folders it's in, and `.git/info/exclude`)
    on threads of its own, which that isn't for, so if one isn't
    downloaded, the folder is shown with what git ignores
    (`ignores_online`), also on Windows.
  - A pipe, a socket or a device (`Kind::None`), which reading could
    wait on forever: "No preview", or what can't be read, which says why
    ("Can't read it: …").
  - Else (`Kind::Picture`), the system's thumbnail of it, as Finder
    makes them, rather than Qt's image plugins decoding it. Those cover
    more (a camera's RAW, HEIC, PSD, a video's frame, a PDF's first
    page, what an app's Quick Look extension makes), turn a photo
    upright as its EXIF says, and convert its colors (an iPhone's
    Display P3) to sRGB, which Qt Quick draws in; the system keeps them,
    so going back to a file shows it at once, and makes them in
    processes of its own, so a broken file can't break Koil; and the
    bundles leave Qt's image plugins out (see macOS). Not a setting:
    Qt's way would only be worse. It's an `Image` of
    `image://thumbnail/` and the path (encoded, as `#` and `?` would end
    it), from native.cpp's `ThumbnailProvider`, an async image provider
    the engine gets before any window (`useThumbnails`, lib.rs): on
    macOS, Quick Look's `QLThumbnailGenerator` (finder_mac.mm's
    `makeThumbnail`: a thumbnail only, not the file's icon, which it
    gives a folder; its `CGImage` drawn into a `QImage` in sRGB); on
    Windows, the shell's, as Explorer has them (apps_win.cpp's
    `makeThumbnail`: `IShellItemImageFactory::GetImage` with
    `SIIGBF_THUMBNAILONLY`, so a text, which has only an icon, has none,
    and no `SIIGBF_SCALEUP`, so a small picture stays small, on threads
    of its own, each in COM's apartment; a folder has none, though
    Explorer shows its files peeking out of it, as on macOS; what covers
    which types is what's installed: HEIC and RAW need Microsoft's Store
    extensions, a PDF a reader that makes them, as in Explorer). Its
    `HBITMAP` is read top down (`GetDIBits`) into a `QImage`, whose
    alpha is premultiplied if it has one (a PNG's), opaque if it's all 0
    (a photo's, which would be clear), or straight if a color is over it
    (as some providers make it). Tried with a JPG, an MP4's frame and a
    half-clear PNG (its colors and alpha right, a small one not made
    bigger). The shell takes no `\\?\` path (`SHCreateItemFromParsingName`
    fails with `E_INVALIDARG`), so a share's has none (see Shares).
    The shell makes them in a process of its own, one for all programs
    (`dllhost.exe`), and once that hangs, which it did in a test, for a
    reason that isn't known, `GetImage` never returns, for any file. So
    nothing waits for the threads it's asked on (`shellThreads`, 4 at most,
    in a pool that's never deleted): Qt waits for its own pool's as it
    quits, so Koil's process stayed, without a window. And a sound's cover,
    asked for on one of the 4 threads that read previews, is waited for 2 s
    (`hasCover`), and not at all while another is late: four sounds took
    all of them, and nothing was previewed any more until Koil restarted.
    Elsewhere (Linux, whose desktops share no one way to make
    thumbnails), `QImageReader` on Qt's thread pool, read no bigger than
    shown, and upright, so it has what its Qt's plugins read. It's made
    on a thread, and dropped when the cursor moves on (`cancel`), so a
    slow file (a RAW, a share whose server stopped answering) never
    holds the window. The response may finish on any thread, also after
    Qt deleted it, so what it made is kept apart under a mutex, and
    `finished` is queued on its thread: Qt has it even if the thumbnail
    came before it had the response. No thumbnail is an empty
    image, not an error, which Qt writes to the console for every one:
    the pane shows its details. The thumbnail is made for the pane's
    size (`sourceSize`, in steps of 128, so a window resized by dragging
    makes it again only now and then; Qt multiplies it by the screen's
    ratio for an image provider), and shown no bigger than it is, so a
    small picture stays small; the last one stays until the next is made
    (`retainWhileLoading`), and none is cached (`cache: false`), as the
    file can change on disk, and the system's cache knows.
  - A file that has no thumbnail, as most do on Windows (a program, a
    sound, an installer), where the pane said only "No preview": its
    icon, its name and its details (`Preview::details`; `showsDetails`).
    The icon is the system's, as Explorer or Finder shows it (`image://icon/`,
    the same provider: `SIIGBF_ICONONLY`, Quick Look's icon
    representation), or where it has none (Linux, a share on Windows) the
    listing's. The details are its type, size and when it was modified,
    and what the system knows of it besides (`fileProperties`, a
    `preview::Properties` as JSON): the type as Explorer's Type column has
    it (`SHGetFileInfo`), Finder's Kind (`NSURLLocalizedTypeDescriptionKey`)
    or the MIME type's description on Linux, else by the extension; and
    only on Windows, from its property store, a program's description,
    company and version, and a sound's title, artist, album, length and bit
    rate. An installer's (`.msi`) title is always "Installation
    Database", so its subject is the description and its author the
    company. They're read with the preview, on its thread, before it's
    known whether there's a thumbnail, so they come at once with the icon,
    which takes some 5 to 30 ms, so not of a photo or a video (by its
    perceived type), which would wait for nothing. On macOS a link's are
    those of what it links to, as is its icon (`followed`): of
    `/Applications/Safari.app`, a link, Quick Look's icon was some
    document's, and its type "Alias".
  - A sound on macOS (`public.audio`) and Windows (by its perceived type)
    has its details whether or not it has a thumbnail
    (`Preview::detailed`). A cover is shown in place of the icon, twice as
    big (`Preview::cover`), still as the system's thumbnail, so it's
    decoded outside Koil. On Windows a sound has one only if it has a
    cover, so it's asked for to know (the shell keeps it; tried with an MP3,
    in some 20 ms, 200 the first time). On macOS Quick Look has one of every
    sound, a gray note unless it finds a cover, so that's asked of
    AVFoundation, which finds one just where Quick Look does (an MP3's, an
    M4A's, an AIFF's, but not a FLAC's). Its title, artist, album and
    length on macOS are AudioToolbox's (`AudioFile`), which reads them of
    more kinds than AVFoundation (a FLAC, an Ogg), in a few ms; but an
    MP3's and a raw AAC's length AVFoundation's, as AudioToolbox guesses it
    by the first packets if the file doesn't say it (61 s of 77), and the
    other way round for an Ogg (67.6 s of 65). Its bit rate is its bytes by
    its length, and on Windows too where the system says none (an Opus) or
    more than the file has (an Ogg's is what it unpacks to, 706 kbps of
    14; `bits_a_second`).
  - An app on macOS, which is a folder, has its details rather than its
    entries (only `Contents/`): its version and copyright, as Finder's Get
    Info has them, and its size. It's one if it's called `.app` and has an
    `Info.plist` (`Properties::app`), which is read anew each time, as
    NSBundle keeps what it read, so an app updated meanwhile would have its
    old version. Its size is counted as K's is (`with_size`, with a `Sizes`
    of its own, see Dir sizes), unless the listing has it: Spotlight has it
    at once (`kMDItemFSSize`), but not every app's (none of Google Drive
    and iMovie), nor always as it is now (Chrome's was 2% off). Most are
    counted within `SIZE_WAIT`; a bigger one (iMovie's 55,000 files take
    0.6 s) says "Counting..." at first, and `previewRead` gets it twice. It
    stops once the pane shows something else (`previews`, `stopPreview`).
    `Enter` still opens the folder.
  - The pane follows the cursor as K's box does (`followCursor`:
    `followPreview`, by `infoSpot`, also after `showListing`, as another
    dir can have the cursor where it was), 50 ms after it stops
    (`previewTimer`), so holding `j` reads the listing
    (`Koil.pathOnLine` parses all of it) and the entry only once. A
    line without an entry on disk says why (a new one's "No entry on
    this line"), but not the scratchpad's, where each line of text would
    be vim's E447.
  - It's there while `root.preview` is, per window, which none has as it
    opens: not saved, as a pane takes room from the listing that nobody
    asked it for. Hidden in a file, it lets what it showed go, and shows
    the cursor's entry again once the window settles (`resetPreview`,
    called later, as from the scratchpad to the listing it's neither for
    a moment).
  - It takes `:set previewwidth` (`pvw`, Koil's, as vim's
    `previewheight` is its preview window's) percent of the window's
    width, 10 to 90, 40 at first, as far as `paneWidth` lets it: never
    under 150 pixels, nor leaving the listing under 200 (at zoom 1),
    unless the window is too narrow for both, which halves it. A saved
    vim setting, as the font size is (see Settings): `:set pvw=30` is
    this window's until it closes, `:set pvw&` goes back to the saved
    width, and `:settings pvw=30` and `:settings pvw&` (Koil's 40) save
    it, as Settings' Preview width does (a − value + of 5% steps, the
    font size's `NumberSetting`), whose reset button is the one a user
    who knows no vim finds. Its edge drags (a `MouseArea` 6 pixels wide,
    in the pane, clear of the listing's scroll bar, the edge in the
    accent's color while the pointer is on it): it asks for the width
    that keeps where it was grabbed under the pointer
    (`widthRequested`), which `resizePreview` makes this window's, to a
    tenth of a percent (whole percents would move it in steps of up to
    18 pixels: `:set` shows it with a decimal then), and letting go
    saves it and uses it in every window, as Settings does
    (`changeSetting`), only after a drag, as a click would save a width
    `:set` changed for a while; a double-click puts back Koil's 40%,
    saved. Not on the web, which has no threads (nor the key, the menu
    item or the setting).
  - `Space P` (`:quicklook`, `:ql`, File > Quick Look, on macOS Finder's
    Cmd+Y, which `menuShortcuts` keeps from the user's shortcuts; in a
    file the file and in the scratchpad as `Space r` takes it; a key
    only on macOS and Windows, `hasQuickLook`) shows the entry in full,
    for what a picture in the pane can't do: play a video, page through
    a PDF, zoom, full screen (`System.quickLook`, which says why it
    can't). On macOS in Quick Look's panel, as Finder's Space does.
    `Space P` again, `Esc` (`highlightsCleared`) or `Space` alone closes
    it, as do its own button and, once it has the keys, its Esc and
    Space. `Space` closes it at once, as in Finder, rather than waiting
    for the key after it (Space j would list the recent folders):
    main.qml's `quickLookKey`, which vim asks first about a key typed in
    normal mode with nothing typed before it (`Vim.keyFilter`, in
    `handleKey`, so not a macro's, nor a motion's, as `d` Space). The
    `P` of a `Space P` that closes it that way is dropped, if it comes
    within a second, as it would paste. It counts as closed as soon as
    it's asked to close, not once it's gone (`wanted`), so a second
    Space isn't taken too. It follows the cursor at once, as Finder's
    follows the selection (`followQuickLook`, by `infoSpot`), as Koil
    keeps the keys: the panel takes them as it shows (also as it's
    drawn, after `quickLook` returns), so finder_mac.mm's `keepKeysFrom`
    gives them back to the main window whenever it becomes key, but for
    a click on it: then it keeps them, to scroll a PDF, and a key it
    doesn't take goes back with them (`previewPanel:handleEvent:`;
    untried with a real click). It's `QLPreviewPanel`, in Koil's process
    (Quartz), not `qlmanage -p`, a debugging tool in a process of its
    own, which takes the keys and shows one file until it's closed. The
    panel takes a data source only from its controller, an object in the
    key window's responder chain that answers
    `acceptsPreviewPanelControl:`, which it asks only once it's shown
    (`updateController` after `orderFront:`); not the app (a category on
    NSApplication was never asked), so `controlQuickLookFrom` adds the
    three methods to Qt's window class (`QNSWindow`) as Koil runs. Its
    reload of what it shows comes a moment later. Whether it's open is
    asked each time (`System.quickLookShown`), as its own keys close it.
    On Windows, in PowerToys' Peek or QuickLook (QL-Win), whichever goes
    first if it's installed, else the other. The previewer setting says
    which (Settings' Quick Look app, `:set previewer`, only there:
    `hasPreviewer`; `peek_first`): `peek`, `quicklook` or `auto`, its
    default, the one the user seems to use: QuickLook if it's running
    (`quicklook_running`, by the mutex it holds), else Peek if it's on,
    else QuickLook. With both on, it's QuickLook, as it's installed for
    this alone, while Peek comes with PowerToys, on unless it's turned
    off, and as QuickLook follows the cursor and leaves Koil the keys.
    Peek is on (`peek_on`) if PowerToys is running, by the
    mutex its runner holds (`powertoys_running`; by session, so not
    another user's), and its settings
    (`%LOCALAPPDATA%\Microsoft\PowerToys\settings.json`, wherever it's
    installed) don't have `enabled.Peek` off (`peek_enabled`), read at each
    Space P, as it can be turned off meanwhile. One that's off is still
    used where there's no QuickLook, as its program is there to start
    (untried with it off). Each is the first installed of system.rs's `previewers` (`Places`: Peek in
    `%LOCALAPPDATA%\PowerToys\WinUI3Apps`, a per-user install's, then
    `%ProgramFiles%`'s, as PowerToys' installer has them, then where the
    list of installed programs says it put it, then Scoop's, then
    QuickLook's in `%LOCALAPPDATA%\Programs\QuickLook`, `%ProgramFiles%`
    and Scoop's), or a message that says to install one. QuickLook works
    as Quick Look's panel does on macOS (`show_in_quicklook`): its window
    opens without taking the keys (`ShowActivated="False"`), so it follows
    the cursor, and `Space`, `Esc` or `Space P` closes it, by the same
    main.qml code (see QuickLook's window below). Peek is started with the
    path (`peek`), takes the keys (its Esc closes it) and can't be told to
    show another, so it doesn't follow, and `quickLookShown` is never true
    for it. Peek shows a file it's given
    only from PowerToys 0.96 on (PowerToys' #38754, `PEEK_SHOWS_PATHS`):
    an older one (tried with 0.93) takes the path for nothing and runs on
    without a window, waiting for its shortcut, so Space P did nothing
    and left it running. So `previewer` passes over a Peek whose file
    says it's older (`file_version`, its version resource, as
    Explorer's Details show it), and says to update PowerToys if that's
    all there is. Tried with Peek 0.99.1, also on a path with spaces and
    accents. PowerToys from the Microsoft Store is its per-user installer
    (winget's `XP89DCGQ3K6VLD` is an `exe`, PowerToysUserSetup from
    GitHub), so it's in `%LOCALAPPDATA%`, as winget's is too (unless
    `--scope machine`). The installer's `InstallFolder=` (overridable, in
    its `PowerToys.wxs`) puts it anywhere, which it says as its
    `InstallLocation` in the list of installed programs (the Uninstall
    key, HKCU's and HKLM's): `powertoys_locations` reads those named
    `PowerToys…` (`POWERTOYS_NAME`), but not one in another user's
    profile (`own_install`), which HKLM's had here (another user's
    per-user 0.93). Microsoft's install page says a per-user install is
    in `%LOCALAPPDATA%\Programs`, but the installer's source and that
    install have it in `%LOCALAPPDATA%\PowerToys`. Scoop (its Extras)
    unpacks PowerToys' installer and QuickLook's zip into its own
    `apps\<app>\current` (`scoop_dir`: `%SCOOP%`, else `scoop` in the
    user's profile). QuickLook from the Microsoft Store is a package in
    `WindowsApps`, with no command of its own (no alias on the PATH), but
    it starts with Windows (a startup task), and any QuickLook running
    listens on a pipe of the user's, `QuickLook.App.Pipe.<SID>` (`user_sid`:
    another user's runs too, with a pipe of its own), which its own
    `QuickLook.exe path` sends `QuickLook.App.PipeMessages.Toggle|path` to.
    So when Peek isn't there, or isn't first, Koil tells that one first
    (`tell_quicklook`, which covers a copy unzipped anywhere too), then
    starts (`start_quicklook`) a QuickLook found as above, with
    `/autorun`, as it starts with Windows, for no notification that it
    did, or else the Store's, if its package is
    installed (`package_installed`, by its family name,
    `QUICKLOOK_PACKAGE`), as its Start menu item does (`explorer
    shell:AppsFolder\…!Main`), and tells it once it listens, on a thread
    (`await_quicklook`; the Store's listened after some 4 s), what to show
    by then, as the cursor may have moved, or it was closed again. Not if
    one runs that doesn't listen yet (by the mutex it holds,
    `QuickLook.App.Mutex`), as a second one only says in a box that it's
    already running: then it just waits for it. Its pipe's `Quit` left it
    running without its pipe: Koil never sends it. Nothing elsewhere
    (Linux, the web).
  - **QuickLook's window** (Windows, from its source, 4.6.0's
    `PipeServerManager` and `ViewWindowManager`): Koil sends it `Invoke`,
    which opens its window or shows another file in it, and `Close`
    (`quicklook_message`). Not `Toggle`, which closes it if it shows that
    file, nor `Switch`, which does nothing until it's open, and would take
    the place of an `Invoke` it didn't get to yet, as any message does:
    so holding `j` shows only the last one. What Koil has it show is in
    `QUICKLOOK`, one for every window of Koil's, as the panel is on macOS.
    Its pipe has no buffer, so what's written waits until QuickLook reads
    it, which it does at once, but one that hangs (or is suspended) never
    does, and Koil's window waited with it for good. So `tell` gives up
    after a second (`QUICKLOOK_READS`, an overlapped write), and the status
    line says that QuickLook doesn't answer. Tried with a stand-in that
    never reads, and one that takes 3 s.
    Its pipe only listens, so whether it's open, which its own button and
    keys can close, is whether its process (the pipe's server's) has a
    visible window titled `QuickLook…` (`quicklook_visible`), asked only
    while Koil has it open, or whether it's opening: for 5 s
    (`QUICKLOOK_OPENS`), as it doesn't show some files, by its settings,
    and until it showed once, which a thread waits for
    (`await_quicklook_window`): without it, closing it there before Koil
    asked left it "opening", and the next `j` opened it again. A window
    pinned in it ("Prevent closing") stays, and counts as open: the cursor
    then opens another. Its own key hook takes Space, Esc and the arrows
    only in Explorer and its own window, so it doesn't see Koil's. A click
    on Koil puts Koil over it, unless its "Stay on top" is on. As Koil
    quits, it's closed (the end of `run`: by `aboutToQuit`, the last
    window's QML was gone, and it stayed). Tried with the Store's 4.6.0
    running, posting keys to Koil's window: following, all three ways to
    close it, its own button, and quitting. Starting it was tried only with
    a stand-in that had the mutex and listened 4 s later (and, before it
    followed, with the Store's); `/autorun` is untried.
- **Update** (`updateListing`): koil reads the entries with the settings they
  were shown with, then takes vim's `:set hidden/gitignore/regex`, then opens
  the Enter/`-` target, else the path field's path if it changed, or if
  the pattern open was read as a glob and `:set regex` is on, or the other
  way round
  (`listing::rereads`): koil-core keeps a pattern as it was read when only
  the settings change, so `gr` left a regex written as a glob a glob,
  matching nothing, and Enter didn't open it again, as it hadn't changed
  (`takeSettings` reads it again too). `:set` while a file is open
  reaches koil only once a listing is shown: `Koil.open` (back to a file's
  dir, a folder opened) opens with the settings (koil-core's `open_with`,
  so what was open isn't read again for them first), and `showListing`
  of a new listing (`moved`, which no text of the one before is read
  into: `-` back to it) has koil take them (`Koil.takeSettings`), else it
  came back unsorted and without hidden entries, as vim said otherwise.
  The field is read with the listing
  wherever the update comes from, so a path typed there and left without
  Enter is opened by the next update. koil-core does all of it as one step
  (`Koil::update_and_open`), so if opening fails, koil stays as it was, since
  the listing isn't shown again: koil keeping the new settings would read the
  shown listing as missing what they show (`g.` with a bad path, then fixing
  it, deleted every hidden entry).
  The listing is then shown again. If what's shown stayed the same (same
  dir and pattern, same hidden/gitignore: koil's `Updated::moved` is
  false), the new text replaces
  the old as one vim change (`vim.replaceText`, which changes only the span
  that differs), so `u` can take it back: Koil reads the buffer as a whole
  each time, so undoing to an earlier listing of the same view is safe. But
  what an update moved out of the listing (`a` renamed to `dir/a`, a new
  `dir/x`) isn't in the text after it, and is pending elsewhere, as another
  listing's changes are, so an older text with `a` in it made that a copy.
  So each text has what was pending elsewhere with it (`keepBase` and
  `koilAtText` in main.qml): koil-core keeps that after each update
  (`Koil.keepElsewhere`, a number), vim has the number with its undo step
  (`Vim.base`), and Koil goes back to it before it reads the text again.
  In a folder that's deleted in the listing above, what was changed in it
  before stays readable, and so does what `u` brings back of it (koil-core
  keeps what an update took out: `Koil::keep_taken_out`), where something
  new is an error: that was one too, and with nothing older to undo to, the
  folder couldn't be left.
  Deleting the line of a new dir takes back what goes in it.
  Otherwise vim starts over (`vim.reset`): undo must never bring back
  another view's entries, which Koil would read as this one's (missing
  hidden entries would be deleted, other dirs' IDs moved here). `from` puts
  the cursor on the dir `-` came from. Whenever the same location is shown
  again (the same listing, or other entries of it: `:set hidden`,
  `gitignore`, a sort), the cursor stays on the same line (`listingSpot`),
  even if the update moved its entry (a rename or a new entry goes where
  it sorts), at the same column and the same place in the view.
- **Colors** (`setListingColors` in native.cpp): a `QSyntaxHighlighter` on
  the editor's document colors each line's icon (colors from devicons,
  gathered from every listing shown, `iconColors`, dark or light by theme)
  and a name up to its last `/` (`theme.directory`: a dir's whole name,
  and the dirs of a pattern's path, `src/` of `src/main.rs`). It's
  text-based, so it follows
  edits. A pending entry's icon (one applying would change: new, or at a
  path that isn't its ID's on disk, so renamed, copied or moved here;
  `listing::pending_lines`, from `Koil::is_pending`) is pure white in a dark theme and
  pure black in a light one (`PENDING_COLOR`, sent as `pendingColor`), and
  `listing::apart` moves devicons' colors that come within `APART` of those
  (its white icons, like `vercel.json`'s) a fifth away. The name of a file
  that can be run (any execute permission, as `ls` and eza color it; a
  file, not a dir nor a link to one: `listing::looks`, read at each render
  and sync, on threads (see Big dirs), as koil-core keeps no permissions; a `chmod`, from Koil's `:!`
  or anywhere, has the watcher sync, see Changes on disk, and the sync
  colors the lines again, though it changes none; none on Windows) is
  green (`theme.infoColor("execute")`, K's `x`), after the dirs it's in,
  wherever its line is moved or copied, as it's the same file (by its ID,
  in `KoilRust::executables`). main.qml finds the
  pending lines and those after every edit of the listing (`updatePendingLines`, with
  `Qt.callLater`: halfway through vim's `replaceRange` its hidden text isn't
  up to date, and coloring is a text change to Qt, which would make
  `trackEdit` shift the hidden text again; `listing::pending_lines`, as `{
  pending, executable }`), and the highlighter colors those
  lines (`setEntryLines`): every line last colored
  otherwise (`ColoredAs`, its block's user data), not only those that were
  pending, as Qt colors a line as an edit reaches it, with the pending
  lines it has then, and vim's edit is a remove and an insert, between
  which lines have other numbers (a `:s` preview left a file's icon
  white). The highlighter is found by object name
  (no moc for native.cpp). Highlighting counts as a text change to Qt, so
  Editor.qml only emits `edited` when the text
  really changed (see `latest` under Long texts), and `trackEdit` returns
  at once. Coloring again goes through `recolor`: only the lines whose
  pending state changed,
  nothing if the colors are the same, and as one edit, with layout off for
  more than a few lines (`QSyntaxHighlighter` lays the document out after
  each line, so coloring a 3000-line listing again took a second, and `-`
  out of it two). The path field's document has one too
  (`setPathColors`, `isPath`): all of it in `theme.directory`, and if the
  path has a pattern, `pathSyntax` gives it in the text's color, so it's
  told apart from the dirs before it (`dir/*`), and its parts over that
  (`listing::path_syntax`: from where `Koil::read_location` says the
  pattern starts, after the longest existing dir, at the first part with a
  special character that isn't quoted; a regex's, `regex_parts`, with
  `:set regex`, which the next update reads it with, else a glob's,
  `glob_parts`), in `theme.patternColors`. A regex is koil-core's, which
  can look around and back (`,*(?<!\.min)\.js`, `(,+)/\1\.rs`, see its
  CLAUDE.md), so `(?<!`, `(?<=`, `(?=`, `(?!` and `(?>` are a `group` each
  (what they look for is colored as the rest), `a++` one `quantifier` and
  `\k<name>` one `escape`.
- **Clipboard**: the `"+` data carries `session`, random per run; another
  Koil's hidden texts (IDs, which mean other paths there) are dropped on
  paste, so its lines become new entries rather than copies of whatever has
  that ID here (and what other apps copied has its line breaks made
  `\n`s, see Line ends in docs/files.md); but not those of a zip's entries, which say where they are
  (see Zips). On the web the system clipboard is the browser's, which Qt
  learns of only from its paste event (Cmd+V, which so pastes what was
  copied elsewhere), so `"+p` pasted what was copied before that: there
  (`Vim.asyncClipboard`) a key that reads `"+` or `"*` (the `+` or `*`
  after a `"`, which is only a register's name there, or `:reg`'s Enter;
  `readsClipboard`) is held, with the keys typed after it
  (`clipboardKeys`; Esc or Ctrl-C drops them), while `clipboardWanted`
  has web.cpp's `readWebClipboard` ask the browser
  (`navigator.clipboard.readText`, which may ask the user first: Chrome
  once, Firefox and Safari with a Paste button each time); then
  `clipboardRead` runs them (`clipboardReady`) with what it gave
  (`freshClipboard`, which `getRegister` takes over Qt's, unless it's the
  text Koil copied last, whose data has its entries), or, if it couldn't,
  with Koil's own, saying why. A macro's keys aren't held.
- **Pasted files**: files copied in Finder or Explorer paste in the listing
  as lines, as if they were yanked where they are: their icons hide IDs
  Koil gives them (`Koil::ids_for`, as for what's pasted from a zip), so
  they can be renamed, `u` takes them back, and applying copies them, and
  leaves them where they are, but for those to be moved (see Moved files).
  `Vim.clipboardFiles` (`copiedFiles` in main.qml) gives
  the lines (`listing::copy_lines`) wherever `"+` pastes
  (`clipboardToPaste`), and only there: `:reg`, the command line, the path
  field, a file and the scratchpad have the text the other app gave with
  them, their names. A path is made the one koil has for the file
  (`pasted::as_on_disk`), as another would be another entry: its dir as
  koil reads it (no symlinks), and on macOS a name with accents as its dir
  has it, found by the file's number, as it comes written another way. The
  paths come from `System.clipboardFiles`: on Windows Qt's, on macOS
  AppKit's (`clipboardFiles` in finder_mac.mm), as on a busy computer Qt
  gave 2 or 4 of 5 files now and then, and went on so. One that can't be
  read (gone since: Finder's say which file by its number) is "", and then
  nothing is pasted, and the status line says so, rather than paste the
  others.
- **Moved files**: Cmd+Option+V, Finder's Move Item Here, pastes the
  clipboard's lines in the listing so that applying moves their entries
  here (`clipboardToMove` in Vim.qml, `Vim.moveLines`), wherever Cmd+V
  pastes: files copied in Finder, which has no cut for them, and entries
  yanked in Koil. In Explorer files are cut, and then every paste of them
  moves them (`copiedFiles`), as there: it puts a DROPEFFECT beside them
  (`clipboardCut` in native.cpp), and one that can't be read is a copy.
  Once an apply moved all of them, the clipboard is emptied, as Explorer
  does (`all_moved`, in `Koil.apply`), as it says where they were; Finder's
  says which files they are, wherever they go.
  What's moved is in the text, as all else: `listing::moving_lines` gives
  the icons IDs that say so (koil-core's `Id::moving`), so `u`, a yank or
  a Cmd+V of the same files next mean what they say. An entry cut in Koil
  (`dd`) is gone from its own listing, and pasting its line (a plain ID)
  puts it here, so without the line it's deleted. That's not for files that
  only came from another app: with a plain ID and the source deleted, `dd`
  of a line just pasted would have trashed the file in its folder. A
  moving ID's file only goes while a line has that ID, and else stays
  where it was (unless something else was put there since, which replaces
  it, and the apply lists its TRASH). A line of what's in the open dir
  already is left out, and the status line says so ("`x` is already
  here"), as Finder and Explorer do nothing then, where a copy is a line
  to rename. What has no ID (a zip's entries, text) pastes as with Cmd+V.
  The key is one of `menuShortcuts`, so no shortcut can have it, and does
  nothing outside the listing.
- **Big dirs** (`target/debug/deps`, 260,000 files): opening one froze
  Koil for half a minute. macOS keeps fewer vnodes than that
  (`kern.maxvnodes`, 119,687 here), so every stat of its entries reads the
  dir again (10 µs each, however often it's done: 2.5 s for all of them),
  and each pass over them counts. koil-core's walk reads what's at each
  once, after the walk, on as many threads as there are cores
  (`seen_at`: the walk reads a dir's own entries on one thread), its
  `listing` takes whether each is a dir from that (`is_dir_at`, where it
  asked the disk again), and sorts a dir's own paths as bytes, the order
  of their parts (by parts it took most of a second); the icons ask
  nothing (see The listing); `looks` reads each on threads (`read_all`:
  four were as fast as more, and a thread for fewer than a thousand is
  slower). Parallel stats of one dir contend, so the walk's still takes
  1.5 to 2 s, and `looks` a second more, as Koil reads each file's mode
  itself (see Colors); on Windows, where asking takes some 50 us a file, it
  reads the dir once more instead, which says what each is (`look_at_all`):
  asked for each, that was half of a sync (2 s for 200,000 files). Koil
  started on it in 30 s, now in 10, and
  entering it from its dir took 14 s, now 8 (a release build): `update`
  3 s, `render` 2 s, `JSON.parse` 0.3 s, `setText` 1.1 s (it was 7, all
  but a little of it Qt laying out each line, which only the lines in
  view are now: see Measured lines), then `checkListing` 0.8 s and
  `updatePendingLines` 0.5 s. A `:%s` of every line took 23 s, and the
  `check` after it over a minute, as koil-core asks the disk about each
  new name. Typing there took 0.4 s a letter, nearly all of it finding the
  pending lines anew at each (all the text and hidden text, as JSON): from
  `longListing` (5,000) entries on, that's done with the check, once the
  edits stop (`checkTimer`), and the hidden text's JSON is kept while it's
  the same (`hiddenJson`).
- **Names a line can't have**: Qt's `TextArea` ends a line at a `\r`,
  U+2028 or U+2029 too, takes a `\r` and the line break after it for one,
  and gives a no-break space back as a space, and `parse` trims a name. So
  a folder with an icon of its own, whose hidden file is `Icon\r`, had
  every entry after it a character off: no icon of theirs hid an ID, and
  opening the folder left all of them deleted, and made anew, empty, for
  the next apply. A no-break space (common in names from the web) or a
  space at an edge was a rename to the name without it. Now koil-core's
  `shown_name` puts `␣` in place of such a space, and `�` of a line break
  or what isn't Unicode, in the text, the messages and the confirmations
  (`show_path`, `shown_in`), and `Koil::read_shown` reads each line's back
  by its ID (read its CLAUDE.md, `Entry`), so one that's edited keeps the
  others. `Rendered.names` has the names as they are. The path field and
  the location have the open dir so too (`show_location`), which koil reads
  back (`Koil::path_shown`): as it was, it wasn't the field's any more, so
  each update looked for another dir. `␣` rather than a space that looks
  the same, as `/a b` doesn't find it.
- **Paths that aren't Unicode** (only on Linux, or a malformed name on
  Windows; macOS keeps only UTF-8 names): a name shows with `�`
  (see Names a line can't have), so an unchanged line isn't a rename (`MOVE
  a� -> a�`, which applying made). QML's strings can't hold one, so Koil's JSON gives QML only
  strings, and where it would act on such a path (Enter, gf, Space r,
  Space o, Space O, a shell command's `%` or `<cfile>` on an entry) it
  says it can't
  (`listing::unicode`: `Target::Error`, the `message` of `{ path, message }`
  and `{ paths, message }`), rather than give another path; a dir's name
  is the same (the dir can't be entered). koil-core's types that QML hands
  back (a question's `Conflict`s) and the undo history's file keep it, as
  koil-core keeps paths in JSON (`serde_path`); serde's own `Path` fails on
  it, which made `to_json`'s `expect` abort Koil.
