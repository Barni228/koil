# Formats of what Koil keeps

- **Kept files**: what Koil keeps from one version to the next, so what an
  update must still read, all of it in format 1:

  | What | Where | Read by |
  |---|---|---|
  | Settings | Qt's `Settings` (see Settings) | main.qml's `settings` |
  | Shortcuts | JSON in the `shortcuts` setting, and in exports | `Txt.readShortcuts` |
  | Undo history | `history.json`, in the data dir (`data_dir`) | history.rs, with koil-core's `Applied` |
  | What a killed Koil did | `running-….jsonl`, there | history.rs's `stopped`, with koil-core's `Ran` |
  | Recent folders | `recent.json`, there | recent.rs's `Folder` |
  | The user's words | `words.txt`, there | spell.rs's `Words` |

- **Changing a format**: a change to any of these comes with a migration,
  code that makes the new format of what the user has. They mustn't lose
  it, nor find it set aside as `.broken`, which is only for damage (see
  Damaged files). Not every change is one: a new setting, a new field with
  a default (`#[serde(default)]`) and a new kind of undo step are read as
  they are, and an older Koil leaves out the field or the setting, and
  writes back the applies it can't read (see Undo history). What is one: a
  field, a setting or a value renamed or taken out, another type or
  meaning, another layout, and a setting's default (below).
  - **A file** of a new format has a name of its own, `history.2.json`
    (`FILE`), so the name is its version. When it isn't there but
    `history.json` is, Koil reads that one, changes it to the new format and
    writes the new file, whole or not at all, as it writes the others.
    `history.json` is copied, never renamed nor changed: a Koil killed
    halfway migrates again at the next start, a migration that was wrong
    can be done again by a version that has it right, and an older Koil (the
    one installed, beside a debug build, or one gone back to) finds its
    file where it was, and never one it can't read. What that one adds after
    isn't taken over, and an apply undone in the new one is still in its
    list, where koil-core refuses what can't be undone any more. A number
    inside the file would do less: a Koil from before could only set aside
    a newer file, or keep nothing as long as it's there.
  - Each migration takes one step (1 to 2, 2 to 3), so any older version is
    brought up through them all, and none is ever taken out. The one to 3
    deletes `history.json`, and leaves `history.2.json`: there's one older
    file at most.
  - `running-….jsonl` has the history's steps, so it changes with it: a
    new prefix, and `stopped` reads the older ones too.
  - The history's steps are koil-core's: one of its releases can change
    them, which the samples' tests (below) find after `cargo update`.
  - An export of shortcuts has no version, and is read at any time: so
    `Txt.readShortcuts` must take every format there was.
- **Settings' version** (`settingsVersion` in main.qml's `settings`, 1):
  the settings are all in one place, so they have a number, not a name. It
  goes up by one with each change of format, not with Koil's version, which
  most often changes none. Declared as the newest, it's what a new install
  starts with, and what's saved is loaded over it: so in
  `Component.onCompleted`, a number under the newest is a user's from
  before, whose settings are migrated there (before the line that has Qt
  save them all, see Settings), and then the number is set:

  ```qml
  if (settingsVersion < 2) {
      asks = confirmChanges !== "never";
      settingsVersion = 2;
  }
  ```

  A setting that changes gets a new name, as a file does, and the old one
  stays declared: it's read by its type that way (Qt turns what's saved
  into the type declared as far as it can: `"always"` was `true` as a
  bool), and an older Koil still has it. That one leaves the number as it
  is. A new default doesn't reach who has Koil already, as Qt saves all the
  settings, those never changed too: it takes a migration that changes the
  old default to the new one, which can't tell who picked it. A Koil from
  before 1.0 saved no number, which is taken for the newest: 1.0 gives them
  1. A saved value that Koil doesn't know must do what's safe: `asksFirst`
  asks, where it applied without asking. Neither the Settings window,
  `:settings` nor Restore Defaults has the number.
- **Format samples** (`tests/formats/`): each format as Koil writes it,
  made up, by its number: `history-1-macos.json` and
  `history-1-windows.json` (the trash is told apart otherwise there),
  `running-1.jsonl`, `recent-1.json`, `words-1.txt` and `settings-1.txt`
  (the settings as main.qml declares them, which saved_settings.rs
  compares). Those Windows reads have times of whole 100 ns, as its clock
  does: it would read another as less, and the test fail. The tests that
  read them (`test_reads_format_1`) fail when a format changes: then it's
  a migration that's missing, and the sample stays as it is, for the test
  to read through it. A new format has a sample of its own. Only a new
  setting is added to the newest one's. The shortcuts' sample is in
  tst_shortcuts.qml (`test_readsFormat1`), and the settings' values in
  tst_vim.qml (`test_savedValues`), as QML can't read files;
  tst_settings.qml's `test_settingsVersion` has a migration of settings,
  as above.
- **Damaged files**: only a history that isn't one at all (a disk that
  failed, an edit by hand) is set aside, as `history.json.broken`
  (`set_aside`), in place of one from before: it says where what's in the
  trash was, which can be got back by hand. Nobody would clean it up, so
  Koil deletes it at the first start after 30 days (`KEPT_BROKEN`,
  `take_old_broken`), counted from when it was set aside, which its time is
  set to. It's done on a thread, holding the history's lock, as another Koil
  could set one aside just then. Recent folders that can't be read are
  written over: they come back as Koil is used.
