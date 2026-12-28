# Vim's commands

- **Visual block** (`visualBlock`): the editor's selection can't be a block, so
  it's cleared and Editor.qml draws `vim.blockSpans()` (the lines in
  view: all of a 100,000-line block took a second a key). Columns count
  characters, and `wantCol === Infinity` (after `$`, till `o` or `O`) makes
  the block reach every line end. `I`/`A`/`c` put an extra cursor on each
  other line; `blockHome` makes Esc remove them and go back to the block's
  start, but after `c`, as vim's, to the end of what was typed. `>` and `<`
  go from the block's left on, as vim's, not the whole lines. Ctrl+V is Paste
  on Windows, so `handleKey` lets it through as `<C-v>` outside insert mode; in
  insert mode it pastes on every OS. Likewise Ctrl+Y (Redo on Windows, Paste in
  Qt's macOS bindings) scrolls outside insert mode.
- **Multiple cursors**: `vim.cursors` holds the extra ones (Alt+click via a
  `MouseArea` over the editor, see Mouse in docs/editor.md). The editor
  knows one cursor, so with extras vim handles insert-mode typing and arrows
  itself: `editAll` runs an edit at every cursor from last to first, and
  `replaceRange` (or `trackEdit`, for the editor's own edits) moves the cursors
  after each edit. Each edit goes over all the text and hidden text, so a key
  typed at cursors close together is one edit over all of them instead
  (`editAtOnce`, `replaceRanges`: a block insert over 3000 lines took 12 s
  a key), and so is a count's repeat of an insert (`repeatInsert`: `10000o`).
  What moves them otherwise (a `:s`, a macro) may leave one in a prefix or
  past a line's end, so they're put on characters after it
  (`settleCursors`).
  With 100,000 cursors a key still takes over a second, most of it Qt
  laying out every changed line again (a native edit per line, in one
  edit block, was no faster).
  Leaving insert mode removes them. In normal mode `moveBy`
  moves them too (`moveCursors`; each keeps its own `col` for j/k, and
  `motion(..., quiet)` doesn't scroll), and `execute` runs operators and
  `everyCursorActions` once per cursor (`atEveryCursor`), swapping in each
  extra cursor's own `registers`. They're drawn like the main one (no cursor
  blinks), but only those in view
  (`visibleCursors`): drawing a block insert's 100,000 took minutes a key.
  A normal-mode command at every cursor one cursor at a time
  (`atEveryCursor`) is an edit per cursor, each making the whole text
  again (a new string of it, which V4 copies, and its line starts), so
  `g~iw` at 20,000 cursors (one a line) took 125 s, where `:%norm g~iw`
  took 26 s (4 s since, see Batches and runs) and typing at them 0.36 s. So the operators `d`, `c`, `y`,
  `g~`, `gu`, `gU`, `g?`, `>` and `<` (over characters or lines: `dd`,
  `yy`, `cc`, `>>`), and `x`, `X`, `D`, `C`, `s`, `S`, `Y`, `~`, `r`,
  `p`, `P`, `o`, `O`, `J`, `gJ`, `<C-a>` and `<C-x>`, are one edit
  (`atOnce`; `J`'s line breaks are `parts` of a cursor's): `plannedEdit`
  works out what each would do at its cursor on the text as it is
  (`operatorRange`
  from that cursor, as an operator works out its range before it edits;
  `p` with that cursor's own registers), and `replaceRanges` makes them
  all (not moving the cursors as it does, `shifting`, as `editAtOnce`'s
  doesn't: it took a twentieth of the time at 20,000); each cursor then
  goes where the command would have put it, by the
  text after (`at`), and gets the registers it would have (each extra
  cursor its own, written last to first, as `atEveryCursor` writes them),
  and the message is the one the first cursor would give. 0.6 s for the
  20,000 `g~iw`s, `dd` at every line of them 0.24 s, `<C-a>` at 10,000
  0.37 s, and `ga` then `g~gn` at 40,000 matches 1.2 s. Edits that overlap (two cursors in one word,
  or on one line for `dd`, where one at a time the second took the next
  line) or touch go one at a time: one at a time, a command reads up to
  its range's end, so the one before reads the edit of the cursor after
  it (`cw` on an icon right before a word whose `cw` went first changed
  more). Not whole lines that touch (`dd`, `g~~`), which read only their
  own lines, where a line going leaves the next one's as it was; and `dd`
  on the last line takes the line break before it, so lines going
  together up to there each take the one before them (`dLines`). There
  it does better than one at a time: the cursors meet on the line left,
  where one at a time, the one that went first was left past that line's
  end. It also does better where a command reads past what it changes
  (`dE` over lines takes them whole if only blanks would be left after it,
  `dip` looks for the paragraph's end, `>?a` for a match): each cursor
  does what it would alone, on the text as it is, where one at a time it
  reads what the next one's edit left. `dip` on a paragraph and on the
  blank line after it took the next paragraph too, which no cursor was on.
  Otherwise it does what one at a time does, which the tests check by
  turning it off (`cursorsAtOnce`). A motion that fails at a cursor
  leaves it there, as one at a time, and fails the macro once. What it
  can't plan goes one cursor at a time (`atEveryCursor`): `=`, surround,
  a block's `p`, `r` with a line break, `X` at a
  listing name's start (it takes the icon), `c` on a listing line
  without a prefix (`prefixEmptyLine` gives it one). That runs as a long
  command (`startTask`, a step a cursor), as `:normal` on lines does: in
  chunks once it takes long, so the window goes on (at 20,000 cursors it
  never waited over 73 ms), the status line counts the cursors
  (`20000 cursors 5%`), keys do nothing meanwhile, and Esc stops it,
  keeping what it did, one undo step. Not a command that ends in insert
  mode (`typingActions`, and `c`): a run would drop the keys typed
  meanwhile, and `.` types its insert right after it (`repeatDot`), so
  it runs at once; `i`, `A` and the like edit nothing, and `o`, `O`,
  `c`, `cc` and `s` are planned unless they overlap.
- **Matches** (Matches in Vim.qml): `/` and `?` after an operator
  (`d/foo`, `c?bar`, parse's `searchMotion`) open the search with the
  operator waiting (`searchOperator`, dropped as the command line closes
  otherwise), and Enter runs it over `n` with that search
  (`runCommandLine`'s `operator`), as vim's: exclusive, a count for a
  later match (`d2/b`), `"1` filled. The motion keeps its search
  (`motion.search`, the last search again as it runs), so `.` looks for
  `foo` again, whatever was searched for since. Before, `/` ended the
  operator, and the rest ran as normal mode's keys: `d/foo` jumped
  with `fo`, then `o` opened a line. `gn` and `gN` are vim's, on the last
  search (`matchRange`): the match the cursor is on (one starting on its
  line, at it or before, that ends after it or is empty at it, so one
  over lines from a line before isn't), or else the next one (the one
  before), going round as `n` does. After an operator it's a text object
  (`cmd.textObj.match`, through `textObject`, worked out when the
  operator runs), so `.` after `cgn` changes the next match; in normal
  mode it selects the match, and in visual mode it takes the cursor on
  to the end of the match after the cursor's character, or back to the
  start of the one before it (`extendToMatch`). `ga` (`cursorsAtMatches`;
  vim's shows the character's code, which Koil hasn't) puts a cursor at
  the start of every match of the last search, the main one at the first
  from the cursor on, so the view stays; in visual mode and on marked
  lines, only the matches all in them (`selectionScope`, `inRegion`, as
  `:'<,'>s`), leaving them. Cursors are points, not Kakoune's selections,
  so `gn` then acts on exactly each match (`g~gn`, `cgn`). `gA` (Koil's)
  selects every match instead (`cursorsAtMatches(true)`, each from its
  start to its last character, `matchSelection`, as `gn` there would),
  for visual mode's commands at each (see Multiple selections), with the
  same main one and scope; it finds them in one pass, where `ga` then
  `gn` searches again at each cursor (a match over lines, or one at a
  line's end that `ga`'s cursor steps back from, can differ). At many
  cursors, `gn` and `gN` select at each, and in visual mode take every
  selection's end on (`selectMatch`, `extendToMatch`; the others' quiet,
  as there's one from each if there's one from the main one). All four
  highlight the matches, as `n` does, which shows where each ends. A
  search back (`N`, or `n` after `?` or `#`, `gN`, `dgN`) goes through
  the matches from the text's start to the last before the cursor
  (`re.before`, each from where the one before ends), so from every
  cursor it took time in proportion to the text: `N` at 10,000 cursors
  took 44 s. So while one key searches from many cursors in one text
  (`searchingFromMany`: `moveCursors`, `selectMatch`, `extendToMatch`
  and `atOnce`'s planning), they share one regular expression
  (`searchRe`), and the first that goes back finds the starts of every
  match once, the same ones in the same order, and each its own by
  binary search (`manyBefore`): 58 ms, and `gN` 140 ms where it took
  55 s. Not for one cursor (the main one's search is its own), where it
  would only add the matches after it, nor one at a time, where each
  edit changes the text. Searching forward was already from the cursor.
- **Multiple selections** (Multiple cursors in Vim.qml): with extra
  cursors (Alt+click, `ga`), `v` selects at each: each extra cursor has an
  `anchor`, as `vim.anchor` is the main one's, and only in visual mode
  (`setMode` drops them all as it leaves it, and `leaveVisual` puts each
  on its end's character, so `Esc` goes back to cursors, and again to
  one). The editor's selection is the main one's alone, so Editor.qml
  draws the others (`extraSelectionSpans`: those in view, found by binary
  search on their ends, as `visibleCursors` finds cursors), and their
  whitespace. Motions move every one's end (`moveCursors`, to a line's
  end after `$`, as `moveBy` does; a search typed too, as `n`), and so
  do text objects, `gn`, `gN`, `o` and `O` (`moveSelections`,
  `extendToMatch`). `*` and `#` search for what the main one selects,
  then every cursor goes on to it, as `n` (see `searchSelection`). Ends that meet are one
  selection, as cursors that meet are one (`setCursors`), with the main
  one's anchor or the first one's; others stay as they are, also if they
  overlap, till a command changes what they have (`visualChanges`: `d`,
  `c`, the case changes, `r`, `p`, `S)`), which then has them as one
  (`mergeSelections`). It would change what's in two of them twice (`~`
  did nothing there), and going one at a time, the end of one that lost
  some of its text to the next was left on the character after, which `d`
  and `c` took too (`gAaw` then `d` lost 52, and took 15 s for its 4,000
  selections, all one at a time for those few; now 0.4). Those that touch
  stay apart, but `d` deletes them together (`deletedSpans`). The edits
  (`visualEdit`: `d`, `c`, `y`, `x`, `s`, `X`, `D`, `C`, `R`, `Y`, `>`,
  `<`, the case changes, `r`, `J`, `gJ`, `I`, `A`, `p`, `P`, and `S`,
  whose tag is asked for once: `visualState` keeps the extra ones in
  lastVisual's `selections`, which `surroundSelection` goes back to) are
  one edit through `atOnce` (`plannedVisual`, as `plannedEdit`
  for normal mode: the same ranges `visualEdit` takes, `p`
  with each cursor's own registers, its unnamed one then holding what was
  selected, and `I` and `A` that `.` doesn't repeat, `noDot`), leaving
  what one at a time leaves (`test_selectionsAtOnce` compares them), each
  a cursor again, going on from its column (unless `>` or `D` kept it, as
  toLine does). 20,000 selections from `gA` took 0.4 to 0.9 s for `U`,
  `d`, `>`, `p` and `cZ`, 0.2 s for `y`, and `gA` itself 70 ms. One at a
  time (`atEveryCursor`, which in visual mode puts each selection back,
  `mode` and `anchor`, before its step, and whose edits move both ends of
  the others) are selections that touch (or overlap, for what leaves them
  so, as `>`), as cursors' edits, but not for what goes by nothing after
  them (`visualFixed`: `d`, `c`, the case changes, `r`, `S)`), `=` and
  `g=`, `gS`, whose pair on lines of its own indents what's in it, and
  `c`, `I` and `A` on a listing line without a prefix. `m`, `@` and `Q`
  take the lines of them all (`selectedLines`), back at one cursor, and `ga` and `gA` the matches in them all, as does Find in
  Selection (`selectionScope`, with those that overlap as one span). `:`,
  `!`, `gf` and `gx` are the main one's: `'<,'>` is one range, and while
  `:` is typed only the main one is drawn. `gv` brings
  back the extra ones with the main one, in place of the cursors there
  are, as it brings back what was selected (and none with lines or a
  block). Selecting all (Cmd+A) is one selection. `V` and `Ctrl-V` say
  they work only at one cursor (lines and blocks at many can come later),
  so every selection is of characters. V4's `sort` with a comparator
  took 3 s for 20,000 cursors with one out of place (`gn` going round the
  text's end), so `sortedBy` merges the runs in order instead, one pass
  for a list almost in order.
- **Marked lines** (Marked lines in Vim.qml): `m` marks the cursor's line
  (`3m` three; in visual mode, the selection's lines, back in normal
  mode), or unmarks them if they're all marked (`toggleMarks`), so lines
  far apart can be used together, as the cursor still moves as in normal
  mode. `vim.marked` is their starts, sorted. While there are any, the
  keys of `markedActions` act on them as on a `V` selection of them all
  together (`executeMarked`; `parse`'s `marking` makes an operator act at
  once, as in visual mode): `d` and `y` put them in one register, `c`, `p`
  and `J` put what takes their place where the first one is, `>`, case
  changes (`U` too, which normal mode doesn't have) and `r` change each
  one where it is (`markedBlocks`, as one edit through `replaceRanges`),
  `S` and `gS` surround each run of them (see Surround), `@` and `Q` run
  a macro on each one, unmarked first, so its keys don't act on them all
  (`runOnLines`, as in visual mode, with a copy of them, as it takes its
  lines from the array it's given), `I`, `A` and `gI` type on each one (extra
  cursors; they stay marked meanwhile, `markedInsert`, so the edits move
  them for `gv`, but aren't drawn, as a block's selection isn't while its
  insert types), and `:` (and `!`
  and `g!`: `bangLines`) types `'<,'>`, which then stands for them
  (`exRange` gives their `lines`: `:s` keeps to them through
  `selectionRegion`, `:!` with `%` runs on their entries, `pathsOnLines`
  taking spans of lines, and a filter takes them together), and a
  shortcut of the user's for visual mode runs on them (see
  Shortcuts). Other keys are normal
  mode's (`u` undoes, `i` types at the cursor), and `.` repeating a change
  isn't on them. A command (or `Esc`) unmarks them (`unmark`), and
  `lastVisual` (mode `"marked"`) keeps them for `gv`: where they are after
  the command if it kept them all (`>gv>`), else where they were, which `u`
  brings back. Edits move them with their lines (`movedMarks`, in
  `replaceRange` and `trackEdit`): an edit with as many line breaks as it
  took away (`:s`, `>`) leaves each after the same one, else a line taken
  away with a line break is unmarked, and one joined to the line before
  goes with it. `replaceRanges` moves them edit by edit (`placingMarks`),
  as one edit from its first to its last would take away the lines
  between. Each buffer has its own (`leaveBuffer`), the listing's drawn
  also while vim is in the path field. In the listing they follow the
  entries' IDs when it's shown again (`listingSpot`'s `marks`, which
  `showListing` gives `Vim.markTexts`): a sort or `:set hidden` moves
  every line, and a file or the scratchpad shows something else in the
  editor. They're drawn like a selection of lines in `theme.marked` (the
  selection's color, paler: they aren't what the cursor selects), under
  visual mode's selection, and from `visualShown` while `:` is typed.
- **Numbers** (`addToSelected` in Vim.qml): in visual mode `<C-a>` and
  `<C-x>` add to the first number of what's selected on each line
  (`linePartsOf`, or a block's part of it; of a number half selected, only
  those digits, as vim's), and `g<C-a>` and `g<C-x>` add as many times as
  lines with one so far (a line without one doesn't count), so the same
  number on each becomes 1, 2, 3: how to number files (`numberEdits`). The
  count is by how much. With extra selections it goes on from one to the
  next in the text's order, so `gA` and `g<C-a>` number each match. They're
  one edit, for any mode, so not through `visualEdit` and `atOnce`, where
  each selection would count from 1. On marked lines they do the same
  (`markedActions`), `<C-a>` too, which is the cursor's number otherwise.
  Which number, and what a `-` before it is, is `numberIn`'s, as for normal
  mode's. A message says how many it changed, over two, as vim's. On
  Windows and Linux, Ctrl+A in visual mode is Select All and Ctrl+X Cut, so
  there they're Ctrl+Shift+A and Ctrl+Shift+X (a Ctrl letter with Shift
  that's nothing else is the one without), but those after `g` get to vim
  (`addKey` in `handleKey`), and so do marked lines' (normal mode's). In normal mode `g<C-a>` is no command (vim's
  shows its memory use).
- **Surround** (Surround in Vim.qml, `parseSurround`): vim-surround's keys,
  `ys{motion}{pair}` (`yss` the line, after its indent), `ds{target}`,
  `cs{target}{pair}` and `S{pair}` in visual mode, which takes the place of
  vim's visual `S` (change lines), and on marked lines, around each run
  of them next to each other (`markedBlocks`), as on those lines selected
  with `V` (`surroundMarked`, all as one edit and one reindent through
  `surroundAll`; asking for a tag, they're drawn as `visualShown`, and
  marked again for the edit, so `gv` marks them where they are). `yS`,
  `ySS`, `cS` and `S` on lines (`gS` on characters) put the pair on lines
  of its own and what's inside a level deeper, as `>` indents it
  (`wrapEdits`), then for brackets and tags reindent what's inside and
  the closing line as `=` does (`surroundWith`), as vim-surround's
  `'[=']` does: not for a quote or a sign, which `=` knows nothing of, so
  it keeps the `>`'s level. A linewise motion and `gS` on lines put it on
  lines of its own, not deeper, and nothing is reindented (vim-surround
  reindents only with a language's indent). Pairs (`surroundPair`)
  and targets (`surroundTarget`) are vim-surround's, but for `p`, `s` as a
  target, `f`, `<C-t>` and `/` as a comment: `/` is a sign like `*`. A
  parsed one is an action, `surround`, with `cmd.surround` holding its
  motion or text object (so `execute` doesn't take it for a motion), and
  runs at every cursor; `operatorRange` (out of `executeOperator`) gives
  the range `ys` goes over. Each is one `replaceRanges` of the pair's
  spans only, so the hidden text inside stays, and none touches a
  register (vim-surround puts its own back). Over lines, `ds` takes a
  bracket alone on its line away with its line (`ysip)` then `ds)` gives
  the paragraph back), and a pair's space inside isn't put next to a line
  break (`cs)(` on a block that's on its own lines). A tag (`<` or `t`) is
  asked for in the command line, as its kind `"<"` (`askTag`, with its
  own history; `>` ends it as Enter does, as vim-surround's `cnoremap`),
  before anything changes, so Esc leaves no undo step, and the command
  runs again with `surround.tag` (`finishTag`), which `.` then repeats
  without asking. From visual mode, it keeps the selection
  (`surround.selection`, drawn as `visualShown` meanwhile), and isn't
  repeated, as visual commands aren't.
- **Reindent** (`=`, `Txt.reindent`): vim's `=` operator (`==`, `=ip`,
  visual mode, marked lines), as its C-indenting does without a language,
  but by brackets and tags only: a line in them goes a level deeper than
  the line the innermost opens on (only the first still open on a line
  makes a level: `foo({` is one), one starting by closing them as deep as
  the line the outermost it closes opens on, and a blank line has none.
  A line in none keeps its indent, so Python, YAML and Markdown, whose
  levels brackets don't show, aren't flattened (vim's `gg=G` puts every
  top-level line at column 0). Brackets in strings and comments don't
  count, read as syntax.rs reads them (`'` as an apostrophe or a
  lifetime's isn't a string, but one after Python's prefix is, `f'('`),
  and across lines, which syntax.rs doesn't read: a `"""` or `'''` string
  goes on to the lines after, as a `/* */` comment does, and its lines
  keep their indent (only a `/* */` comment's ` * ` lines go under it),
  all in `codeScanner`, which `g=` reads lines with too. Every file is
  read the same, so a `//` is a comment in Python too, but not a
  division whose line goes on to close a bracket opened before it on the
  line (`range(n // 2)`, `divides`, as syntax.rs's `closes_before`),
  which hid the bracket: `g=` over the standard library changed 13,489
  lines for it. Only tags with a closing tag of their name count
  (`pairedTags`), so
  `List<String>` and `<br>` don't. It reads from the text's start, as a
  bracket that's open can be anywhere above (0.3 s for 120,000 lines),
  jumping between the characters that can start something with a regex
  (`signs`). A level is the text's (`indentUnit`): a tab if most indented
  lines start with one, else 2, 4 or 8 spaces, the step lines most often
  go in by, if twice or more (a text to reindent can have one stray), else
  4; surround's levels use it too, `>` doesn't.
- **Guessed indent** (`g=`, `Txt.guessIndents`): `=` for Python and
  YAML, whose blocks only indents show: a line's indent is guessed from
  the lines around it, as autoindent would put it there, not read from
  brackets. A line opens a level if it ends with `:` or `\`, or leaves a
  bracket or tag open (read as `=` reads them, with every `#` first or
  after a blank a comment, as in YAML and shell too); a `:` in brackets
  ends a dict's key. The first line of what's reindented (one alone, or
  a block put where it doesn't fit) goes where the line above it lets
  it: a level deeper if that opens one (under what follows the bracket
  on its line, if anything does, as PEP 8 lines them up), else at that
  line's level or that of a line it's in, the nearest to where it was (so
  a dedent stays one), or at a list item's text (`- a: 1`) if it was that
  deep. Alone, it also goes deep enough for the line below, if that's at
  a level above (`b()` before an indented `c()` goes in with it). The
  lines after keep their places among themselves, moved with the first:
  putting each at the one above's, as vim's autoindent does, would
  flatten Python's blocks, whose ends only their old indents show. Only
  what can't be meant changes in them: a line not deeper than a bracket
  or `\` above it goes deeper as the first would, but not one after a
  `:` (YAML's list can be as deep as its key); one a column deeper than
  a line that opens none goes back to it (not two: a shell `then`
  doesn't open one); one shallower than the line above, out of brackets,
  goes at the nearest level (between two, the shallower). A
  block's own steps stay: 2 spaces pasted into a file of 4 are still 2,
  which is valid Python, and a file whose `indentUnit` comes out wrong (2,
  from a long list) isn't rewritten by it. In brackets, a line goes on as
  deep as it was from the line above, as Python's lines there can line
  up with anything. A line starting by closing a bracket goes as deep as
  the line that opened it (matched by kind, as `=` does, so a regex's
  stray `[` doesn't count), or in the block, as much deeper as it was
  (PEP 8's other way, under the list's last line); the lines after go by
  that line, as after a `\`'s next one (an `if (a and` whose `b):` ends
  it gives `if`'s level to its block). A line in a `/* */` comment or a
  docstring (a `"""` first on its line) moves with the line it starts
  on; another `"""` string's lines are its text, and stay, blank ones
  too. A line of only a comment moves with the line above, and the next
  doesn't go by it (Python ignores its indent: a comment at column 0 in a
  class stays). It reads every file the same, whatever its name: in
  Markdown, a sentence's brackets across lines count as code's. A blank
  line has no indent, as with `=`, and a tab is 4 columns, as `>` has it.
  It reads from the text's start too (0.6 s for 120,000 lines, `=` 0.3).
  Over each of the standard library's modules, `gg=G` changes 203 of
  305,000 lines, in 12 of 589 files: bracket contents flat with their
  opener, continuation lines not deeper than their bracket, a `}`
  shallower than its opener's line. A body taken out of 510 `if`s and
  `def`s and shifted (flat, by 4 or 8 either way) comes back as it was,
  but for docstrings' examples, which are text.
- **Regular expressions** (`Txt.regExp`, `regexMatches` in native.cpp): the
  search, `:s`, the find bar, the help's search and a list's after `\v`
  (see Lists to pick from) look for PCRE2's,
  through Qt's `QRegularExpression`, not QML's `RegExp`: Qt's JavaScript
  has no look behind (`(?<!a)b` is "Invalid regular expression"), no
  `(?i)`, `a++`, `(?>a)` nor `\p{L}`, and nothing stops a pattern that
  takes forever (PCRE2 gives up after its match limit, as no match). It
  reads the text as it is (UTF-16, so the positions are the editor's, and
  nothing is copied), compiled to machine code, and the compiled ones are
  kept (`compiledRegex`), as a search asks for the same one at every key
  and scroll. `^` and `$` are a line's (`MultilineOption`), `.` is a whole
  character but no line break, and `\w`, `\d` and `\b` know every script
  (`UseUnicodePropertiesOption`). Of vim's own, only `\v` and `\V` at
  the start (see `Txt.searchRegExp`), and `\%V` anywhere
  (`Txt.selectionAtom`, which takes it out, as PCRE2 reads `\%` as a
  `%`; `\\%V` is text), which the command line colors apart from
  PCRE2's (see Command line colors): vim's search (`/`, `n`, `gn`, `ga`, the
  highlights, `:s`, `:g`: `patternRegExp`) then finds only the matches
  all in the selection, or else the marked lines, or else the last
  selection, as Find in Selection keeps to (`selectionScope`, its spans
  where the search looks, without the prefixes), and none without one
  (`Txt.scopedRegExp`, which wraps `first`, `all` and `before`, looking
  in each span, and after a match not all in it a character after its
  start, as one in it can start in that one). Vim's keeps only the
  character where it is to the selection (`\%Vfoo\%V` keeps all of
  `foo`), which `/\%Vfoo` rarely means. `g/` (Koil's, as vim has none)
  is an operator for it: what it goes over (`g//` the line, `g/ip`, in
  visual mode the selection, the marked lines) becomes the last
  selection (`lastVisual`, which `gv` selects again), drawn while the
  search is typed (`visualShown`), and it types `/\%V`
  (`searchInSelection`). The cursor stays, and it changes nothing (not
  in `isChange`, so `.` repeats what was before, and once at many
  cursors, as `!`). Doubled it's the line, as `g??` is in vim, so it
  takes no `/` motion (`g//foo` is the line's search for `foo`). The highlights follow the
  selection while their search has it (`highlightScope`, an input of
  Editor.qml's layer, a key of the selection: as `cursor` is in it,
  they're found again as it moves then). `Txt.regExp(source, ignoreCase, engine)`
  gives `first`, `all` and `before` (a search backwards), each one call
  into C++ however many matches (`regexMatches` gives numbers: where each
  match and its groups start and end, as the bytes of an `Int32Array`,
  which QML reads three times faster than a list's), and matches as
  `RegExp`'s, with `end`. PCRE2 would check that the text is UTF-16 at
  every match it's asked for, from there to the text's end (32 s for the
  5,000 matches the highlights ask for at most in 10 MB, 7 ms for the one
  at the cursor), so `isUtf16` checks it once and keeps the text it found
  right (which shares it, so it can tell it's the same one), for half a
  minute after it was last asked about, and the matches are asked for
  without the check; a text that isn't UTF-16 (half a surrogate pair) has
  no matches, and a search never starts inside a pair (`characterStart`).
  In 10 MB (200,000 lines), against QML's `RegExp`: the first match, at
  the end, 3 ms (117), none at all 2 ms (115), a search backwards from the
  end 34 ms (196), 19,999 for the find bar 11 ms (31), a match at the
  cursor or the view's highlights under 1 ms (the same), and the first on
  each line with a group, as a `:%s` asks at every key of its preview,
  181 ms (123): 200,000 calls into PCRE2 take 88 of them. After a match of nothing the next is looked for a whole character
  on (`afterMatch`), and `:s` without `g` asks for the first on each line
  (`perLine`, an `l` in the flags). `engine` is `System`, which `Vim`, `HelpPanel` and `PickList` take as
  `regexEngine`; the tests have none, so there it's QML's `RegExp` behind
  the same three functions (`scriptRegExp`), one QML never compiles to
  machine code (`interpretedRegExp`, as the stand-in's): compiled, on
  x86-64 (Windows', Linux's; macOS's Qt compiles none), Qt 6.10's didn't
  step back from a greedy loop with the `u` flag, so `\w+_\w+` found only
  the match at the text's end once it had been asked a few times, and
  only Windows' CI failed (6.11's and dev's Yarr, which compiles them,
  is 6.10's, so this stays). PCRE itself is tested in
  ffi/tests.rs (a test can call native.cpp's functions that need no app),
  and `test_regexEngine` has a stand-in, for the reading of the numbers.
  A `\r` finds what stands for one in the editor (`Txt.findingHeld`, see
  Line ends in docs/files.md).
  A look behind can be of a few lengths (`(?<=ab|c)`), but not of any
  (`(?<=a+)`), unlike the path field's (koil-core's `fancy-regex`, see The
  path field), whose regexes are otherwise written the same. Of vim's
  own, there's only `\v` and `\V` at a pattern's start
  (`Txt.searchRegExp`, so for every search but the find bar's, which has
  a regex button, and the path field's): `\V` searches for the rest as
  it is, as vim's very nomagic does, and `\v` for the rest as a regex,
  as vim's very magic is close to PCRE2's. Anywhere else they're
  PCRE2's: a line break, and any character but a line break (`/\V` alone went to
  the next character, before it was read as vim's). Smart case
  (`Txt.ignoresCase`) doesn't count the letters of an escape (`\S`,
  `\p{Lu}`, `\k<Name>`), a group's name or a verb.
- **Substitute** (`:s`, Substitute in Vim.qml): vim's, with `/`'s patterns
  (see Regular expressions; smart case unless the `i` or `I` flag says) through
  the text without its prefixes, as a search (a line starts at its name,
  and a line a replacement starts gets one: `prefixLines`), and vim's
  replacement (`Txt.substitution`: `&`, `\1`, `\u`, `\r`; but `~` is only
  a `~`, which paths have). Flags `g`, `c`, `i`, `I`, `n`, `e`, `r`, `&`
  first keeping the last one's, then a count (`substituteParts`): that
  many lines from the range's last, as vim's. `:s` alone, `:&`, `:&&`,
  `&` (`:&&`, as Neovim's) and `g&` run `lastSubstitute` again, and so
  does `:~`, with the last search's pattern, as `r` makes `:&` and `:s`
  do (it's left out of the flags kept). Vim's `:s` with flags right after
  it (`:sg`, `:sgi`, `:sI`, `substituteName`) is `:s` and the flags, the
  first `c`, `g`, `i`, `I` or `r`, but for vim's commands of those
  letters (`:sil`, `:sre`…), as vim reads it. Left out: vim's flags `p`,
  `#` and `l`, which print the last line changed as ex's `:p`, `:#` and
  `:l` do (Koil has none of them, and the line is in view), and `:sno`
  and `:sm`, which set vim's `magic` for the pattern, which PCRE2's
  patterns don't have.
  `c` (`confirmSubstitute`) asks about each match, as vim's: the cursor
  goes to it, the status line asks, and the matches left are highlighted,
  it the current one. Its answers go to `confirmKey` before anything
  else (`keyPressed`, `runKey`), so a macro's keys answer it, as typed
  ones do in vim. Each `y` replaces its match then, all in one change,
  which ends with the questions, and the matches after it move by the
  replacement's length (`confirming.shift`, one number, rather than each
  match moved at each `y`). What moves vim from outside (`interrupt`: a
  click, the find bar, the listing synced) ends the questions as `q`
  does, keeping what was replaced; `reset` drops them, as the text is
  new. While typed, a `:s` with `c` is previewed as one with `n` is: the
  matches highlighted, as which it replaces is up to the answers. Its pattern becomes the
  last search's, as in vim, but unlike vim's it isn't highlighted after
  (`highlightPattern` cleared, as by `:noh`): it may match what replaced
  it (`s(?=;)` the `s` left of `ss;`), which looked like a match left
  over. The `n` flag (count only) highlights the matches, as `/` would,
  and so does the `n` key after any `:s`. With the range `'<,'>` it keeps to the last
  selection (`selectionRegion`: its characters or block, where vim's takes
  the lines), whose `wantCol` `lastVisual` keeps for a `$` block. Typed,
  it's previewed as neovim's `inccommand` does (`previewSubstitute`, at
  every `commandLine` change): the matches it would replace are
  highlighted (`substitution.spans`, which `searchHighlights` and
  `previewSearch`'s view use), and once the replacement's delimiter is
  typed, the buffer itself shows the result, made at each key from the
  text as it was (`substitution.before`, put back first in the same batch,
  so the editor gets one edit). A replacement that shows nothing (empty,
  or only line breaks) is highlighted as a thin line where it is
  (`addHighlight`'s `thin`: an empty span, which Editor.qml draws as
  wide as the insert bar, a little shorter than the line, so ones above
  each other stay apart), so it's still seen. The cursor, and the
  selection `:` left visual mode with (`visualShown`, drawn while the
  command line is open, as in vim), stay on their characters through it
  (`previewedAt`). Qt lays out again every line an edit changes (400 ms a
  key for 20,000 lines), so only the matches `previewMargin` (500) lines
  or less from the view are replaced (`previewWindow`), and the others
  are highlighted as they are.
  The command line closing puts the text back, and Enter then runs it, as
  one change. Not for a macro's keys (`inChunk`). The preview isn't the
  user's text: main.qml works out `modified` from the text before it
  (`usersText`, the substitution's `before`), and `previewing` is in
  `boxOpen` (nothing syncs, drops or saves meanwhile); `updateListing`
  ends it first (`endPreview`: an option button updates), and `reset`
  drops it without putting the text back, as the new text replaced it.
- **Global** (`:g`, Global in Vim.qml): vim's `:g/pat/cmd`, `:g!` and
  `:v`, over every line without a range (or the marked ones, for `'<,'>`
  after lines were marked), with `/`'s patterns from a line's name, as
  `:s`, a line matching if a match starts on it (`globalLines`, through
  the text once with the first match on each line, so a match over
  several lines leaves out the ones it goes on to, where vim's tries each
  line). Without a command it marks the lines (see Marked lines): vim's
  prints them, which shows nothing Koil hasn't, while marked, the keys
  for marked lines act on them, and you see which entries they are
  before `d` trashes them. With one, the command's keys (`:cmd<CR>`)
  run on each line as `:normal`'s do with a range (`runKeys` with
  `each.starts`, through `macroStep`), which is what vim does: one
  change (a run's), the lines left moving with the edits and a line taken
  away left out (`moveLineRuns`). Its frame's `each.global` holds what it
  counts (`globalRun`): its `:s`s give no E486 and no count of their own,
  and add to it, as do `n`'s matches, and its `:d`s say nothing, so that
  once its last line is done (`globalDone`, as its frame goes), as vim's
  `global_exe`, what was replaced is counted, or else the lines that came
  or went (over two, as vim's `report`). Its command lines aren't added
  to the history (vim's aren't typed), so `@:` runs the `:g` again. An
  error stops it only on its line (`macroFails`, as for `:normal`):
  vim's stops at the first error, but there a motion that fails isn't
  one, and here it is, so `:g/x/norm f;x` would stop at the first line
  without a `;`. With only `:d` (and a register), it's one edit instead
  (`deleteEach`): each edit of a run makes the whole text again, so
  `:g/index/d` took 9 s for 4,000 of 20,000 lines, and now 0.2, and in a
  listing of 5,000 entries 3.8 s, and now 0.1. It leaves what line by line
  does, which the tests check against `:g/x/.d`, whose range has it go
  line by line: each line goes in the register alone, so `"1` to `"9` have
  the last nine and `:g/x/d A` collects them all, the cursor goes where
  the last one was, and what `gv` selects moves line by line
  (`visualPastLines`), as the one edit has all from the first to the last
  in it. Not with other cursors or Find in Selection, whose places move
  with each edit. `:s` with `c` can't ask in it (the run's own keys come
  next), so it's an error that says to mark the lines and `:s` on them.
  A `:g` in a `:g` is E147, as in vim. Its pattern becomes the last
  search's but, as `:s`'s, isn't highlighted. `:d` (`deleteCommand`):
  vim's `:[range]d [x] [count]` (a digit is the count, not a register),
  through `deleteLines`, as marked lines' `d`, the cursor on the line
  after them.
- **Command line colors** (`Vim.commandLineParts`, `commandLineHtml` in
  StatusLine.qml, `theme.commandColor`): as a `:` command is typed, the status
  line colors its range, the name of a command `runEx` knows
  (`exCommands`, `substituteName`, `globalParts`, `!`, `_!`, `_`,
  `_put`), and after `:g`'s pattern, the command it runs, as one typed
  alone (its range too), a shell command's `%` and `<cfile>` with
  their modifiers (in the dirs' color, as a path) and `\%` and
  `\<cfile>`, `:set`'s options and `:e`'s
  path. A pattern (a search's, all of it, and `:s`'s and `:g`'s) is
  colored as the path field colors a regex (`Txt.patternParts`, a port
  of listing.rs's `regex_parts`, in `theme.patternColors`, which
  `commandColor` gives for their kinds, so a shell command's `\%` is in
  the escapes' color too), but as PCRE2 reads it (`(?<name>`, `(?i)`,
  `(*UCP)`, `\pL`) and without `,`, which only the path's patterns
  have; vim's own (`\%V`, and `\v` or `\V` at the start once the `\%V`
  are out, as `Txt.selectionAtom` and `Txt.searchRegExp` read them) are
  in a color of their own ("vim"), as they aren't PCRE2's, and after
  `\V` nothing else is, as the rest is text. As the path field's, only
  the syntax is read, so a pattern still being typed (`/(a`, searched
  for as text until it's a regex) is colored as far as it goes. `:s`'s
  replacement has its `&` and `\0` to `\9` as a group and the rest of
  its `\` escapes as escapes (`Txt.replacementParts`). The `q/` and
  `q?` windows are colored by the same parts (see Command-line window),
  and so is every other field a pattern is typed in, each as it's read
  (`Txt.patternParts`' `reader`): the find bar's (see Find bar), the
  help's search (the output box's too) and a list's (see Lists to pick
  from), whose lines keep the colors once the search is done, as they
  show it then. Each is a `ColoredInput`: a `TextInput` colors none of its
  text, so it's drawn again over the input's own, which is clear then,
  as the shortcuts window draws its keys (see Shortcuts): at the
  cursor's place less the text before it, and with a cursor of its own
  (`FieldCaret`), as Qt's has the text's color. While an input method
  composes, the input shows its own text, as only it has what's
  composed (`colored`).
  It's styled text (`<font color>`, `Txt.partsHtml`), a row at a time (see Long
  command lines: a part can go on to the next row), where spaces are
  `&nbsp;`, as styled text runs spaces together; the cursor block is
  measured on the plain text, which is as wide in a font of one width.
  A new command goes in `exCommands`, which both `runEx` and the colors
  read.
- **Long command lines** (`wrapCommandLine` in StatusLine.qml): a command
  line too long for the status line wraps, as vim's does, rather than
  losing its end, where the cursor would be out of sight: as many
  characters a row as fit (measured as the cursor is, by `FontMetrics`,
  never half a character, at least one), its last row on the status line
  and the others above it, over the editor's last lines, on the status
  line's color. They're drawn over the editor, not with it moved up:
  the footer's height stays one row, so the editor isn't laid out again
  at every row the command gains, and its view doesn't jump. The rows
  are wrapped with a blank after the line, where the cursor goes past
  its end, so it never needs a row of its own and moving it doesn't
  rewrap them. A row is its own `Text`, in its parts' colors
  (`commandLineHtml(from, to)`), with its share of the selection; the
  cursor, a press (`commandPositionAt`, on the row nearest, its last
  character at most but on the last row, as the place after it is the
  next row's first) and Tab's options (`commandCell`) find their places
  by the row and the widths of its start. The rows follow the width
  and the font: `commandRows` is a binding given `statusFont.font`
  (see SortMenu's `widest`), and the widths are calls bindings make
  again as the rows change.
- **Command-line window** (`commandWindow` in Vim.qml, `openCommandWindow`
  in main.qml, `Editor.commandWindow`): vim's cmdwin. `q:`, `q/` and `q?`
  in normal mode (`q` takes `:`, `/` and `?` there, not in visual mode,
  where they stay no register), and Ctrl-F in the command line, have
  vim emit `commandWindowRequested` with the history of that kind (`/`
  and `?` share one), an entry a line, oldest first, the line typed last
  (empty for `q:`) and the cursor where it was in it. main.qml puts that
  in `commandView`, a third `Editor` beside the listing's and the path
  field (see Buffers), and has vim edit it (`activate`); `vim.commandWindow`
  is its kind while vim does, and `commandKeys` are none there. It's
  over the editor's last lines, above the status line, under a line
  that says what it is and its keys (a `CodeLabel`), seven lines tall
  (vim's `cmdwinheight`) or half the window, and shown only while vim
  edits it: whatever has vim edit another editor (a click on the
  listing, a file opening, `-c`'s commands, see `shown`) closes it, as
  vim won't leave a cmdwin open behind. Its lines are colored as the
  command line colors them (`commandSpans`, through `setSpanColors`, again
  after each edit, once it's done: the highlighter colors the lines it
  changes with their old spans), and its gutter has the kind in place of
  line numbers. Enter (`commandWindowKey`, in normal mode with no keys
  before it, so `3<CR>` still moves, or while typing) runs the line the
  cursor is on, Ctrl-C takes it to the command line (on Windows, where
  Ctrl+C is Copy, with nothing selected, as in the command line), and
  `:q` (`:q!`, `ZQ`) closes it: vim emits `commandWindowDone`, main.qml
  goes back to the editor it was opened from (`leaveCommandWindow`, the
  listing's if that's hidden) and calls `endCommandWindow`, which runs
  the line there as Enter in the command line would, history and all,
  or opens the command line with it. That's done within the key, as the
  path field's Tab is (`outside`), so a macro goes on in that editor.
  The window's edits are its own: the history changes only by what runs,
  and by what's left in the command line with Esc or Ctrl-C, as vim's: a
  line typed in vain can be had back with Up. But not one with only what
  Koil put in it (`commandGiven`: `:'<,'>` from visual mode, or a line
  taken there from the window), which vim keeps too: Up then gave that.
  What would leave its buffer is refused with vim's E11 (`runEx`'s
  `commandWindowRefuses`: a shell command, `:_`, the `exCommands` that
  `leaves`, as `:w`, `:e`, `:qa`, and Koil's keys, `:apply`), and `ZZ`,
  `q:` and Ctrl-F there; `:s`, `:g`, `:normal`, `:set`, `:h` and `:reg`
  aren't. Nothing from outside replaces vim's text while it's open: the
  listing's sync and a file's reload wait (`syncListing`, `checkFile`),
  and showing the listing again (a `:set sort` there) comes back to it,
  as it does to the path field. On Windows and Linux, Ctrl+F is Find and
  Ctrl+H Replace, but not in the command line, where they have no use (and
  closed it, so what was typed was gone): there the editor takes them
  before the menu's shortcuts (`Keys.onShortcutOverride`, as
  `Vim.takesShortcut` says), so Ctrl-F opens the window everywhere, and
  Ctrl-H is Backspace, as vim's. While typing in the text, Replace wins.
- **Command-line completion** (Command-line completion in Vim.qml,
  `commandLineCompletions`): Tab in a `:` command completes the word
  before the cursor, reading the line as `commandLineParts` does: a
  command's name (after a range, and after `:confirm`) to its full name
  (`exCommands`' `full`, `commandNames`: not one of Koil's keys that
  does nothing here, `keys` not in `commandKeys`, as `commandKey` would
  fail; and `substitute`, `global`, `vglobal`); after `:set` and
  `:settings`, an option's name (`optionsFor`, so `:set` doesn't offer
  `startdir` nor `:settings` `hidden`), matched by its short name too
  (`fs` is `fontsize`), with `no` and `inv` before one that's on or off,
  and after its `=`, one of its `values`, a font (`fontFamilies`,
  loaded first), or else, with nothing written, what it is now (saved,
  for `:settings`), as vim's Tab puts it in, with `\` before blanks and
  backslashes, as `setOptions` reads them; after `:h`, a topic
  (`vim.helpTopics`, `HelpPanel.topics`: the sections' tags, sorted,
  each once); after `:syntax`, `on` and `off`; after `:e` and `:sav`, the
  path, as the path field's Tab completes it but to files too
  (`vim.pathCompleter`, `Koil.complete` with `files`, koil-core's
  `Koil::complete_with_files`: see Completion), each with its icon, as
  in the listing; and after `:!` (`:_!`, a range's filter), the shell
  command's word before the cursor (`vim.shellCompleter`,
  `Koil.completeShell`, `shell::complete`): a command's name (the first
  word, or after a `|`, `&`, `;` or `(`: `word_before`'s `first`, not
  after `<` or `>`, whose word is a file) to the commands on the PATH
  the command runs with (`commands_for`, `shell::search_path`: the one
  read from the user's shell with the Shell environment setting, once
  it has been, else Koil's), the files there that can run (an `x`; on
  Windows, an extension `PATHEXT` has, which the name leaves out), each
  once, matched as a path's part is (`listing::completion_of`,
  `has_in_order`), asking only those that match whether they run; else,
  or for a name that's a path (with a `/`, or starting with `.` or
  `~`), a path too. `word_before` reads the word as
  the shell (`:set shell`'s `Kind`) would, after the last blank or
  operator (`|&;<>()`) out of quotes, without its quotes and escapes
  (`escapes`, as `expand` reads them, and `quote_after`, which it uses
  too), each
  character where it's written, so the path read from the open dir
  (where the command runs) puts each name back from where its part
  starts, written as the shell reads it there (`typed`: `\` before what
  sh must have escaped, `` ` `` for PowerShell, cmd.exe a `"` it opens,
  as `^` can't escape a blank; in quotes, what they need; `%` as `\%`,
  which `expand` reads as one; `~/` as it is), and the options show it
  as it is (`label`). As the path field's Tab
  does (see Completion, `completionsOf`: those that start with it, or
  else have its characters in order, smart case), it fills in the only
  one, or the longest start they share, and once that adds nothing it
  shows them (`commandCompletion`, drawn by a `CompletionList` given the
  `statusLine`, a name a row in its part's color, or a path's with its
  icon, a dir's in the dirs' color, its names lined up
  with the word, `StatusLine.commandCell`, and over the status line, as
  there's no room under it, and above all of a command line that wraps,
  so they hide none of it, as many as fit in the window): Tab and Shift+Tab, Down and Up, Ctrl-N and
  Ctrl-P go through them, Enter takes one (then another runs the
  command), Esc closes them and leaves the line open, typing and
  Backspace narrow them and go on to the next word's (a blank after
  `:set wrap` shows the options again), but not to one that's just what's
  written, so Enter then runs it, and other keys close them first.
  Editing the line otherwise, or moving its cursor, closes them
  (`onCommandLineChanged`, `onCommandCursorChanged`: completing sets them
  after its edit). Where it completes nothing (a search, a `:s` or
  `:g`'s pattern), Tab is typed, as before.
- **Find bar**: moving to a match moves vim's cursor to its start
  (`vim.jumpTo`, which leaves visual mode and breaks an insert); it doesn't
  select it. Its regex option (`useRegex`) is on at first, so Find's seed
  goes in escaped; a query that isn't one shows PCRE2's reason (`error`).
  Tab in the find field goes on to the replace field, showing it if it's
  hidden, as the chevron does, and Shift+Tab there comes back.
  Its fields are in the editor's font, as a pattern is written in it,
  and with a regex they're colored as the command line's patterns (see
  Command line colors): the query as PCRE2's alone
  (`Txt.patternParts`' "regex" reader, as the bar has none of vim's own),
  the replacement's `$1`, `$&`, `$<name>` and `\1` as a group and its
  `$$`, `\n`, `\t`, `\\` and `\u`… as escapes (`findReplacementParts`,
  by the syntax alone, as `replacementFor` reads it), each field a
  `ColoredInput` (see Command line colors).
  It asks for as many matches as it shows (`maxMatches`) at a time, and
  for more while whole word or the selection left some out. The current match is the one starting at the cursor
  (`currentStart`), however the cursor got there. Its matches take over the
  search highlights while it's open; Esc in normal mode (`highlightsCleared`)
  closes it. Replace All is one `replaceRange` over the first to last match,
  keeping the hidden text between matches (`vim.substituted`, as `:s`).
  While the replace field has the keys (`previewShown`), the buffer shows
  what Replace All would make of it, as `:s`'s preview does
  (`vim.previewReplacements`, a `substitution` with `findBar` set), the
  replacements highlighted; in the find field the matches are only
  highlighted. Whatever the bar does (find, move, replace, undo, an
  option) is done on the text without it (`unpreviewed`: put back first,
  `endReplacements`, then shown again, in one batch, so the editor gets
  one edit), and `matches` are that text's. Whatever else edits or moves
  vim puts it back first (`toNormal`, `jumpTo`, `externalEdit`,
  `nativeUndo`, and a press on the editor, whose `TextArea` moves its
  cursor before it takes the keys), and the bar shows it again if the
  field still has them (`onPreviewingChanged`). A Replace there can leave
  the editor's text as it was (the preview showed it already), so
  main.qml checks `modified` again as the substitution changes. On
  Windows, Ctrl+F is Find, not vim's page down (but in the command line,
  see Command-line window). Each field keeps a history (`Field.remember`: the newest
  100, until Koil quits) of what it had when it was used (a match moved to,
  a replace, the bar closed, or a query replaced by Find's seed), and Up
  and Down put those back (`browse`) as the path history does, apart from
  vim's `/` history (the bar's query isn't a vim pattern). Find in
  Selection (Cmd+Option+L, Alt+L elsewhere, as in VS Code) keeps it to
  `vim.findScope`, spans as `:'<,'>s` keeps to (`selectionScope`: the
  selection, else the marked lines, which it unmarks as a command does,
  else `lastVisual`; a `V` selection's lines from the first's start to the
  last's end), and finds as `:'<,'>s` does too (`inRegion`), so `^` is
  only where a line starts. It's on at once when the bar opens with a
  selection that can't be the query (over lines, a block, marked lines),
  as VS Code's `autoFindInSelection: multiline`, and off when it closes.
  Opening the bar takes the editor's keys, which drops its selection, so
  leaving visual mode that way (`syncFromEditor`), as by `jumpTo`, keeps
  it in `lastVisual`, as vim does whichever way visual mode ends. Edits
  move the spans (`moveScope`, from `replaceRange` and `trackEdit`), and
  text put in at their edges goes in them, so undoing a Replace All puts
  its first and last matches back in. They're the buffer's only
  (`leaveBuffer` drops them), and drawn in `theme.findScope`, under the
  marked lines.
