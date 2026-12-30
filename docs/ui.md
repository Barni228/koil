# Theme and settings

- **Theme and zoom**: `Theme` (one, in main.qml, passed to every control)
  takes its colors from the editor's palette, so they follow the light or dark
  theme. When the theme changes, a `Palette` emits only `changed`, not its
  per-color signals, so a binding on `palette.base` keeps the old color;
  `Theme` copies the colors on `changed`, and QML reads them from `theme`
  (`theme.base`, `theme.highlight`), never from a palette. It also holds `zoom` (font size / default). Every text in the app grows
  and shrinks with View > Zoom (Cmd+ / Cmd- / Cmd+0), not just the editor:
  text in the editor's font uses `theme.font`, other UI scales its sizes by
  `theme.zoom`. Both are in pixels (`fontSize` too: `font.pixelSize`): in
  points, Windows' 96 dpi (macOS's 72 makes them the same) made the editor
  a third bigger next to the UI. New UI must do the same, and use `Panel` for a box over the
  editor, `Tip` for tooltips (keys that do the same go in its
  `shortcuts`, each shown as code, not in the text; other keys, commands
  like `:set wrap` and file names go in its text in backquotes, which
  `CodeLabel` shows as the help does: `Txt.parseCode`, `Txt.codeHtml`, and
  a shade a line behind each; with `plain`, the text is shown as it is,
  for a path, which can have a backquote) and `IconButton` for small
  buttons.
- **Settings**: `settings` (a QtCore `Settings` in main.qml) holds the saved
  values. One that isn't saved yet, as a new version has, makes Qt save all
  of them (`QQmlSettings`' `load`), but with the values they have at that
  point, before those declared after it are loaded: so an update to one
  with a new setting reset the user's shortcuts and Start in, though only
  from the second start on, as the first had loaded them.
  `Component.onCompleted` there has Qt take them all again, once they're
  loaded, before it writes them. They say which format they're in
  (`settingsVersion`), and one that's there already isn't renamed, nor its
  type or default changed, without a migration (see Settings' version). The ones in use are vim's (`fontSize`, `fontFamily`, `number`,
  `relativeNumber`, `syntax`, `wrap`, `visualWhitespace`, `shell`,
  `dirsFirst`, `findSkip` (see Finding), `autoSave`, `autoPairs` (see Auto pairs), `autoIndent` (see
  Auto-indent), `spell`, `spellCode` and `spellNames` (see Spelling),
  `colorScheme`, `confirmChanges`, `shellEnvironment`, `shellTerminal`, `previewer` (which app Space P tries first, only on Windows: `vim.hasPreviewer`, see Preview) and
  `previewWidth`, which `:set`
  changes, as View > Word Wrap does `wrap` (and dragging the preview
  pane's edge `previewWidth`, which letting go saves: see Preview):
  `root.vimSettings`; main.qml's `colorScheme`, `confirmChanges`,
  `shellEnvironment` and `shellTerminal` are bound to vim's), bound to
  the saved ones at startup. So the theme, when applying asks, the shell
  environment and the terminal (see Shell commands and Terminal) can be
  changed for a while, as the font is
  (`:set theme=dark`, `confirm=never`, `shellenv`, which is only in
  macOS's app: `vim.hasShellEnvironment`, and `guipty`, vim's, but not on
  Windows nor in the browser: `vim.hasShellTerminal`). The Settings
  window
  shows the saved ones and changes both (`changeSetting`), in every window
  (see New windows). The zoom and `:set`
  change only the ones in use, until Koil quits, so the Settings window
  doesn't show them. Their defaults (Cmd+0, `:set fs&`) are the saved values
  (vim's `default*` properties are bound to `settings`), not Koil's defaults.
  The theme is the app's (Qt's `styleHints.colorScheme`, see below), not a
  window's, so a window's change of it is every window's
  (`takeColorScheme`, through `System.callWindows`; one that already has
  it stops the calls), and a window that opens takes the one in use
  (`shareColorScheme`) rather than the saved one: `:set theme` lasts
  until Koil quits, not until its window closes. Until then
  (`hasColorScheme`), its own changes aren't shared: its `Settings` reads
  the saved one as it's made, which would undo another window's.
  Koil's own options (`:set hidden`, `gitignore`, `regex`, `sort`,
  `sortreverse`, `readonly`) aren't saved, and start off (sorted by
  name), nor is `fileformat`, which is the file's (see Line ends).
  `:settings`
  takes `:set`'s arguments for the saved ones, as the window changes them
  (`vim.savedSettings`, main.qml's `savedOptions`): vim's that are saved,
  and Start in as an option of its own (`startdir`), but the
  shortcuts. `fs?` shows the saved value and `fs+=2` adds to it, not to the
  one in use, and `&` is Koil's own default (the window's `defaults()`), as
  its reset buttons are. An option it doesn't save is an error that says
  `:set` has it, rather than a change that's quietly lost at quitting, and
  `:set startdir` is one that says `:settings` has it.
  Alone, it opens the window (Space ,). Explorer's shortcut, on Windows, is
  the window's alone, as whether it's on is the registry's to say
  (`explorerShortcut` is only its keys): Restore Defaults puts its keys back,
  and leaves it on or off. Start in
  (`startDir`, empty for the home dir) is only read at
  startup, with no path on the command line, so the Settings window writes
  it to `settings` alone, and so does `changeSetting`. It's a dir or pattern as the path field takes it,
  read from the home dir (`Document.startDir`), so it can't open a file;
  the folder button puts a picked one in with `~` (not on the web, whose
  picker gives no paths: see docs/platform.md, Web). The color scheme sets `Application.styleHints.colorScheme` (Qt 6.8+), which
  also switches the palette, title bar and menus; "system" unsets it. On
  the web, Qt reads no scheme from the browser (it's Unknown in both
  modes) and then gives windows a light palette but text areas a dark
  one, so "system" there has the scheme follow the browser's
  `prefers-color-scheme`, now and as it changes
  (`System.followBrowserColorScheme`, in web.cpp), which makes every
  palette match. The
  Settings window's size follows the zoom, so it isn't resizable
  (`theme.fitWindow`, the Shortcuts window's too, which sets its size and
  its limits in an order that never has it past them: Windows refused each
  such step of a zoom, with a warning). Its
  settings scroll (`scroller`, a `WheelFlickable`, as a drag selects in a
  field) past
  `maxListHeight` (440 at zoom 1, and never past the screen), with Restore
  Defaults under them, which asks first (`askToRestore`: a `ConfirmDialog`
  of the window's own, as the main one's would show behind it), as
  nothing brings the settings back, and Tab scrolls to what it goes to
  (`onActiveFocusItemChanged`). The pointer on a setting's name (its
  `SettingLabel`'s `HoverHandler`) shows what it does after a moment, in a
  `Tip` under its row (over it, at the view's end; `rowOf`: GridLayout
  puts the children that show three to a row), from the label's `about`,
  so its note (if any) is a short line. Only the name: anywhere on the row
  (and its note's), a tip showed wherever the pointer rested. They're
  stored in `~/Library/Preferences/io.github.barni228.Koil.plist` on macOS
  (Qt's name for it, from the organization domain lib.rs sets and the
  app's name, is the bundle ID, so they're the app's own defaults: one
  that differed only in case would be the same file under two names), the
  registry (`HKEY_CURRENT_USER\Software\Koil\Koil`) on Windows.
