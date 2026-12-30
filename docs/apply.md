# Applying, undoing and quitting

- **Apply and undo**: `Space Space`, `Space a`, File > Apply Changes… update,
  then `ConfirmDialog` lists `listing::actions` (paths relative to
  the open dir; `Koil::changes`, so a swap is its two renames, not the
  three steps through a temp name), a row each, with a checked box before
  it, all picked.
  The user leaves some out (j and k move the current line, Space or x or a
  click on the row toggles it, a or Select All picks all or none; the
  current line is highlighted only once one of those keys is used, and
  the first j or k only shows it, on the first line), and a line goes with
  what it needs (`needs`: a swap's other half, the new dir a file goes
  in): picking one picks those, leaving one out leaves out what needs it.
  Copy copies the list as text (the lines `v` selected, or all of it:
  `copyText`), as its rows can't be selected with the pointer. The
  question counts what's picked, and stays over the
  list as it scrolls. The word a line starts with is
  colored by the change it stands for (`root.changeKeywords`, passed to
  `ask` by the apply, undo and create questions only, as a conflict's
  lines are paths; `theme.changeColor`): ADD and RESTORE green, DELETE
  and TRASH red, MOVE yellow, COPY blue (`rowParts`). ADD was CREATE,
  which is as long as DELETE and ends as it does, so little but the color
  told them apart; sentences and buttons still say create ("Create it?",
  "`notes` created"). Yes applies the
  picked lines (`Koil.apply(picked)`, indexes into the `shown` actions
  `actions()` kept, given to `Koil::apply_only`, so only what the user saw
  is applied), and the rest stay pending, to apply later: koil-core moves
  them along with what was applied (a change inside a renamed dir follows
  it, one inside a deleted dir goes with it) and keys each by the path its
  file is at now (`Diff::after_steps`, `Koil::rekey`), so the status line
  says how many are left ("2 changes applied, 3 left"). It says how many
  of each kind it applied too, as the undo history's closed groups count
  theirs, most first ("8 changes applied (5 DELETE · 2 MOVE · 1 COPY)",
  `listing::action_kinds`, `kinds`), each word in its color in the list
  (`spans`, which `report` gives `Vim.showMessage`): "5D 2M 1C" was shorter, but C was
  CREATE (now ADD) as much as COPY, and other words ("5 deleted") would be a second
  name for what the list just said. Leaving a line
  out isn't discarding it: Discard (`d`, `ask`'s `extra`, as Delete from
  History is in the undo history's) takes the picked lines back instead
  (`Koil.discard`, `Koil::discard_only`: the diff without them, and
  without those that need one, which couldn't be applied, so it can
  discard more than is picked; nothing on disk changes), says how many
  of each kind it took back, as an apply does ("4 changes discarded (2
  ADD · 1 DELETE · 1 MOVE)": what's no longer pending, so those that
  went with the picked ones too; "discarded" says it did none, as the
  list's colors are those of changes not made yet), and shows the
  listing again as an edit (`showListing` not `moved`, as the IDs stay),
  which `u` takes back, also another dir's changes (see Update in
  docs/listing.md: `koilAtText`). Not if the open dir went with them, a
  new one (`moved`): the dir over it is listed anew, with nothing to undo,
  as the text before is another dir's, and read as this one's it had all
  its files deleted. With none picked, Yes and Discard are off
  ("Pick what to apply or discard"). After either, if any are left, the
  question is asked again about those (`askAgain`, from the listing as
  it is now), so what was left out can be applied or discarded next, as
  if it never closed (`ask`'s `again`): a line still there (by its text)
  picked as it was, so all left out, as the picked ones went (and so is
  one whose text changed, a move inside a dir that was renamed), the
  current line on its line, or the next one left, and it highlighted,
  the list scrolled and the choice highlighted as they were; not after
  one that failed, whose error the status line shows. `u` there
  (`ask`'s `undo`, `undoInApply`) undoes the listing's edits, as Esc, `u`
  and Space a would (from the path field too), as far back as changes
  what applying does: an update can be a step that doesn't (a renamed
  entry's icon), which the next update would do again, so `u` never got
  past it, and past a text it can't read, as a copy's between `yyp` and
  its new name, which was an error that closed the question. Koil reads the listing after each step (`readListing`, the
  update of `tryUpdate` without showing it), and it's shown once, after
  the last, then asked again with the current line at the same index
  (`ask`'s `row`), the lines still there picked as they were, and one
  that came back picked (as a discarded one was). With nothing left in
  vim to undo since an apply made from the question (after which vim
  started over), it undoes that apply as if it never ran
  (`undoApplied`): `Koil.apply` gives an `unapply` with it (its time,
  how many lines it applied and of which kinds, which the status line
  says it undid, as they're pending again, "3 changes undone (2 MOVE ·
  1 COPY)", and what was pending before it, koil-core's
  `Koil::pending`), which main.qml keeps with the listing as
  it was, its text and vim's buffer (`appliedFrom`, newest last), and
  `Koil.unapply` gives back to `Koil::unapply`, which undoes it while
  changes are pending (only the last apply), and has what was pending
  before it pending again, the applied changes too, in every dir; vim
  gets the listing back, undo history and all, so the next `u` goes on
  from there, and the question is asked as it was before it (its
  `place`), the applied lines picked again. The apply can have renamed or
  deleted the open dir, and Koil opened the one it was in: `unapply`
  opens what was open before again (`listing::Place`), as the text was
  put back over the dir above otherwise, and the next `u` had its lines
  read as that dir's, all of whose entries were then to be deleted. If it
  can't be opened (`moved`), vim starts over. A new question starts over,
  and so does one that fails, as the older ones need it undone first.
  With nothing in vim to undo and no apply made from the question, it
  says so, rather than ask to undo the last apply (which can't be undone
  while there are changes). `v` there (in any list to
  pick from) selects lines, from the current one to where `j` and `k`
  (or `g` and `G`, the first and last line: `moveToEnd`) take it (`anchor`, drawn in `theme.marked`), which Space or `x` then
  picks, or leaves out if they're all picked (`toggleSelected`), ending
  the selection, as `v`, `a`, a click and Esc do (Esc cancels only
  then). The uppercase of a key that acts on the picked lines acts on
  the current line, or those `v` selected, picked or not, in any list to
  pick from (`answerHighlighted`, `answer`'s `lines`, `chosenLines`;
  Shift shows the current line, if it isn't yet, and the buttons show
  `Y` and `D` while it's held, see Questions): `Y`
  (Yes; not on a line Yes can't do) and `D` (Shift and the button
  apart's key: Discard here, Delete from History in the undo history,
  which lists what it deletes, `forgetApplies`). What takes more than was
  chosen asks first, listing them all (`confirmMore`): an apply or an
  undo the lines it needs (`withNeeds`: `applyLines`, `undoLines`), and
  a discard the lines that need it (`withDependents`: `discardLines`,
  `d`'s too); Cancel asks the list again as it was before (`ask`'s
  `again` taking what `place` gave), and Yes does it, then asks it again
  so (`applyPicked`, `discardNow`). The choice that isn't Yes is Cancel (`ask`'s `cancel`), as it
  leaves them all as they are (No would read as leaving them out). After an apply vim starts
  over (koil refreshed: new IDs for renamed paths), with the cursor where it was (`listingSpot`: the
  same line; the listing's cursor even while vim is in the path field) and
  the view as it was; so does undoing an apply. If an action fails, those
  that didn't run stay pending too. The "Ask before applying" setting
  (`confirmChanges`, `:set confirm` for a while: always, when deleting,
  never; `asksFirst`) can skip
  the confirmation (but not `Space a`'s or File > Apply Changes…'s: `ask`),
  applying every line (`deletes` says which delete), and Enter's create's
  too, and `ZZ`'s in the listing, which is Space Space and quitting.
  `:confirm q` always asks, as `ZZ` does in a file or the scratchpad
  while the listing has changes, which weren't in view. The question when
  quitting is whether to quit without the changes; there, what's left out is lost with them
  ("Apply 2 of these 5 changes and quit without the rest?"), and there's
  no Discard, as No quits without them all.
- **Pending changes** (`listing::Pending`, `StatusLine.pending`): how
  many changes of each kind there are to apply, "2 DELETE · 1 MOVE",
  shows in the status line before the position, in the words, order and
  colors an apply says what it did in. A deleted line is just gone, and
  what's changed in another dir isn't in the listing, so only the
  title's `•` said there was any of it. On the right, as messages, the
  mode and the command line take the left in turn. It's what applying
  would list now, before any update: `listing::check` reads the edits
  into a copy of koil-core's Koil anyway, to find the problems, and
  counts that one's `changes`, so it comes 200 ms after the last edit,
  with them. An entry pasted from a zip is new to that copy, but counted
  as the COPY the update makes it. With an error the edits can't be
  read, so there's no telling: the counts from before stay, dimmed
  (`pendingKindsOld`), as none would say nothing is pending; so do they
  while another listing's are still being counted. Counting 5,000
  changes takes some 100 ms, over three times what the check did, so
  it's all on a thread (see Waiting). It isn't shown over a file, whose
  changes it would seem to be, nor with a command line, nor a message
  (until the user types on) or a mode that doesn't fit beside it, which
  would lose its middle or go over the text. Else it shows wherever it
  fits, with room left for a position of five digits and three (`room`):
  it was hidden once it took more than half of what the position left,
  so four kinds went as the cursor got to line 10, whose position is a
  digit longer. The keys typed of a command (`keysView`) are left of it,
  or each would move it.
- **Undo history** (`undoApply`, koil-core's `Koil::undoable` and
  `Koil::undo_some`): `Space u` (from the listing or the path field)
  updates (vim's undo may have taken the buffer back past an update) and
  lists the applies (and Enter's creates) koil can undo, newest first, in
  `ConfirmDialog` (`listing::history`, a `HistoryList`): each a heading
  (a group, see Questions: its time, and its dir if it isn't the open
  one, with how many changes it has at the row's end), over what undoing
  it does, a step a line to pick from, relative to its dir, so one change
  of an apply can be undone without the others (it was all of an apply
  or nothing). The cursor is on all of an apply at first, as it was
  when an apply was a line: `j` and `k` go from apply to apply, Space
  picks all of one (its heading's box shows whether all, some or none
  are picked), and `Y` and `D` take it. `l` (or Right, or Tab) goes into
  it, where the cursor is on one of its steps, and `j` and `k` stay in
  it, until `h` (or Left, or Tab again) goes out. An apply with more
  than `SHOWN_STEPS` (10) steps shows only three of them while the
  cursor isn't in it, those picked first, then a row that says how many
  more it has ("… 21 more"), and its heading says how many of its steps
  are of each kind, in their colors (`16 MOVE · 4 TRASH`), in place of
  how many it has, so what's in it can be told without going in; going
  in shows them all, as a click on that row or its arrow does. The
  time is in the color of how old it is
  (`listing::age`, by what `time_ago` counts it in; `theme.ageColor`:
  under a day cyan, days blue, weeks purple, months dim, a year or more
  faint, so the newest stand out, and none is a change's color), which
  main.qml gives the heading as its `lead` (`{ length, color }`, the
  start of a row's text in a color: `rowParts`); koil refuses while changes are pending.
  None is picked at first, and the first row is highlighted at once
  (`ask`'s `showRow`). `/` searches them, as any list to pick from (see
  Questions): typing a file's name shows only what was done with it,
  and the applies that have it. `u` or Cmd+Z with nothing left
  to undo in vim emits `nothingToUndo`, and `undoLast` asks only about
  the last apply alone: "Undo the last apply?"
  over every step undoing it does, relative to the open dir
  (`HistoryApply::steps`), all of which it undoes, or says why it can't
  be undone (`HistoryApply::blocked`, the apply's as a whole). Not from the
  path field, whose undo history is its own. A step needs the steps that
  run before it (a newer apply's, or one before it in its own) that
  changed a path it changed, or one in it or that it's in
  (koil-core's `UndoableStep::needs`), which picking it picks. One that can't
  be undone now (koil-core checks it against the disk, with the steps
  it needs: something gone, or taken, or emptied from the trash) says
  why on a line under it, in the error's color, and is dimmed, with a
  crossed out box (`blocked`, the reason), but the other steps of its
  apply can still be undone. Yes undoes the picked
  ones, newest first (`Koil.undo(picked)`, indexes into the steps
  `history()` gave, which `Koil` keeps as `shown_steps`, each an apply of
  `shown_history` and one of its steps: `picked_steps`), and is off while one that
  can't be undone is picked (`blockedPicked`); a step koil can see won't run
  undoes nothing. The status line says how many of each kind it undid,
  as the list has them ("3 changes undone (2 TRASH · 1 MOVE)",
  `listing::undo_kinds`), the words in their colors, as an apply's (see
  Apply and undo). An apply keeps the steps that weren't undone, under
  the same time, and goes once it has none. Delete from History (`d`; `ask`'s `extra`, a button
  on the left, apart from the choices, where the highlight doesn't start,
  so Enter answers it only once it's moved there, and off while none is
  picked) asks again, then forgets the picked steps
  (`Koil.forgetHistory`, `History::forget`, by their apply's time and
  their index in it, also for other Koils; an apply keeps its others),
  so they can't be undone: it's what one that can't be
  undone is picked for (its box filled in the error's color, with a
  cross; `a` picks only the others). An older step that needed one deleted is then checked
  against the disk without it. `A`, or Select Unavailable, a button that's there only
  if there are any, picks all that can't be undone (`PickList.pickStuck`),
  so `A` and `d` clear them out: only those that are `stuck`
  (koil-core's `UndoableStep::stuck`), blocked by themselves, as one
  blocked only for a step it needs may well be undone once that one is
  forgotten (a folder renamed, then a file made in it that's gone now:
  the rename can still be undone), and never a step a stuck one needs,
  which may be fine. They're not deleted on their own, as some come
  back: what's on a drive or a share that isn't connected is gone too,
  and a path that's taken can be free again, and the newest `KEPT` are
  all there ever are. Undoing always asks (a `u` too many mustn't change files
  unasked). The history lasts across sessions (`History` in history.rs):
  it's in `history.json` in Koil's data dir (`~/Library/Application
  Support/Koil` on macOS, `%APPDATA%\Koil` on Windows), the newest
  `KEPT` (100), and every Koil running shares it: `History::merge`
  reads the file and merges both ways after anything that changes
  koil's (an apply, a create, an undo, and a sync whose steps followed a
  rename, `merge_changed`), and before the history is shown or undone.
  A sync merges first what another Koil wrote since (`merge_new`, by the
  file's time and size), as it finds what that one renamed: koil-core has
  the steps before a rename follow it, but not before an apply that did it.
  Applies are told apart by their time, and what both had at the last
  merge (`last`) tells one the other Koil added from one this one undid.
  A file that can't be read (half written) is as it was at the last
  merge, not empty, which would make every apply one the other undid, and
  each Koil writes it through a temp file of its own
  (`history.json.<pid>.new`). It's then written over, but kept as
  `history.json.broken` for 30 days (see Damaged files; a change of its
  format takes a migration instead, see Changing a format), and an apply in it that has something this Koil
  doesn't know, as a newer one's can (the installed one and a debug build
  share the file), is written back as it was: a Koil that started with
  such a file had no history, and wrote only its next apply. Two merge
  one at a time (`history.lock`), or what one wrote while the other
  merged was lost to both; one that waited a second for the other leaves
  it to its next merge (three Koils with 60,000 changes each lost some 4 of
  90 applies when it went on without the lock), and what couldn't be
  written isn't taken for what the file has (`last`), or the next merge took it for
  undone by another. An apply is in the history only once all of it
  ran, so each step of an apply, a create or an undo is also kept as it
  goes (`changing` in koil.rs, koil-core's `Koil::recording`), a line
  before and after each in `running-<pid>-….jsonl` next to it, locked while its Koil runs,
  which the merge after it takes away. A Koil that's killed meanwhile (a
  Force Quit of a long apply) leaves it, unlocked, and the next merge has
  what it did in the history (`Ran::recover`), so it can be undone, also
  a swap that stopped halfway, with a file under a temp name.
- **Deleting for good** (koil-core's No trash; read its CLAUDE.md): a
  share's folder has no trash (nor has a drive on Windows that isn't a
  fixed disk, or whose bin is turned off, and its bin takes nothing
  larger than it may hold, nor most paths of 260 characters or more), so a
  delete there would be for good. Koil asks first; the question doesn't say
  why, as each can have its own reason. `Koil.apply(picked, forGood)` without `forGood` applies nothing
  if a picked delete has no trash (`Action::deletes_for_good`, on the
  work's thread, as it asks the disk, see Waiting), and gives those
  lines (`forGood`, as the list had them); `applyPicked` then asks
  (`askForGood`: "Delete Permanently", whose Cancel asks the list again as
  it was, as confirmMore's does), and applies with `forGood`, which
  gives koil-core their paths (`apply_only`'s `for_good`): consent only
  lets it, so one that has a trash since still goes there. That's also
  the never-ask path's question (Ask before applying: never), and
  quitting's. Each is then an `Undo::Lost` in the history, a RESTORE
  that can never run (`Blocked::DeletedForGood`: "`a` was permanently
  deleted"), so the apply's other steps can
  still be undone, and the history says what was done. Undoing a create
  there trashes it, which would delete it for good too: `Koil.undo` and
  `Koil.unapply` ask the same way (`undo_for_good`; `undoPicked`'s and
  `undoApplied`'s `forGood`), and `Koil::undoable` doesn't count it as
  blocked, so the list doesn't show it so. The list to apply doesn't say
  which have no trash before: asking the disk for each line, for every
  list, would be slow on a share, and the question after says.
- **Deleting now** (`Space d`, `:rm`; `deleteForGood` in main.qml, koil-core's
  `Koil::delete_now`; read its CLAUDE.md, Deleting now): deletes for good
  also where there's a trash, for what's too big to keep there, say, where
  `dd` and applying leaves the disk as full until the trash is emptied. A
  key of its own, not one in the list to apply, whose `d` and `D` are
  Discard. It acts on the lines `Vim.linesForKey` gives: those selected
  (`visualCommandKeys`), else the marked ones, else a count's from the
  cursor's; and `:rm` on its range's, which `commandKey` hands on with
  `keyCommand`. The marked ones stay marked, as Cancel leaves them there.
  `Koil.pathsOnLines` finds where they are on disk, as for `!`: a line that
  renames an entry is where it is now, and one that's new or a copy is an
  error. The listing is updated then (as before Enter on a new file), as
  what's refused goes by Koil's changes: one that copies it, or moves
  something out of it, has to be applied first (`listing::delete_steps`,
  which gives the lines to ask about too), or what the user moved out of a
  folder would go with it. It always asks, whatever the setting (Ask before
  applying: never), as `Space d` is near `dd` and Space Space, and with
  `noEnter` (see Questions), so an Enter out of habit does nothing. Then
  it's done at once (`Koil.deleteNow`, through `changing`, so it says how
  far it is, and Esc stops it: see Stopping an apply), not as a change to
  apply, and the listing syncs, as after another program's delete (see
  Changes on disk): only the lines gone leave it, and the user's edits and
  vim's undo of them stay, where showing it again, as after an apply,
  would drop that. The sync asks nothing about a line that renamed it. It's
  in the undo history as an apply of its own, `Undo::Lost`, so `u` with
  nothing left to undo says it can't be undone, and Space u lists it, to be
  deleted from there. Not from the path field, where it would be the open
  dir, nor in a file or the scratchpad.
- **Stopping an apply** (koil-core's `Progress`, `Koil::with_progress`; read
  its CLAUDE.md), also an undo and a create: `changing` gives koil-core one,
  which says how far it is and stops it, both from Qt's thread. While
  it's waited for, main.qml's `progressTimer` asks `Koil.progress` for what
  the status line says 10 times a second, as each step telling it would be
  thousands of events: "Applying 3 of 12: 1.2 of 2.7 GB… (Esc to stop)"
  (`listing::progress_text`: the change it's at, counted as the question
  lists them, so a swap is two; what's copied of what there is to copy,
  which a move to another disk is too; and how many files were deleted for
  good). Sizes rather than a percent, as 1% of a big copy can take minutes,
  and then nothing seems to happen. Esc doesn't wait for the file it's
  at, which can be all of it: what it's copying is removed again, so each
  change is made whole or not at all ("Stopping" meanwhile, as removing many
  files takes a moment), but a swap, once begun, is finished. Only a delete
  for good stops halfway through a folder, as that keeps what's left, and
  the status line says a part of it is gone. What was done is in the
  history, and what wasn't is pending still ("Stopped, 3 of 12 changes were
  applied, 9 left", as an error, as "Stopped waiting" is). As after an
  apply that left some out, the question is asked again (`askAgain`), with
  those left picked: y goes on, and u undoes what was done (`Koil.apply`
  gives its `unapply` then too), which the listing's own `u` couldn't while
  changes are pending. Not when it wasn't asked, nor quitting (ZZ, `:conf q`),
  where the window stays open. A create that was stopped opens nothing.
- **Waiting** (work.rs; `waitForWork` in native.cpp): an apply, an
  undo and a create (Enter on a copy, and the copies made before a
  command or a file opens: a big folder's froze the window), what's
  unpacked of a zip (see Zips), what reads the listing from disk (`open`,
  `update`, `take_settings`, `discard`: `reading`), and what else asks a
  share's folder (`reads_remote`: `remote::is_network` of the open dir,
  the location asked for, or a dir changed in another listing,
  `on_share`: `render`, `complete`, `file_at`, `target_on_line`,
  `create_steps`, `copies_of`, `kind_at`; mounting, see Shares)
  run on a thread of their own (`with_koil`: on a clone of koil-core's
  Koil, which then takes its place; `ask_koil`, what changes nothing of
  it; `in_work`), as a share whose server is gone has
  `readdir` wait 2 minutes, and a big apply (a move across volumes, a
  copy) or a pattern's walk (a slow disk's, a million files') took long
  anywhere, Koil frozen meanwhile. (A sync runs on one too, but nothing
  waits for it: see Changes on disk.) Qt's thread first
  waits 50 ms (`BLOCKS_FOR`), as it would have anyway: most work is done
  by then, and nothing else runs meanwhile. Reading this computer's disks,
  it waits half a second (`READS_FOR`): the walk of a home dir takes
  0.3 to 0.4 s, and what's typed right after Enter would be dropped
  by what comes next, where now it comes in once the listing is there.
  Then it waits in a nested
  `QEventLoop`, so the window draws: `Koil.waiting` ("Applying",
  "Reading", "Undoing", "Copying", "Creating", "Unpacking", "Connecting")
  shows in the status line, where
  the position is ("Reading… (Esc to stop)"), and a
  `WaitFilter` on the app drops the user's input (keys, clicks, the
  wheel, drops; a window's Close is refused, so quitting is too), but
  Esc, which does what `work::OnEsc` says (the filter asks `Work::stop`).
  It stops waiting for a read (`Leave`): `work::run` gives None, what the
  read gives is dropped, and Koil is as it was ("Stopped waiting"), its settings too, as
  `:set`, the sort menu and `g.` show them (`keepUsedSettings`: `gsm`
  stopped was then in use for vim, so `gsm` again did nothing); a walk
  ends there too (koil-core's `Koil::until`), but what waits for a server
  goes on; and `render` then shows the listing without what it asks the
  disk for (`listing::render_read`: where links point, which files can be
  run), as koil has read it by then. An apply, an undo or a create
  (`Koil.changesDisk`) isn't left to itself, as its history must be kept
  (if the app quits meanwhile, it still waits): Esc has it stop (`Stop`),
  and it's waited for until it did (see Stopping an apply).
  The work's thread can't reach the loop, which polls it every 10 ms.
  Qt's timers and signals do run in the loop: `syncListing` and
  `sortCounted` (`midway`), `checkFile` and `checkTimer` hold back while
  `koil.waiting`, and the
  calls that would change koil-core's Koil (which the work's clone will
  replace) do nothing then, but say "Still applying" (`busy`): what's
  left is macOS's menu bar, which Qt's events don't go through. What
  decides to wait mustn't wait itself: `is_network` asks only the mount
  table (see Shares). What's asked of the disk as the user types can't
  wait so, as their keys are dropped meanwhile: on a share, the listing's
  problems (`check`) and the path field's colors (`pathSyntax`) are looked
  for on a thread (`Newest`, one at a time, then the last one asked for),
  which Qt's waits 50 ms for, and come later if it takes more (`checked`,
  `pathColored`; `checking` meanwhile, for `sortCounted`). The problems are
  so on this computer's disks too, as counting many changes takes a while
  (see Pending changes), in a lane of their own (`Typed::Problems`), which
  a share that hangs doesn't hold up. Measured with
  the server paused (`docker pause`) and smbfs's cache run out (30 s):
  `-` from a file froze for 15 s in `render`'s `looks`, and so did the
  check after a key, and `pathSyntax` after both. So does a check of a
  listing with entries pasted from a share, wherever that's open (its IDs
  that aren't listed there, `any_remote`: a paste into a folder of this
  computer froze it), and what the scratchpad shows of those
  (`pasted_looks`, then `pastedLooked`; until then only the dirs they're
  from, `pasted_from`). `K` can't wait either, as its box follows the
  cursor: it says "Reading…" until what's read on a thread comes
  (`infoRead`, dropped once it's closed or asked for something else:
  `infos_asked`). Space r, Space o, Space O and Space P ask what's there
  first as Enter does (`entryPath`, by `kindAt`), as what shows it
  (Explorer, `gone` in system.rs) asks again on Qt's thread. Windows has
  no cache for any of it, so each froze every window for as long as the
  server hung, over 72 s. What isn't on the thread still waits there: a
  file's reading and saving, the list to apply (`actions`).
- **Changes on disk** (koil-core's `Koil::sync`; read its CLAUDE.md): the
  listing shows what changes on disk as it happens, keeping the user's
  edits. `Koil.watch()` (after every `showListing`, sync and answer) has a
  `notify` watcher watch what `Koil::watched` says, and the dirs whose
  sizes are kept (see Stale sizes), changing only the watches that
  changed, at once (`paths_mut`: on macOS each change restarts the
  FSEvents stream), and only if the dirs did. On Windows it's a watcher of
  Koil's own (`DirWatch` in watch.rs, also of the file that's open), as
  `notify` has each dir it watches open, and Windows renames no folder
  while one deeper in it is open: with a window in `d/sub`, or a change
  made there, no program could rename `d`, nor Koil itself, which said
  that another program had it open. So only a drive's root is opened, and
  the folder in it that has what's watched, with everything in it (like
  `C:/Users`): nothing above those can be renamed. What isn't asked for
  is left out by its name (`wants`), before any path is made of it, but
  not that a folder above one of those is renamed, so the listing follows
  it. While a program made and deleted 1,800 files a second in the home
  dir, it took a tenth of a core, and nothing worth measuring otherwise.
  It rests 30 ms after some changes, so many come at once. `notify`
  also drops what changes when there's no room for all of it; this one says
  so, and the listing is read again (and its sizes, see Stale sizes). A
  share's folder is opened itself, as before, so one above it still can't
  be renamed while Koil shows it: other computers may write all over a
  share. Once its server is gone, so is the watch, and after a moment
  without Wi-Fi the listing stayed as it was, with an error from then: so
  the watcher's thread opens the folder again every 5 s until it can
  (`found_again`; a try takes Windows some 6 s while the server is off,
  and it connects again some 25 s after it's back), and then says that
  anything may have changed, which has the listing read again and takes
  the error away (`syncFailed`). The watcher's thread
  skips reads, writes (unless sorted by a size or a date, see Sorting) and
  events `Watched::affects` says can't matter (`Filter::matters`), but
  not a `chmod` that makes a file listed one that can be run, or one that
  can't any more (see Colors): it comes as a change of metadata, as a
  write's new time does, so for a file listed (`Filter::files`, from
  `listing::looks`, by its path) the thread reads its permissions again
  (`listing::runs`), which costs a write one `lstat`, and only a change of
  what its name shows syncs. Windows tells a write as it does a change of
  attributes (`ModifyKind::Any`), so there only one that hides a file
  listed, or may show one that wasn't, does (what a sync takes out isn't
  listed any more, or one that's shown again never came back). Then it
  queues `changedOnDisk` once per burst (`queued`). `syncTimer` then syncs
  (`syncListing`) 100 ms later, and not again for four times as long as
  the last sync took (a pattern's walk can be slow; `scheduleSync`); not
  while a file is open (`showListing` syncs when the listing is back), nor
  the command-line window, nor while the user is halfway through something
  (`midway`, as `canSync` says; it goes on once they aren't). A
  share's dirs are watched another way on macOS (see Shares).
  - *In the background*: `Koil.sync` reads on a thread, in a clone of
    koil-core's Koil (`Current::copy_to_read`), and Qt's waits for it for
    10 ms only (`SYNC_BLOCKS_FOR`: most dirs are read by then); else
    `synced` says it's done. The user goes on meanwhile, where waiting as
    for an Enter (see Waiting) would drop what they type, and nobody
    asked for it. With a pattern over 300,000 files open, a window with
    files coming and going in it froze for 0.15 s of every 0.75 s; now it
    misses a frame. `showSynced` then takes it (`Koil.takeSync`: the clone
    takes Koil's place) and merges it, if neither the listing nor Koil
    changed since: an edit stops the reading (`stopSync`,
    `Koil::until`), as it's how the listing it was given changes, and so
    does any change of Koil (`Current`'s `DerefMut` and `set`, so none can
    be missed). Then it's read again, once the edits stop for a moment:
    someone who keeps editing sees what changed when they pause. One
    that's read while the user is halfway through something is kept until
    they aren't, unless they edit.
  - *While the user is halfway through something* (`midway`), the listing
    stays as it is: while they type (insert and replace mode, also in the
    path field), select, or are in the middle of a command (`d`, `:`, a
    `:s` that asks), a macro runs, a box is open or questions are asked,
    or Koil waits. It synced while they typed before, around the cursor,
    but a name half typed could be a new file's (a line `no` on its way to
    `notes` became the entry of a `no` that came, which applying would
    then rename), and a question that came up (the file being renamed is
    gone) took the next key for its answer, `y` to delete among them. In a
    selection, an entry that came was deleted with it by `d`. A command's
    second key (`yy`) could answer too. The line typed is then merged as
    any edit, right after Esc: kept, or asked about.

  `listing::sync` parses the
  buffer as the user has it (errors and all), gives it to `Koil::sync`,
  and turns its entry edits into text edits (`merge`): a line changes or
  goes for its entry, and a new one goes where `render` would put it among
  the lines with IDs (a new entry's after the last entry), as few spans as
  possible, without the line breaks around them (`trim_breaks`). Vim makes
  them with `mergeEdits` (see Edits from outside), from the listing
  (`mergeListing` switches from the path field and back), and they don't
  make the listing modified, but go in each text undo goes back to as well
  (`listing::steps`, see Edits from outside). A renamed open dir puts its new path in the
  field; a gone one shows its parent as a new listing (`moved`). What goes
  against the user's edits comes as one question per kind (`Question`:
  "`a` was renamed to `b` on disk, but you deleted it. Delete it anyway?"),
  asked in turn (`askConflicts`, chained by `ConfirmDialog.ask`'s `after`,
  which also runs when it's closed by a click outside). Until answered it
  stays the safe way; Yes resolves it (`Koil.resolve`), as an edit undo
  can take back.
  - *Read again for something else* (`followDisk`, `listing::changed_since`):
    an update that opens the dir again (a sort, `:e .`, `gr`) or a discard
    can find what changed before a sync did: in the moment before the
    watcher tells, after a name was typed (`midway`), or long after, on a
    share, whose other computers' changes nothing tells. What it finds is
    shown as an edit, so undoing it, or anything before, went back to a
    text without the file that came, which Koil then took for deleted. So
    `showListing` has it merged first, as a sync's, into the text and
    vim's undo steps, and only then shows the rest as an edit. What came
    is what's listed now (koil-core's `Koil::listed`) and wasn't when the
    listing was shown or synced last (`KoilRust::on_disk`), and is in no
    text there is; a text from before an apply that `u` in the question
    undid (`restored`) goes by the texts alone, as it can lack what a sync
    added since.
- **Quitting**: `modified` (the title's dot) is the file's unsaved
  changes, or in the listing, edits or pending changes
  (`pendingChanges`: `koil.hasChanges()` after each update, koil-core's
  `has_changes`, from the diff alone). An edit
  makes it only if the text isn't what it was (`unedited`, as the file
  was opened or saved, or the listing shown, with its hidden text;
  `checkModified`), so `a` typed and deleted, or undone, leaves it off.
  The texts are compared only when they're as long (`System.sameText`).
  A sync merged into an edited listing makes that unknown (null) until
  it's shown again. `:q` updates first (`unsaved`); `:confirm q` asks to
  apply the changes, where No quits without them, and so does `ZZ` in the
  listing, unless the "Ask before applying" setting has it apply them
  unasked (one that fails keeps the window open); if the listing can't be
  read (errors, or a path that can't be opened), they ask instead whether
  to quit without them, under the update's error. `:wq` updates, as `:w`
  does, then quits as `:q` (`quitCommand`), so it doesn't apply either.
  Its key is the window's close button's, Cmd+W (see Closing the window);
  Shift+Esc was too, in normal mode, before that asked.
- **Quitting**: `:q` with unsaved changes fails (E37), unless autosave
  saves them first (see Autosave); in the file of the user's words
  (`:spellwords`, see Spelling) it goes back to what that was opened over,
  and quits as `:q` does there, after `:q!` too, as its `!` wasn't for the
  changes there (`quitApp`); `:confirm q` asks
  instead, in a `ConfirmDialog` rather than a `MessageDialog` (which is native
  on macOS, can't use the editor's font or vim's keys). `ConfirmDialog.ask`
  takes what Yes and No do; without a No action it offers only Yes and No.
  Every file shown has a path, so with none (nothing is shown: the home
  dir couldn't be listed) `:w` is vim's E32.
- **Closing the window**: its close button, File > Close Window (Cmd+W;
  Ctrl+W or Ctrl+Shift+W elsewhere) and the system quitting Koil closed it, or
  would, whatever was unsaved. Now `onClosing` refuses the close while
  there are unsaved changes (`unsavedChanges`, once autosave has saved what
  it can) and asks as `:confirm q` does (`askToClose`, `quitCommand`), so
  it's one question wherever it's asked, and the window closes once it's
  answered. `unsavedChanges` is the file's, those of the files kept under
  the scratchpad or the words' file (`keptUnsaved`), and the listing's that
  aren't applied, also with a file open over it, or that Koil couldn't
  read as the scratchpad opened over it (`heldListing`, see Scratchpad). macOS shows it as the dot
  in the close button (`setUnsaved`, `NSWindow`'s `documentEdited`), and
  the title has a kept file's own (`👻 (notes.md •)`), as its dot went
  with it. A question that's open is answered first, and a running command
  stopped (the status line says so). `closedByCommand` is for what was
  asked or forced already.
  While Koil waits (an apply), neither asks (`stillWaiting`): every update
  fails then, so the question said that the changes can't be applied, and
  the listing, shown again under it, took its keys. Only macOS' menu bar
  gets that far (see Waiting).
  File > Quit asks in each window with unsaved changes, one at a time,
  this one first (`quitKoil`, `askToQuit`; `quitAsked` tells every window
  that one asks), before any closes, so a cancelled quit closes none that
  wasn't answered: Qt closes those with nothing unsaved first, scratchpad
  and all, then stops at the first that refuses. Once the one asked closes
  (`quitsAfter`), the first of the others goes on (`goOnQuitting`), and
  with none left to ask, Qt quits. The Dock's Quit and a logout don't go
  through `quitKoil`, so a window that refuses only stops them, and asks.
  Windows closes no window when it shuts down or signs out: it asks each
  program, and Qt, which only tells it (`commitDataRequest`), said yes at
  once, so unsaved text was gone, and an apply cut off halfway. Now
  native.h's `askBeforeSessionEnds` says no while a window has unsaved
  changes, or Koil applies (`keepsSession`, whose reason is given to Windows
  for its own screen, which can also shut down anyway), and `quitKoil` asks
  about them.
  Not on the web, whose tab the browser closes.
