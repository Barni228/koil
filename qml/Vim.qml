import QtQuick

import "text.js" as Txt

// Vim emulation for a TextEdit. The editor keeps the text; this object keeps
// the mode, the cursor (a character index: in normal and visual mode the
// cursor sits *on* the character at `cursor`), registers and undo history.
// While a key runs, vim edits a copy of the text, which the editor then gets
// as one edit through editor.insert/remove, so the view keeps its scroll
// position (see Batches).
QtObject {
    id: vim

    required property Item editor
    property Flickable flickable: null
    // Object with clipboardText(), clipboardData() and setClipboardText(text,
    // data): backs the "+ and "* registers. No other register touches the
    // system clipboard. data is Koil's own (the hidden texts).
    property var clipboard: null
    // What files another app copied to the clipboard (Finder, Explorer)
    // paste as in Koil's listing, in place of the text it has for them: a
    // function that gives lines as a register holds them (see
    // getRegister), whose icons hide their IDs, or null if there are none
    // (or it isn't the listing), or "" if they can't be read, which it
    // says, and nothing is pasted.
    property var clipboardFiles: null
    // In Koil's listing, a function that gives lines (as a register holds
    // them) so pasting them moves their entries, rather than copies them, or
    // "" if none can be, which it says: Cmd+Option+V on macOS, as Finder's
    // Move Item Here.
    property var moveLines: null
    // Object with regexError(), regexMatches(), regexBefore() and
    // regexGroupNames() (System's): the regular expressions the search, :s
    // and the find bar look for, PCRE2's. Without one (the tests), they're
    // QML's RegExp (see Txt.regExp).
    property var regexEngine: null
    property real lineHeight: 16
    // How wide a column is (a character of the editor's font).
    property real charWidth: 8
    // Where the first line's row starts in the editor: its top padding.
    property real textTop: editor ? editor.topPadding : 0
    readonly property int pageLines: flickable ? Math.max(2, Math.floor(flickable.height / lineHeight)) : 20

    // "normal", "insert", "replace", "visual", "visualLine" or "visualBlock"
    property string mode: "normal"
    property int cursor: 0
    property int anchor: 0
    property string pendingKeys: ""
    property bool awaitingReplaceChar: false
    property string commandLine: ""
    // Index in commandLine that the command-line cursor sits on (1 or more;
    // index 0 holds the ":", "/" or "?").
    property int commandCursor: 1
    // What the command line had as it opened (":", or ":'<,'>"), see
    // commandLineKey's Esc.
    property string commandGiven: ""
    // The other end of the command line's selection, an index like
    // commandCursor, or -1: what's selected is between the two (see
    // commandLineEdit), [commandSelectionStart, commandSelectionEnd).
    property int commandAnchor: -1
    readonly property bool commandSelecting: commandLine !== "" && commandAnchor >= 1
        && commandAnchor <= commandLine.length && commandAnchor !== commandCursor
    readonly property int commandSelectionStart: commandSelecting ? Math.min(commandAnchor, commandCursor) : -1
    readonly property int commandSelectionEnd: commandSelecting ? Math.max(commandAnchor, commandCursor) : -1
    property string message: ""
    property bool messageIsError: false
    // Whether a key was typed since the message was shown, in a mode that
    // keeps it (insert, visual): the status line no longer shows it whole,
    // over the text, if it's long (see StatusLine's messageWhole).
    property bool messageRead: false
    // The message while it changes as it comes (a running shell command's
    // last line, see showMessage), which the status line keeps to a row:
    // its rows would move over the editor with it. Another message isn't.
    property string liveMessage: ""
    // The message's parts in a color of their own, while it's the one they
    // were given with (see setMessage): `{ text, spans }`, each span
    // `[start, length, kind]`, "key" for a key it names (see Txt.key), or a
    // kind of change (see Theme.changeColor).
    property var messageLook: null
    // :set number and :set relativenumber (the view draws the line numbers),
    // with their defaults.
    property bool number: false
    property bool defaultNumber: false
    property bool relativeNumber: false
    property bool defaultRelativeNumber: false
    // :set syntax: color files and the scratchpad (the view does, see
    // syntax.rs), with its default. Vim's is the language to color as.
    property bool syntax: true
    property bool defaultSyntax: true
    // :set visualwhitespace: in visual mode, the selection shows its
    // spaces, tabs and line breaks (the view does, see
    // Editor.whitespaceIn), with its default. Koil's, as VS Code's
    // renderWhitespace "selection"; vim's `list` shows them everywhere.
    property bool visualWhitespace: true
    property bool defaultVisualWhitespace: true
    // :set wrap: a line too long for the view goes on in rows under it (at
    // a word's start where it can), with its default. Vim's default is on.
    // Not in a buffer of one line (`singleLine`). While lines wrap
    // (`wrapping`), the view doesn't scroll sideways, and what it shows is
    // counted in rows (screen lines), not lines (see View).
    property bool wrap: false
    property bool defaultWrap: false
    readonly property bool wrapping: wrap && !singleLine && flickable !== null
    // :set fontsize, in pixels (the view sets the editor's font), with its
    // default and range.
    property int fontSize: 16
    property int defaultFontSize: 16
    property int minFontSize: 1
    property int maxFontSize: 999
    // :set guifont, a font family (the view sets the editor's font), with
    // its default and the families it can be (any, if empty), which
    // fontFamiliesNeeded asks the view to fill in.
    property string fontFamily: ""
    property string defaultFontFamily: ""
    property var fontFamilies: []
    // :set previewwidth: how much of the window's width the preview pane
    // takes, in percent (the view sizes it), with its default and range.
    // Not a whole number after its edge is dragged (a tenth of a percent).
    property real previewWidth: 40
    property real defaultPreviewWidth: 40
    property int minPreviewWidth: 10
    property int maxPreviewWidth: 90
    // :set sidescrolloff: the columns kept in view on either side of the
    // cursor when the view scrolls sideways (see showColumn). Vim's
    // default is 0.
    property int sideScrollOff: 4
    // Where zh, zl, zH, zL, zs or ze last scrolled sideways to, as they
    // meant it, before the view rounded it (see scrollSideways).
    property real sideScrolledTo: -1
    // :set shell, the shell :! runs commands in (empty for the system's,
    // `systemShell`), with its default.
    property string shell: ""
    property string defaultShell: ""
    property string systemShell: ""
    // Koil's saved settings, which :settings changes as :set changes the
    // ones in use (see setOptions), or null where there are none: an
    // object with saves(property), whether it saves that one of `options`;
    // moreOptions(), its settings that aren't vim's options, as `options`'
    // entries are (:settings startdir=~/src); value(property), the saved one;
    // change(property, value), which saves it and uses it now; and
    // defaultOf(property), Koil's own default, which & goes back to.
    property var savedSettings: null
    // A function of main.qml's that can take a key typed (its token, like
    // " " for Space) before vim does, in normal mode with nothing typed
    // before it (not a macro's, nor one in the command line), returning
    // whether it took it: Space closes Quick Look's panel, as in Finder.
    // Null for none.
    property var keyFilter: null
    // Koil's :set hidden, gitignore and regex: show hidden entries, hide
    // what git ignores, and read the path to open as a regex (see Settings
    // in koil-core). The view applies them to the listing.
    property bool showHidden: false
    property bool gitignore: false
    property bool regex: false
    // Koil's :set sort and sortreverse: what the listing is sorted by (one
    // of `sorts`, see SortBy in koil-core), and whether the other way round.
    property string sort: "name"
    property bool sortReverse: false
    // Whether the listing is what words find (Koil's find), which is sorted
    // apart, the best first unless :set sort and sortreverse say otherwise
    // there: these are then theirs.
    property bool finds: false
    property string findSort: "match"
    property bool findSortReverse: false
    // :set findskip: the names find leaves out, with what's in them,
    // between commas (Settings::find_skip in koil-core). Saved in Settings,
    // which defaultFindSkip is.
    property string findSkip: ""
    property string defaultFindSkip: ""
    // :set dirsfirst: the listing's dirs before its files, else sorted with
    // them (Sort::dirs_first in koil-core). Saved in Settings, which
    // defaultDirsFirst is.
    property bool dirsFirst: true
    property bool defaultDirsFirst: true
    // :set autosave: files are saved a moment after each edit, and as
    // they're left (main.qml does it, see autoSaveFile). Saved in
    // Settings, which defaultAutoSave is.
    property bool autoSave: false
    property bool defaultAutoSave: false
    // :set autopairs: typing a bracket or quote puts in what closes it
    // (see Auto pairs), with its default, the saved one.
    property bool autoPairs: true
    property bool defaultAutoPairs: true
    // :set autoindent: a new line starts with the indent of the one above
    // it (see Auto-indent), with its default, the saved one. Not where
    // lines have no indent (`autoIndents`): in the listing, the path field
    // and the command-line window.
    property bool autoIndent: true
    property bool defaultAutoIndent: true
    readonly property bool autoIndents: autoIndent && !linePrefixes && !singleLine && commandWindow === ""
    // :set spell: misspelled words are underlined (the view does it, see
    // Editor's spelling), with its default, the saved one. Koil's spellcode
    // checks code's names and strings too, not only its comments, and
    // spellnames the names of the listing's entries. See Spelling in
    // docs/files.md.
    property bool spell: false
    property bool defaultSpell: false
    property bool spellCode: true
    property bool defaultSpellCode: true
    property bool spellNames: false
    property bool defaultSpellNames: false
    // Where zj (or zk, `back`) goes from `at` in the text `t`: a function
    // (t, at, back) that gives where the next misspelled word starts, or
    // why there's none, as a string (main.qml's, see nextMisspelled). Null
    // for none.
    property var nextMisspelled: null
    // Koil's :set theme, confirm and shellenv, the settings saved for the
    // look ("system", "light" or "dark"), when applying asks first
    // ("always", "deleting" or "never", see main.qml's asksFirst) and
    // whether :! gets the environment read from the user's shell, with
    // their defaults, the saved ones. main.qml uses them; the theme is the
    // app's, so every window has the one set last (see its
    // takeColorScheme). shellenv is only where that environment is read
    // (`hasShellEnvironment`: macOS's app).
    property string colorScheme: "system"
    property string defaultColorScheme: "system"
    property string confirmChanges: "always"
    property string defaultConfirmChanges: "always"
    property bool shellEnvironment: false
    property bool defaultShellEnvironment: false
    property bool hasShellEnvironment: false
    // Whether :! commands write to a terminal of Koil's (main.qml's
    // shellTerminal), vim's :set guipty, with its default, the saved one;
    // only where Koil has one (`hasShellTerminal`: not on Windows, nor in
    // the browser).
    property bool shellTerminal: true
    property bool defaultShellTerminal: true
    property bool hasShellTerminal: false
    // Which app Space P tries first on Windows ("auto", "peek" or
    // "quicklook", see System.quickLook), Koil's :set previewer, with its
    // default, the saved one; only there (`hasPreviewer`).
    property string previewer: "auto"
    property string defaultPreviewer: "auto"
    property bool hasPreviewer: false
    readonly property var sorts: ["name", "natural", "extension", "size", "disk", "items", "modified", "created", "accessed"]
    // Keys that run one of Koil's commands in normal mode instead of what
    // they do in vim, as { keys: name }, like { "-": "parent" }: " " is
    // Space and "<CR>" Enter. Only at the start of a command, so "d-" still
    // deletes up a line. Typing one emits keyCommand.
    property var commandKeys: ({})
    // Like commandKeys, in visual mode (Space q, the shortcuts' list, and
    // Space d, which takes the selected lines: see linesForKey).
    property var visualCommandKeys: ({})
    // All of Koil's own keys, wherever they're commandKeys, written as
    // those are (" u", "K", "gs"): typed where they aren't, they say they
    // do nothing here (see badKeys), rather than that they're no command.
    property var ownKeys: []
    // The user's shortcuts (Koil's, see ShortcutsWindow): keys that run
    // keys of theirs, as @ runs a register's, as many times as their
    // count, as { keys, macro, label, normal, visual }: `keys` written as
    // commandKeys' are (" c" is Space c, "gc", "<C-k>"), which type it in
    // normal mode, visual mode or both, `macro` as a register's text, and
    // `label` what the status line calls its run. commandKeys come first,
    // and a shortcut comes before what vim does with its keys.
    property var shortcuts: []
    // A buffer of one line (Koil's path field): a line break put in it
    // becomes a space, and Enter while typing leaves insert mode, then does
    // what it does in normal mode.
    property bool singleLine: false
    // So does Tab there (while Koil's path field has words to find), where
    // it would type or complete.
    property bool tabIsKey: false
    // The kind (":", "/" or "?") of the command-line window while vim edits
    // it (Koil's, see Command-line window), else "": each line of it a
    // command line of that kind, where Enter runs the one the cursor is
    // on, and what would leave the buffer is refused, as in vim (E11).
    property string commandWindow: ""
    // Where Tab while typing completes (Koil's path field, see Completion):
    // a function of the text and the cursor that gives { start, fill,
    // options } (see listing::Completion), each option { name, icon,
    // colors } to write from `start` to the cursor. Null elsewhere.
    property var completer: null
    // Where Tab completes :e's and :sav's path in the command line (see
    // Command-line completion): a function like `completer`, whose
    // options are files too (names without a `/`). Null where there's
    // none.
    property var pathCompleter: null
    // And a shell command's word, after :! (see Command-line completion):
    // a function of the command up to the cursor that gives { start,
    // fill, options } as `completer` does, a command's name or a path,
    // each option written as the shell reads it (its `label` as it is).
    // Null where there's none.
    property var shellCompleter: null
    // The options Tab shows once it can't fill in more, as { start,
    // options, index } (the picked one), or null. Moving the cursor (or
    // leaving insert mode) closes them. Ctrl-N and Ctrl-P's words too,
    // with `words` (see Word completion).
    property var completion: null
    // The options Tab shows in the command line once it can't fill in more
    // (see Command-line completion), as { start, options, index }, each
    // option { name, kind } (its color, as commandLineParts' kinds), or
    // null. Editing the line or moving its cursor otherwise closes them.
    property var commandCompletion: null
    // The :help topics, which Tab completes after :h (main.qml's, from
    // help.js), in order, each once.
    property var helpTopics: []
    // The texts of the other buffers, whose words Ctrl-N and Ctrl-P
    // complete from after this one's: a function that gives them, or null
    // for none (see Word completion).
    property var wordSources: null
    // The lines a buffer of one line had before (Koil's path field: the
    // locations listed), oldest first: k and j (and Up and Down, also
    // while typing) put the one before or after in (see browseLines). Null
    // where there's none.
    property var lineHistory: null
    // While going through it: { index, typed, shown }, the entry shown
    // (lineHistory.length for `typed`), what the line was before, and the
    // text put in, so a line edited since starts over.
    property var lineBrowse: null
    // Why the text can't be changed (what a zip has: "it's in a zip"), or
    // "" if it can, as vim's 'nomodifiable' (see refusesChange). Moving,
    // searching, yanking and visual mode work as ever.
    property string locked: ""
    // :set readonly: what the user edits can't be changed, as if it was
    // locked (so it's vim's 'nomodifiable', whose 'readonly' only warns,
    // and refuses :w), in every file and listing the view shows, until
    // it's off. Not in the scratchpad, the path field nor the command-line
    // window, which hold nothing of the disk's, nor what Koil puts in
    // itself (see koilsEdit).
    property bool readOnly: false
    // Whether vim edits Koil's scratchpad, which is never read-only.
    property bool scratchpad: false
    // Why the text vim edits can't be changed, for either, or "" if it can.
    readonly property string unchangeable: locked || (readOnly && !scratchpad && !singleLine && commandWindow === ""
        ? "it's read-only (" + Txt.key(":set noreadonly") + ")" : "")
    // While koilsEdit runs.
    property bool koilEditing: false
    // :set fileformat: what ends the file's lines once it's saved, "unix"
    // (\n), "dos" (\r\n) or "mac" (\r), as those it was read with, until
    // it's set. main.qml says which it is, and whether there's a file.
    property string fileFormat: "unix"
    property bool hasFileFormat: false
    // Koil's listing: each line starts with a prefix, its entry's icon
    // and two spaces, or three spaces on a line that has none, which the
    // cursor never goes into (see Prefixes). A line without one is plain.
    property bool linePrefixes: false
    // Whether a no-break space in the text stays one (see
    // Editor.keepsNbsp, which is the same).
    readonly property bool keepsNbsp: !linePrefixes && !singleLine
    // What ! in visual mode, or on marked lines, types after '<,'>! for a
    // command on the lines' entries: a % in Koil's listing, a <cfile> in
    // its scratchpad, where entries are pasted, or nothing, for vim's
    // filter, which g! types (see openBang).
    property string bangEntries: ""
    // What a new line starts with, and a line break that starts one.
    readonly property string blankPrefix: linePrefixes ? "   " : ""
    readonly property string lineBreak: "\n" + blankPrefix
    // The text searched last, without its prefixes (see withoutPrefixes).
    property var unprefixed: null

    readonly property bool isVisual: mode === "visual" || mode === "visualLine" || mode === "visualBlock"
    // Insert or replace mode: typing edits the text, at the editor's cursor.
    readonly property bool inserting: mode === "insert" || mode === "replace"
    readonly property string cursorShape: mode === "insert" ? "bar"
        : mode === "replace" || awaitingReplaceChar ? "underline" : "block"
    // While completing words, what the status line says in place of the
    // mode, as vim's: which match is in, counted in the order found (after
    // Ctrl-P, up from the list's bottom: "match 2 of 5"), or why none is,
    // its keys marked (see Txt.key).
    readonly property string wordsLabel: completion === null || !completion.words ? ""
        : "-- Keyword completion (" + Txt.key("^N^P") + ") " + (completion.failed ? "Pattern not found"
            : completion.index < 0 ? "Back at original"
            : completion.options.length === 1 ? "The only match"
            : "match " + (completion.backward ? completion.options.length - completion.index : completion.index + 1)
                + " of " + completion.options.length)
    // Whether that's an error, which the status line shows as one.
    readonly property bool wordsFailed: completion !== null && completion.words === true && completion.failed
    // Whether the CompletionList shows the options: Tab's always, and the
    // words once there's more than one, or one is picked without being put
    // in (vim's `menu` without `menuone`).
    readonly property bool completionListed: completion !== null && (!completion.words
        || completion.options.length > 1 || completion.selects && completion.options.length > 0)
    readonly property string modeLabel: [wordsLabel || ({
            insert: "-- INSERT --",
            replace: "-- REPLACE --",
            visual: "-- VISUAL --",
            visualLine: "-- VISUAL LINE --",
            visualBlock: "-- VISUAL BLOCK --"
        })[mode] || "", unchangeable ? "READ-ONLY" : "", marked.length ? marked.length + " MARKED" : "",
        cursors.length ? "MULTI CURSOR" : "", recording ? "recording @" + recording : ""]
        .filter(s => s).join(" ")

    signal fontFamiliesNeeded
    // `confirm` (ZZ): if writing asks first (Koil's apply), No quits
    // without writing. `force` (:w!, :wq!, :x!): it's written also if
    // something else changed the file on disk, rather than asking.
    signal writeRequested(bool quit, bool confirm, bool force)
    // `confirm` (:confirm q): ask whether to save unsaved changes instead
    // of failing. `all` (:qa, :qa!): quit everything, not just what's shown.
    signal quitRequested(bool force, bool confirm, bool all)
    // gh: show what's under the cursor at `at` (the text an icon hides, or a
    // warning or error), if anything.
    signal hoverRequested(int at)
    // gf (or gx, `external`): open the link at `at` in Koil (or in its
    // default app), or in visual mode `text`, what was selected.
    signal linkRequested(int at, string text, bool external)
    // z=, zg, zw, zug or zuw (`keys`), with the count before it (0 if
    // none): what the misspelled word at the cursor could be, to pick from
    // (or with a count, the one of that number put in: see replaceWords),
    // or the word there saved as one that's right, or always wrong (zw),
    // or not any more.
    signal spellingRequested(string keys, int count)
    // :spellgood, :spellwrong and :spellundo (`how`: "right", "wrong" or
    // "forget"), with the words (or a /regular expression/) to save so,
    // or not any more.
    signal wordsRequested(string words, string how)
    // :spellwords: Koil opens the file of the words saved.
    signal wordsFileRequested()
    // Esc in normal mode, or :noh: search highlights should go.
    signal highlightsCleared()
    // :help, or :help topic.
    signal helpRequested(string topic)
    // :e path: Koil opens the file, or lists the dir or pattern, at `path`
    // (as written, quotes and all). :e alone (`path` ""): what's shown, read
    // again. `force` (:e!): unsaved changes are dropped, not asked about.
    signal editRequested(string path, bool force)
    // :sav path (:saveas): Koil saves what's shown to `path` (as written,
    // from the open dir), and shows that file in its place, as Save As
    // does; `force` (:sav!) lets it be a file already.
    signal saveAsRequested(string path, bool force)
    // :emptytrash: Koil asks to delete what's in its trash for good (the web
    // version's, which nothing else empties).
    signal emptyTrashRequested()
    // :skips: Koil lists the names finding could skip (:set findskip).
    signal skipsRequested()
    // The keys read the "+ register (see asyncClipboard): Koil asks the
    // browser for its clipboard, then calls clipboardReady.
    signal clipboardWanted()
    // :reg, with the registers it names (all of them if blank), of which
    // some hold something (see registerList).
    signal registersRequested(string names)
    // One of commandKeys was typed, with its count (0 if none), or run as
    // an Ex command, with its argument, if it takes one (see commandKey;
    // else ""), and its range ({ first, last, lines }, see exRange), if it
    // was given one (else null).
    signal keyCommand(string name, int count, string arg, var range)
    // :!command, with the lines of the range before it ({ first, last },
    // from 1), or null: Koil runs it in the shell, while vim waits (see
    // waiting). The lines go through it, and its output replaces them (see
    // filterLines), unless it's on their entries (a % in the listing or
    // the scratchpad). With `scratchpad` (:_!command), its output goes in
    // the scratchpad instead (see replaceWhole), and the lines only go
    // through it.
    signal shellRequested(string command, var range, bool scratchpad)
    // :_ (Koil's, after the scratchpad's key): Koil shows the scratchpad,
    // or stays in it, where the key would leave it.
    signal scratchRequested()
    // :_put: Koil puts the lines `text` (each with its line break, whose
    // icons hide `entries`) after the scratchpad's last line, shown or not
    // (see putAtEnd and putInState).
    signal scratchPutRequested(string text, var entries)
    // Esc or Ctrl-C while vim waits.
    signal stopRequested()
    // u (or Cmd+Z) with no change left to undo: Koil offers to undo its last
    // apply.
    signal nothingToUndo()
    // q:, q/ or q?, or Ctrl-F in the command line: Koil opens the
    // command-line window of that kind with `text` in it (the history, an
    // entry a line, then the line typed), the cursor at `cursor`, and has
    // vim edit it, with commandWindow set (see openCommandWindow).
    signal commandWindowRequested(string kind, string text, int cursor)
    // In the command-line window: Enter on `line` ("run"), Ctrl-C on it
    // ("edit", for the command line) or :q ("close", `line` ""). Koil
    // closes it, back in the buffer it was opened from, and calls
    // endCommandWindow.
    signal commandWindowDone(string line, string how)

    // macOS's keys (see main.qml's isMac).
    property bool isMac: Qt.platform.os === "osx"
    readonly property var operators: ["d", "c", "y", ">", "<", "=", "g=", "g~", "gu", "gU", "g?", "!", "g!", "g/"]
    readonly property var motions: ["h", "j", "k", "l", "<Left>", "<Right>", "<Up>", "<Down>", "<BS>", " ",
        "w", "W", "b", "B", "e", "E", "ge", "gE", "0", "^", "$", "<Home>", "<End>", "gg", "G", "gj", "gk",
        ";", ",", "%", "{", "}", "+", "-", "_", "<CR>", "<S-CR>", "|", "n", "N", "*", "#", "H", "M", "L",
        "<C-d>", "<C-u>", "<C-f>", "<C-b>", "<PageDown>", "<PageUp>"]
    readonly property var normalActions: ["i", "a", "I", "A", "gI", "o", "O", "v", "V", "x", "<Del>", "X",
        "s", "S", "C", "D", "Y", "p", "P", "J", "gJ", "u", "<C-r>", ".", "~", "r", "R", ":", "/", "?",
        "ZZ", "ZQ", "zz", "zt", "zb", "<C-e>", "<C-y>", "zh", "zl", "zH", "zL", "zs", "ze", "z=", "zg", "zw", "zu", "zj", "zk",
        "gv", "gh", "<C-a>",
        "<C-x>", "q", "@", "Q", "<C-v>", "<Esc>", "&", "g&", "gf", "gx", "m", "gn", "gN", "ga", "gA"]
    // Ctrl-C leaves visual mode, as Esc does (vim's v_CTRL-C).
    readonly property var visualActions: ["<Esc>", "<C-c>", "v", "V", "<C-v>", "o", "O", "x", "<Del>", "X", "D",
        "s", "C", "R", "Y", "~", "u", "U", "r", "J", "gJ", "p", "P", ":", "/", "?", "q", "@", "Q", "I", "A", "<C-e>",
        "<C-y>", "zh", "zl", "zH", "zL", "zs", "ze", "gf", "gx", "m", "gn", "gN", "ga", "gA"].concat(Object.keys(adding))
    // Those that add to the numbers selected (see addToNumbers): 1 or -1
    // for each count.
    readonly property var adding: ({ "<C-a>": 1, "<C-x>": -1, "g<C-a>": 1, "g<C-x>": -1 })
    // The visual-mode commands that end in insert mode (see
    // atEveryCursor), and those that are an operator on what's selected,
    // or in capitals on its lines (see visualEdit).
    readonly property var visualTyping: ["c", "s", "C", "R", "I", "A"]
    // Those that change the characters selected, which selections that
    // overlap are one for (see mergeSelections); and those of them that go
    // by nothing else, so on ones that touch they're one edit too (see
    // atOnce).
    readonly property var visualChanges: visualFixed.concat(["p", "P"], Object.keys(adding))
    readonly property var visualFixed: ["d", "x", "<Del>", "c", "s", "~", "g~", "u", "gu", "U", "gU", "g?", "r",
        "surround"]
    readonly property var visualOperators: ({ d: "d", x: "d", "<Del>": "d", c: "c", s: "c", y: "y", X: "D", D: "D",
        C: "C", R: "C", Y: "Y" })
    // While lines are marked, the keys that act on them, as they act on a
    // linewise selection in visual mode (see Marked lines): an operator at
    // once, S and gS surround (as "surround"), U, and @ and Q on each one.
    // The others are normal mode's, so u still undoes, and i and o type at
    // the cursor.
    readonly property var markedActions: ["d", "c", "y", ">", "<", "=", "g=", "g~", "gu", "gU", "g?", "!", "g!", "g/", "x",
        "<Del>", "X", "D", "s", "C", "R", "Y", "~", "U", "r", "J", "gJ", "p", "P", "I", "A", "gI", ":", "@", "Q", "surround"].concat(Object.keys(adding))
    // Scroll the view sideways (see scrollSideways).
    readonly property var sideScrolls: ["zh", "zl", "zH", "zL", "zs", "ze"]
    // Normal-mode commands that run at every cursor (as do operators and
    // motions). "." does too, through the command it repeats.
    readonly property var everyCursorActions: ["i", "a", "I", "A", "gI", "o", "O", "x", "<Del>", "X", "s",
        "S", "C", "D", "Y", "p", "P", "J", "gJ", "~", "r", "R", "<C-a>", "<C-x>"]
    // Those of them that end in insert mode (see atEveryCursor).
    readonly property var typingActions: ["i", "a", "I", "A", "gI", "o", "O", "s", "S", "C", "R"]
    // The registers vim fills itself, and the actions that write a register.
    // "! is Koil's: what the last shell command wrote (see lastOutput).
    readonly property var readOnlyRegisters: [".", ":", "/", "%", "!"]
    // main.qml's: what the last shell command but a filter wrote, for "!
    // (see System.lastOutput): { text }, { tooLong: true }, { binary: true }
    // or {}.
    property var lastOutput: null
    readonly property var writingActions: ["d", "c", "y", "x", "<Del>", "X", "s", "S", "C", "D", "Y"]
    readonly property var visualModes: ({ "v": "visual", "V": "visualLine", "<C-v>": "visualBlock" })
    // Marks the clipboard data this Koil writes. Another Koil's hidden texts
    // (IDs) mean other things, so its icons are pasted without them, but for
    // those of a zip's entries, which say where they are (listing::IN_ZIP).
    readonly property string clipboardSession: Math.random().toString(36).slice(2)
    // Normal-mode commands that modify the text (and so can be repeated with ".").
    readonly property var changeActions: ["i", "a", "I", "A", "gI", "o", "O", "x", "<Del>", "X", "s", "S",
        "C", "D", "p", "P", "J", "gJ", "~", "r", "R", "<C-a>", "<C-x>", "surround"]
    readonly property var textObjects: ["w", "W", "p", "\"", "'", "`", "(", ")", "b", "[", "]", "{", "}",
        "B", "<", ">", "t"]

    property var keys: []
    property var registers: ({})
    // What clearRegisters emptied, newest last, for bringBackRegisters: a
    // list each time, of { name, held }, `held` as getRegister gave it.
    property var clearedRegisters: []
    // The text the last insert typed (the ". register).
    property string lastInsert: ""
    // The last command :! ran, which a ! it starts with stands for (:!!
    // runs it again).
    property string lastShell: ""
    // While Koil waits for something vim can't go on without (a shell
    // command, see shellRequested, or the update a run's :set asks for):
    // what the status line calls it. Keys do
    // nothing then, but Esc or Ctrl-C, which emit stopRequested. A run
    // waits too, and goes on once it's done (see endWait).
    property string waiting: ""
    // The file or listing being edited (the "% register).
    property string fileName: ""
    // In a browser, where the system clipboard is the browser's, which Qt
    // learns of only from its paste (Cmd+V), so "+p would paste what was
    // copied before that: a key that reads "+ or "* (`"+`, `"*`, `:reg`'s
    // Enter) is held, with those typed after it (`clipboardKeys`), while
    // Koil asks the browser for it (clipboardWanted), which may ask the
    // user first; then they run (clipboardReady) with what it gave
    // (`freshClipboard`, { text, ok }), which getRegister reads. A macro's
    // keys aren't held, as nothing could be typed meanwhile.
    property bool asyncClipboard: false
    // In a browser, which takes the keys Koil has no use for (see
    // insertKey).
    property bool inBrowser: false
    property var clipboardKeys: null
    property var freshClipboard: null
    property var undoStack: []
    property var redoStack: []
    // What the app says the text is of, before the undo stack's first step
    // (see base).
    property int firstBase: 0
    property var change: null
    property var wantCol: 0
    // Where gj and gk (and the page keys, while lines wrap) left the
    // cursor, and the x in its row they keep to (see onRow), as { at, x }.
    property var rowWant: null
    // Whether vim edited the text since the editor had a key (see
    // editorKey).
    property bool columnOld: false
    property var lastFind: null
    property var lastSearch: null
    // While searches go from many cursors in one text (see
    // searchingFromMany): { pattern, re, text, starts }, the pattern they
    // last searched for and its regular expression (see searchRe), and
    // once one went back, the text it went through and the starts of
    // every match in it (see manyBefore). Null otherwise.
    property var manySearches: null
    property var lastVisual: null
    property var dot: null
    property var insertSession: null
    // Extra cursors (Alt+click, or one per line of a block insert), sorted:
    // { pos, col, registers, replaceStack, anchor }, where col is its
    // wantCol, registers its own (see atEveryCursor), replaceStack what it
    // replaced in replace mode, and in visual mode, anchor its selection's
    // other end, as `anchor` is the main one's (see Multiple selections;
    // undefined otherwise). Commands work at all of them, and leaving
    // insert or replace mode removes them. Edits move them (see
    // replaceRange). Replaced, never changed in place, so the view sees
    // every change.
    property var cursors: []
    // The marked lines (m), as their starts, sorted: while there are any,
    // the keys of markedActions act on them as on a linewise selection of
    // them all together, and motions only move the cursor (see Marked
    // lines). Edits move them with their lines (see movedMarks).
    // Replaced, never changed in place, as `cursors` is.
    property var marked: []
    // While replaceRanges makes its edits as one, having moved the marked
    // lines (and `pairs`) itself; and while I or A types on the marked
    // lines, which stay marked until it ends (see endInsert).
    property bool placingMarks: false
    property bool markedInsert: false
    // What the find bar finds in, while its Find in Selection is on: spans
    // of the text, as { start, end }, in order and apart (see
    // selectionScope). Null otherwise. Edits move them (see moveScope),
    // and they're this buffer's only. Replaced, never changed in place.
    property var findScope: null
    // While editAll runs: every cursor, the main one too, for edits to move
    // (none while editAtOnce runs, which places them itself).
    property var shifting: null
    // During a block insert: where it started ({ line, offset, moved }), to go
    // back to after it unless the cursors moved.
    property var blockHome: null
    property var replaceStack: []
    // What closes the brackets and quotes typed (see Auto pairs), where
    // Koil put it in and it's still to be typed, as { open, close, insert
    // }: where both of the pair are, and the insert (insertCount) it was
    // typed in. Edits move them (see movedPairs), one that touches either
    // ends it, and so does typing with no cursor between them (livePairs).
    property var pairs: []
    property int insertCount: 0
    // Where the cursor is after Koil indented its line (and each extra
    // cursor's), with nothing typed there since, or -1 (see Auto-indent).
    property int indentedAt: -1
    // A level of indent in the text (see indentLevel), "" until it's asked
    // for.
    property string level: ""
    property bool syncing: false
    property bool replaying: false
    // Macros: the register being recorded into ("" when not recording) and
    // the keys typed so far. Running a macro puts its keys in `typeahead`,
    // which runs them one by one; a failing command empties it, as in vim.
    property string recording: ""
    property var recordKeys: []
    // The keys left to run, as a stack of { keys, next, runs, each, macro,
    // plain }: the top one's keys[next] is next, and each runs its keys
    // `runs` times (rather than holding them that many times: 10000@q
    // copied them 10000 times over), on each line of `each` if it has one
    // (see runOnLines). `macro` for a register's keys, and keys they run,
    // not a shortcut's; `plain` for :normal!'s, which no shortcut takes.
    property var typeahead: []
    // While a key of a macro runs (see flashYank): its frame may be gone
    // by then (see nextMacroKey).
    property bool macroKey: false
    // While a key of :normal! runs (see commandFor), as macroKey.
    property bool plainKey: false
    // A long command running in steps (see startTask), before any more
    // keys: { steps, done, step, finish }. Null if none.
    property var task: null
    // The run that hasn't finished (a macro's, or a long command's; see
    // Runs), as { label, frame, runs }: what the status line calls it, and
    // for a macro, its frame in typeahead and how many times it runs. Null
    // if none.
    property var running: null
    // While a chunk of it runs (runChunk).
    property bool inChunk: false
    // How long a chunk runs, in ms (at least one key or step): the editor
    // gets its edits, the status line its progress, and the user a chance
    // to stop it after each one.
    property int chunkTime: 50
    // Whether a command at many cursors is one edit where it can be (see
    // atOnce): the tests turn it off to compare.
    property bool cursorsAtOnce: true
    // Qt draws only once nothing is waiting, which a timer that's due never
    // lets it: the chunks run back to back, but now and then the next one
    // waits drawTime ms, for Qt to show the edits and the progress. As it
    // takes a while to draw a long text (over 100 ms at 40000 lines), that's
    // only as often as keeps drawing to about a fifth of the time, and at
    // most 4 times a second (drawEvery ms). `nextDraw` is when the next
    // chunk lets Qt draw, and `drawStart` when it did, until the next one.
    readonly property int drawTime: 20
    readonly property int drawEvery: 250
    property real nextDraw: 0
    property real drawStart: 0
    readonly property Timer chunkTimer: Timer {
        onTriggered: vim.runChunk()
    }
    // While a key or a chunk runs: the text vim edits instead of the
    // editor's, with the cursor, anchor and mode the editor has, as { text,
    // cursor, anchor, mode } (see bufferText and flush). Null otherwise.
    property var batch: null
    // While a run goes on: what the status line shows instead of the
    // cursor's position, like "@q 34%".
    property string progress: ""
    property string lastMacro: ""
    // The register q recorded into last, which Q runs, as Neovim's.
    property string lastRecorded: ""
    // As vim's 'maxmapdepth': macros running macros, past this, fail, and
    // so do shortcuts and macros running only each other (see execute).
    readonly property int maxMacroDepth: 1000
    // The shortcuts and macros run since a command or a key typed (see
    // execute).
    property int chainedRuns: 0
    // Set by a command on whole lines that left the cursor in its column
    // (see toLine), so j and k keep wantCol after it.
    property bool colKept: false
    // Whether the command running has failed (see macroFails).
    property bool failing: false
    // Command-line history: ":" commands, "/" and "?" searches together,
    // and the tags typed for a surround ("<", see askTag).
    property var history: ({ ":": [], "/": [], "<": [] })
    property int historyIndex: -1 // -1 while not browsing
    property string historyTyped: ""
    // While the command line asks for a surround's tag ("<"): the command
    // it's for (see askTag).
    property var surroundTag: null
    // While a search is typed: where Enter would jump (-1 if nowhere), and
    // the view to go back to if the search is cancelled.
    property int searchTarget: -1
    property var searchView: null
    // The last search stays highlighted until Esc in normal mode (or :noh).
    property string highlightPattern: ""
    // What the highlights keep to while their search has \%V (see
    // patternRegExp), as a key they're found again by as it changes (the
    // selection, the marked lines, the last selection); "" for one without.
    readonly property string highlightScope: !Txt.selectionAtom(typedSearch() ?? highlightPattern).inSelection ? ""
        : [mode, anchor, cursor, marked.join(","), lastVisual ? [lastVisual.mode, lastVisual.anchor, lastVisual.cursor,
            (lastVisual.marked || []).join(",")].join(" ") : ""].join(" ")
    // Start of the match to show as current: the one a typed search (or
    // :s) would go to, otherwise the one under the cursor.
    readonly property int highlightTarget: commandLine[0] === "/" || commandLine[0] === "?" || substitution
        ? searchTarget : cursor
    // The last :s, which :s alone, :&, :~, & and g& run again: { pattern,
    // replacement, flags }.
    property var lastSubstitute: null
    // While a :s with the c flag asks about each match (see
    // confirmSubstitute): { found, index, shift, replacement, textFor,
    // done, lines, line, from, at }: its matches (see substituteMatches),
    // the one it asks about, how far the text moved those from it on, the
    // replacement as typed and what it makes of a match, how many it
    // replaced on how many lines, and the last one's line (as substitute
    // numbers them), the cursor before, and the last replacement's start.
    property var confirming: null
    // While a :s is typed, what it would do (see previewSubstitute): {
    // spans, target, before }, the matches it would replace, or once its
    // replacement is typed, what replaced them in the buffer, as { start,
    // end }; the index of the one to show; and the buffer before it was
    // replaced, { text, hidden, cursors, cursor, marked, pairs, findScope }
    // (null if it wasn't). Likewise, with `findBar` set, what the find bar's
    // Replace All would do (see previewReplacements). Null otherwise, and
    // while it would replace nothing.
    property var substitution: null
    // While the buffer shows what a :s or the find bar would make of it,
    // and the edits that show it (or put the text back): they aren't the
    // user's (see main.qml).
    property bool previewing: false
    // How many lines above and below the view a :s's preview replaces in
    // (see previewWindow).
    property int previewMargin: 500
    // The selection : (or !) left visual mode with, which stays drawn while
    // the command line is open, as in vim: lastVisual, in the text as shown
    // (through a :s's preview, see previewedAt). Null otherwise.
    property var visualShown: null
    // An operator waiting for the search typed after it (d/foo, c?bar), as
    // parse gives it (its `searchMotion` / or ?), which Enter runs over it
    // (see runCommandLine); dropped as the command line closes otherwise.
    property var searchOperator: null
    // What was just yanked, which the view shows for flashTime ms, as
    // Neovim's vim.hl.on_yank does: spans of the text, as { start, end },
    // in order and apart (see flashYank). Null otherwise, and once the
    // text changes or vim edits another buffer.
    property var yanked: null
    property int flashTime: 150
    readonly property Timer yankTimer: Timer {
        interval: vim.flashTime
        onTriggered: vim.yanked = null
    }

    onCommandLineChanged: {
        // Completing shows them again after its edit.
        commandCompletion = null;
        previewSubstitute();
        previewSearch();
        if (commandLine === "") {
            visualShown = null;
            searchOperator = null;
            commandAnchor = -1;
        }
    }
    // The options are for where they were found (completing sets them again
    // after it moves the cursor).
    onCursorChanged: completion = null
    onModeChanged: completion = null
    onCommandCursorChanged: commandCompletion = null
    onLineHistoryChanged: lineBrowse = null

    // ---- Entry points ------------------------------------------------------

    // Starts over with the editor's new text, whose icons hide the texts in
    // `entries` (see Hidden text). Leaves other buffers alone (see Buffers).
    function reset(entries) {
        // The matches a :s asks about aren't in the new text.
        confirming = null;
        interrupt();
        forgetKeys();
        // The text a :s's preview replaced isn't the editor's any more.
        substitution = null;
        previewing = false;
        commandLine = "";
        message = "";
        undoStack = [];
        redoStack = [];
        firstBase = 0;
        change = null;
        rowWant = null;
        hidden = entries || [];
        trackedText = bufferText();
        insertSession = null;
        cursors = [];
        marked = [];
        markedInsert = false;
        findScope = null;
        visualBehind = null;
        yanked = null;
        blockHome = null;
        pairs = [];
        setMode("normal");
        setCursor(0);
        // Not the column of the text before (the listing's, when a file
        // opens), which j would go to.
        wantCol = 0;
    }

    // Returns whether the key was consumed; unconsumed keys go to the editor.
    function handleKey(event) {
        const tok = tokenFor(event);
        // Esc or Ctrl-C drops them all (see asyncClipboard).
        if (clipboardKeys) {
            if (tok === "<Esc>" || tok === "<S-Esc>" || tok === "<C-c>") {
                clipboardKeys = null;
                if (commandLine === "")
                    forgetKeys();
                showMessage("Interrupted");
            } else if (tok !== null) {
                clipboardKeys.push(tok);
            }
            return true;
        }
        if (waiting) {
            if (tok === "<Esc>" || tok === "<S-Esc>" || tok === "<C-c>")
                stopRequested();
            return true;
        }
        // While a run goes on (keys come between its chunks), Esc or Ctrl-C
        // stops it, and other keys do nothing.
        if (running) {
            if (tok === "<Esc>" || tok === "<S-Esc>" || tok === "<C-c>")
                stopRun();
            return true;
        }
        if (keyFilter && mode === "normal" && pendingKeys === "" && commandLine === "" && !confirming
                && keyFilter(tok))
            return true;
        // However many edits the key makes, the editor gets one.
        return batched(() => keyPressed(tok, event));
    }

    function keyPressed(tok, event) {
        // Ctrl+Shift and a letter is Ctrl and the letter (Ctrl+Shift+V
        // pastes while typing), but for a shortcut that takes it.
        if (tok && /^<C-[A-Z]>$/.test(tok))
            tok = unshifted(tok);
        // While a :s asks, every key answers it (or does nothing).
        if (confirming)
            return typedKey(tok, event);
        // Enter with a modifier vim doesn't type (Cmd+Enter), which the
        // editor would make a line break.
        if (singleLine && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                && (tok === null || mode === "insert" && tok !== "<CR>" && tok !== "<S-CR>"))
            return true;
        if (commandLine !== "")
            return commandLineEdit(tok, event) || typedKey(tok, event);
        // Before the key clears it.
        if (event.matches(StandardKey.Copy) && copyError(tok))
            return true;
        // Not a modifier alone, which Cmd+C starts with.
        if (tok !== null) {
            if (!isVisual && mode !== "insert")
                message = "";
            messageRead = true;
        }
        // A shortcut's keys come before the editor's own: on macOS, Ctrl+K
        // is Qt's Cut and Ctrl+Y its Paste, and elsewhere Ctrl+A is Select
        // All.
        if (shortcutTakes(tok))
            return typedKey(tok, event);
        // Ctrl+Y is also Redo on Windows and Linux, and Paste (yank) on
        // macOS, except outside insert mode, where it scrolls as in vim,
        // and while completing words, where it keeps the word.
        const vimCtrlY = tok === "<C-y>" && (mode !== "insert" || completion !== null && completion.words === true);
        if ((event.matches(StandardKey.Undo) || event.matches(StandardKey.Redo)) && !vimCtrlY) {
            nativeUndo(event.matches(StandardKey.Redo));
            return true;
        }
        // Nothing elsewhere, where the editor would type what Option makes
        // of the v.
        if (tok === "<M-D-v>") {
            const r = moveLines && linePrefixes && mode !== "replace" ? clipboardToMove() : null;
            if (r && mode === "insert")
                insertPaste(r);
            else if (r)
                execute({ reg: r, count: 0, action: "P" });
            return true;
        }
        if (mode === "insert") {
            // Also through the "+ register, so hidden text stays hidden
            // when pasted here.
            const s = editor.selectionStart, e = editor.selectionEnd;
            // With nothing selected, Ctrl-C (Copy on Windows) is the
            // command-line window's (see commandWindowKey), as it's the
            // command line's.
            const windowKey = commandWindow !== "" && tok === "<C-c>" && e === s;
            if ((event.matches(StandardKey.Copy) || event.matches(StandardKey.Cut)) && !windowKey) {
                if (e > s) {
                    setRegister("+", bufferText().slice(s, e), false, true, hiddenIn(hidden, s, e));
                    if (event.matches(StandardKey.Cut)) {
                        replaceRange(s, e, "");
                        setCursor(s);
                    } else {
                        flashYank("+", [{ start: s, end: e }]);
                    }
                }
                return true;
            }
            // Ctrl+V pastes too, also on macOS (where Paste is Cmd+V).
            if (event.matches(StandardKey.Paste) && !vimCtrlY || tok === "<C-v>") {
                const r = clipboardToPaste();
                if (r)
                    insertPaste(r);
                return true;
            }
        } else {
            // On Windows and Linux, Ctrl+A and Ctrl+X are Select All and Cut,
            // except in normal mode, where they add to a number as in vim,
            // and after a g in visual mode (g Ctrl-A). Ctrl+V (Paste there)
            // starts visual block mode.
            const addKey = (mode === "normal" || isVisual && keys[keys.length - 1] === "g")
                && ["<C-a>", "<C-x>"].includes(tok);
            const blockKey = tok === "<C-v>";
            // But Ctrl-C in normal mode in the command-line window (see
            // above).
            if (event.matches(StandardKey.Copy) && !(commandWindow !== "" && tok === "<C-c>" && !isVisual)) {
                if (isVisual) {
                    // Cmd+C again, with nothing selected now, would copy
                    // the error in place of this (see copyError).
                    message = "";
                    execute({ reg: "+", count: 0, action: "y" });
                }
                return true;
            }
            if (event.matches(StandardKey.Cut) && !addKey) {
                if (isVisual)
                    execute({ reg: "+", count: 0, action: "d" });
                return true;
            }
            if (event.matches(StandardKey.Paste) && !blockKey && !vimCtrlY) {
                if (mode !== "replace")
                    execute({ reg: "+", count: 0, action: "P" });
                return true;
            }
            if (event.matches(StandardKey.SelectAll) && !addKey) {
                if (mode !== "replace") {
                    // All of it, one selection.
                    clearCursors();
                    setMode("visualLine");
                    anchor = clampNormal(bufferText(), 0);
                    setCursor(bufferText().length);
                }
                return true;
            }
        }
        return typedKey(tok, event);
    }

    // A key the user typed, which a macro being recorded keeps.
    function typedKey(tok, event) {
        if (asyncClipboard && !freshClipboard && readsClipboard(tok)) {
            clipboardKeys = [tok];
            showMessage("Reading the clipboard…");
            clipboardWanted();
            return true;
        }
        if (recording && tok !== null)
            recordKeys.push(tok);
        chainedRuns = 0;
        const ran = runKey(tok, event);
        // The command that read the clipboard is done (see clipboardReady).
        if (freshClipboard && !keys.length)
            freshClipboard = null;
        return ran;
    }

    // Whether `tok` reads the "+ register (or "*, the same): it names it
    // after a " (which is only a register's name there, see parse), or runs
    // a :reg, which lists it.
    function readsClipboard(tok) {
        if (commandLine !== "")
            return tok === "<CR>" && /^:\s*(?:reg|di)/.test(commandLine);
        return (tok === "+" || tok === "*") && keys.length === 1 && keys[0] === "\""
            && mode !== "insert" && mode !== "replace" && !confirming;
    }

    // What the browser's clipboard has (see asyncClipboard), or why it
    // couldn't be read: the held keys run, with Koil's own clipboard if it
    // couldn't (what it copied, or the browser pasted, last). What it gave
    // stays until the command that named the register is done, which may
    // be after the held keys (the browser answered before `p` was typed).
    function clipboardReady(text, error) {
        const held = clipboardKeys;
        if (!held)
            return;
        clipboardKeys = null;
        if (message === "Reading the clipboard…")
            message = "";
        freshClipboard = { text: text, ok: !error };
        try {
            for (const tok of held) {
                if (waiting || running)
                    break;
                batched(() => typedKey(tok, null));
            }
        } finally {
            if (!keys.length)
                freshClipboard = null;
        }
        if (error)
            showError("Can't read the clipboard: " + error);
    }

    // Runs a typed key, or one from a macro (with no event).
    function runKey(tok, event) {
        // Shift+Enter is Enter, except as a motion: then it's vim's Enter
        // where Koil's does something else (see commandKeys). In one line,
        // Enter and Shift+Enter while typing are normal mode's (Koil's),
        // and so can Tab be (tabIsKey).
        if (tok === "<S-CR>" && (commandLine !== "" || inserting && !singleLine))
            tok = "<CR>";
        tok = unshifted(tok);
        // Ctrl-H is Backspace while typing, as in vim.
        if (tok === "<C-h>" && (commandLine !== "" || inserting)) {
            tok = "<BS>";
            event = null;
        }
        if (commandLine !== "")
            return commandLineKey(tok);
        if (confirming)
            return confirmKey(tok);
        // Ctrl-N and Ctrl-P complete words, but pick a dir while Tab's
        // options show (in the path field).
        if (mode === "insert" && (completion ? completion.words : tok === "<C-n>" || tok === "<C-p>")
                && wordKey(tok))
            return true;
        if (mode === "insert" && completer && (completion ? !completion.words : tok === "<Tab>")
                && completionKey(tok))
            return true;
        if (commandWindow && commandWindowKey(tok))
            return true;
        if (singleLine && inserting && (tok === "<CR>" || tok === "<S-CR>" || tabIsKey && tok === "<Tab>")) {
            leaveInsert();
            // After the insert's repeat, if it goes on (see Runs).
            if (task)
                typeahead.push({ keys: [tok], next: 0, runs: 1 });
            else
                feed(tok);
            return true;
        }
        if (mode === "insert")
            return insertKey(tok, event);
        if (tok === null)
            return true;
        // Cmd+Backspace deletes only while typing (and in the command line).
        // Shift+Tab only picks from the completion's options, and F-keys,
        // keys with a name with Ctrl or Cmd, and characters with Ctrl that
        // aren't vim's, are no command unless a shortcut takes them (see
        // shortcutOnly). In replace mode they do nothing.
        if ((tok === "<D-BS>" || shortcutOnly(tok))
                && parse(keys.concat([tok]), isVisual, !isVisual && marked.length > 0).status === "bad") {
            if (mode !== "replace") {
                const ks = keys.concat([tok]);
                forgetKeys();
                badKeys(ks);
            }
            return true;
        }
        if (mode === "replace") {
            if (tok === "<Esc>") {
                leaveInsert();
            } else if (!isSpecial(tok) || ["<CR>", "<Tab>", "<BS>", "<Del>"].includes(tok)) {
                if (insertSession)
                    keepKey(insertSession, tok);
                replaceKey(tok);
            } else if (insertMoves.includes(tok)) {
                // As in insert mode, it starts over there.
                breakInsert();
                insertMove(tok);
                replaceStack = [];
                for (const c of cursors)
                    c.replaceStack = [];
            }
            return true;
        }
        feed(tok);
        return true;
    }

    // The key `tok` without its Shift, where vim has no use for that: Shift
    // and a key vim knows (Shift+Esc, Shift+PageDown) is the key alone, and
    // Ctrl+Shift and a letter (<C-K>) is Ctrl and the letter (<C-k>, as
    // vim reads it), but for a shortcut that takes it (in normal or visual
    // mode).
    function unshifted(tok) {
        const plain = tok && (/^<()S-(Esc|Left|Right|Up|Down|Home|End|PageUp|PageDown)>$/.exec(tok)
            || /^<(C-)([A-Z])>$/.exec(tok));
        if (plain && (commandLine !== "" || inserting
                || parse(keys.concat([tok]), isVisual, !isVisual && marked.length > 0).status === "bad"))
            return "<" + plain[1] + (plain[1] ? plain[2].toLowerCase() : plain[2]) + ">";
        return tok;
    }

    // Whether, in normal or visual mode, the keys typed so far and `tok`
    // are a shortcut's or one of commandKeys', or start one, where vim
    // alone has no command of them.
    function shortcutTakes(tok) {
        if (tok === null || inserting || commandLine !== "")
            return false;
        const ks = keys.concat([tok]), marking = !isVisual && marked.length > 0;
        const r = parse(ks, isVisual, marking);
        if (r.status === "ok")
            return r.cmd.shortcut !== undefined || r.cmd.command !== undefined;
        return r.status === "more" && parse(ks, isVisual, marking, true).status === "bad";
    }

    // Called when the editor's cursor or selection changes, e.g. by the mouse.
    function syncFromEditor() {
        if (syncing)
            return;
        interrupt();
        const p = editor.cursorPosition, t = editorText();
        if (inserting) {
            // Not into a line's prefix (by an arrow key, Home or a click):
            // to its end instead. Typing moves the cursor before `text`
            // has the typed character (`length` does), and never into one.
            const q = editor.length === t.length ? outOfPrefix(t, p) : p;
            if (q !== p && editor.selectionStart === editor.selectionEnd) {
                setCursor(q);
                return;
            }
            if (q !== p) {
                syncing = true;
                editor.moveCursorSelection(q);
                syncing = false;
            }
            cursor = q;
            // The editor scrolls only as far as shows its cursor: the room
            // beside it, once `text` has what was typed.
            if (editor.selectionStart === editor.selectionEnd)
                Qt.callLater(showColumn);
            return;
        }
        forgetKeys();
        const s = editor.selectionStart, e = editor.selectionEnd;
        if (s !== e) {
            mode = "visual";
            const a = p === e ? s : Txt.charStart(t, e - 1), c = p === e ? Txt.charStart(t, e - 1) : s;
            anchor = outOfPrefix(t, a);
            cursor = outOfPrefix(t, c);
            if (anchor !== a || cursor !== c) {
                syncing = true;
                updateSelection();
                syncing = false;
            }
            return;
        }
        // Left for gv, as jumpTo does: a click, or the editor losing the
        // keys to the find bar, which drops its selection.
        if (isVisual) {
            lastVisual = visualState();
            mode = "normal";
        }
        const c = clampNormal(t, p);
        wantCol = Txt.column(t, c);
        if (c !== p)
            setCursor(c);
        else
            cursor = c;
    }

    // Forgets the keys typed so far.
    function forgetKeys() {
        keys = [];
        pendingKeys = "";
        awaitingReplaceChar = false;
    }

    function closeCommandLine() {
        if (commandLine !== "")
            commandLineKey("<Esc>");
    }

    // Ends a run, the find bar's preview and the command line, for what
    // comes from outside vim.
    function endOutside() {
        interrupt();
        endReplacements();
        closeCommandLine();
    }

    // Back to normal mode from visual mode, on the character the cursor is
    // on, and each extra selection a cursor again, on its end's character
    // (see Multiple selections).
    function leaveVisual() {
        setMode("normal");
        const t = bufferText();
        setCursor(clampNormal(t, cursor));
        if (cursors.length)
            setCursors(cursors.map(c => Object.assign({}, c, { pos: clampNormal(t, c.pos) })));
    }

    // The selection, as lastVisual keeps it for gv, with the extra ones
    // (`selections`, as `cursors` has them) if there are any.
    function visualState() {
        const v = { mode: mode, anchor: anchor, cursor: cursor, wantCol: wantCol };
        if (isVisual && cursors.length)
            v.selections = cursors;
        return v;
    }

    // Runs an edit made outside vim (e.g. from a menu) as its own undo step,
    // on the text without the find bar's preview.
    function externalEdit(fn) {
        if (refusesChange())
            return;
        interrupt();
        endReplacements();
        commitChange();
        beginChange();
        fn();
        commitChange();
        if (inserting)
            beginChange();
    }

    // Cmd+Z / Cmd+Shift+Z, in any mode (also from the find bar).
    function nativeUndo(isRedo) {
        endOutside();
        const wasInserting = inserting;
        if (wasInserting)
            breakInsert();
        if (isVisual)
            leaveVisual();
        undo(1, isRedo);
        if (wasInserting)
            beginChange();
    }

    // Moves the cursor to p from outside vim (the find bar): back to one
    // cursor, out of visual mode, and a new undo step in insert mode, in
    // the text without the find bar's preview.
    function jumpTo(p) {
        endOutside();
        forgetKeys();
        clearCursors();
        // Leaving the selection for gv (and Find in Selection), as vim
        // does whichever way visual mode ends.
        if (isVisual) {
            lastVisual = visualState();
            setMode("normal");
        }
        if (inserting) {
            breakInsert();
            replaceStack = [];
        }
        const t = bufferText();
        p = mode === "normal" ? clampNormal(t, p) : outOfPrefix(t, Math.max(0, Math.min(p, t.length)));
        setCursor(p);
        wantCol = Txt.column(t, p);
    }

    // Runs a motion from outside vim, as if typed (Koil's Enter, on a line
    // it doesn't open).
    function runMotion(name, count) {
        interrupt();
        execute({ reg: null, count: count, motion: { name: name } });
    }

    // Columns count from where a line's prefix ends, as the cursor can't
    // go before it.
    function positionLabel() {
        const t = bufferText(), ls = Txt.lineStart(t, cursor);
        return Txt.lineOf(t, cursor) + ":" + (Txt.column(t, cursor) - Txt.column(t, prefixEnd(t, ls)) + 1);
    }

    function showError(text) {
        setMessage(text, true);
        macroFails();
    }

    function showMessage(text, live, spans) {
        setMessage(text, false, live, spans);
    }

    // Shows `text`, an error or not: the keys it names (marked, see
    // Txt.key) in a color of their own, and `message` without the marks.
    // With `live`, it changes as it comes (see liveMessage); with `spans`,
    // which aren't for one that names keys, those parts of it are in their
    // colors (see messageLook).
    function setMessage(text, isError, live, spans) {
        const told = Txt.takeKeys(text), look = told.spans.length ? told.spans : spans || [];
        message = told.text;
        messageIsError = isError;
        messageRead = false;
        liveMessage = live ? told.text : "";
        messageLook = look.length ? { text: told.text, spans: look } : null;
    }

    // Copy (`tok`) with nothing selected, while an error is shown: copies
    // it, all of it, and says so. Whether it did. Ctrl-C in the command-line
    // window (Copy on Windows) is the window's (see commandWindowKey).
    function copyError(tok) {
        const selected = isVisual || mode === "insert" && editor.selectionEnd > editor.selectionStart;
        if (message === "" || !messageIsError || selected || commandWindow !== "" && tok === "<C-c>" || !clipboard)
            return false;
        clipboard.setClipboardText(message, "");
        showMessage("Error copied");
        return true;
    }

    // ---- Buffers -----------------------------------------------------------
    // Vim can edit several editors (buffers, in vim's words), one at a time:
    // Koil's path field and its listing. To switch, leaveBuffer the one it
    // edits, give vim the other one's `editor` and `flickable`, and
    // enterBuffer it. Registers, searches, macros, the command line and the
    // options are shared; each buffer has its own cursor, undo history,
    // hidden text and marked lines, which leaveBuffer gives back.

    // Leaves the buffer vim edits in normal mode, and returns its state for
    // enterBuffer: { cursor, wantCol, undoStack, redoStack, base, hidden,
    // lastVisual, marked }. Not the find bar's scope, which the next one
    // doesn't have.
    function leaveBuffer() {
        toNormal();
        commitChange(true); // even in a macro: the step is this buffer's
        findScope = null;
        settleHidden();
        return { cursor: cursor, wantCol: wantCol, undoStack: undoStack, redoStack: redoStack, base: firstBase,
            hidden: hidden, lastVisual: lastVisual, marked: marked };
    }

    // Ends the mode vim is in (back to normal), the command line, a run,
    // the extra cursors and the find bar's preview, and forgets the keys
    // typed so far.
    function toNormal() {
        endOutside();
        // Without the count's repeat, which would go on after (see Runs), as
        // when the cursor moves.
        if (inserting)
            leaveInsert(false);
        if (isVisual)
            leaveVisual();
        clearCursors();
        forgetKeys();
    }

    // Starts a command from outside vim, as if `tokens` were typed in normal
    // mode, which it goes to first (see toNormal): Koil's sort button types
    // gs, which shows the sort menu, and a click there types gs and its
    // sort's key. No tokens only forgets the keys typed so far.
    function startCommand(tokens) {
        batched(() => {
            toNormal();
            for (const t of tokens)
                feed(t);
        });
    }

    // Types at the text's end, as A on its last line: for a command of
    // Koil's that gives vim something to type in (Space f), whose own keys
    // may be a macro's, which goes on typing there. `.` doesn't repeat it.
    function typeAtEnd() {
        batched(() => {
            startInsert(1, bufferText().length, null);
            if (insertSession)
                insertSession.dot = null;
        });
    }

    // Edits the buffer vim was just given, from the state leaveBuffer gave
    // for it. Whatever `state` leaves out starts empty (all of it for null),
    // and the cursor at 0.
    function enterBuffer(state) {
        const s = state || {}, t = bufferText();
        rowWant = null;
        undoStack = s.undoStack || [];
        redoStack = s.redoStack || [];
        firstBase = s.base || 0;
        hidden = s.hidden || [];
        lastVisual = s.lastVisual || null;
        marked = s.marked || [];
        findScope = null;
        yanked = null;
        pairs = [];
        trackedText = t;
        cursor = clampNormal(t, s.cursor || 0);
        setMode("normal");
        setCursor(cursor);
        wantCol = s.wantCol === undefined ? Txt.column(t, cursor) : s.wantCol;
    }

    // ---- Keys --------------------------------------------------------------

    // Turns a key event into a vim key: a character, or a name like "<Esc>",
    // "<CR>", "<F12>", "<S-PageDown>", "<C-r>", "<C-Esc>" or (Cmd on macOS,
    // as MacVim names it) "<D-k>". With Ctrl or Cmd, a letter, digit or
    // sign is the character Shift makes of it ("<C-K>", "<C-?>", "<D-K>"),
    // and every modifier held is in the name, in this order: "<C-M-k>",
    // "<C-D-K>", "<C-M-D-S-Left>". M is Alt (Option on macOS), a modifier
    // only with Ctrl or Cmd: alone it types characters, or opens a menu.
    // Returns null for keys vim doesn't handle.
    function tokenFor(event) {
        const mods = event.modifiers;
        const ctrl = (mods & (isMac ? Qt.MetaModifier : Qt.ControlModifier)) !== 0;
        const cmd = isMac && (mods & Qt.ControlModifier) !== 0;
        const alt = (mods & Qt.AltModifier) !== 0;
        const text = event.text;
        const typed = text.length > 0 && text.charCodeAt(0) >= 32 && text !== "\x7f";
        if (cmd && !ctrl && event.key === Qt.Key_Backspace)
            return "<D-BS>";
        // Off macOS, Ctrl+Alt is AltGr too, which types a character. But
        // not the key's own letter or digit, which is what Windows gives
        // when it types none (Ctrl+Alt+K comes with "K", Ctrl+Alt+1 with
        // "1"): then it's the key, with Ctrl and Alt.
        const altGr = !isMac && alt && typed && !(/^[A-Za-z0-9]$/.test(text)
            && text.toUpperCase().charCodeAt(0) === event.key);
        if ((ctrl || cmd) && !altGr) {
            const prefix = (ctrl ? "C-" : "") + (alt ? "M-" : "") + (cmd ? "D-" : "");
            if (event.key === Qt.Key_BracketLeft && prefix === "C-")
                return "<Esc>";
            // Qt gives a letter as its key whatever is held, and a digit
            // or sign as Shift has it (Ctrl+Shift+/ is "?"). Which only
            // the user's shortcuts do something with, but vim's Ctrl
            // letters: Koil's menus take theirs first (see menuShortcuts
            // in main.qml).
            if (event.key >= Qt.Key_A && event.key <= Qt.Key_Z)
                return "<" + prefix + String.fromCharCode(event.key - Qt.Key_A
                    + (mods & Qt.ShiftModifier ? 65 : 97)) + ">";
            if (event.key > 0x20 && event.key < 0x7f && event.key !== 0x3e) // not ">"
                return "<" + prefix + String.fromCharCode(event.key) + ">";
            return modifiedName(event, prefix);
        }
        // With Shift, a key of its own (<S-F12>, <S-Esc>), which is the key
        // alone where vim has no use for it (see unshifted); but Backspace
        // and Delete. Alt alone isn't told apart, as on macOS it types
        // characters.
        const name = keyName(event.key);
        if (name === "BS" || name === "Del")
            return "<" + name + ">";
        if (name)
            return "<" + (hasShift(event) ? "S-" : "") + name + ">";
        return typed ? text : null;
    }

    // vim's name of a key that has one ("Esc", "PageDown", "F12"), else
    // null.
    function keyName(key) {
        if (key >= Qt.Key_F1 && key <= Qt.Key_F35)
            return "F" + (key - Qt.Key_F1 + 1);
        return {
            [Qt.Key_Escape]: "Esc",
            [Qt.Key_Return]: "CR",
            [Qt.Key_Enter]: "CR",
            [Qt.Key_Backspace]: "BS",
            [Qt.Key_Delete]: "Del",
            [Qt.Key_Tab]: "Tab",
            [Qt.Key_Backtab]: "Tab",
            [Qt.Key_Left]: "Left",
            [Qt.Key_Right]: "Right",
            [Qt.Key_Up]: "Up",
            [Qt.Key_Down]: "Down",
            [Qt.Key_Home]: "Home",
            [Qt.Key_End]: "End",
            [Qt.Key_PageUp]: "PageUp",
            [Qt.Key_PageDown]: "PageDown"
        }[key] || null;
    }

    // Whether a key has Shift, as Shift+Tab (Qt's Backtab) does.
    function hasShift(event) {
        return event.key === Qt.Key_Backtab || (event.modifiers & Qt.ShiftModifier) !== 0;
    }

    // A key with a name (see keyName) with Ctrl, Alt or Cmd (`prefix`:
    // "C-", "D-", "C-M-"), and Shift, as vim names them ("<C-Esc>",
    // "<D-S-F12>"), which only the user's shortcuts take (see
    // shortcutOnly); null for another key, and Backspace and Delete, whose
    // Ctrl and Alt are the editor's.
    function modifiedName(event, prefix) {
        const name = keyName(event.key);
        return name && name !== "BS" && name !== "Del" ? "<" + prefix + (hasShift(event) ? "S-" : "") + name + ">" : null;
    }

    // Keys vim has no use for outside insert mode, which only the user's
    // shortcuts take: Shift+Tab, F-keys, keys with a name with Ctrl or Cmd
    // (see modifiedName), a digit or sign with Ctrl, and a character with
    // Ctrl or Cmd and another modifier (Cmd alone and one is a bad
    // command, and Ctrl+Shift and a letter is Ctrl and the letter, see
    // unshifted).
    function shortcutOnly(tok) {
        return /^<(?:S-Tab|(?:C-(?:M-)?(?:D-)?|M-D-|D-)?(?:S-)?F\d+|(?:C-(?:M-)?(?:D-)?|M-D-|D-)(?:S-)?(?:Esc|CR|Tab|Left|Right|Up|Down|Home|End|PageUp|PageDown)|C-[!-=?@\[-`{-~]|(?:C-M-(?:D-)?|C-D-|M-D-)[!-=?-~])>$/
            .test(tok);
    }

    function isSpecial(tok) {
        return tok.length > 2 && tok[0] === "<" && tok[tok.length - 1] === ">";
    }

    // The keys that move the cursor in insert mode (see insertMoved).
    readonly property var insertMoves: ["<Left>", "<Right>", "<Up>", "<Down>", "<Home>", "<End>", "<PageUp>",
        "<PageDown>"]

    function insertKey(tok, event) {
        if (tok === "<Esc>") {
            leaveInsert();
            return true;
        }
        const own = linePrefixes && event && tok !== "<D-BS>" ? prefixKey(event) : null;
        if (own)
            tok = own;
        if (tok === null)
            return editorKey(event);
        // Ctrl+Alt and a letter or digit off macOS, which Windows gives as
        // the key's text: Qt's editor would type it, as if it were AltGr's
        // (which tokenFor tells apart).
        if (!isMac && /^<C-M-[a-z0-9]>$/i.test(tok))
            return true;
        if ((tok === "<Up>" || tok === "<Down>") && lineStep(tok)) {
            breakInsert();
            browseLines(lineStep(tok), 1);
            return true;
        }
        if (leavesIndent(tok))
            return true;
        const s = insertSession;
        const move = insertMoves.includes(tok);
        const typed = !isSpecial(tok) || ["<CR>", "<Tab>", "<BS>", "<Del>", "<D-BS>"].includes(tok);
        if (move)
            breakInsert();
        else if (s && typed)
            keepKey(s, tok);
        // The editor doesn't know Cmd+Backspace: with a selection, it
        // deletes that, as Backspace does.
        const from = editor.selectionStart, to = editor.selectionEnd;
        if (tok === "<D-BS>" && event && to > from) {
            replaceRange(from, to, "");
            setCursor(from);
            return true;
        }
        // An emoji, which the editor types only as an input method's text
        // (see typePairsAsKeys in native.h).
        const pair = tok.length > 1 && !isSpecial(tok);
        if (pair && to > from && !cursors.length) {
            replaceRange(from, to, "");
            setCursor(from);
        }
        // Enter in the listing, in place of what's selected.
        if (own === "<CR>" && to > from) {
            breakSelected(from, to);
            return true;
        }
        // A macro has no event for the editor to handle, and the editor
        // knows only one cursor, so vim does it. Shift+Enter too, which the
        // editor would make a line separator rather than a line break,
        // Cmd+Backspace, and the keys that must keep the prefixes.
        if (!event || own || pair || tok === "<D-BS>" || cursors.length && (move || typed)
                || tok === "<CR>" && event.modifiers & Qt.ShiftModifier) {
            if (move)
                insertMove(tok);
            else if (typed)
                typeKey(tok);
            return true;
        }
        // Enter, which indents the new line (see Auto-indent), in place of
        // what's selected.
        if (tok === "<CR>" && autoIndents) {
            if (to > from) {
                replaceRange(from, to, "");
                setCursor(from);
            }
            typeKey(tok);
            return true;
        }
        // What vim types for a pair or an indent (see Auto pairs), but not
        // over what's selected.
        const edit = typed && to === from ? keyEdit(tok) : null;
        if (edit && edit(bufferText(), cursor)) {
            typeKey(tok);
            return true;
        }
        if (typed || move)
            indentedAt = -1;
        // The editor's backspace deletes one code point, which would leave
        // most of an emoji (or of an icon hiding text) behind. With Shift
        // too, which is often still held after a capital.
        if (tok === "<BS>" && (event.modifiers & ~Qt.ShiftModifier) === 0
                && editor.selectionStart === editor.selectionEnd) {
            typeKey(tok);
            return true;
        }
        // Ctrl and a key on a Mac (Qt's Meta) that the editor has no use
        // for: macOS gives it a control character, which it doesn't type,
        // but the web version's Qt gives it the key's own, which it would.
        if (isMac && event.modifiers & Qt.MetaModifier && /^[ -~]$/.test(event.text)
                && !macEditorKeys.some(k => event.matches(k)))
            return true;
        // Elsewhere the browser would do its own with one: Ctrl+R, which
        // vim has, would load the page again.
        if (inBrowser && !isMac && /^<C-(?:S-)?[a-z]>$/i.test(tok) && !fieldCtrlKeys.some(k => event.matches(k)))
            return true;
        return editorKey(event);
    }

    // Leaves an insert-mode key, `event`, to the editor, but one that vim
    // does (see longLineKey): true if it did. The editor's Up and Down go by
    // the column it kept as the cursor was last put somewhere, which an edit
    // of vim's that takes the cursor along (Backspace, `db`) isn't: so it
    // went to where the cursor was before what's deleted. So the cursor is
    // put where it is, which `cursorPosition` does nothing for.
    function editorKey(event) {
        if (longLineKey(event))
            return true;
        if (columnOld && editor.selectionStart === editor.selectionEnd)
            editor.select(editor.cursorPosition, editor.cursorPosition);
        columnOld = false;
        return false;
    }

    // The keys that move the cursor in a text field, those that select with
    // it, and those that delete as far as one goes, each with where it goes
    // from p (see longLineKey).
    readonly property var fieldKeys: [
        { keys: [StandardKey.MoveToPreviousChar, StandardKey.SelectPreviousChar],
            go: (t, p) => p > 0 ? Txt.charStart(t, p - 1) : p },
        { keys: [StandardKey.MoveToNextChar, StandardKey.SelectNextChar],
            go: (t, p) => p < t.length ? Txt.charEnd(t, p) : p },
        { keys: [StandardKey.MoveToPreviousWord, StandardKey.SelectPreviousWord, StandardKey.DeleteStartOfWord],
            go: Txt.fieldWordBefore },
        { keys: [StandardKey.MoveToNextWord, StandardKey.SelectNextWord, StandardKey.DeleteEndOfWord],
            go: Txt.fieldWordAfter },
        { keys: [StandardKey.MoveToPreviousLine, StandardKey.SelectPreviousLine], go: (t, p) => insertRow(t, p, -1) },
        { keys: [StandardKey.MoveToNextLine, StandardKey.SelectNextLine], go: (t, p) => insertRow(t, p, 1) },
        { keys: [StandardKey.MoveToStartOfLine, StandardKey.SelectStartOfLine],
            go: (t, p) => wrapping ? rowStart(t, rowOf(p)) : Txt.lineStart(t, p) },
        { keys: [StandardKey.MoveToEndOfLine, StandardKey.SelectEndOfLine],
            go: (t, p) => wrapping ? onRow(t, p, rowOf(p), true, 1e6) : Txt.lineEnd(t, p) }
    ]

    // An insert-mode key of the editor's own, `event`, in a line of over
    // `longLine` characters, or right beside one. Qt doesn't lay that out
    // (see Long lines in docs/editor.md), so its cursor doesn't know where
    // the characters are in it: Right went to its end, and Down past it. So
    // vim does those that go by that. True if it did.
    function longLineKey(event) {
        const t = bufferText(), p = editor.cursorPosition;
        if (!event || !besideLongLine(t, p))
            return false;
        for (const k of fieldKeys) {
            const which = k.keys.findIndex(key => event.matches(key));
            if (which < 0)
                continue;
            const s = editor.selectionStart, e = editor.selectionEnd, q = k.go(t, p);
            if (which === 0) {
                breakInsert();
                setCursor(q);
            } else if (which === 1) {
                breakInsert();
                outside(() => editor.moveCursorSelection(outOfPrefix(t, q)));
            } else {
                const from = e > s ? s : Math.min(p, q);
                replaceRange(from, e > s ? e : Math.max(p, q), "");
                setCursor(from);
            }
            return true;
        }
        return false;
    }

    // Whether p's line of t, or one right above or below it, is over
    // `longLine` characters.
    function besideLongLine(t, p) {
        const ls = Txt.lineStart(t, p), le = Txt.lineEnd(t, p);
        return le - ls > longLine || ls > 0 && ls - 1 - Txt.lineStart(t, ls - 1) > longLine
            || le < t.length && Txt.lineEnd(t, le + 1) - le - 1 > longLine;
    }

    // Where Up or Down (`rows`) goes from p in insert mode: as far along
    // the row as it was (see rowWant), or nowhere past the first or last.
    function insertRow(t, p, rows) {
        const row = rowOf(p) + rows;
        if (row < 0 || row > rowOf(t.length))
            return p;
        const x = rowWant && rowWant.at === p ? rowWant.x : rowRect(p).x;
        const q = onRow(t, p, row, true, x);
        rowWant = { at: q, x: x };
        return q;
    }

    // What the editor does with Ctrl and a letter, not on a Mac.
    readonly property var fieldCtrlKeys: [StandardKey.Copy, StandardKey.Cut, StandardKey.Paste, StandardKey.Undo,
        StandardKey.Redo, StandardKey.SelectAll, StandardKey.Backspace, StandardKey.DeleteEndOfLine,
        StandardKey.DeleteCompleteLine]

    // What a Mac's text fields do with Ctrl and a key, as Qt's editor does
    // there (Ctrl-A to the line's start, Ctrl-K deletes to its end).
    readonly property var macEditorKeys: [StandardKey.Backspace, StandardKey.Delete, StandardKey.DeleteEndOfLine,
        StandardKey.MoveToNextChar, StandardKey.MoveToPreviousChar, StandardKey.MoveToNextLine,
        StandardKey.MoveToPreviousLine, StandardKey.MoveToStartOfBlock, StandardKey.MoveToEndOfBlock,
        StandardKey.MoveToNextPage, StandardKey.InsertLineSeparator, StandardKey.SelectStartOfBlock,
        StandardKey.SelectEndOfBlock, StandardKey.SelectNextChar, StandardKey.SelectPreviousChar,
        StandardKey.SelectNextLine, StandardKey.SelectPreviousLine, StandardKey.SelectNextPage]

    // In Koil's listing, the insert-mode key `event` as vim's <CR>, <BS> or
    // <Del> if vim must type it to keep the prefixes (see Prefixes): Enter,
    // so the new line gets one, and the keys that delete (like
    // Alt+Backspace) back from a name's start or forward from a line's
    // end, into a prefix. Null for the others, which the editor types.
    function prefixKey(event) {
        // Ctrl-O too on macOS, where text fields break the line with it.
        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.matches(StandardKey.InsertLineSeparator))
            return "<CR>";
        if (editor.selectionStart !== editor.selectionEnd)
            return null;
        const t = bufferText(), p = editor.cursorPosition;
        if (event.key === Qt.Key_Backspace || event.matches(StandardKey.Backspace)
                || event.matches(StandardKey.DeleteStartOfWord))
            return /^[ \t]*$/.test(t.slice(prefixEnd(t, Txt.lineStart(t, p)), p)) ? "<BS>" : null;
        if (event.key === Qt.Key_Delete || event.matches(StandardKey.Delete)
                || event.matches(StandardKey.DeleteEndOfWord))
            return p === Txt.lineEnd(t, p) ? "<Del>" : null;
        return null;
    }

    // Puts a line break in place of [from, to) in the listing. If that has
    // one already, the line it ends in keeps its prefix, and so what's left
    // of its name stays its entry's (a rename, not a new file).
    function breakSelected(from, to) {
        const t = bufferText(), ls = Txt.lineStart(t, to);
        if (ls <= from || to === Txt.lineEnd(t, to)) {
            replaceRange(from, to, "");
            setCursor(from);
            typeKey("<CR>");
            return;
        }
        const ends = replaceRanges([{ start: from, end: ls - 1, text: "" },
            { start: Math.min(prefixEnd(t, ls), to), end: to, text: "" }]);
        setCursor(ends[1]);
    }

    // Moves the insert-mode cursors like the editor does for these keys.
    function insertMove(tok) {
        setCursor(editAll(p => insertMoved(bufferText(), p, tok)));
    }

    function insertMoved(t, p, tok) {
        let q = p;
        if (tok === "<Left>") {
            q = p > 0 ? Txt.charStart(t, p - 1) : p;
        } else if (tok === "<Right>") {
            q = p < t.length ? Txt.charEnd(t, p) : p;
        } else if (tok === "<Home>") {
            q = Txt.lineStart(t, p);
        } else if (tok === "<End>") {
            q = Txt.lineEnd(t, p);
        } else {
            const lines = tok === "<Up>" ? -1 : tok === "<Down>" ? 1 : tok === "<PageUp>" ? -pageLines : pageLines;
            const col = Txt.column(t, p);
            const r = lineMotion(t, p, lines);
            if (r) {
                const ls = Txt.lineStart(t, r.pos);
                q = Txt.advance(t, ls, col, Txt.lineEnd(t, ls));
            }
        }
        return outOfPrefix(t, q);
    }

    // With `text` typed already (a range), and the cursor after it.
    function openCommandLine(kind, text) {
        commandLine = kind + (text || "");
        commandGiven = commandLine;
        commandCursor = commandLine.length;
        commandAnchor = -1;
    }

    // Replaces commandLine[from, to) with text and puts the cursor after it.
    function editCommandLine(from, to, text) {
        commandCursor = from + text.length;
        commandAnchor = -1;
        commandLine = commandLine.slice(0, from) + text + commandLine.slice(to);
    }

    // ---- The command-line window -------------------------------------------
    // Vim's: q: (q/, q?), or Ctrl-F in the command line, shows the history
    // of that kind in a window of its own, an entry a line, oldest first,
    // with the line typed last (empty for q:) and the cursor where it was
    // in it, which vim edits as any buffer (Koil's, see
    // commandWindowRequested). There Enter runs the line the cursor is on,
    // Ctrl-C takes it to the command line, and :q closes it, each back in
    // the buffer it was opened from. What would leave the window's buffer
    // (:w, :e, :!, Koil's keys) is refused, as in vim.

    readonly property string commandWindowRefused: "E11: Invalid in command-line window; <CR> executes, CTRL-C quits"

    // Asks Koil for the window of `kind`, with `line` last and the cursor
    // at its `column`. Not from the window itself.
    function openCommandWindow(kind, line, column) {
        if (commandWindow) {
            showError(commandWindowRefused);
            return;
        }
        const text = historyList(kind).concat([line]).join("\n");
        outside(() => commandWindowRequested(kind, text, text.length - line.length + column));
    }

    // Whether vim takes the key `event` before a shortcut of the window
    // would (its editor accepts the ShortcutOverride): Ctrl-F and Ctrl-H
    // in the command line, which are Find and Replace on Windows and
    // Linux. Those have no use there, and closed it, so there too the keys
    // open the command-line window and delete a character.
    function takesShortcut(event) {
        return commandLine !== "" && ["<C-f>", "<C-h>"].includes(tokenFor(event));
    }

    // A key of the window's own (see commandWindow): Enter runs the line
    // the cursor is on and Ctrl-C takes it to the command line, while
    // typing or in normal mode with no keys before them (3 Enter is still
    // 3 lines down). Whether it was one.
    function commandWindowKey(tok) {
        const typing = mode === "insert";
        if (tok !== "<CR>" && tok !== "<C-c>" || !(typing || mode === "normal" && keys.length === 0))
            return false;
        if (typing)
            leaveInsert();
        const t = bufferText();
        const line = t.slice(Txt.lineStart(t, cursor), Txt.lineEnd(t, cursor));
        outside(() => commandWindowDone(line, tok === "<CR>" ? "run" : "edit"));
        return true;
    }

    // :q (or ZQ) in the window: it closes, and nothing runs.
    function closeCommandWindow() {
        outside(() => commandWindowDone("", "close"));
    }

    // What the window of `kind` was left for (see commandWindowDone), once
    // Koil has closed it, in the buffer it was opened from: `line` runs, as
    // Enter in the command line would run it (added to the history), or
    // goes in the command line, or nothing happens.
    function endCommandWindow(kind, line, how) {
        if (how === "run") {
            batched(() => {
                addToHistory(kind + line);
                runCommandLine(kind + line);
            });
        } else if (how === "edit") {
            openCommandLine(kind, line);
        }
    }

    // ---- The command line as a text field ----------------------------------
    // The keys every text field has work in the command line too, beside
    // vim's (see commandLineKey): the arrows move by a word with Option
    // (Ctrl elsewhere) and to the line's ends with Cmd (Home and End),
    // and select with Shift; Backspace and Delete take a word with Option
    // (Ctrl); Cmd+A selects it all, Cmd+C and Cmd+X copy and cut what's
    // selected, which what's typed or pasted takes the place of. The
    // status line draws the selection, and gives the mouse's presses
    // (commandLineClick, commandLineWord). These come as key events, not
    // as vim's keys (Option isn't told apart there), so a macro being
    // recorded keeps what they did as vim's keys instead: the cursor's
    // moves as <Left> and <Right>, and what was deleted as <BS>, each as
    // many times, so it runs the same without a selection.

    // The command line's selection, { start, end }, or null.
    function commandSelection() {
        return commandSelecting ? { start: commandSelectionStart, end: commandSelectionEnd } : null;
    }

    // Where the word before `p` in the command line starts (past the
    // blanks before `p`), and where the one after it ends: a word as
    // Ctrl-W takes it, letters and digits, or other signs.
    function commandWordStart(p) {
        const line = commandLine;
        let s = p;
        while (s > 1 && Txt.isBlank(line[s - 1]))
            s--;
        const cls = Txt.charClass(line[s - 1], false);
        while (s > 1 && !Txt.isBlank(line[s - 1]) && Txt.charClass(line[s - 1], false) === cls)
            s--;
        return s;
    }

    function commandWordEnd(p) {
        const line = commandLine, n = line.length;
        let e = p;
        while (e < n && Txt.isBlank(line[e]))
            e++;
        const cls = Txt.charClass(line[e], false);
        while (e < n && !Txt.isBlank(line[e]) && Txt.charClass(line[e], false) === cls)
            e++;
        return e;
    }

    // Puts the command line's cursor at `p`; with `extend`, what's between
    // where the selection started (or the cursor was) and there is
    // selected, else nothing is.
    function moveCommandCursor(p, extend) {
        const c = commandCursor, to = Math.max(1, Math.min(commandLine.length, p));
        const anchor = !extend ? -1 : commandSelecting ? commandAnchor : c;
        if (recording) {
            for (let i = Math.abs(to - c); i > 0; i--)
                recordKeys.push(to < c ? "<Left>" : "<Right>");
        }
        commandCursor = to;
        commandAnchor = anchor;
    }

    // Deletes commandLine[from, to).
    function deleteCommandRange(from, to) {
        moveCommandCursor(to, false);
        if (recording) {
            for (let i = from; i < to; i++)
                recordKeys.push("<BS>");
        }
        historyIndex = -1;
        editCommandLine(from, to, "");
    }

    // A key in the command line that's a text field's (see above): whether
    // it was one. Others are vim's (commandLineKey), which end the
    // selection.
    function commandLineEdit(tok, event) {
        const c = commandCursor, n = commandLine.length, sel = commandSelection();
        const shift = (event.modifiers & Qt.ShiftModifier) !== 0;
        // By a word, and (on macOS, where Home and End are rare) to the
        // line's ends.
        const byWord = (event.modifiers & (isMac ? Qt.AltModifier : Qt.ControlModifier)) !== 0;
        const toEnd = isMac && (event.modifiers & Qt.ControlModifier) !== 0;
        // Ctrl+V too, as while typing.
        if (event.matches(StandardKey.Paste) || tok === "<C-v>") {
            chainedRuns = 0;
            pasteInCommandLine();
            return true;
        }
        if (event.matches(StandardKey.Copy) || event.matches(StandardKey.Cut)) {
            // With nothing selected, Ctrl-C closes the command line, as
            // in vim (it's Copy on Windows).
            if (!sel)
                return tok !== "<C-c>";
            if (clipboard)
                clipboard.setClipboardText(commandLine.slice(sel.start, sel.end), "");
            if (event.matches(StandardKey.Cut))
                deleteCommandRange(sel.start, sel.end);
            return true;
        }
        if (event.matches(StandardKey.SelectAll)) {
            moveCommandCursor(n, false);
            commandAnchor = 1;
            return true;
        }
        const left = event.key === Qt.Key_Left, right = event.key === Qt.Key_Right;
        const home = event.key === Qt.Key_Home, end = event.key === Qt.Key_End;
        if (left || right || home || end) {
            // The key alone, with nothing selected, is vim's.
            if (!(shift || byWord || toEnd || sel))
                return false;
            // Without Shift, from a selection to its end that way.
            const to = home || left && toEnd ? 1 : end || right && toEnd ? n
                : byWord ? (left ? commandWordStart(c) : commandWordEnd(c))
                : sel && !shift ? (left ? sel.start : sel.end) : c + (left ? -1 : 1);
            moveCommandCursor(to, shift);
            return true;
        }
        const back = event.key === Qt.Key_Backspace, del = event.key === Qt.Key_Delete;
        if (sel && (back || del || tok === "<C-u>" || tok === "<C-w>")) {
            deleteCommandRange(sel.start, sel.end);
            return true;
        }
        if ((back || del) && byWord) {
            if (back)
                deleteCommandRange(commandWordStart(c), c);
            else
                deleteCommandRange(c, commandWordEnd(c));
            return true;
        }
        // What's typed takes the selection's place.
        if (sel && tok !== null && (!isSpecial(tok) || tok === "<Tab>"))
            deleteCommandRange(sel.start, sel.end);
        return false;
    }

    // A press in the command line (the status line's) at `p`: the cursor
    // goes there, or with `extend` (Shift, or a drag from a press), the
    // selection reaches there.
    function commandLineClick(p, extend) {
        if (commandLine !== "")
            moveCommandCursor(p, extend);
    }

    // A double click there: the word at `p` is selected (or the blanks).
    function commandLineWord(p) {
        const line = commandLine, n = line.length;
        if (n < 2)
            return;
        const at = Math.max(1, Math.min(n - 1, p)), cls = Txt.charClass(line[at], false);
        let s = at, e = at + 1;
        while (s > 1 && Txt.charClass(line[s - 1], false) === cls)
            s--;
        while (e < n && Txt.charClass(line[e], false) === cls)
            e++;
        moveCommandCursor(s, false);
        moveCommandCursor(e, true);
    }

    // Cmd+V in the command line: types the clipboard's text at its cursor
    // (in place of what's selected), as one line (its line breaks are
    // spaces, but those it ends with, as a yanked line's), without the
    // characters that can't be typed. A macro being recorded keeps the keys
    // that type it, not the paste, as the clipboard has something else when
    // it runs.
    function pasteInCommandLine() {
        const r = getRegister("+");
        const text = r ? r.text.replace(/[\r\n]+$/, "").replace(/\r\n?|\n/g, " ").replace(/[\x00-\x08\x0b-\x1f\x7f]/g, "")
            : "";
        if (!text)
            return;
        if (commandSelecting)
            deleteCommandRange(commandSelectionStart, commandSelectionEnd);
        if (recording) {
            for (const c of text.match(/[\s\S]/gu))
                recordKeys.push(c === "\t" ? "<Tab>" : c);
        }
        historyIndex = -1;
        editCommandLine(commandCursor, commandCursor, text);
    }

    function commandLineKey(tok) {
        // Not a modifier alone, which Cmd+C starts with.
        if (tok !== null)
            commandAnchor = -1;
        if (commandCompletion && commandCompletionKey(tok))
            return true;
        // The line in the command-line window, but a surround's tag.
        if (tok === "<C-f>" && commandLine[0] !== "<") {
            const kind = commandLine[0], line = commandLine.slice(1), column = commandCursor - 1;
            commandLine = "";
            historyIndex = -1;
            openCommandWindow(kind, line, column);
            return true;
        }
        if (tok === "<Up>" || tok === "<Down>") {
            browseHistory(tok === "<Up>" ? -1 : 1);
            return true;
        }
        const c = commandCursor, n = commandLine.length;
        if (["<Left>", "<Right>", "<Home>", "<End>", "<C-b>", "<C-e>"].includes(tok)) {
            commandCursor = tok === "<Left>" ? Math.max(1, c - 1)
                : tok === "<Right>" ? Math.min(n, c + 1)
                : tok === "<Home>" || tok === "<C-b>" ? 1 : n;
            return true;
        }
        historyIndex = -1;
        // A surround's tag ends with its > too, as vim-surround's.
        if (commandLine[0] === "<" && (tok === "<CR>" || tok === ">")) {
            if (tok === ">")
                editCommandLine(c, c, ">");
            const line = commandLine;
            commandLine = "";
            addToHistory(line);
            finishTag(line.slice(1));
            return true;
        }
        if (tok === "<Esc>" || tok === "<C-c>") {
            // It's in the history too, as vim's, but not with only what
            // Koil put in it ("'<,'>"), nor what :g runs (as for Enter).
            const line = commandLine;
            commandLine = "";
            if (line !== commandGiven && !globalRun())
                addToHistory(line);
        } else if (tok === "<CR>") {
            // Before closing the line drops it.
            const line = commandLine, operator = searchOperator;
            if (searchTarget >= 0)
                searchView = null; // keep the view on the match
            commandLine = "";
            // Not the command :g runs on each line, as in vim, so :g stays
            // the last one (for @: too).
            if (!globalRun())
                addToHistory(line);
            runCommandLine(line, operator);
        } else if (tok === "<BS>") {
            if (n === 1)
                commandLine = ""; // backspace on an empty line leaves it
            else if (c > 1)
                editCommandLine(c - 1, c, "");
        } else if (tok === "<Del>") {
            if (c < n)
                editCommandLine(c, c + 1, "");
        } else if (tok === "<C-u>" || tok === "<D-BS>") {
            editCommandLine(1, c, "");
        } else if (tok === "<C-w>") {
            editCommandLine(commandWordStart(c), c, "");
        } else if (tok === "<Tab>") {
            if (!completeCommandLine())
                editCommandLine(c, c, "\t");
        } else if (tok !== null && !isSpecial(tok)) {
            editCommandLine(c, c, tok);
        }
        return true;
    }

    function historyList(kind) {
        return history[kind === "?" ? "/" : kind];
    }

    function addToHistory(line) {
        const body = line.slice(1);
        if (!body)
            return;
        const list = historyList(line[0]);
        const i = list.indexOf(body);
        if (i >= 0)
            list.splice(i, 1);
        list.push(body);
        if (list.length > 200)
            list.shift();
    }

    // Steps to the previous (-1) or next (1) entry that starts with what was
    // typed before browsing; stepping past the newest restores the typed text.
    function browseHistory(step) {
        const kind = commandLine[0];
        const list = historyList(kind);
        if (historyIndex < 0) {
            historyTyped = commandLine.slice(1);
            historyIndex = list.length;
        }
        let i = historyIndex + step;
        while (i >= 0 && i < list.length && !list[i].startsWith(historyTyped))
            i += step;
        if (i < 0)
            return;
        historyIndex = Math.min(i, list.length);
        const text = kind + (i >= list.length ? historyTyped : list[i]);
        commandCursor = text.length;
        commandLine = text;
    }

    // Where k and j (Up and Down) go in lineHistory, where there's one: a
    // step back (-1) or on (1). 0 elsewhere, and for other keys.
    function lineStep(tok) {
        return singleLine && lineHistory ? ({ "k": -1, "<Up>": -1, "j": 1, "<Down>": 1 })[tok] || 0 : 0;
    }

    // Puts the entry of lineHistory `count` steps before (-1) or after (1)
    // the one shown in the line, with the cursor at its end, as a change of
    // its own. Entries that are what the line was before are skipped, as
    // they'd change nothing, and after the newest it's that again. False if
    // there's nothing there.
    function browseLines(step, count) {
        const list = lineHistory, t = bufferText();
        const b = lineBrowse && lineBrowse.shown === t ? lineBrowse : { index: list.length, typed: t };
        let i = b.index;
        for (let n = 0; n < count; n++) {
            let j = i + step;
            while (j >= 0 && j < list.length && list[j] === b.typed)
                j += step;
            if (j < 0 || j > list.length)
                break;
            i = j;
        }
        if (i === b.index)
            return false;
        const text = i < list.length ? list[i] : b.typed;
        clearCursors();
        commitChange();
        beginChange();
        replaceRange(0, t.length, text);
        commitChange();
        if (inserting)
            beginChange();
        lineBrowse = { index: i, typed: b.typed, shown: text };
        setCursor(inserting ? text.length : clampNormal(text, text.length));
        wantCol = Txt.column(text, cursor);
        return true;
    }

    function feed(tok) {
        if (recording && tok === "q" && keys.length === 0) {
            stopRecording();
            return;
        }
        keys.push(tok);
        const r = parse(keys, isVisual, !isVisual && marked.length > 0);
        if (r.status === "more") {
            pendingKeys = keys.join("");
            awaitingReplaceChar = tok === "r" && keys[keys.length - 2] !== "\"";
            return;
        }
        const ks = keys;
        forgetKeys();
        if (r.status === "ok")
            execute(r.cmd);
        else
            badKeys(ks);
    }

    // The keys `ks` are no command (their last one made them so): an
    // error that says so, as nothing else shows they did nothing, and
    // which stops a macro. Not if they end with Esc after others, or with
    // Ctrl-C, which cancel the command typed so far, as in vim. It says if
    // the other mode (normal or visual) has a command of them (Space r in
    // visual mode, U in normal mode), or if they're one of Koil's own keys
    // that aren't keys here (Space u in a file, as ":undolist does nothing
    // here"). It names them without the register and count before them.
    function badKeys(ks) {
        const last = ks[ks.length - 1];
        if (last === "<C-c>" || last === "<Esc>" && ks.length > 1) {
            macroFails();
            return;
        }
        const start = readCount(ks, ks[0] === "\"" ? 2 : 0).next;
        const typed = ks.slice(start < ks.length ? start : 0);
        const name = keysName(typed.join(""));
        const startsOwn = k => {
            const own = macroKeys(k);
            return typed.length <= own.length && typed.every((t, i) => t === own[i]);
        };
        if (startsCommand(ks, !isVisual))
            showError(Txt.key(name) + " works only in " + (isVisual ? "normal" : "visual") + " mode");
        else if (ownKeys.some(startsOwn))
            showError(Txt.key(name) + " does nothing here");
        else
            showError(Txt.key(name) + " isn't a command");
    }

    // Whether, in visual mode (`visual`) or else normal mode, the keys
    // `ks` are a command, or the start of one, as feed takes them key by
    // key: none of their starts is bad, nor a command (parse reads d in
    // visual mode as one, whatever comes after it).
    function startsCommand(ks, visual) {
        for (let n = 1; n <= ks.length; n++) {
            const s = parse(ks.slice(0, n), visual, false).status;
            if (s === "bad" || s === "ok" && n < ks.length)
                return false;
        }
        return true;
    }

    // ---- Parsing -----------------------------------------------------------

    // Parses a key sequence into a command:
    //   ["x] [count] operator [count] (motion | text object | operator again)
    //   ["x] [count] (motion | action)
    // In visual mode, or while lines are marked (`marking`), an operator
    // is an action of its own, on what's selected or marked. `plain` reads
    // vim's own keys alone, without commandKeys and the shortcuts.
    // Returns { status: "more" | "bad" | "ok", cmd }.
    function parse(keys, visual, marking, plain) {
        const more = { status: "more" }, bad = { status: "bad" };
        const cmd = { reg: null, count: 0 };
        let i = 0;
        if (keys[0] === "\"") {
            if (keys.length < 2)
                return more;
            if (!/^[a-zA-Z0-9"+*_\-.:\/%!]$/.test(keys[1]))
                return bad;
            cmd.reg = keys[1];
            i = 2;
        }
        const c1 = readCount(keys, i);
        cmd.count = c1.count;
        i = c1.next;
        if (i < keys.length && !plain) {
            const c = commandFor(keys.slice(i), visual, marking);
            if (c && (c.name || c.shortcut)) {
                cmd.command = c.name;
                cmd.shortcut = c.shortcut;
                return { status: "ok", cmd };
            }
            if (c)
                return more;
            // Keys that started one, then went on differently, are bad
            // (Space l), unless they went on as a name of vim's (gg, where
            // g. is one).
            let started = 0;
            while (commandFor(keys.slice(i, i + started + 1), visual, marking))
                started++;
            if (started && readName(keys, i).next - i <= started)
                return bad;
        }
        const w = readName(keys, i);
        if (!w)
            return more;

        if (operators.includes(w.name)) {
            if (visual || marking) {
                cmd.action = w.name;
                return { status: "ok", cmd };
            }
            cmd.op = w.name;
            const c2 = readCount(keys, w.next);
            if (c2.count)
                cmd.count = Math.max(cmd.count, 1) * c2.count;
            const j = c2.next;
            if (j >= keys.length)
                return more;
            const k = keys[j];
            if (!c2.count && (k === "s" && ["y", "d", "c"].includes(cmd.op) || k === "S" && ["y", "c"].includes(cmd.op)))
                return parseSurround(keys, j + 1, cmd);
            const last = cmd.op[cmd.op.length - 1];
            if (k === last) {
                cmd.linewise = true;
                return { status: "ok", cmd };
            }
            if (cmd.op.length === 2 && k === "g") {
                if (j + 1 >= keys.length)
                    return more;
                if (keys[j + 1] === last) {
                    cmd.linewise = true;
                    return { status: "ok", cmd };
                }
            }
            if (k === "i" || k === "a") {
                if (j + 1 >= keys.length)
                    return more;
                if (!textObjects.includes(keys[j + 1]))
                    return bad;
                cmd.textObj = { around: k === "a", ch: keys[j + 1] };
                return { status: "ok", cmd };
            }
            // gn and gN: a match of the last search (see matchRange).
            if (k === "g" && (keys[j + 1] === "n" || keys[j + 1] === "N")) {
                cmd.textObj = { match: keys[j + 1] };
                return { status: "ok", cmd };
            }
            // d/foo and d?foo: a search typed next is the motion (see
            // searchOperator).
            if (k === "/" || k === "?") {
                cmd.searchMotion = k;
                return { status: "ok", cmd };
            }
            const m = parseMotion(keys, j);
            if (m.status !== "ok")
                return m;
            cmd.motion = m.motion;
            return { status: "ok", cmd };
        }

        // vim-surround's S and gS (see Surround), also on marked lines.
        if ((visual || marking) && (w.name === "S" || w.name === "gS")) {
            const r = parseReplacement(keys, w.next);
            if (r.status !== "ok")
                return r;
            cmd.action = "surround";
            cmd.surround = { kind: "add", with: r.with, pad: r.pad, g: w.name === "gS" };
            return { status: "ok", cmd };
        }

        if (visual && (w.name === "i" || w.name === "a")) {
            if (w.next >= keys.length)
                return more;
            if (!textObjects.includes(keys[w.next]))
                return bad;
            cmd.textObj = { around: w.name === "a", ch: keys[w.next] };
            return { status: "ok", cmd };
        }

        const m = parseMotion(keys, i);
        if (m.status === "more")
            return more;
        if (m.status === "ok") {
            cmd.motion = m.motion;
            return { status: "ok", cmd };
        }
        if (!(visual ? visualActions : normalActions).includes(w.name) && !(marking && markedActions.includes(w.name)))
            return bad;
        cmd.action = w.name;
        if (w.name === "r") {
            if (w.next >= keys.length)
                return more;
            const ch = charArg(keys[w.next], true);
            if (ch === null)
                return bad;
            cmd.ch = ch;
        } else if (w.name === "q" || w.name === "@") {
            // The register to record into, or to run. A plain "q" stops a
            // recording (see feed). In normal mode, q: q/ and q? open the
            // command-line window.
            if (w.name === "q" && recording)
                return bad;
            if (w.next >= keys.length)
                return more;
            const names = w.name === "@" ? /^[0-9a-zA-Z"+*:@-]$/ : visual ? /^[0-9a-zA-Z"]$/ : /^[0-9a-zA-Z":\/?]$/;
            if (!names.test(keys[w.next]))
                return bad;
            cmd.ch = keys[w.next];
        } else if (w.name === "zu") {
            // zug and zuw, those of vim's that start with zu Koil has.
            if (w.next >= keys.length)
                return more;
            if (!["g", "w"].includes(keys[w.next]))
                return bad;
            cmd.action = "zu" + keys[w.next];
        }
        return { status: "ok", cmd };
    }

    // The command of commandKeys (visualCommandKeys in visual mode) or the
    // shortcut that `keys` type, as { name } or { shortcut }, or {} while
    // they're only the start of its keys. Null if none. While lines are
    // marked (`marking`), which keys act on as on a selection, visual
    // mode's shortcuts take keys too, before normal mode's, so one for a
    // selection runs on them (see Marked lines).
    function commandFor(keys, visual, marking) {
        const typing = ks => keys.length <= ks.length && keys.every((t, j) => t === ks[j]);
        const own = visual ? visualCommandKeys : commandKeys;
        for (const k in own) {
            const ks = macroKeys(k);
            if (typing(ks))
                return keys.length === ks.length ? { name: own[k] } : {};
        }
        const modes = visual ? ["visual"] : marking ? ["visual", "normal"] : ["normal"];
        for (const m of plainKey ? [] : modes) {
            for (const s of shortcuts) {
                const ks = macroKeys(s.keys);
                if (s[m] && typing(ks))
                    return keys.length === ks.length ? { shortcut: s } : {};
            }
        }
        return null;
    }

    function parseMotion(keys, i) {
        const w = readName(keys, i);
        if (!w)
            return { status: "more" };
        if (["f", "F", "t", "T"].includes(w.name)) {
            if (w.next >= keys.length)
                return { status: "more" };
            const ch = charArg(keys[w.next], false);
            if (ch === null)
                return { status: "bad" };
            return { status: "ok", motion: { name: w.name, ch }, next: w.next + 1 };
        }
        if (motions.includes(w.name))
            return { status: "ok", motion: { name: w.name }, next: w.next };
        return { status: "bad" };
    }

    // vim-surround's keys from keys[i], after the operator and the s (or S)
    // that start them (see Surround): ys{motion}{pair} (yss the line),
    // ds{target}, cs{target}{pair}, and yS, ySS and cS, which put what's
    // inside on lines of its own. A count can go before the motion or the
    // target, as for an operator.
    function parseSurround(keys, i, cmd) {
        const more = { status: "more" }, bad = { status: "bad" }, ok = { status: "ok", cmd };
        const s = { kind: { y: "add", d: "delete", c: "change" }[cmd.op], indented: keys[i - 1] === "S" };
        delete cmd.op;
        cmd.action = "surround";
        cmd.surround = s;
        const c = readCount(keys, i);
        if (c.count)
            cmd.count = Math.max(cmd.count, 1) * c.count;
        let j = c.next;
        if (j >= keys.length)
            return more;
        const k = keys[j];
        if (s.kind === "add") {
            if (k === "s" || s.indented && k === "S") {
                s.line = true;
                j++;
            } else if (k === "i" || k === "a") {
                if (j + 1 >= keys.length)
                    return more;
                if (!textObjects.includes(keys[j + 1]))
                    return bad;
                s.textObj = { around: k === "a", ch: keys[j + 1] };
                j += 2;
            } else {
                const m = parseMotion(keys, j);
                if (m.status !== "ok")
                    return m;
                s.motion = m.motion;
                j = m.next;
            }
        } else {
            // A space first trims the blanks inside, as an opening bracket
            // does.
            if (k === " ") {
                s.trim = true;
                if (++j >= keys.length)
                    return more;
            }
            const target = keys[j++];
            if (!(target.length === 1 && ("b()B{}r[]a<>t\"'`wW".includes(target) || /^[!-\/:-@\[-`{-~ ]$/.test(target))))
                return bad;
            s.target = target;
            s.trim = s.trim || "([{<".includes(target);
            if (s.kind === "delete")
                return ok;
        }
        const r = parseReplacement(keys, j);
        if (r.status !== "ok")
            return r;
        s.with = r.with;
        s.pad = r.pad;
        return ok;
    }

    // What ys, cs and S put around (see surroundPair), from keys[i]: a key
    // that isn't a letter (but b, B, r, a, s and t), or a space and one,
    // which puts a space inside too. { status, with, pad }.
    function parseReplacement(keys, i) {
        const pad = keys[i] === " ";
        if (pad)
            i++;
        if (i >= keys.length)
            return { status: "more" };
        const k = keys[i];
        if (isSpecial(k) || /[A-Za-z]/.test(k) && !/^[bBrast]$/.test(k))
            return { status: "bad" };
        return { status: "ok", with: k, pad: pad };
    }

    // A command name: one key, or two for the g, z and Z prefixes.
    function readName(keys, i) {
        if (i >= keys.length)
            return null;
        const k = keys[i];
        if (k === "g" || k === "z" || k === "Z") {
            if (i + 1 >= keys.length)
                return null;
            return { name: k + keys[i + 1], next: i + 2 };
        }
        return { name: k, next: i + 1 };
    }

    function readCount(keys, i) {
        let s = "";
        while (i < keys.length && /^[0-9]$/.test(keys[i]) && !(s === "" && keys[i] === "0"))
            s += keys[i++];
        return { count: s ? parseInt(s, 10) : 0, next: i };
    }

    function charArg(tok, allowNewline) {
        if (tok === "<Tab>")
            return "\t";
        if (tok === "<CR>" || tok === "<S-CR>")
            return allowNewline ? "\n" : null;
        return isSpecial(tok) ? null : tok;
    }

    // ---- Execution ---------------------------------------------------------

    function isChange(cmd) {
        if (isVisual)
            return !cmd.motion && !cmd.textObj
                && !["<Esc>", "<C-c>", "v", "V", "<C-v>", "o", "O", ":", "/", "?", "y", "Y", "q", "@", "Q", "!",
                    "g!", "g/", "gf", "gx", "gn", "gN", "ga", "gA"]
                    .includes(cmd.action);
        // ! only types a command line, whose command may change the text,
        // and g/ a search.
        return cmd.op ? !["y", "!", "g!", "g/"].includes(cmd.op) : changeActions.includes(cmd.action);
    }

    // Whether the text can't be changed (see locked and readOnly), which
    // the status line then says: for what would change it, before it does
    // anything. replaceRange, which every edit goes through, asks too, so
    // one that doesn't changes nothing either.
    function refusesChange() {
        const why = koilEditing ? locked : unchangeable;
        if (why)
            showError("E21: Can't change this: " + why);
        return why !== "";
    }

    // Runs `fn`, whose edits aren't the user's but Koil's (a file read
    // again, the listing as it changed on disk or is shown again), so a
    // read-only text gets them too (see readOnly).
    function koilsEdit(fn) {
        const was = koilEditing;
        koilEditing = true;
        try {
            fn();
        } finally {
            koilEditing = was;
        }
    }

    // Whether `cmd` would change the text, for one that can't be: in visual
    // mode, isChange takes marking lines and scrolling for changes, which
    // make none.
    function wouldChange(cmd) {
        if (isVisual)
            return isChange(cmd) && !["m", "<C-e>", "<C-y>"].concat(sideScrolls).includes(cmd.action);
        if (marked.length && markedActions.includes(cmd.action))
            return !["y", "Y", ":", "!", "g!", "g/", "@", "Q"].includes(cmd.action);
        return isChange(cmd);
    }

    function execute(cmd) {
        // Shortcuts and macros that run only each other, with no command
        // between (s running ys, which runs s; qa@aq), fail rather than run
        // until Esc, as vim's 'maxmapdepth' catches mappings (see runKeys).
        // One that runs a command first (qa<C-a>j@aq) goes on until a
        // command fails.
        chainedRuns = cmd.shortcut || cmd.action === "@" || cmd.action === "Q" ? chainedRuns + 1 : 0;
        colKept = false;
        if (cmd.command) {
            outside(() => keyCommand(cmd.command, cmd.count, "", null));
            return;
        }
        if (cmd.shortcut) {
            runKeys(macroKeys(cmd.shortcut.macro), Math.max(cmd.count, 1), cmd.shortcut.label);
            return;
        }
        if (unchangeable && wouldChange(cmd)) {
            refusesChange();
            if (isVisual)
                leaveVisual();
            return;
        }
        if (isVisual && cursors.length && visualChanges.includes(cmd.action))
            mergeSelections();
        // A tag to put in is asked for first, then the command runs with it.
        if (cmd.surround && (cmd.surround.with === "<" || cmd.surround.with === "t") && cmd.surround.tag === undefined) {
            askTag(cmd);
            return;
        }
        // So is the search an operator goes to (d/foo, see searchOperator).
        if (cmd.op && cmd.searchMotion) {
            openCommandLine(cmd.searchMotion);
            searchOperator = cmd;
            return;
        }
        // On the marked lines, but not for "." repeating a change (made at
        // the cursor: a marked line's isn't repeated).
        const marking = !isVisual && !replaying && marked.length > 0 && markedActions.includes(cmd.action);
        // ". ": "/ and "% can only be pasted.
        if (readOnlyRegisters.includes(cmd.reg) && (cmd.op || writingActions.includes(cmd.action)
                || (isVisual || marking) && cmd.action === "R")) {
            macroFails();
            return;
        }
        const repeated = dot;
        failing = false;
        const changing = marking ? !["y", "Y", ":", "!", "g!", "g/", "@", "Q"].includes(cmd.action) : isChange(cmd);
        const wasVisual = isVisual;
        // A selection's surround, once its tag is typed, isn't repeated, as
        // visual mode's commands aren't.
        const selected = cmd.surround && cmd.surround.selection;
        if (changing) {
            beginChange();
            if (!isVisual && !replaying && !marking && !selected)
                dot = { cmd: Object.assign({}, cmd), insertKeys: [] };
        }
        if (marking)
            executeMarked(cmd);
        else if (isVisual)
            executeVisual(cmd);
        else if (selected)
            surroundSelection(cmd.surround.selection, cmd.surround);
        else if (cmd.surround && cursors.length)
            atEveryCursor(() => surround(cmd));
        else if (cmd.surround)
            surround(cmd);
        else if (cmd.op && cursors.length && !["!", "g!", "g/"].includes(cmd.op)) {
            if (!atOnce(cmd))
                atEveryCursor(() => executeOperator(cmd), cmd.op === "c");
        } else if (cmd.op)
            executeOperator(cmd);
        else if (cmd.motion && lineStep(cmd.motion.name)) {
            if (!browseLines(lineStep(cmd.motion.name), Math.max(cmd.count, 1)))
                macroFails(); // as a motion that fails
        } else if (cmd.motion)
            moveBy(cmd); // moves the extra cursors itself
        else if (cursors.length && everyCursorActions.includes(cmd.action)) {
            if (!atOnce(cmd))
                atEveryCursor(() => executeAction(cmd), typingActions.includes(cmd.action));
        } else
            executeAction(cmd);
        // One that failed isn't what . repeats, as in vim (dfx with no x).
        if (failing && !inserting)
            dot = repeated;
        // What the status line calls the insert's repeat (see repeatInsert).
        if (insertSession && insertSession.count > 1)
            insertSession.label = insertSession.count + cmd.action;
        if (changing && !inserting)
            commitChange();
        // As in vim, j and k go on from the column an edit or a yank left
        // the cursor in (d0, x, p), not the one they had before it, unless
        // it kept that one (dd, >>: see toLine).
        if ((changing || cmd.op || wasVisual && ["y", "Y"].includes(cmd.action)) && !inserting && !colKept)
            wantCol = Txt.column(bufferText(), cursor);
    }

    function moveBy(cmd) {
        const t = bufferText();
        const count = Math.max(cmd.count, 1);
        const from = cursor;
        const r = motion(t, from, cmd.motion, count, cmd.count > 0, false);
        if (r) {
            let p = r.pos;
            if (isVisual)
                p = r.eol ? Math.min(p, t.length) : clampNormal(t, p);
            else
                p = clampNormal(t, p);
            if (!r.keepCol)
                wantCol = r.eol ? Infinity : Txt.column(t, p);
            setCursor(p);
        }
        // l on a line's last character goes nowhere, which fails as in vim:
        // a macro that goes on along the line (qalx@aq) ends there.
        const stuck = r && !isVisual && ["l", "<Right>", " "].includes(cmd.motion.name) && cursor === from;
        if (!r || r.failed || stuck)
            macroFails();
        if (cursors.length && (mode === "normal" || mode === "visual"))
            moveCursors(t, cmd.motion, count, cmd.count > 0);
    }

    // Moves the extra cursors as the main one moved (in visual mode, their
    // selections' ends). Each keeps its own column for j and k (`col`,
    // like wantCol).
    function moveCursors(t, m, count, explicit) {
        // "*" and "#" search for the main cursor's word, which is now the
        // last search, from every cursor.
        if (m.name === "*" || m.name === "#")
            m = { name: "n" };
        const mainCol = wantCol, visual = isVisual;
        setCursors(searchingFromMany(() => cursors.map(c => {
            wantCol = c.col === undefined ? Txt.column(t, c.pos) : c.col;
            const r = motion(t, c.pos, m, count, explicit, false, true);
            if (!r)
                return Object.assign({}, c, { col: wantCol });
            // As moveBy: a line's end, in visual mode, after $.
            const p = visual && r.eol ? Math.min(r.pos, t.length) : clampNormal(t, r.pos);
            return Object.assign({}, c, { pos: p, col: r.keepCol ? wantCol : r.eol ? Infinity : Txt.column(t, p) });
        })));
        wantCol = mainCol;
    }

    function executeOperator(cmd) {
        const t = bufferText();
        const count = Math.max(cmd.count, 1);
        if (cmd.op === "d" && cmd.motion && ["h", "<Left>", "<BS>"].includes(cmd.motion.name)) {
            // dh and X at a name's start clear its line's icon (the ID
            // goes), as Backspace does there (see typedEdit), and leave the
            // registers alone like it. They don't join the line to the one
            // above, as vim's don't at a line's start: with no icon, h fails.
            const ls = Txt.lineStart(t, cursor), pe = prefixEnd(t, ls);
            if (cursor > ls && cursor === pe && t.slice(ls, pe) !== blankPrefix) {
                replaceRange(ls, pe, blankPrefix);
                setCursor(clampNormal(bufferText(), ls + blankPrefix.length));
                return;
            }
        }
        const range = operatorRange(t, cmd, count);
        if (!range) {
            macroFails();
            return;
        }
        applyOperator(cmd.op, range, cmd.reg, operatorCursor(t, cmd, cursor, range));
    }

    // The lines of t from a's to b's, as a linewise range (see
    // operatorRange). `last`: the text's last line is one of them, which
    // has no line break of its own. (`adjusted`, in what they give: lines
    // that a motion or brackets made whole, after which d goes to the
    // first character that isn't blank rather than keep the column.)
    function linesRange(t, a, b) {
        const le = Txt.lineEnd(t, b);
        return { start: Txt.lineStart(t, a), end: Math.min(le + 1, t.length), linewise: true, last: le >= t.length };
    }

    // The text of `range` (see operatorRange), as a register holds it:
    // each line with a line break.
    function rangeText(t, range) {
        return t.slice(range.start, range.end) + (range.last ? "\n" : "");
    }

    // What a motion goes over, `range` of t, as vim's operators take it (`:h
    // exclusive`): up to a line's start (not `inclusive`), it stops at the
    // end of the line before (`d}` leaves the blank line, `db` the line
    // break), and is whole lines if it starts at a line's first character
    // that isn't blank, or before it, as it is for d if only blanks would
    // be left of them (`2d$`).
    function motionRange(t, range, inclusive, op) {
        const s = range.start, ls = Txt.lineStart(t, s), first = Txt.lineEnd(t, s) + 1;
        if (range.end < first)
            return range;
        const indented = s <= indentEnd(t, ls), le = Txt.lineStart(t, range.end);
        if (!inclusive && range.end <= prefixEnd(t, le)) {
            if (indented)
                return Object.assign(linesRange(t, s, le - 1), { adjusted: true });
            range = { start: s, end: le - 1, linewise: false };
        }
        if (op === "d" && indented && range.end >= first && onlyBlanks(t, range.end, Txt.lineEnd(t, range.end)))
            return linesRange(t, s, range.end);
        return range;
    }

    // What operator `cmd.op` goes over from the cursor (or `from`), by
    // cmd's motion or text object, or the operator again (linewise), as {
    // start, end, linewise, last, regOne, target }, where `target` is where
    // the motion went (`last` as linesRange's). Null if it fails.
    function operatorRange(t, cmd, count, from) {
        const n = t.length, p = from === undefined ? cursor : from;
        let range, target = p;
        if (cmd.linewise) {
            let le = Txt.lineEnd(t, p);
            for (let i = 1; i < count && le < n; i++)
                le = Txt.lineEnd(t, le + 1);
            range = linesRange(t, p, le);
        } else if (cmd.textObj) {
            range = textObject(t, p, cmd.textObj, count);
            if (!range)
                return null;
            if (!range.linewise)
                range = motionRange(t, range, true, cmd.op);
            else if (cmd.textObj.ch !== "p")
                range.adjusted = true;
            target = range.start;
        } else {
            let r;
            const blank = iconBlanks(t);
            // "cw" on a word changes to the end of the word, like "ce", but
            // stays on the current word when the cursor is at its last letter
            // (not on an icon that's indentation, which is a blank).
            if (cmd.op === "c" && (cmd.motion.name === "w" || cmd.motion.name === "W")
                    && Txt.classAt(t, p, false, blank) !== 0) {
                const big = cmd.motion.name === "W";
                const last = Txt.classAt(t, Txt.charEnd(t, p), big, blank) !== Txt.classAt(t, p, big, blank);
                const end = steps(p, last ? count - 1 : count, q => wordStep(t, q, Txt.wordEnd, big));
                r = { pos: end, type: "inclusive" };
            } else {
                r = motion(t, p, cmd.motion, count, cmd.count > 0, true);
            }
            if (!r)
                return null;
            target = r.pos;
            const a = Math.min(p, r.pos), b = Math.max(p, r.pos);
            const inclusive = r.type === "inclusive";
            if (r.type === "linewise")
                range = linesRange(t, a, b);
            else
                range = motionRange(t, { start: a, end: inclusive && t[b] !== "\n" ? Txt.charEnd(t, b) : Math.min(b, n),
                    linewise: false }, inclusive || r.eol, cmd.op);
            // Deleting with these always fills "1, even within a line, as in Vi.
            range.regOne = ["%", "n", "N", "*", "#", "{", "}"].includes(cmd.motion.name);
        }
        range.target = target;
        return range;
    }

    // Where operator `cmd.op` that leaves the lines of `range` where they are
    // (y, a case change) at p puts the cursor, as vim's: where they start,
    // but gUU, on one line, no further than its first character that isn't
    // blank.
    function operatorCursor(t, cmd, p, range) {
        const alone = cmd.linewise && cmd.op !== "y" && range.end <= Txt.lineEnd(t, p) + 1;
        return range.linewise ? Math.min(p, alone ? firstNonBlank(t, p) : range.target) : range.start;
    }

    // Runs operator `op` over `range`. The cursor goes to `yankCursor` for
    // what leaves the text where it is: y and the case changes.
    function applyOperator(op, range, reg, yankCursor) {
        const t = bufferText();
        // Nothing to do, but for what goes by lines, or types there.
        if (!range.linewise && range.end <= range.start && !["c", ">", "<", "=", "g=", "!", "g!"].includes(op))
            return;
        const lines = range.linewise ? Txt.spannedLines(rangeText(t, range)) : 0;
        switch (op) {
        case "y":
            yank(t, range, reg);
            if (lines > 2)
                showMessage(lines + " lines yanked");
            setCursor(clampNormal(t, yankCursor));
            break;
        case "d":
            deleteRange(t, range, reg);
            if (lines > 2)
                showMessage(lines + " fewer lines");
            break;
        case "c": {
            yank(t, range, reg, true);
            let s = range.start, e = range.end;
            if (range.linewise) {
                if (!range.last)
                    e--; // keep an empty line to type on
                s = Math.min(textStart(t, s), e); // and its prefix (icon and all) or indent
            } else {
                e = withPrefixes(t, range, true).end;
            }
            replaceRange(s, e, "");
            startInsert(1, s, null, range.linewise);
            break;
        }
        case ">":
        case "<":
            shiftLines(range, op === ">" ? 1 : -1, 1);
            break;
        case "=":
        case "g=":
            reindentLines([range], op === "g=");
            break;
        case "!":
        case "g!": {
            // As vim's: a command line for the lines, on the first of them.
            const first = Txt.lineOf(t, range.start);
            const last = Txt.lineOf(t, range.last ? t.length : Math.max(range.start, range.end - 1));
            setCursor(clampNormal(t, firstNonBlank(t, range.start)));
            openCommandLine(":", (last > first ? ".,.+" + (last - first) : ".") + "!");
            break;
        }
        case "g/": {
            // Koil's: a search in what it goes over, which becomes the last
            // selection (gv's), as \%V keeps a search to that (see
            // patternRegExp), shown while it's typed. The cursor stays.
            const last = range.last ? t.length : Math.max(range.start, range.end - 1);
            lastVisual = range.linewise ? { mode: "visualLine", anchor: range.start, cursor: Txt.lineStart(t, last),
                wantCol: wantCol } : { mode: "visual", anchor: range.start, cursor: Txt.charStart(t, last), wantCol: wantCol };
            searchInSelection();
            break;
        }
        default: // g~, gu, gU
            changeCase(range, op[1]);
            setCursor(clampNormal(bufferText(), yankCursor));
            break;
        }
    }

    function executeAction(cmd) {
        const t = bufferText();
        const count = Math.max(cmd.count, 1);
        const p = cursor;
        switch (cmd.action) {
        case "i":
            startInsert(count, p, null);
            break;
        case "a":
            startInsert(count, p < Txt.lineEnd(t, p) ? Txt.charEnd(t, p) : p, null);
            break;
        case "I":
            startInsert(count, firstNonBlank(t, p), null);
            break;
        case "gI":
            startInsert(count, prefixEnd(t, Txt.lineStart(t, p)), null);
            break;
        case "A":
            startInsert(count, Txt.lineEnd(t, p), null);
            break;
        case "o": {
            const le = Txt.lineEnd(t, p), text = lineBreak + indentBelow(t, le);
            replaceRange(le, le, text);
            startInsert(count, le + text.length, "o", true);
            break;
        }
        case "O": {
            const ls = Txt.lineStart(t, p), start = blankPrefix + indentAbove(t, ls);
            replaceRange(ls, ls, start + "\n");
            startInsert(count, ls + start.length, "O", true);
            break;
        }
        case "v":
        case "V":
        case "<C-v>":
            // v selects at every cursor (see Multiple selections), but
            // lines and blocks only at one.
            if (cursors.length && cmd.action !== "v") {
                showError(Txt.key(keysName(cmd.action)) + " works only at one cursor");
                break;
            }
            anchor = p;
            setMode(visualModes[cmd.action]);
            setCursor(p);
            if (cursors.length)
                setCursors(cursors.map(c => Object.assign({}, c, { anchor: c.pos })));
            break;
        case "gn":
        case "gN":
            selectMatch(cmd.action === "gN");
            break;
        case "ga":
        case "gA":
            cursorsAtMatches(cmd.action === "gA");
            break;
        case "x":
        case "<Del>":
        case "X":
        case "C":
        case "D": {
            const [op, motion] = { x: "dl", "<Del>": "dl", X: "dh", C: "c$", D: "d$" }[cmd.action];
            executeOperator({ op: op, reg: cmd.reg, count: cmd.count, motion: { name: motion } });
            break;
        }
        case "s":
            applyOperator("c", { start: p, end: Txt.advance(t, p, count, Txt.lineEnd(t, p)), linewise: false }, cmd.reg);
            break;
        case "S":
            executeOperator({ op: "c", reg: cmd.reg, count: cmd.count, linewise: true });
            break;
        case "Y":
            // As Neovim's: to the line's end, like D and C (Vim's is yy).
            executeOperator({ op: "y", reg: cmd.reg, count: cmd.count, motion: { name: "$" } });
            break;
        case "p":
        case "P":
            paste(cmd.reg, cmd.action === "p", count);
            break;
        case "J":
        case "gJ":
            joinLines(count, cmd.action === "J");
            break;
        case "u":
        case "<C-r>":
            undo(count, cmd.action === "<C-r>");
            break;
        case ".":
            repeatDot(cmd.count);
            break;
        case "~": {
            const e = Txt.advance(t, p, count, Txt.lineEnd(t, p));
            if (e > p) {
                const text = Txt.toggleCase(t.slice(p, e));
                replaceRange(p, e, text, carriedHidden(p, e, text));
                setCursor(clampNormal(bufferText(), e));
            } else {
                macroFails(); // on an empty line
            }
            break;
        }
        case "r": {
            const le = Txt.lineEnd(t, p);
            let e = p, k = 0;
            for (; k < count && e < le; k++)
                e = Txt.charEnd(t, e);
            if (k < count) {
                macroFails(); // the line is shorter
                break;
            }
            if (cmd.ch === "\n") {
                breakLine(p, e);
            } else {
                replaceRange(p, e, cmd.ch.repeat(count));
                setCursor(p + cmd.ch.length * (count - 1));
            }
            break;
        }
        case "R":
            setMode("replace");
            setCursor(prefixEmptyLine(p));
            replaceStack = [];
            insertSession = { count: count, keys: [], openLine: null, dot: replaying ? null : dot, broken: false };
            break;
        case ":":
        case "/":
        case "?":
            openCommandLine(cmd.action);
            break;
        case "ZZ":
            if (commandWindow)
                showError(commandWindowRefused);
            else
                outside(() => writeRequested(true, true, false));
            break;
        case "ZQ":
            // :q! there closes the command-line window.
            if (commandWindow)
                closeCommandWindow();
            else
                outside(() => quitRequested(true, false, false));
            break;
        case "zz":
        case "zt":
        case "zb":
            scrollToCursor(cmd.action[1]);
            break;
        case "<C-e>":
        case "<C-y>":
            scrollText(cmd.action === "<C-e>" ? count : -count);
            break;
        case "zh":
        case "zl":
        case "zH":
        case "zL":
        case "zs":
        case "ze":
            scrollSideways(cmd.action, count);
            break;
        case "z=":
        case "zg":
        case "zw":
        case "zug":
        case "zuw":
            outside(() => spellingRequested(cmd.action, cmd.count));
            break;
        case "zj":
        case "zk":
            goToMisspelled(count, cmd.action === "zk");
            break;
        case "<Esc>":
            // The marked lines too, which gv marks again.
            if (marked.length) {
                lastVisual = markedVisual(marked);
                setMarked([]);
            }
            highlightPattern = "";
            cursors = [];
            highlightsCleared();
            break;
        case "m":
            if (!singleLine)
                toggleMarks(lineStarts(t, p, count));
            break;
        case "gv":
            if (lastVisual && lastVisual.mode === "marked") {
                setMarked(validStarts(t, lastVisual.marked));
            } else if (lastVisual) {
                // With the extra selections it had, in place of the
                // cursors there are now.
                const v = lastVisual, n = t.length;
                // On whole characters, whatever the text is now.
                const at = p => outOfPrefix(t, Txt.charStart(t, Math.min(p, n)));
                anchor = at(v.anchor);
                setMode(v.mode);
                setCursor(at(v.cursor));
                if (cursors.length || v.selections) {
                    setCursors((v.selections || []).map(c => Object.assign({}, c,
                        { pos: at(c.pos), anchor: at(c.anchor) })));
                }
                // A block to its lines' ends, after `$`, is that still.
                if (v.wantCol === Infinity)
                    wantCol = Infinity;
            }
            break;
        case "gh":
            outside(() => hoverRequested(p));
            break;
        case "gf":
        case "gx":
            outside(() => linkRequested(p, "", cmd.action === "gx"));
            break;
        case "<C-a>":
        case "<C-x>":
            addToNumber(cmd.action === "<C-a>" ? count : -count);
            break;
        case "q":
            if (":/?".includes(cmd.ch))
                openCommandWindow(cmd.ch, "", 0);
            else
                startRecording(cmd.ch);
            break;
        case "@":
            runMacro(cmd.ch, count);
            break;
        case "Q":
            // As Neovim's: the macro recorded last.
            if (lastRecorded)
                runMacro(lastRecorded, count);
            else
                showError("E748: No previously used register");
            break;
        case "&":
            runEx("&&"); // with its flags, as Neovim's (Vim's is :s)
            break;
        case "g&":
            substituteEverywhere();
            break;
        }
    }

    // r and Enter: a line break in place of [p, e), with the indent Enter
    // gives the new line (see Auto-indent), the cursor where Esc after it
    // would leave it, as vim's.
    function breakLine(p, e) {
        if (!autoIndents) {
            replaceRange(p, e, lineBreak);
            setCursor(p + lineBreak.length);
            return;
        }
        replaceRange(p, e, "");
        const edit = indentedEdit(bufferText(), p, "<CR>", false, {}, null);
        replaceRange(edit.start, edit.end, edit.text);
        let q = edit.start + editCursor(edit);
        const blanks = freshIndent(bufferText(), q);
        if (blanks) {
            replaceRange(blanks.start, blanks.end, "");
            q = blanks.start;
        }
        const t = bufferText();
        setCursor(clampNormal(t, q > Txt.lineStart(t, q) ? Txt.charStart(t, q - 1) : q));
    }

    // zj (zk, `back`): goes to the start of the next misspelled word (or
    // the one before), `count` times, going on from the text's other end,
    // as vim's ]s and [s, whose brackets are Koil's keys.
    function goToMisspelled(count, back) {
        const t = bufferText();
        let p = cursor;
        for (let i = 0; i < count; i++) {
            const next = nextMisspelled ? nextMisspelled(t, p, back) : "No spell checking here";
            if (typeof next === "string") {
                showError(next);
                return;
            }
            if (next === p)
                break;
            p = next;
        }
        setCursor(clampNormal(t, p));
        wantCol = Txt.column(t, cursor);
    }

    // Puts `text` in place of each of `spans` ({ start, end }, in order), as
    // one change, the cursor on the one that starts at `at` (z='s fix, at
    // the cursor or everywhere the word is).
    function replaceWords(spans, text, at) {
        if (refusesChange())
            return;
        batched(() => {
            toNormal();
            beginChange();
            const ends = replaceRanges(spans.map(s => ({ start: s.start, end: s.end, text: text })));
            commitChange();
            const i = Math.max(0, spans.findIndex(s => s.start === at));
            setCursor(clampNormal(bufferText(), ends[i] - text.length));
            wantCol = Txt.column(bufferText(), cursor);
        });
    }

    // A visual-mode command. With extra selections (see Multiple
    // selections), motions, text objects, gn, gN, o and O move every one,
    // m, @ and Q go by the lines of them all, and the edits (see
    // visualEdit) are made at each, as one edit where atOnce can. What's
    // left (:, gf, *'s text) is the main one's.
    function executeVisual(cmd) {
        const t = bufferText();
        const count = Math.max(cmd.count, 1), many = cursors.length > 0;
        // * and # search for what's selected, as Neovim's, leaving visual
        // mode (see searchSelection).
        if (cmd.motion && (cmd.motion.name === "*" || cmd.motion.name === "#")) {
            searchSelection(t, cmd.motion.name === "*");
            return;
        }
        if (cmd.motion) {
            moveBy(cmd);
            return;
        }
        if (cmd.textObj) {
            selectObject(t, cmd.textObj, count);
            return;
        }
        if (cmd.action === "gn" || cmd.action === "gN") {
            extendToMatch(cmd.action === "gN");
            return;
        }
        const a = cmd.action;
        lastVisual = visualState();
        if (a === "ga" || a === "gA") {
            cursorsAtMatches(a === "gA");
            return;
        }
        if (a === "surround") {
            if (!many)
                setMode("normal");
            surroundSelection(lastVisual, cmd.surround);
            return;
        }
        if (a === "<Esc>" || a === "<C-c>" || visualModes[a] === mode) {
            leaveVisual();
            return;
        }
        // m marks its lines (see toggleMarks), leaving visual mode, and
        // the lines of the extra ones, which then go.
        if (a === "m") {
            const starts = selectedLines(t);
            leaveVisual();
            clearCursors();
            if (!singleLine)
                toggleMarks(starts);
            return;
        }
        if (visualModes[a]) {
            if (many) {
                showError(Txt.key(keysName(a)) + " works only at one cursor");
                return;
            }
            setMode(visualModes[a]);
            setCursor(cursor);
            return;
        }
        if (a === "O" && mode === "visualBlock") {
            // To the other corner on the same line.
            const ca = Txt.column(t, anchor), cc = Txt.column(t, cursor);
            const la = Txt.lineStart(t, anchor), lc = Txt.lineStart(t, cursor);
            anchor = Txt.advance(t, la, cc, Txt.lineEnd(t, la));
            setCursor(Txt.advance(t, lc, ca, Txt.lineEnd(t, lc)));
            wantCol = Txt.column(t, cursor);
            return;
        }
        if (a === "o" || a === "O") {
            moveSelections((from, p) => ({ anchor: p, pos: from }));
            wantCol = Txt.column(t, cursor); // no longer to the lines' ends, after $
            return;
        }
        // :, ! and g! leave visual mode, for a command on its lines, as in
        // vim, which still shows them selected while it's typed.
        if (a === ":" || a === "!" || a === "g!") {
            leaveVisual();
            visualShown = lastVisual;
            if (a === ":")
                openCommandLine(":", "'<,'>");
            else
                openBang("'<,'>", a === "!" ? bangEntries : "");
            return;
        }
        // g/: a search in the selection (see searchInSelection).
        if (a === "g/") {
            leaveVisual();
            searchInSelection();
            return;
        }
        if (a === "/" || a === "?") {
            openCommandLine(a);
            return;
        }
        if (a === "q") {
            startRecording(cmd.ch);
            return;
        }
        // @ and Q run a macro on each of its lines, as Neovim's (see
        // runOnLines), leaving visual mode, and on the extra ones', with
        // one cursor.
        if (a === "@" || a === "Q") {
            const starts = selectedLines(t);
            leaveVisual();
            clearCursors();
            runOnLines(a === "Q" ? lastRecorded : cmd.ch, starts, count);
            return;
        }
        // gf and gx open what's selected (a block's corners, as characters).
        if (a === "gf" || a === "gx") {
            const r = selectedRange(t, mode === "visualLine" ? mode : "visual", anchor, cursor);
            leaveVisual();
            outside(() => linkRequested(cursor, t.slice(r.start, r.end), a === "gx"));
            return;
        }
        if (a === "<C-e>" || a === "<C-y>") {
            scrollText(a === "<C-e>" ? count : -count);
            return;
        }
        if (sideScrolls.includes(a)) {
            scrollSideways(a, count);
            return;
        }
        if (adding[a]) {
            addToSelected(adding[a] * count, a[0] === "g");
            return;
        }
        if (mode === "visualBlock" && executeBlock(cmd))
            return;
        if (many) {
            if (!atOnce(cmd))
                atEveryCursor(() => visualEdit(cmd), visualTyping.includes(a));
            return;
        }
        visualEdit(cmd);
    }

    // A text object in visual mode, `count` times: it's what's selected
    // then, or with more than a character selected already, goes on from
    // that (see Txt.textObject). As vim's, ip and ap select lines, and the
    // others characters, but at many cursors, which select only those.
    function selectObject(t, obj, count) {
        const lines = mode === "visualLine", many = cursors.length > 0;
        let next = mode;
        moveSelections((from, p) => {
            const r = textObject(t, p, obj, count, from, lines);
            if (!r || r.end <= r.start && r.to === undefined)
                return null;
            const whole = r.linewise && obj.ch === "p";
            if (whole && !many)
                next = "visualLine";
            else if (obj.ch !== "p" && (lines || !"wW\"'`".includes(obj.ch)))
                next = "visual";
            const a = r.anchor !== undefined ? r.anchor : whole && Txt.lineStart(t, from) === r.start ? from : r.start;
            return { anchor: outOfPrefix(t, a),
                pos: outOfPrefix(t, r.to !== undefined && !(whole && many) ? r.to : Txt.charStart(t, r.end - 1)) };
        });
        if (next !== mode) {
            setMode(next);
            setCursor(cursor);
        }
        wantCol = Txt.column(t, cursor);
    }

    // A visual-mode edit (d, c, y, >, ~, r, J, I, p and the like) on the
    // selection from `anchor` to `cursor`, back in normal mode (or insert
    // mode, to type).
    function visualEdit(cmd) {
        const t = bufferText();
        const count = Math.max(cmd.count, 1);
        const a = cmd.action;
        const lo = Math.min(anchor, cursor), hi = Math.max(anchor, cursor);
        const lineRange = linesRange(t, lo, hi);
        const range = mode === "visualLine" ? lineRange : { start: lo, end: Txt.charEnd(t, hi), linewise: false };
        setMode("normal");
        setCursor(clampNormal(t, lo));
        // d, c and y on what's selected, or on its lines (in capitals).
        const op = visualOperators[a];
        if (op) {
            applyOperator(op.toLowerCase(), op === op.toLowerCase() ? range : lineRange, cmd.reg, lo);
            return;
        }
        switch (a) {
        case ">":
        case "<":
            shiftLines(range, a === ">" ? 1 : -1, count);
            break;
        case "=":
        case "g=":
            reindentLines([range], a === "g=");
            break;
        case "~":
        case "g~":
        case "u":
        case "gu":
        case "U":
        case "gU":
        case "g?":
            changeCase(range, a[a.length - 1]);
            break;
        case "r": {
            if (cmd.ch !== "\n") {
                // Line breaks and prefixes stay as they are.
                let s = "";
                for (let q = range.start; q < range.end; q = Txt.charEnd(t, q))
                    s += t[q] === "\n" || inPrefix(t, q) ? t.slice(q, Txt.charEnd(t, q)) : cmd.ch;
                replaceRange(range.start, range.end, s, carriedHidden(range.start, range.end, s));
            }
            setCursor(clampNormal(bufferText(), range.start));
            break;
        }
        case "J":
        case "gJ":
            joinLines(Txt.spannedLines(rangeText(t, lineRange)), a === "J");
            break;
        case "I":
            startInsert(1, range.start, null);
            insertSession.dot = null;
            break;
        case "A":
            // Before a line break it ends with.
            startInsert(1, range.linewise ? Txt.lineEnd(t, hi) : t[hi] === "\n" ? hi : range.end, null);
            insertSession.dot = null;
            break;
        case "p":
        case "P": {
            const r = registerToPaste(cmd.reg);
            if (!r)
                break;
            let text = r.text, entries = r.hidden;
            if (r.linewise && !range.linewise) {
                text = "\n" + text;
                entries = shifted(entries, 1);
            } else if (!r.linewise && range.linewise) {
                text = text + "\n";
            }
            // The text's last line had no line break to replace.
            if (range.last)
                text = text.slice(0, -1);
            const removed = rangeText(t, range);
            const removedHidden = hiddenIn(hidden, range.start, range.end);
            const end = range.linewise || r.linewise ? range.end : withPrefixes(t, range, true).end;
            if (r.blockwise && !range.linewise) {
                // A block goes on this line and the ones after it.
                replaceRange(range.start, end, "");
                const u = bufferText(), line = Txt.lineOf(u, range.start), col = Txt.column(u, range.start);
                putBlock(r, line, col, 1);
                const nt = bufferText();
                setCursor(clampNormal(nt, range.start));
            } else {
                const x = prefixLines(range.start, end, text, entries);
                replaceRange(range.start, end, x.text, x.entries);
                const nt = bufferText();
                setCursor(clampNormal(nt, r.linewise || range.linewise
                    ? firstNonBlank(nt, range.start + (range.linewise ? 0 : 1))
                    : pastedCursor(nt, range.start, x.text)));
            }
            if (a === "p")
                setRegister(null, removed, range.linewise, false, removedHidden);
            break;
        }
        }
    }

    // ---- Insert and replace mode ------------------------------------------

    // At pos, in a line opened for o or O (`openLine`), or with `indented`,
    // after an indent Koil put in or kept (see Auto-indent).
    function startInsert(count, pos, openLine, indented) {
        if (refusesChange())
            return;
        beginChange();
        setMode("insert");
        setCursor(prefixEmptyLine(pos));
        indentedAt = indented && autoIndents ? cursor : -1;
        insertCount++;
        visualBehind = lastVisual && !tracking() ? bufferText() : null;
        insertSession = { count: count, keys: [], openLine: openLine, dot: replaying ? null : dot, broken: false };
    }

    // In Koil's listing, puts a prefix on p's line if it's empty, to type
    // after (see Prefixes). Returns where p is then.
    function prefixEmptyLine(p) {
        const t = bufferText(), ls = Txt.lineStart(t, p);
        if (!linePrefixes || ls !== Txt.lineEnd(t, ls))
            return p;
        replaceRange(ls, ls, blankPrefix);
        return ls + blankPrefix.length;
    }

    // Keeps the key `tok` typed in the insert `s`, for . and counts to type
    // again. After the cursor moved, what's typed is an insert of its own
    // (i's, or R's), as vim's.
    function keepKey(s, tok) {
        if (s.broken) {
            s.broken = false;
            s.keys = [];
            s.count = 1;
            s.openLine = null;
            if (!replaying)
                s.dot = dot = { cmd: { reg: null, count: 0, action: mode === "replace" ? "R" : "i" }, insertKeys: [] };
        }
        s.keys.push(tok);
    }

    // Moving around in insert mode ends the repeatable part of the insert and
    // starts a new undo step, like in vim.
    function breakInsert() {
        if (blockHome)
            blockHome.moved = true;
        const s = insertSession;
        if (s && !s.broken) {
            if (s.dot)
                s.dot.insertKeys = s.keys.slice();
            s.broken = true;
            s.closers = typedClosers();
        }
        commitChange();
        beginChange();
    }

    // Types what the insert typed again for its count (unless the cursor
    // moved, or `repeat` is false), then goes back to normal mode. A long
    // repeat runs in chunks (see repeatInsert), and leaving insert mode
    // waits for it.
    function leaveInsert(repeat) {
        dropIndents();
        const s = insertSession;
        insertSession = null;
        if (s)
            lastInsert = insertedText(s.keys) + (s.broken ? s.closers : typedClosers());
        if (s && !s.broken) {
            if (s.dot)
                s.dot.insertKeys = s.keys.slice();
            if (repeat !== false) {
                repeatInsert(s, endInsert);
                return;
            }
        }
        endInsert();
    }

    function endInsert() {
        replaceStack = [];
        // I or A on marked lines (see executeMarked) is done with them.
        if (markedInsert) {
            markedInsert = false;
            if (marked.length)
                unmark(marked);
        }
        // Back to one cursor. After a block insert it goes back to where the
        // insert started (unless the cursors moved), otherwise it steps back
        // onto what was typed, as in vim.
        const block = blockHome;
        clearCursors();
        const t = bufferText();
        const p = block && !block.moved ? blockStart(t, block)
            : cursor > Txt.lineStart(t, cursor) ? Txt.charStart(t, cursor - 1) : cursor;
        setMode("normal");
        commitChange();
        setCursor(clampNormal(t, p));
        wantCol = Txt.column(t, cursor);
    }

    // Where the block insert that started at `block` (blockHome) did, or
    // the line's end if Backspace made it shorter than that.
    function blockStart(t, block) {
        const ls = Txt.lineToPos(t, block.line);
        return Math.min(ls + block.offset, Txt.lineEnd(t, ls));
    }

    // Types what the insert `s` typed count - 1 more times (3ix<Esc>), each
    // time on a new line for o and O, then calls done(). Text alone goes in
    // as one edit at each cursor rather than key by key, as each edit has
    // Qt and vim go over all the text (10000osome text<Esc> took about two
    // minutes). Keys that delete, Enter in the listing (which depends on
    // where it's typed, see typedEdit), with auto-indent (as the indent
    // does) or between a pair (`split`), and replace mode go key by key, as
    // a long command (see startTask): 10000ia<BS>b<Esc> took over a minute,
    // which nothing could stop. Each time goes after what closes the pairs
    // the one before left open (see Auto pairs): 3i(x<Esc> types (x)(x)(x).
    function repeatInsert(s, done) {
        const n = s.count - 1;
        const keyByKey = k => k === "<BS>" || k === "<Del>" || k === "<D-BS>"
            || (linePrefixes || autoIndents) && k === "<CR>";
        if (n > 0 && (mode !== "insert" || s.split || s.keys.some(keyByKey))) {
            let i = 0;
            startTask(s.label, n, () => {
                if (pairs.length)
                    setCursor(editAll(closersEnd));
                if (s.openLine) {
                    setCursor(editAll(q => {
                        const t = bufferText(), le = Txt.lineEnd(t, q), text = lineBreak + indentBelow(t, le);
                        replaceRange(le, le, text);
                        return le + text.length;
                    }));
                    indentedAt = autoIndents ? cursor : -1;
                }
                for (const k of s.keys)
                    typeKey(k);
                dropIndents();
                return ++i < n;
            }, done);
            return;
        }
        if (n > 0) {
            const typed = s.keys.map(typedText).join("");
            setCursor(editAll(q => {
                const t = bufferText(), end = closersEnd(q), at = s.openLine ? Txt.lineEnd(t, end) : end;
                // Each line with the indent the first was opened with: what
                // it starts with, but the blanks typed.
                const blanks = s.openLine && autoIndents ? Txt.indentOf(t, Txt.lineStart(t, q), q) : "";
                const indent = blanks.slice(0, Math.max(0, blanks.length - Txt.indentOf(typed, 0, typed.length).length));
                const text = ((s.openLine ? lineBreak + indent : "") + typed + t.slice(q, end)).repeat(n);
                replaceRange(at, at, text);
                return at + text.length;
            }));
        }
        done();
    }

    // The text the keys of an insert typed, with what its Backspaces took
    // back from it (not from the text before the insert) gone.
    function insertedText(keys) {
        let s = "";
        for (const k of keys) {
            if (k === "<BS>")
                s = s.slice(0, s ? Txt.charStart(s, s.length - 1) : 0);
            else if (k === "<D-BS>")
                s = s.slice(0, s.lastIndexOf("\n") + 1);
            else if (k === "<CR>" || k === "<Tab>" || !isSpecial(k))
                s += k === "<CR>" ? "\n" : typedText(k);
        }
        return s;
    }

    // The text an insert-mode key types (one that isn't <BS> or <Del>).
    function typedText(tok) {
        return tok === "<CR>" ? lineBreak : tok === "<Tab>" ? "\t" : tok;
    }

    // Types an insert-mode key at every cursor (for extra cursors, macros,
    // "." and counts; otherwise the editor does it).
    function typeKey(tok) {
        if (mode === "replace") {
            replaceKey(tok);
            return;
        }
        const own = keyEdit(tok), session = insertSession;
        let indented = false;
        editAtCursors((t, p) => {
            const e = own && own(t, p);
            if (e && e.split && session)
                session.split = true;
            if (e && e.indented)
                indented = true;
            return e || typedEdit(t, p, tok);
        });
        indentedAt = indented ? cursor : -1;
    }

    // What the insert-mode key `tok` does for a pair or an indent (see
    // pairedEdit and indentedEdit): a function of the text and the position
    // of a cursor that gives an edit as typedEdit's, or null where it does
    // what it does without them. Null if that's everywhere.
    function keyEdit(tok) {
        const paired = pairedEdit(tok), fresh = indentedAt >= 0 && indentedAt === cursor;
        if (!autoIndents || mode !== "insert"
                || !(tok === "<CR>" || fresh && (tok === "<BS>" || ")]}{".includes(tok))))
            return paired;
        // The closing brackets Koil put in, which the cursor is still before.
        const own = {};
        for (const r of pairs)
            own[r.close] = true;
        return (t, p) => indentedEdit(t, p, tok, fresh, own, paired && paired(t, p));
    }

    // Makes the edit `edit(text, pos)` gives (see typedEdit) at every
    // cursor, and puts it where that says.
    function editAtCursors(edit) {
        if (cursors.length && editAtOnce(edit))
            return;
        setCursor(editAll(p => {
            const e = edit(bufferText(), p);
            if (!e)
                return p;
            replaceRange(e.start, e.end, e.text);
            if (e.opens)
                addPairs([e.start + editCursor(e) - 1]);
            return e.start + editCursor(e);
        }));
    }

    // What the insert-mode key `tok` does at p in t: replaces [start, end)
    // with text, and puts the cursor `cursor` characters after start (after
    // the text, if not given). Null if nothing. Cmd+Backspace deletes back
    // to the line's start, and there is Backspace. In Koil's listing (see
    // Prefixes), a line starts after its prefix; Backspace at a name's
    // start clears its line's icon, and on a line without one, joins it to
    // the line above; Delete at a line's end joins the next line without
    // its prefix; and Enter at a name's start puts the new line above, so
    // the name keeps its icon.
    function typedEdit(t, p, tok) {
        const ls = Txt.lineStart(t, p), pe = prefixEnd(t, ls);
        if (tok === "<D-BS>")
            return p > pe ? { start: pe, end: p, text: "" } : typedEdit(t, p, "<BS>");
        if (tok === "<BS>") {
            if (pe > ls && p === pe)
                return t.slice(ls, pe) !== blankPrefix ? { start: ls, end: pe, text: blankPrefix }
                    : ls > 0 ? { start: ls - 1, end: pe, text: "" } : null;
            return p > 0 ? { start: Txt.charStart(t, p - 1), end: p, text: "" } : null;
        }
        if (tok === "<Del>") {
            if (p < t.length && t[p] === "\n")
                return { start: p, end: prefixEnd(t, p + 1), text: "" };
            return p < t.length ? { start: p, end: Txt.charEnd(t, p), text: "" } : null;
        }
        if (tok === "<CR>" && pe > ls && p === pe && p < Txt.lineEnd(t, p))
            return { start: ls, end: ls, text: blankPrefix + "\n", cursor: blankPrefix.length + 1 + pe - ls };
        return { start: p, end: p, text: typedText(tok) };
    }

    // Where an edit (see typedEdit) puts the cursor, from its start.
    function editCursor(e) {
        return e.cursor === undefined ? e.text.length : e.cursor;
    }

    // Makes the edit `edit(text, pos)` gives (see typedEdit) at every
    // cursor, as one edit from the first to the last, and puts each cursor
    // where its edit says. One edit per cursor (editAll) has Qt and vim go
    // over all the text and hidden text each time, so with thousands of
    // cursors (a block insert in a long listing) typing a key took seconds.
    // Not for edits that overlap, or cursors over 1000 characters apart on
    // average, where the one edit would be long: returns whether it made it.
    function editAtOnce(edit) {
        const t = bufferText();
        const all = sortedBy([{ pos: cursor, main: true }].concat(cursors.filter(c => c.pos !== cursor))
            .map(c => ({ c: c, e: edit(t, c.pos) || { start: c.pos, end: c.pos, text: "" } })), x => x.e.start);
        for (let i = 1; i < all.length; i++) {
            if (all[i].e.start < all[i - 1].e.end)
                return false;
        }
        if (all[all.length - 1].e.end - all[0].e.start > 1000 * all.length)
            return false;
        // The cursors are placed below, so the edit needn't move them.
        shifting = [];
        const ends = replaceRanges(all.map(x => x.e));
        shifting = null;
        const placed = all.map((x, i) => Object.assign({}, x.c, { pos: ends[i] - x.e.text.length + editCursor(x.e) }));
        addPairs(all.map((x, i) => x.e.opens ? ends[i] - x.e.text.length + editCursor(x.e) - 1 : -1).filter(p => p >= 0));
        const main = placed.find(c => c.main);
        setCursors(placed.filter(c => c !== main), main.pos);
        setCursor(main.pos);
        showCursor();
        return true;
    }

    // Makes `edits` ({ start, end, text, entries }, in order and not
    // overlapping; `entries` are its text's, if any) as one replaceRange,
    // keeping the hidden text between them, and returns where each one's
    // text ends.
    function replaceRanges(edits) {
        const t = bufferText(), list = hidden, first = edits[0].start, last = edits[edits.length - 1].end;
        // The new text, with the entries of the icons it keeps (hidden is
        // sorted, so one pass finds them).
        const parts = [], entries = [], ends = [];
        let at = first, length = 0, k = firstAt(list, first);
        for (const e of edits) {
            for (let ha; k < list.length && (ha = entryAt(list, k)) < e.start; k++) {
                const h = list[k];
                if (ha >= at && ha + h.icon.length <= e.start)
                    entries.push({ at: ha - at + length, icon: h.icon, text: h.text });
            }
            parts.push(t.slice(at, e.start), e.text);
            length += e.start - at;
            for (const h of e.entries || [])
                entries.push({ at: h.at + length, icon: h.icon, text: h.text });
            length += e.text.length;
            ends.push(first + length);
            at = e.end;
        }
        // The marked lines move as they would edit by edit (from the last,
        // so each goes by the text as it was before it), not as for one
        // edit from the first to the last (see movedMarks).
        const moved = list => {
            for (let i = edits.length - 1; i >= 0 && list.length; i--)
                list = movedMarks(list, t, edits[i].start, edits[i].end, edits[i].text);
            return list;
        };
        const marks = moved(marked), closing = pairs.length ? movedPairs(edits) : pairs;
        moveLineRuns(moved, last, length - (last - first));
        // The editor's cursor moves to the end of the new text, and the view
        // follows it: keep the view where it was.
        const view = flickable && { x: flickable.contentX, y: flickable.contentY };
        placingMarks = true;
        replaceRange(first, last, parts.join(""), entries);
        placingMarks = false;
        pairs = closing;
        if (marks !== marked)
            marked = marks;
        if (view) {
            flickable.contentX = view.x;
            flickable.contentY = view.y;
        }
        return ends;
    }

    // Types a replace-mode key at every cursor. Each cursor keeps what it
    // replaced (the main one in replaceStack), for Backspace to put back.
    function replaceKey(tok) {
        setCursor(editAll((p, c) => {
            if (!c.main && !c.replaceStack)
                c.replaceStack = [];
            return replaceAt(p, c.main ? replaceStack : c.replaceStack, tok);
        }));
    }

    // Each entry of `stack` is what a typed character replaced ({ text,
    // hidden }), null if it replaced nothing, or for a line break, { text:
    // "", hidden: [], typed }, with the length of what it typed.
    function replaceAt(p, stack, tok) {
        const t = bufferText();
        if (tok === "<BS>") {
            const q = Txt.charStart(t, p - 1);
            if (stack.length) {
                const orig = stack.pop();
                const from = orig && orig.typed ? p - orig.typed : q;
                replaceRange(from, p, orig ? orig.text : "", orig ? orig.hidden : []);
                return from;
            }
            return p > prefixEnd(t, Txt.lineStart(t, p)) ? q : p;
        }
        // Delete replaces nothing, as in insert mode.
        if (tok === "<Del>") {
            const e = typedEdit(t, p, tok);
            if (e)
                replaceRange(e.start, e.end, e.text);
            return p;
        }
        // A line break is inserted without replacing anything, with the new
        // line's prefix.
        if (tok === "<CR>") {
            stack.push({ text: "", hidden: [], typed: lineBreak.length });
            replaceRange(p, p, lineBreak);
            return p + lineBreak.length;
        }
        for (const ch of tok === "<Tab>" ? "\t" : tok) {
            const t = bufferText();
            if (ch !== "\n" && p < t.length && t[p] !== "\n") {
                const e = Txt.charEnd(t, p);
                stack.push({ text: t.slice(p, e), hidden: hiddenIn(hidden, p, e) });
                replaceRange(p, e, ch);
            } else {
                stack.push(null);
                replaceRange(p, p, ch);
            }
            p += ch.length;
        }
        return p;
    }

    function repeatDot(count) {
        if (!dot)
            return;
        // From "1 to "8, the next one each time, as in vim: "1p.. puts the
        // last three deletes.
        if (/^[1-8]$/.test(dot.cmd.reg || ""))
            dot = Object.assign({}, dot, { cmd: Object.assign({}, dot.cmd, { reg: String(Number(dot.cmd.reg) + 1) }) });
        // A count is the one from then on.
        if (count)
            dot = Object.assign({}, dot, { cmd: Object.assign({}, dot.cmd, { count: count }) });
        const cmd = Object.assign({}, dot.cmd);
        replaying = true;
        execute(cmd);
        if (inserting && insertSession) {
            for (const k of dot.insertKeys) {
                insertSession.keys.push(k);
                typeKey(k);
            }
            leaveInsert();
        }
        replaying = false;
    }

    // ---- Auto pairs --------------------------------------------------------
    // With `autoPairs`, typing a bracket or quote puts what closes it after
    // the cursor, where it isn't likely to be in the way (Txt.closerOf).
    // Koil keeps where (`pairs`), and typing that then steps over it,
    // Backspace between the two deletes both, and Enter between brackets
    // puts the closing one on a line of its own, the cursor on one between,
    // a level deeper. Only for those Koil put in: a bracket that was there
    // is never taken for the one typed. See Auto pairs in docs/vim.md.

    // What the insert-mode key `tok` does for the pairs: a function of the
    // text and the position of a cursor that gives an edit as typedEdit's,
    // with `opens` if it puts in a pair, around the cursor, and `split` if
    // it puts one on lines of its own, or null where the key does what it
    // does without pairs. Null if that's everywhere. Not in the path field, whose Tab would
    // complete a path before a bracket left after it, nor in the
    // command-line window, whose commands take brackets that aren't paired
    // (as the command line doesn't), nor for :normal!'s keys, which do
    // vim's own.
    function pairedEdit(tok) {
        livePairs();
        if (!autoPairs || singleLine || commandWindow !== "" || plainKey || mode !== "insert"
                || (tok === "<BS>" || tok === "<CR>" ? !pairs.length : !"()[]{}\"'`".includes(tok)))
            return null;
        const byClose = {};
        for (const r of pairs)
            byClose[r.close] = r;
        // A quote in a file's name is more often alone (an apostrophe, 7").
        const name = linePrefixes ? null : fileName;
        const opensAbove = (i, ls) => byClose[i] !== undefined && byClose[i].open < ls;
        return (t, p) => {
            const own = byClose[p], between = own !== undefined && own.open === p - 1;
            if (tok === "<BS>")
                return between ? { start: p - 1, end: p + 1, text: "" } : null;
            if (tok === "<CR>") {
                if (!between || linePrefixes || !")]}".includes(t[p]))
                    return null;
                const indent = Txt.indentOf(t, Txt.lineStart(t, p), p), inside = lineBreak + indent + indentLevel();
                return { start: p, end: p, text: inside + lineBreak + indent, cursor: inside.length, split: true };
            }
            // Over it: typed in its place, so it's the user's from now on.
            if (own !== undefined && t[p] === tok && !Txt.closingEscaped(t, p, tok))
                return { start: p, end: p + 1, text: tok };
            const later = linePrefixes ? null : closedLater(t, p, tok, byClose);
            if (later)
                return later;
            const close = Txt.closerOf(t, p, tok, name, opensAbove);
            // With pairs to keep, vim types it anyway: the editor's edit is
            // found by comparing the texts (see trackEdit), which can't tell
            // a quote typed before the closing one from one after it.
            return close ? { start: p, end: p, text: tok + close, cursor: 1, opens: true }
                : pairs.length ? { start: p, end: p, text: tok } : null;
        };
    }

    // What typing `tok` at p in t does when the one Koil put in (`byClose`,
    // the pairs by where those are) is further on, as an edit (see
    // pairedEdit), so what's typed whole is what it would be without pairs.
    // A bracket takes the place of one past only blanks and line breaks,
    // on a line below since Enter: `f(` Enter `a)` has its ) after a, and on
    // a blank line it's on that line, indented as Koil's was ({ Enter a;
    // Enter }). A quote ends its string before the brackets open in it are
    // closed, so what would have closed them goes ("*+?{"). Null if there's
    // none, or tok closes a bracket opened since.
    function closedLater(t, p, tok, byClose) {
        if (!pairs.length)
            return null;
        if (!")]}".includes(tok)) {
            let q = p;
            while (byClose[q] !== undefined && ")]}".includes(t[q]))
                q++;
            const string = byClose[q];
            return q > p && string !== undefined && string.open < p && t[q] === tok && !Txt.closingEscaped(t, p, tok)
                ? { start: p, end: q + 1, text: tok } : null;
        }
        let q = p;
        while (q < t.length && Txt.charClass(t[q], false) === 0)
            q++;
        const own = byClose[q];
        if (own === undefined || q === p || t[q] !== tok || own.open >= p)
            return null;
        let open = 0;
        for (let i = own.open + 1; i < p; i++) {
            if (t[i] === t[own.open])
                open++;
            else if (t[i] === tok && open > 0)
                open--;
        }
        if (open > 0)
            return null;
        const ls = Txt.lineStart(t, p), below = Txt.lineStart(t, q);
        return below > p && /^[ \t]*$/.test(t.slice(ls, p)) ? { start: ls, end: q + 1, text: t.slice(below, q + 1) }
            : { start: p, end: q + 1, text: tok };
    }

    // Keeps the pairs typed at `starts` (see pairedEdit), in the text with
    // them.
    function addPairs(starts) {
        if (!starts.length)
            return;
        pairs = pairs.concat(starts.map(p => ({ open: p, close: p + 1, insert: insertCount })));
        trackedText = bufferText();
    }

    // Drops the pairs no cursor is in: what closes them is text like any
    // other once something is typed elsewhere.
    function livePairs() {
        if (!pairs.length)
            return;
        const all = cursors;
        pairs = pairs.filter(r => {
            if (cursor > r.open && cursor <= r.close)
                return true;
            const i = Txt.partition(0, all.length, k => all[k].pos <= r.open);
            return i < all.length && all[i].pos <= r.close;
        });
    }

    // `pairs` after `edits` ({ start, end, text }, in order and apart),
    // without those whose bracket or quote one replaces.
    function movedPairs(edits) {
        // The edits that end at q or before it, and by how much they move
        // it, from the ones found last: one pass for pairs side by side.
        let k = 0, by = 0;
        const moved = q => {
            for (; k < edits.length && edits[k].end <= q; k++)
                by += edits[k].text.length - (edits[k].end - edits[k].start);
            for (; k > 0 && edits[k - 1].end > q; k--)
                by -= edits[k - 1].text.length - (edits[k - 1].end - edits[k - 1].start);
            return k < edits.length && edits[k].start <= q ? -1 : q + by;
        };
        return pairs.map(r => ({ open: moved(r.open), close: moved(r.close), insert: r.insert }))
            .filter(r => r.open >= 0 && r.close >= 0);
    }

    // Where what closes the pairs this insert left open around p ends (p,
    // if there are none).
    function closersEnd(p) {
        return pairs.reduce((end, r) => r.insert === insertCount && r.open < p && r.close >= end ? r.close + 1 : end, p);
    }

    // What closes the pairs the insert left open: text it put in too, for
    // the ". register.
    function typedClosers() {
        return bufferText().slice(cursor, closersEnd(cursor));
    }

    // ---- Auto-indent -------------------------------------------------------
    // With `autoIndents`, a line Enter, o or O starts has the indent of the
    // one above it, or a level more or less as brackets open and close
    // (Txt.indentAfter), and cc keeps its line's. While nothing is typed
    // after such an indent (`indentedAt`), Backspace takes a level of it, a
    // closing bracket goes as deep as the line its opening one is on, and
    // it goes with Enter, Esc or the cursor leaving the line, so no line is
    // left with only blanks. See Auto-indent in docs/vim.md.

    // How many lines up to the cursor's are read for their brackets at
    // first (see Txt.indentAfter): only its own at many cursors, as it's done
    // at each.
    function indentLines() {
        return cursors.length > 100 ? 1 : 30;
    }

    // A level of indent in the text, found once for a key or a chunk of a
    // run (see newBatch): it goes over many lines, and :%norm o asks for it
    // at each line.
    function indentLevel() {
        if (level === "" || !batch)
            level = Txt.indentUnit(bufferText(), fileName);
        return level;
    }

    // The indent of a line started at p in t (see Txt.indentAfter); ""
    // without auto-indent.
    function indentBelow(t, p, closing) {
        return autoIndents ? Txt.indentAfter(t, p, fileName, indentLines(), indentLevel, closing) : "";
    }

    // The indent of a line O opens above the one that starts at ls in t:
    // that one's, or a level deeper if it closes the brackets the new one is
    // in.
    function indentAbove(t, ls) {
        if (!autoIndents)
            return "";
        const indent = Txt.indentOf(t, ls, t.length), closes = ")]}".includes(t[ls + indent.length] || " ");
        return closes && !Txt.isProse(fileName) ? indent + indentLevel() : indent;
    }

    // What the key `tok` (Enter, or after an indent Koil put in, which
    // `fresh` says it is, Backspace, a closing bracket or {) does at p in
    // t, as an edit (see keyEdit), where `e` is what it does for a pair, or
    // null, and `own` has where the closing brackets Koil put in are.
    // `indented` in the edit is whether the cursor is then after an indent
    // Koil put in.
    function indentedEdit(t, p, tok, fresh, own, e) {
        const ls = Txt.lineStart(t, p), blanks = Txt.indentOf(t, ls, p), blank = blanks.length === p - ls;
        if (tok === "<CR>") {
            if (e) {
                e.indented = true;
                return e;
            }
            let next = p;
            while (next < t.length && Txt.isBlank(t[next]))
                next++;
            const ends = next === t.length || t[next] === "\n";
            // In the line's indent: a blank line above it, which keeps it.
            if (blank && !ends)
                return { start: ls, end: ls, text: "\n", cursor: 1 + p - ls, indented: fresh };
            // The blanks after the cursor go, as vim's, as they'd add to the
            // indent.
            if (blank)
                return { start: fresh ? ls : p, end: next, text: "\n" + blanks, indented: true };
            const closing = !ends && ")]}".includes(t[next]) && !own[next] ? t[next] : "";
            return { start: p, end: next, text: "\n" + indentBelow(t, p, closing), indented: true };
        }
        if (!blank || !blanks || e && e.start < p)
            return e;
        if (tok === "<BS>") {
            const unit = indentLevel(), one = unit === "\t" || blanks.endsWith("\t");
            return { start: p - (one ? 1 : blanks.length % unit.length || unit.length), end: p, text: "", indented: true };
        }
        if (Txt.isProse(fileName))
            return e;
        // Under an `if (…)`, which is a level less deep than the one line
        // that can be under it.
        if (tok === "{") {
            const head = Txt.readIndents(t, Math.max(0, ls - 1), fileName, indentLines(), indentLevel).head;
            return head === null ? e : { start: ls, end: p, text: head + (e ? e.text : tok),
                cursor: head.length + 1, opens: !!e && e.opens };
        }
        // As deep as the line it's opened on, or if that's too far up to
        // have been read, a level less.
        const indent = Txt.closingIndent(t, p, fileName, indentLines(), indentLevel, tok)
            ?? blanks.slice(0, Math.max(0, blanks.length - indentLevel().length));
        return { start: ls, end: e ? e.end : p, text: indent + tok };
    }

    // Takes away the indents Koil put in where nothing was typed after
    // them, at every cursor.
    function dropIndents() {
        const fresh = indentedAt >= 0 && indentedAt === cursor;
        indentedAt = -1;
        if (fresh && mode === "insert")
            editAtCursors((t, p) => freshIndent(t, p) || { start: p, end: p, text: "" });
    }

    // The edit that takes away the blanks p's line has alone, before p, or
    // null if it has none, or more than them.
    function freshIndent(t, p) {
        const ls = Txt.lineStart(t, p);
        return p > ls && p === Txt.lineEnd(t, p) && Txt.indentOf(t, ls, p).length === p - ls
            ? { start: ls, end: p, text: "" } : null;
    }

    // Moves the cursor for the key `tok` (an arrow, say) off a line that has
    // only an indent Koil put in, which goes. Returns whether it did: not
    // with more cursors, nor if the key stays on the line, which the editor
    // does then.
    function leavesIndent(tok) {
        if (indentedAt < 0 || indentedAt !== cursor || cursors.length
                || !["<Left>", "<Right>", "<Up>", "<Down>", "<PageUp>", "<PageDown>"].includes(tok))
            return false;
        const t = bufferText(), e = freshIndent(t, cursor), q = insertMoved(t, cursor, tok);
        if (!e || q >= e.start && q <= e.end)
            return false;
        dropIndents();
        breakInsert();
        setCursor(q > e.end ? q - (e.end - e.start) : q);
        return true;
    }

    // ---- Completion --------------------------------------------------------
    // Where `completer` is set (Koil's path field), Tab while typing
    // completes what's before the cursor, like a shell: to the only option,
    // or else as far as all of them go alike. Once that adds nothing, it
    // shows them (`completion`, which Editor's CompletionList draws, like VS
    // Code's suggestions): Tab and Shift+Tab (Down and Up, Ctrl-N and
    // Ctrl-P) pick the next or previous one, Enter takes it, and Esc closes
    // them. Typing (and Backspace) narrows them, so a `/` shows that dir's.
    // Any other key closes them, then does what it does. A completion is
    // typed into the insert as Backspaces and its text, which "." and
    // counts repeat.

    // A key while typing, where Tab completes: Tab, or any key while the
    // options show. Returns whether it took the key.
    function completionKey(tok) {
        const c = completion;
        if (!c) {
            complete();
            return true;
        }
        const step = { "<Tab>": 1, "<Down>": 1, "<C-n>": 1, "<S-Tab>": -1, "<Up>": -1, "<C-p>": -1 }[tok];
        if (step) {
            const n = c.options.length;
            completion = Object.assign({}, c, { index: (c.index + step + n) % n });
            return true;
        }
        if (tok === "<CR>") {
            completeWith(c.start, c.options[c.index].name);
            return true;
        }
        // Like a lone modifier, which may start Ctrl-N.
        if (tok === null)
            return false;
        completion = null;
        if (tok === "<Esc>")
            return true;
        if (!isSpecial(tok) || tok === "<BS>") {
            insertKey(tok, null); // vim types it, so the options follow at once
            showCompletions(c.options[c.index].name);
            return true;
        }
        return false;
    }

    // Tab: fills in what it can, or else shows the options.
    function complete() {
        const r = completer(bufferText(), cursor);
        if (r.fill)
            completeWith(r.start, r.fill);
        else if (r.options.length)
            completion = { start: r.start, options: r.options, index: 0 };
    }

    // Shows the options for what's before the cursor (none if there are
    // none), with `picked` picked if it's one of them.
    function showCompletions(picked) {
        const r = completer(bufferText(), cursor);
        if (r.options.length)
            completion = { start: r.start, options: r.options, index: Math.max(0, r.options.findIndex(o => o.name === picked)) };
    }

    // Takes option i of the ones shown (a click).
    function takeCompletion(i) {
        interrupt();
        if (completion)
            batched(() => completeWith(completion.start, completion.options[i].name));
    }

    // Writes `text` in place of what's from `start` to the cursor, as if
    // typed: at every cursor, as those keys. A dir's `/` steps over one
    // right after the cursor, rather than doubling it.
    function completeWith(start, text) {
        const t = bufferText(), s = insertSession, over = text.endsWith("/") && t[cursor] === "/";
        if (over)
            text = text.slice(0, -1);
        const typed = [];
        for (let p = cursor; p > start; p = Txt.charStart(t, p - 1))
            typed.push("<BS>");
        for (const ch of text)
            typed.push(ch);
        if (s)
            typed.forEach(k => keepKey(s, k));
        if (cursors.length) {
            for (const k of typed)
                typeKey(k);
        } else {
            replaceRange(start, cursor, text);
            setCursor(start + text.length);
        }
        if (over)
            setCursor(cursor + 1);
    }

    // ---- Word completion ---------------------------------------------------
    // Ctrl-N and Ctrl-P while typing complete the word before the cursor
    // from the words in the text, as vim's keyword completion does: they
    // put in the next or previous word found that starts with it (past
    // either end, what was written), and show them all (`completion` with
    // `words`, in the CompletionList) as vim's menu does: in the order
    // found, the one put in at the top, but after Ctrl-P the other way, the
    // one put in at the bottom. Ctrl-N goes down the list and Ctrl-P up,
    // whichever started it. Tab and Shift+Tab (while they show,
    // as in the path field's), Up and Down only pick one, which Enter then
    // puts in, and so does typing or Backspace, which find the words again
    // for what's written then. Ctrl-Y keeps what's in (or the one picked),
    // Ctrl-E puts back what was written, and any other key ends it, then
    // does what it does. See Word completion for the rest.

    // A key while typing, for completing words: Ctrl-N or Ctrl-P, or any
    // key while it goes on. Returns whether it took the key.
    function wordKey(tok) {
        const c = completion;
        if (!c || c.failed && (tok === "<C-n>" || tok === "<C-p>")) {
            completeWords(tok === "<C-p>");
            return true;
        }
        // Like a lone modifier, which may start Ctrl-N.
        if (tok === null)
            return false;
        // Tab and Shift+Tab as in the path field's, while the words show:
        // otherwise Tab types itself, as vim's. Down the list or up it,
        // whichever key started it: after Ctrl-P, which lists the nearest
        // last, Ctrl-P goes on up to the next one found.
        const step = { "<C-n>": 1, "<Down>": 1, "<Tab>": 1, "<C-p>": -1, "<Up>": -1, "<S-Tab>": -1 }[tok];
        if (step && !c.failed && (completionListed || tok !== "<Tab>" && tok !== "<S-Tab>")) {
            // Round through what was written (-1), between the last and
            // the first.
            const n = c.options.length, index = (c.index + 1 + step + n + 1) % (n + 1) - 1;
            const putIn = tok === "<C-n>" || tok === "<C-p>";
            if (putIn)
                completeWith(c.start, index < 0 ? c.leader : c.options[index].name);
            completion = Object.assign({}, c, { index: index, selects: !putIn });
            return true;
        }
        completion = null;
        if (c.failed)
            return false;
        // Enter puts in the one picked, but with none picked (back at what
        // was written) makes a new line, as vim's.
        const picked = c.index >= 0 ? c.options[c.index].name : null;
        if (tok === "<C-y>" || tok === "<CR>" && c.selects && picked !== null) {
            if (c.selects && picked !== null)
                completeWith(c.start, picked);
            return true;
        }
        if (tok === "<C-e>") {
            completeWith(c.start, c.leader);
            return true;
        }
        // Backspace that leaves some of the word, or a character typed
        // once one is picked and not in (but a space): vim types it, and
        // finds the words for what's written then.
        const t = bufferText();
        if (tok === "<BS>" ? cursor > c.start && Txt.charStart(t, cursor - 1) > c.start
                : c.selects && !isSpecial(tok) && tok !== " ") {
            insertKey(tok, null);
            narrowWords(c);
            return true;
        }
        return false;
    }

    // Ctrl-N (Ctrl-P with `backward`): puts in the first word found that
    // starts with the one before the cursor (see wordsFor: the list's
    // first, or its last after Ctrl-P), and shows them all, or says
    // there's none.
    function completeWords(backward) {
        const t = bufferText();
        let start = cursor;
        while (start > 0 && Txt.isWordAt(t, start - 1))
            start--;
        const leader = t.slice(start, cursor), options = wordsFor(t, start, leader, backward);
        const index = backward ? options.length - 1 : 0;
        message = ""; // for the status line's wordsLabel
        if (options.length)
            completeWith(start, options[index].name);
        completion = { words: true, start: start, leader: leader, options: options, index: options.length ? index : -1,
            backward: backward, selects: false, failed: !options.length };
    }

    // After a key that narrows them (see wordKey): the words for what's
    // written from c.start now, none of them put in. The one picked before
    // stays picked if it's one of them, or else the nearest above it in
    // the list that is, or else below it, as vim's; none picked stays so.
    // None ends it.
    function narrowWords(c) {
        const t = bufferText(), leader = t.slice(c.start, cursor), options = wordsFor(t, c.start, leader, c.backward);
        if (!options.length)
            return;
        // Each one's place in the new list (an object of keys, see wordsFor).
        const at = Object.create(null);
        options.forEach((o, i) => at[o.name] = i);
        const order = c.index < 0 ? [] : c.options.slice(0, c.index + 1).reverse().concat(c.options.slice(c.index + 1));
        const kept = order.find(o => o.name in at);
        completion = Object.assign({}, c, { leader: leader, options: options, selects: true,
            index: kept ? at[kept.name] : -1 });
    }

    // The words that start with `leader` (but `leader` itself), each once,
    // as options ({ name }) top to bottom as vim's menu lists them: in the
    // order Ctrl-N finds them, t's from `start` on and round to it, but
    // the one at `start`, being written, then the other buffers' (see
    // wordSources); with `backward`, as Ctrl-P finds them (back from
    // `start` and round, then the other buffers' from their ends), but
    // listed the other way, the nearest last. Case counts only if `leader`
    // has an uppercase letter, as in a search. Without a leader, the words
    // of two characters or more, as vim's, which leaves out an icon alone.
    function wordsFor(t, start, leader, backward) {
        const ignoreCase = Txt.ignoresCase(leader, false), before = [], after = [];
        for (const w of Txt.wordsStarting(t, leader, ignoreCase)) {
            if (w.at !== start)
                (w.at < start ? before : after).push(w.word);
        }
        let words = backward ? before.reverse().concat(after.reverse()) : after.concat(before);
        for (const other of wordSources ? wordSources() : []) {
            const found = Txt.wordsStarting(other, leader, ignoreCase).map(w => w.word);
            words = words.concat(backward ? found.reverse() : found);
        }
        // An object of keys, as a Set takes time in proportion to its size.
        const seen = Object.create(null), options = [];
        for (const w of words) {
            if (w !== leader && !seen[w] && (leader || Txt.charEnd(w, 0) < w.length)) {
                seen[w] = true;
                options.push({ name: w });
            }
        }
        return backward ? options.reverse() : options;
    }

    // ---- Visual block ------------------------------------------------------
    // Columns count characters, as elsewhere. After "$" the block reaches the
    // end of every line.

    // The block's columns (right is Infinity after "$") and one entry per
    // line, top to bottom: { line, ls, le, start, end, cols }, where
    // [start, end) is the part in the block (empty if the line is too short)
    // and cols the line's length. Only the lines in [from, to], if given.
    // The block's corners are vim's, or `corners`' (lastVisual's).
    function blockShape(t, from, to, corners) {
        const v = corners || { anchor: anchor, cursor: cursor, wantCol: wantCol };
        const a = Math.min(v.anchor, t.length), c = Math.min(v.cursor, t.length);
        const ca = Txt.column(t, a), cc = Txt.column(t, c);
        const left = Math.min(ca, cc), right = v.wantCol === Infinity ? Infinity : Math.max(ca, cc);
        let ls = Txt.lineStart(t, Math.min(a, c));
        let last = Txt.lineStart(t, Math.max(a, c));
        if (from !== undefined) {
            ls = Math.max(ls, Txt.lineStart(t, from));
            last = Math.min(last, Txt.lineStart(t, to));
        }
        const lines = [];
        for (let line = Txt.lineOf(t, ls); ls <= last; line++) {
            const le = Txt.lineEnd(t, ls);
            const start = Txt.advance(t, ls, left, le);
            lines.push({ line: line, ls: ls, le: le, start: start,
                end: right === Infinity ? le : Txt.advance(t, start, right - left + 1, le), cols: Txt.column(t, le) });
            ls = le + 1;
        }
        return { left: left, right: right, lines: lines };
    }

    // The block as { start, end } spans, for drawing it: only its lines in
    // [from, to], as all of a 100,000-line block took a second a key. Vim's,
    // or the one with `corners` (see blockShape).
    function blockSpans(from, to, corners) {
        return blockShape(bufferText(), from, to, corners).lines.filter(l => l.end > l.start)
            .map(l => ({ start: l.start, end: l.end }));
    }

    // Runs a visual block command. Returns false for the ones that work on
    // whole lines, as in the other visual modes.
    function executeBlock(cmd) {
        const t = bufferText();
        const a = cmd.action;
        const b = blockShape(t);
        const lines = b.lines;
        // Nothing on one line leaves the registers as they are.
        const held = lines.length > 1 || lines[0].end > lines[0].start;
        if (["D", "C"].includes(a))
            for (const l of lines)
                l.end = l.le;
        // Lines that reach the block, or end where it starts (an empty one
        // too, at its first column); the others are left alone.
        const reached = lines.filter(l => l.cols >= b.left || b.left <= Txt.column(t, prefixEnd(t, l.ls)));
        const points = (reached.length ? reached : lines.slice(0, 1))
            .map(l => ({ line: l.line, offset: l.start - l.ls, pad: "" }));
        const home = () => {
            const nt = bufferText();
            const ls = Txt.lineToPos(nt, lines[0].line);
            setCursor(clampNormal(nt, Txt.advance(nt, ls, b.left, Txt.lineEnd(nt, ls))));
            wantCol = Txt.column(nt, cursor);
        };
        switch (a) {
        case "y":
        case "Y":
        case "d":
        case "x":
        case "X":
        case "<Del>":
        case "D":
        case "c":
        case "s":
        case "C": {
            const r = blockText(t, lines), yanking = a === "y" || a === "Y";
            if (yanking || held)
                setRegister(cmd.reg, r.text, false, yanking, r.entries, true);
            if (yanking)
                flashYank(cmd.reg, lines.filter(l => l.end > l.start).map(l => ({ start: l.start, end: l.end })));
            setMode("normal");
            if (!yanking)
                deleteBlock(lines);
            if (["c", "s", "C"].includes(a))
                startBlockInsert(points, null);
            else
                home();
            return true;
        }
        case ">":
        case "<": {
            // As vim's, from the block's left on: blanks put in there, or
            // taken away.
            const width = 4 * Math.max(cmd.count, 1);
            setMode("normal");
            const edits = lines.filter(l => l.cols > b.left).map(l => {
                if (a === ">")
                    return { start: l.start, end: l.start, text: t[l.start] === "\t" ? "\t".repeat(width / 4) : " ".repeat(width) };
                let e = l.start;
                for (let cols = 0; cols < width && Txt.isBlank(t[e]); e++)
                    cols += t[e] === "\t" ? 4 : 1;
                return { start: l.start, end: e, text: "" };
            });
            if (edits.length)
                replaceRanges(edits);
            home();
            return true;
        }
        case "I":
        case "A": {
            setMode("normal");
            if (a === "A") {
                const col = b.right + 1;
                points.length = 0;
                for (const l of lines) {
                    if (b.right === Infinity || l.cols < col)
                        points.push({ line: l.line, offset: l.le - l.ls,
                            pad: b.right === Infinity ? "" : " ".repeat(col - l.cols) });
                    else
                        points.push({ line: l.line, offset: Txt.advance(t, l.ls, col, l.le) - l.ls, pad: "" });
                }
            }
            startBlockInsert(points, a === "I" ? points[0] : { line: lines[0].line, offset: lines[0].start - lines[0].ls });
            return true;
        }
        case "~":
        case "u":
        case "U":
        case "g~":
        case "gu":
        case "gU":
        case "g?":
            setMode("normal");
            editBlock(lines, l => {
                const text = caseChanged(t.slice(l.start, l.end), a[a.length - 1]);
                return { start: l.start, end: l.end, text: text, entries: carriedHidden(l.start, l.end, text) };
            });
            home();
            return true;
        case "r":
            setMode("normal");
            if (cmd.ch !== "\n") {
                editBlock(lines, l => {
                    let s = "";
                    for (let q = l.start; q < l.end; q = Txt.charEnd(t, q))
                        s += cmd.ch;
                    return { start: l.start, end: l.end, text: s };
                });
            }
            home();
            return true;
        case "p":
        case "P": {
            const r = registerToPaste(cmd.reg);
            if (!r) {
                leaveVisual();
                return true;
            }
            const removed = blockText(t, lines);
            let end = -1; // where the text put on its first line ends
            setMode("normal");
            deleteBlock(lines);
            if (r.blockwise) {
                putBlock(r, lines[0].line, b.left, 1);
            } else if (!r.linewise && !r.text.includes("\n")) {
                // One line of text goes on every line of the block.
                const nt = bufferText();
                end = replaceRanges(points.map(q => {
                    const p = Txt.lineToPos(nt, q.line) + q.offset;
                    return { start: p, end: p, text: r.text, entries: r.hidden };
                }))[0];
            } else {
                // Lines go under the block, or above it for P.
                const nt = bufferText();
                setCursor(r.linewise ? Txt.lineToPos(nt, lines[a === "p" ? lines.length - 1 : 0].line)
                    : Txt.lineToPos(nt, points[0].line) + points[0].offset);
                paste(cmd.reg, r.linewise && a === "p", 1);
            }
            if (a === "p" && held)
                setRegister(null, removed.text, false, false, removed.entries, true);
            if (end > 0) {
                const nt = bufferText();
                setCursor(clampNormal(nt, Txt.charStart(nt, end - 1)));
                wantCol = Txt.column(nt, cursor);
            } else if (!r.linewise) {
                home();
            }
            return true;
        }
        }
        return false;
    }

    // The text of a block's lines, one per line, with its hidden entries.
    function blockText(t, lines) {
        let text = "";
        const entries = [];
        lines.forEach((l, i) => {
            if (i > 0)
                text += "\n";
            for (const h of shifted(hiddenIn(hidden, l.start, l.end), text.length))
                entries.push(h);
            text += t.slice(l.start, l.end);
        });
        return { text: text, entries: entries };
    }

    function deleteBlock(lines) {
        editBlock(lines, l => ({ start: l.start, end: l.end, text: "" }));
    }

    // Makes the edits that `edit(l)` gives for the block's lines that have a
    // part in it, as one (one per line had a block of 4000 lines take
    // seconds).
    function editBlock(lines, edit) {
        const edits = lines.filter(l => l.end > l.start).map(edit);
        if (edits.length)
            replaceRanges(edits);
    }

    // Puts a blockwise register's lines at column `col` of line `line` and
    // the lines below it, adding lines at the end and padding short lines
    // with spaces where needed. As one edit, after the lines it adds.
    function putBlock(r, line, col, count) {
        const pieces = r.text.split("\n");
        const width = pieces.reduce((w, s) => Math.max(w, Txt.column(s, s.length)), 0);
        const missing = line + pieces.length - 1 - Txt.countLines(bufferText());
        if (missing > 0) {
            const n = bufferText().length;
            replaceRange(n, n, lineBreak.repeat(missing));
        }
        const t = bufferText(), edits = [];
        let from = 0;
        pieces.forEach((piece, i) => {
            const entries = hiddenIn(r.hidden, from, from + piece.length);
            from += piece.length + 1;
            const ls = Txt.lineToPos(t, line + i), le = Txt.lineEnd(t, ls);
            const cols = Txt.column(t, le);
            const at = Txt.advance(t, ls, col, le);
            const lead = " ".repeat(Math.max(0, col - cols));
            // Pad each copy to the block's width, unless nothing follows it.
            const padded = piece + " ".repeat(width - Txt.column(piece, piece.length));
            const body = lead + (at < le ? padded.repeat(count) : padded.repeat(count - 1) + piece);
            edits.push({ start: at, end: at, text: body,
                entries: shifted(repeated(entries, padded.length, count), lead.length) });
        });
        replaceRanges(edits);
    }

    // Starts insert mode with a cursor at each of `points` ({ line, offset,
    // pad }, top to bottom: offset is from the line's start, and the spaces
    // in pad are added there first, to line the cursors up), the first being
    // the main one. Esc then goes to `home` ({ line, offset }), the block's
    // start, or with none, as after c, to the end of what was typed.
    function startBlockInsert(points, home) {
        // The lines' starts, in one pass (the points are in order of their
        // lines; lineToPos goes over every line before), then the padding,
        // as one edit.
        const t = bufferText(), starts = [];
        let line = points[0].line, ls = Txt.lineToPos(t, line);
        for (const q of points) {
            for (; line < q.line; line++)
                ls = Txt.lineEnd(t, ls) + 1;
            starts.push(ls);
        }
        const pads = points.map((q, i) => ({ start: starts[i] + q.offset, end: starts[i] + q.offset, text: q.pad }));
        const at = pads.some(e => e.text) ? replaceRanges(pads) : pads.map(e => e.start);
        startInsert(1, at[0], null);
        insertSession.dot = null;
        setCursors(at.slice(1).map(p => ({ pos: p })));
        blockHome = home && { line: home.line, offset: home.offset };
    }

    // ---- Multiple cursors --------------------------------------------------
    // Multiple selections: with extra cursors, v selects at each, as
    // `cursors`' anchors, the main one's being `anchor`. Motions, text
    // objects, gn, gN, o and O move every one (moveCursors,
    // moveSelections), the edits act on each (atOnce, with plannedVisual,
    // or atEveryCursor), and leaving visual mode makes each a cursor again
    // (setMode, leaveVisual). Only character ones: V and Ctrl-V take one
    // cursor.

    // Sets the extra cursors, sorted and without doubles or one at `main`
    // (the main cursor, unless given).
    function setCursors(list, main) {
        if (main === undefined)
            main = cursor;
        const sorted = sortedBy(list, c => c.pos);
        cursors = sorted.filter((c, i) => c.pos !== main && (i === 0 || c.pos !== sorted[i - 1].pos));
        if (cursors.length)
            trackedText = bufferText();
    }

    // `list` sorted by key(item), without changing it, keeping the order
    // of those with the same key: itself if it already is, as cursors
    // almost always are (with a block insert's 100,000, sorting them took
    // a tenth of a second a key). Else by merging the runs of it that are
    // in order, which for a list almost in order (a cursor that went round
    // the text's end) is one pass: V4's sort calls its comparator so
    // slowly that 20,000 cursors with one out of place took 3 s.
    function sortedBy(list, key) {
        if (list.length < 2)
            return list;
        let runs = [], from = 0;
        for (let i = 1; i <= list.length; i++) {
            if (i === list.length || key(list[i]) < key(list[i - 1])) {
                if (i === list.length && from === 0)
                    return list;
                runs.push(list.slice(from, i));
                from = i;
            }
        }
        while (runs.length > 1) {
            const merged = [];
            for (let k = 0; k + 1 < runs.length; k += 2) {
                const a = runs[k], b = runs[k + 1], r = [];
                let i = 0, j = 0;
                while (i < a.length && j < b.length)
                    r.push(key(b[j]) < key(a[i]) ? b[j++] : a[i++]);
                while (i < a.length)
                    r.push(a[i++]);
                while (j < b.length)
                    r.push(b[j++]);
                merged.push(r);
            }
            if (runs.length % 2)
                merged.push(runs[runs.length - 1]);
            runs = merged;
        }
        return runs[0];
    }

    // Puts the extra cursors on characters again after an edit that wasn't
    // made at them (a :s, a macro), as it moved them with the text.
    function settleCursors() {
        if (!cursors.length || mode !== "normal")
            return;
        const t = bufferText();
        setCursors(cursors.map(c => Object.assign({}, c, { pos: clampNormal(t, c.pos) })));
    }

    // Alt+click: adds a cursor at pos, or removes the one there.
    function toggleCursor(pos) {
        interrupt();
        if (isVisual)
            leaveVisual();
        if (mode !== "normal" && mode !== "insert")
            return;
        const t = bufferText();
        const p = mode === "normal" ? clampNormal(t, pos) : outOfPrefix(t, Math.min(pos, t.length));
        if (cursors.some(c => c.pos === p))
            setCursors(cursors.filter(c => c.pos !== p));
        else
            setCursors(cursors.concat([{ pos: p }]));
    }

    // Back to one cursor (a plain click, or leaving insert mode).
    function clearCursors() {
        cursors = [];
        blockHome = null;
    }

    // The extra cursor c without its selection (see Multiple selections).
    function pointOf(c) {
        return Object.assign({}, c, { anchor: undefined });
    }

    // Moves every selection, the main one and the extra ones (see Multiple
    // selections): fn(anchor, pos) gives one's new { anchor, pos }, or
    // null to leave it as it is.
    function moveSelections(fn) {
        const r = fn(anchor, cursor);
        const extras = cursors.map(c => {
            const s = fn(c.anchor, c.pos);
            return s ? Object.assign({}, c, s) : c;
        });
        if (r) {
            anchor = r.anchor;
            setCursor(r.pos);
        }
        if (extras.length)
            setCursors(extras);
    }

    // Makes selections that overlap one, over all they have (not ones that
    // only touch), so a command changes what's in two of them once, and one
    // register gets it all: `~` changed that back, and with one of them
    // changed first, the other's end was left on another character. The main
    // one's end stays the end the cursor is on.
    function mergeSelections() {
        const t = bufferText(), merged = [];
        const all = sortedBy([{ anchor: anchor, pos: cursor, main: true }].concat(cursors),
            c => Math.min(c.anchor, c.pos));
        for (const c of all) {
            const lo = Math.min(c.anchor, c.pos), hi = Math.max(c.anchor, c.pos), before = merged[merged.length - 1];
            // By where characters end: a match can start in the middle of
            // one (a flag's second half).
            if (before && lo < Txt.charEnd(t, before.hi)) {
                before.hi = Math.max(before.hi, hi);
                if (c.main)
                    before.c = c;
            } else {
                merged.push({ c: c, lo: lo, hi: hi });
            }
        }
        if (merged.length === all.length)
            return;
        const extras = [];
        let main = null;
        for (const x of merged) {
            const back = x.c.anchor > x.c.pos, ends = { anchor: back ? x.hi : x.lo, pos: back ? x.lo : x.hi };
            if (x.c.main)
                main = ends;
            else
                extras.push(Object.assign({}, x.c, ends));
        }
        anchor = main.anchor;
        setCursor(main.pos);
        setCursors(extras);
    }

    // The starts of the lines of t that the selection is on, and the extra
    // ones (see Multiple selections), sorted, each once.
    function selectedLines(t) {
        const all = [];
        for (const c of [{ anchor: anchor, pos: cursor }].concat(cursors)) {
            const lo = Math.min(c.anchor, c.pos), hi = Math.max(c.anchor, c.pos);
            for (const ls of lineStarts(t, lo, Txt.lineOf(t, hi) - Txt.lineOf(t, lo) + 1))
                all.push(ls);
        }
        return sortedBy(all, ls => ls).filter((ls, i, list) => i === 0 || ls !== list[i - 1]);
    }

    // Runs fn(pos, c) at every cursor, the main one too, from the last to the
    // first, so that each edit moves only cursors that are done (see
    // shiftCursors). fn returns the cursor's new position. Updates the extra
    // cursors and returns the main one's position.
    function editAll(fn) {
        const main = { pos: cursor, main: true };
        const all = [main].concat(cursors.filter(c => c.pos !== cursor).map(c => Object.assign({}, c)));
        shifting = all;
        for (const c of sortedBy(all, c => c.pos).slice().reverse())
            c.pos = fn(c.pos, c);
        shifting = null;
        setCursors(all.filter(c => c !== main), main.pos);
        return main.pos;
    }

    // Runs the normal-mode command cmd at every cursor as one edit, if it's
    // one atOnce can (see plannedEdit), or in visual mode, the edit cmd on
    // every selection (see plannedVisual): each cursor's edit is worked
    // out on the text as it is, and they're made together (replaceRanges), as
    // typing at them is (editAtOnce). An edit per cursor (atEveryCursor)
    // has vim make the whole text again each time, and Qt go over it:
    // g~iw at 20,000 cursors took 125 s, `:%norm g~iw` 26 s, typing at them
    // 0.36 s. Each cursor still gets registers of its own (p puts its own),
    // written last to first, as atEveryCursor writes them, and the message
    // is the first cursor's that has one, which atEveryCursor gives last.
    // Returns false, having changed nothing, for a command it can't, or
    // edits that would overlap (two cursors in one word, or on one line
    // for dd) or touch, which then go one at a time: a command reads up to
    // its range's end (cw and e whether a word goes on, aw where the next
    // one starts), and one at a time, the one before would read the next
    // one's edit. Not lines that touch, for dd (or g~~), which doesn't read
    // past them, and whose lines going leaves the next one's as it was. What
    // reads further than its range (dE over lines, dip, a search) goes by the
    // text as it is, so each cursor does what it would alone.
    function atOnce(cmd) {
        if (!cursorsAtOnce)
            return false;
        // In visual mode, on every selection (see plannedVisual).
        const visual = isVisual, t = bufferText(), main = cursor, plans = [];
        const mainRegisters = registers, initial = Object.assign({}, registers);
        const pasting = cmd.action === "p" || cmd.action === "P";
        const first = visual ? { pos: main, anchor: anchor, main: true } : { pos: main, main: true };
        // Searches (dgN at each) in one text.
        const planned = searchingFromMany(() => {
            for (const c of [first].concat(cursors.filter(c => c.pos !== main))) {
                if (pasting && !c.main)
                    registers = c.registers || initial;
                const plan = visual ? plannedVisual(t, c, cmd) : plannedEdit(t, c.pos, cmd);
                registers = mainRegisters;
                if (!plan)
                    return false;
                plan.c = c;
                plans.push(plan);
            }
            return true;
        });
        if (!planned)
            return false;
        const sorted = sortedBy(plans, x => x.start);
        // dd on the last line takes the line break before it, so lines
        // going together up to there take the one before them instead,
        // each the one before it, as one at a time they do.
        for (let j = sorted.length - 1; j >= 0; j--) {
            if (!sorted[j].dLines || !sorted[j].dLines.last)
                continue;
            for (let k = j; k > 0 && sorted[k - 1].dLines && sorted[k - 1].end === sorted[k].dLines.from; k--) {
                sorted[k - 1].start = Math.max(0, sorted[k - 1].dLines.from - 1);
                sorted[k - 1].end = sorted[k].start;
            }
            break;
        }
        // Selections can touch, for what goes by nothing after them, and
        // those that d deletes go together (see deletedSpans).
        const deleted = visual && ["d", "x", "<Del>"].includes(cmd.action) ? deletedSpans(t, sorted) : null;
        const touching = visual && visualFixed.includes(cmd.action);
        for (let i = 1; i < sorted.length && !deleted; i++) {
            const x = sorted[i - 1], y = sorted[i];
            if ((x.edit || y.edit)
                    && (y.start < x.end || y.start === x.end && !touching && !(x.lines && y.lines)))
                return false;
        }
        const extras = [];
        for (let i = sorted.length - 1; i >= 0; i--) {
            const x = sorted[i], y = x.yank;
            const c = x.c.main ? x.c : Object.assign({}, x.c, { registers: x.c.registers || Object.assign({}, initial) });
            if (y) {
                registers = c.main ? mainRegisters : c.registers;
                setRegister(y.reg !== undefined ? y.reg : cmd.reg, y.text, y.linewise, y.yanking, y.hidden, false,
                    y.regOne);
                registers = mainRegisters;
            }
            x.c = c;
        }
        const flashed = sorted.filter(x => x.flash).map(x => x.flash);
        if (flashed.length)
            flashYank(cmd.reg, flashed);
        const edits = deleted || [];
        for (const x of deleted ? [] : sorted) {
            if (x.edit)
                Array.prototype.push.apply(edits, x.parts || [x]);
        }
        // The cursors are placed below, so the edit needn't move them (as
        // in editAtOnce): moving them all took a twentieth of the time.
        if (edits.length) {
            shifting = [];
            replaceRanges(edits);
            shifting = null;
        }
        // Where each starts now: moved by the edits before it. Out of visual
        // mode, a selection is a cursor again, which goes on from its column
        // there, as the main one does (see execute), unless toLine kept it.
        const u = bufferText(), kept = sorted.some(x => x.toLine);
        let shift = 0, mainPos = main, failed = false, next = 0;
        for (const x of sorted) {
            // One of `deleted` can be of several selections, which all go
            // where it was.
            while (deleted && next < deleted.length && deleted[next].end <= x.start)
                shift += edited(deleted[next++]);
            const within = deleted && next < deleted.length && deleted[next].start < x.start;
            const p = x.at(u, (within ? deleted[next].start : x.start) + shift);
            for (const e of x.edit && !deleted ? x.parts || [x] : [])
                shift += edited(e);
            failed = failed || !!x.failed;
            if (x.c.main)
                mainPos = p;
            else if (visual)
                extras.push(Object.assign(pointOf(x.c), { pos: outOfPrefix(u, p) }, kept ? {} : { col: undefined }));
            else
                extras.push(Object.assign({}, x.c, { pos: outOfPrefix(u, p) }));
        }
        if (visual)
            setMode("normal");
        const typing = sorted.find(x => x.inserting);
        if (typing) {
            startInsert(typing.inserting.count, mainPos, typing.inserting.openLine, typing.inserting.indented);
            if (typing.inserting.noDot)
                insertSession.dot = null; // as visual mode's I and A
        } else {
            setCursor(mainPos);
        }
        setCursors(extras, cursor);
        if (kept)
            colKept = true; // as toLine
        const told = sorted.find(x => x.message);
        if (told)
            showMessage(told.message);
        if (failed)
            macroFails(); // as at each cursor it failed at
        return true;
    }

    // The edits that delete what the selections of `plans` (atOnce's, in
    // order) have of t. Those that touch are one, so in the listing a name
    // and its line break go as one selection of both would, with their own
    // entry (the next one had its name joined to that one's icon).
    function deletedSpans(t, plans) {
        const spans = [];
        for (const x of plans) {
            if (!x.edit)
                continue;
            const start = Math.min(x.c.anchor, x.c.pos), end = Txt.charEnd(t, Math.max(x.c.anchor, x.c.pos));
            const before = spans[spans.length - 1];
            if (before && start <= before.end)
                before.end = Math.max(before.end, end);
            else
                spans.push({ start: start, end: end, text: "" });
        }
        if (!linePrefixes)
            return spans;
        // With the prefixes that go too, as withPrefixes has them: a line
        // break takes the next line's, which is the one after those that go
        // whole, so from the last one back.
        const edits = [];
        for (const x of spans.reverse()) {
            if (t[x.end - 1] === "\n") {
                const ls = Txt.lineStart(t, x.start);
                if (x.start === prefixEnd(t, ls)) {
                    x.start = ls;
                } else {
                    while (edits.length && edits[edits.length - 1].start === x.end)
                        x.end = edits.pop().end;
                    x.end = prefixEnd(t, x.end);
                }
            }
            edits.push(x);
        }
        return edits.reverse();
    }

    // How much longer the edit e ({ start, end, text }) makes the text.
    function edited(e) {
        return e.text.length - (e.end - e.start);
    }

    // The operators atOnce makes at every cursor, and the actions that are
    // one of them, as executeAction runs them (S is cc).
    readonly property var atOnceOperators: ["d", "c", "y", "g~", "gu", "gU", "g?", ">", "<"]
    readonly property var actionOperators: ({ x: "dl", "<Del>": "dl", X: "dh", C: "c$", D: "d$", Y: "y$" })

    // What cmd (an operator of atOnceOperators, an action of
    // actionOperators, or S, s, ~, r, p, P, o, O, J, gJ, <C-a> or <C-x>)
    // would do at p in t, as executeOperator or executeAction would,
    // without doing it: { start, end, text, entries, parts, edit, yank,
    // flash, message, inserting, toLine, lines, dLines, at }: `text` (with
    // its hidden `entries`) in place of [start, end) of t, if `edit`, or
    // for more than one edit (J's line breaks), `parts`, each such an
    // edit, in order, which [start, end) goes over; what goes in the
    // register, if `yank` ({ text, linewise, hidden, regOne, yanking }),
    // and the span to flash for a yank; the message it gives; insert mode
    // after, if `inserting` ({ count, openLine }, as startInsert takes
    // them); a command on lines that keeps the column (`toLine`), and one
    // on whole lines (`lines`), whose edits can touch, dd's with the start
    // of its lines and whether it took the line break before them
    // (`dLines`: { from, last }); and at(u, s), where the cursor goes in
    // the new text u, the edit's start there being s. With nothing to do
    // (an empty range), or `failed` (a motion that doesn't go, no number
    // for <C-a>), an empty span at p, where the cursor stays. Null for
    // what only one cursor at a time can do: =, a block's p, r with a line
    // break, X at a listing name's start (which takes its icon), or c on a
    // line of the listing without a prefix, which startInsert gives one.
    function plannedEdit(t, p, cmd) {
        const count = Math.max(cmd.count, 1), a = cmd.action;
        const stay = { start: p, end: p, at: (u, s) => s };
        const lineAt = (u, s) => clampNormal(u, Txt.atColumn(u, Txt.lineStart(u, Math.min(s, u.length)), wantCol));
        switch (a) {
        case "~": {
            const e = Txt.advance(t, p, count, Txt.lineEnd(t, p));
            if (e <= p)
                return Object.assign({ failed: true }, stay);
            const text = Txt.toggleCase(t.slice(p, e));
            return { start: p, end: e, text: text, entries: carriedHidden(p, e, text), edit: true,
                at: (u, s) => clampNormal(u, s + text.length) };
        }
        case "r": {
            if (cmd.ch === "\n")
                return null;
            const le = Txt.lineEnd(t, p);
            let e = p, k = 0;
            for (; k < count && e < le; k++)
                e = Txt.charEnd(t, e);
            if (k < count)
                return Object.assign({ failed: true }, stay);
            return { start: p, end: e, text: cmd.ch.repeat(count), entries: [], edit: true,
                at: (u, s) => s + cmd.ch.length * (count - 1) };
        }
        case "o": {
            const le = Txt.lineEnd(t, p), text = lineBreak + indentBelow(t, le);
            return { start: le, end: le, text: text, entries: [], edit: true,
                inserting: { count: count, openLine: "o", indented: true }, at: (u, s) => s + text.length };
        }
        case "O": {
            const ls = Txt.lineStart(t, p), start = blankPrefix + indentAbove(t, ls);
            return { start: ls, end: ls, text: start + "\n", entries: [], edit: true,
                inserting: { count: count, openLine: "O", indented: true }, at: (u, s) => s + start.length };
        }
        case "p":
        case "P":
            return plannedPaste(t, p, cmd.reg, a === "p", count, stay);
        case "<C-a>":
        case "<C-x>": {
            const e = numberEdit(t, p, a === "<C-a>" ? count : -count);
            if (!e)
                return Object.assign({ failed: true }, stay);
            return { start: e.start, end: e.end, text: e.text, entries: [], edit: true,
                at: (u, s) => s + e.text.length - 1 };
        }
        case "J":
        case "gJ": {
            const parts = joinEdits(t, p, count, a === "J");
            if (!parts.length)
                return { start: p, end: p, failed: true, at: (u, s) => clampNormal(u, s) };
            // The last line break's place, from the first one's.
            const last = parts[parts.length - 1];
            const to = last.start - parts[0].start + parts.slice(0, -1).reduce((d, e) => d + edited(e), 0);
            return { start: parts[0].start, end: last.end, parts: parts, edit: true,
                at: (u, s) => clampNormal(u, s + to) };
        }
        case "s": {
            const range = { start: p, end: Txt.advance(t, p, count, Txt.lineEnd(t, p)), linewise: false };
            return plannedOperator(t, p, "c", range, stay, lineAt);
        }
        }
        const c = a === "S" ? { op: "c", reg: cmd.reg, count: cmd.count, linewise: true }
            : actionOperators[a] ? { op: actionOperators[a][0], reg: cmd.reg, count: cmd.count,
                motion: { name: actionOperators[a][1] } } : cmd;
        if (!atOnceOperators.includes(c.op)
                || c.op === "d" && linePrefixes && c.motion && ["h", "<Left>", "<BS>"].includes(c.motion.name))
            return null;
        const range = operatorRange(t, c, count, p);
        if (!range)
            return Object.assign({ failed: true }, stay);
        return plannedOperator(t, operatorCursor(t, c, p, range), c.op, range, stay, lineAt);
    }

    // Where what c on the line that starts at ls in t changes starts: after
    // its prefix, or with auto-indent, its indent, as vim's.
    function textStart(t, ls) {
        return autoIndents ? ls + Txt.indentOf(t, ls, t.length).length : prefixEnd(t, ls);
    }

    // What operator `op` over `range` (see operatorRange) in t would do, as
    // applyOperator would, where p is its operatorCursor (see plannedEdit,
    // `stay` and `lineAt`, where toLine puts the cursor), > and < `times`
    // times (once if not given), as visual mode's count has them.
    function plannedOperator(t, p, op, range, stay, lineAt, times) {
        const s = range.start, e = range.end, whole = !!range.linewise, slice = rangeText(t, range);
        if (!whole && e <= s && !["c", ">", "<"].includes(op) || !t.length && op === "d")
            return stay;
        const lines = whole ? Txt.spannedLines(slice) : 0;
        const yank = deleting => ({ text: slice, linewise: whole,
            hidden: hiddenIn(hidden, s, e), regOne: range.regOne, yanking: !deleting });
        switch (op) {
        case "y": {
            const q = whole ? p : s;
            return { start: q, end: q, yank: yank(false), flash: { start: s, end: e },
                message: lines > 2 ? lines + " lines yanked" : "", at: (u, x) => clampNormal(u, x) };
        }
        case "d": {
            if (!whole) {
                const cut = withPrefixes(t, range, false);
                return { start: cut.start, end: cut.end, text: "", entries: [], edit: true, yank: yank(true),
                    at: (u, x) => clampNormal(u, x) };
            }
            const last = range.last;
            return { start: last ? Math.max(0, s - 1) : s, end: e, text: "", entries: [], edit: true, yank: yank(true),
                lines: true, toLine: true, dLines: { from: s, last: last },
                message: lines > 2 ? lines + " fewer lines" : "", at: lineAt };
        }
        case "c": {
            let cs = s, ce = e;
            if (whole) {
                if (!range.last)
                    ce--; // keep an empty line to type on
                cs = Math.min(textStart(t, cs), ce);
            } else {
                ce = withPrefixes(t, range, true).end;
            }
            const ls = Txt.lineStart(t, cs);
            if (linePrefixes && prefixEnd(t, ls) === ls)
                return null;
            return { start: cs, end: ce, text: "", entries: [], edit: ce > cs, yank: whole || e > s ? yank(true) : null,
                inserting: { count: 1, openLine: null, indented: whole }, at: (u, x) => x };
        }
        case ">":
        case "<": {
            const ls = Txt.lineStart(t, s), le = Txt.lineEnd(t, Math.max(s, e - 1));
            const text = shiftedLines(t, ls, le, op === ">" ? 1 : -1, times || 1);
            return { start: ls, end: le, text: text, entries: carriedHidden(ls, le, text), edit: true, toLine: true,
                at: lineAt };
        }
        }
        const text = caseChanged(t.slice(s, e), op[1]), down = whole ? p - s : 0;
        return { start: s, end: e, text: text, entries: carriedHidden(s, e, text), edit: true, lines: whole,
            at: (u, x) => clampNormal(u, x + down) };
    }

    // What p (`after`) or P of register `reg` at p in t would do, as paste
    // would (see plannedEdit). Null for a block.
    function plannedPaste(t, p, reg, after, count, stay) {
        const r = registerToPaste(reg);
        if (!r)
            return stay;
        if (r.blockwise)
            return null;
        let entries = repeated(r.hidden, r.text.length, count);
        const told = x => {
            const n = Txt.lineBreaks(x.text, 0, x.text.length).length;
            return n > 2 ? n + " more lines" : "";
        };
        if (r.linewise) {
            let body = r.text.repeat(count), at, down = 0;
            if (!after) {
                at = Txt.lineStart(t, p);
            } else {
                const le = Txt.lineEnd(t, p);
                if (le < t.length) {
                    at = le + 1;
                } else {
                    at = t.length;
                    body = "\n" + body.slice(0, -1);
                    entries = shifted(entries, 1);
                    down = 1;
                }
            }
            const x = prefixLines(at, at, body, entries);
            return { start: at, end: at, text: x.text, entries: x.entries, edit: true, message: told(x),
                at: (u, s) => clampNormal(u, firstNonBlank(u, s + down)) };
        }
        const at = after && p < Txt.lineEnd(t, p) ? Txt.charEnd(t, p) : p;
        const x = prefixLines(at, at, r.text.repeat(count), entries);
        return { start: at, end: at, text: x.text, entries: x.entries, edit: true, message: told(x),
            at: (u, s) => clampNormal(u, pastedCursor(u, s, x.text)) };
    }

    // What the visual-mode edit cmd (see visualEdit) would do on the
    // selection from c.anchor to c.pos (a character one) in t, without
    // doing it, as plannedEdit has a normal-mode command's: an operator on
    // what's selected or on its lines (see plannedOperator), with its
    // count for > and <, a case change, r, J and gJ on its lines (see
    // joinEdits), I and A (insert mode at its start or after its end,
    // `noDot`: . doesn't repeat them), and p and P, which put the register
    // in its place. Null for what one selection at a time does: = and g=,
    // which go by the lines above, already reindented one at a time, and
    // c, I and A on a line of the listing without a prefix, which
    // startInsert gives one.
    function plannedVisual(t, c, cmd) {
        const a = cmd.action, count = Math.max(cmd.count, 1);
        const lo = Math.min(c.anchor, c.pos), hi = Math.max(c.anchor, c.pos);
        const lines = Object.assign(linesRange(t, lo, hi), { target: lo });
        const chars = { start: lo, end: Txt.charEnd(t, hi), linewise: false, target: lo };
        const at = (u, s) => clampNormal(u, s), stay = { start: lo, end: lo, at: at };
        const lineAt = (u, s) => clampNormal(u, Txt.atColumn(u, Txt.lineStart(u, Math.min(s, u.length)), wantCol));
        const op = visualOperators[a];
        if (op)
            return plannedOperator(t, lo, op.toLowerCase(), op === op.toLowerCase() ? chars : lines, stay, lineAt);
        switch (a) {
        case ">":
        case "<":
            return plannedOperator(t, lo, a, chars, stay, lineAt, count);
        case "~":
        case "g~":
        case "u":
        case "gu":
        case "U":
        case "gU":
        case "g?":
            return plannedOperator(t, lo, "g" + a[a.length - 1], chars, stay, lineAt);
        case "surround": {
            // On lines of its own (gS), a pair indents what's in it by the
            // lines around it, which the one before can have changed.
            if (cmd.surround.g)
                return null;
            const end = t[hi] === "\n" ? hi : chars.end; // as surroundSelection
            return { start: lo, end: end, edit: true, at: at, parts: wrapEdits(t, { start: lo, end: lo },
                { start: end, end: end }, surroundPair(cmd.surround, ""), false, false) };
        }
        case "r": {
            if (cmd.ch === "\n")
                return stay;
            // Line breaks and prefixes stay as they are.
            let s = "";
            for (let q = lo; q < chars.end; q = Txt.charEnd(t, q))
                s += t[q] === "\n" || inPrefix(t, q) ? t.slice(q, Txt.charEnd(t, q)) : cmd.ch;
            return { start: lo, end: chars.end, text: s, entries: carriedHidden(lo, chars.end, s), edit: true, at: at };
        }
        case "J":
        case "gJ":
            return plannedEdit(t, clampNormal(t, lo),
                { action: a, count: Txt.spannedLines(rangeText(t, lines)) });
        case "I":
        case "A": {
            const q = a === "I" ? lo : t[hi] === "\n" ? hi : chars.end, ls = Txt.lineStart(t, q);
            if (linePrefixes && prefixEnd(t, ls) === ls)
                return null;
            return { start: q, end: q, inserting: { count: 1, openLine: null, noDot: true }, at: (u, s) => s };
        }
        case "p":
        case "P":
            return plannedVisualPaste(t, chars, a === "p", cmd.reg, stay);
        }
        return null;
    }

    // What p (`swap`) or P of register `reg` on the selection `range` (see
    // plannedVisual) would do, as visualEdit's: the register in its place,
    // and for p, what was there in the unnamed register.
    function plannedVisualPaste(t, range, swap, reg, stay) {
        const r = registerToPaste(reg);
        if (!r)
            return stay;
        if (r.blockwise)
            return null;
        let text = r.text, entries = r.hidden;
        if (r.linewise) {
            text = "\n" + text;
            entries = shifted(entries, 1);
        }
        const end = r.linewise ? range.end : withPrefixes(t, range, true).end;
        const x = prefixLines(range.start, end, text, entries);
        const plan = { start: range.start, end: end, text: x.text, entries: x.entries, edit: true,
            at: (u, s) => clampNormal(u, r.linewise ? firstNonBlank(u, s + 1)
                : pastedCursor(u, s, x.text)) };
        if (swap) {
            plan.yank = { text: t.slice(range.start, range.end), linewise: false,
                hidden: hiddenIn(hidden, range.start, range.end), yanking: false, reg: null };
        }
        return plan;
    }

    // Runs a normal-mode command (fn, which works at `cursor`) at every
    // cursor, one at a time, from the last to the first, so each edit moves
    // only cursors that are done (see shiftCursors). Each extra cursor has
    // registers of its own (the main ones at first), so "yyp" copies every
    // cursor's own line. An edit per cursor has vim make the whole text
    // again (see atOnce), which at many cursors took minutes, so unless the
    // command ends in insert mode (`typing`), it runs as a long command
    // (see startTask): after the first chunk, in chunks, as :normal on
    // lines does, so the window goes on, the status line counts the
    // cursors, and Esc stops it (what it did stays, one undo step). One
    // that types runs at once: a run would drop the keys typed meanwhile,
    // and . types its insert right after it.
    function atEveryCursor(fn, typing) {
        // In visual mode, fn runs in it on each selection (see Multiple
        // selections), which edits move, both ends.
        const selecting = isVisual;
        const mainRegisters = registers, initial = Object.assign({}, registers);
        const main = selecting ? { pos: cursor, anchor: anchor, main: true } : { pos: cursor, main: true };
        const all = [main].concat(cursors.filter(c => c.pos !== cursor).map(c => Object.assign({}, c)));
        const order = sortedBy(all, c => c.pos).slice().reverse();
        let i = 0;
        const step = () => {
            const c = order[i++];
            if (!c.main)
                registers = c.registers || Object.assign({}, initial);
            if (selecting) {
                setMode("visual");
                anchor = c.anchor;
            }
            setCursor(c.pos);
            fn();
            if (!c.main) {
                c.registers = registers;
                registers = mainRegisters;
            }
            c.pos = cursor;
            return i < order.length;
        };
        // Also when it's stopped: the cursors not done yet stay where they
        // went (selections, cursors at their ends, as leaveVisual leaves
        // them). Out of visual mode, each goes on from its column, as the
        // main one does, unless toLine kept it (see atOnce).
        const finish = () => {
            shifting = null;
            let extras = all.filter(c => c !== main);
            if (selecting)
                extras = extras.map(c => Object.assign(pointOf(c), colKept ? {} : { col: undefined }));
            // One whose place another's edit took is at the start of what's
            // there now, which can be a prefix, or past a line's end.
            if (mode === "normal") {
                const u = bufferText();
                extras = extras.map(c => Object.assign({}, c, { pos: clampNormal(u, c.pos) }));
                main.pos = clampNormal(u, main.pos);
            }
            setCursors(extras, main.pos);
            setCursor(main.pos);
            if (!inserting && !colKept)
                wantCol = Txt.column(bufferText(), cursor);
        };
        shifting = all;
        if (!typing) {
            startTask(counted(order.length, "cursor", "cursors"), order.length, step, finish);
            return;
        }
        while (step()) {
            // the next cursor
        }
        finish();
    }

    // Moves the extra cursors for an edit that replaced [start, end) with
    // `length` characters: the ones after it along, the ones in it to the
    // same offset in the new text if it's that long (so undo keeps them),
    // otherwise to its end.
    function shiftCursors(start, end, length) {
        const move = q => q >= end ? q + length - (end - start) : Math.min(q, start + length);
        // A selection's anchor too (see Multiple selections).
        if (shifting) {
            for (const c of shifting) {
                c.pos = move(c.pos);
                if (c.anchor !== undefined)
                    c.anchor = move(c.anchor);
            }
        } else if (cursors.length) {
            setCursors(cursors.map(c => Object.assign({}, c, c.anchor === undefined ? { pos: move(c.pos) }
                : { pos: move(c.pos), anchor: move(c.anchor) })), -1);
        }
    }

    // ---- Matches -----------------------------------------------------------
    // gn and gN act on a match of the last search, as vim's: after an
    // operator, on the one the cursor is on, or else the next one (gN, the
    // one before), so . after cgn changes the next one; in normal mode,
    // they select it, and in visual mode, take the selection on to the end
    // of the next one (to the start of the one before). At many cursors,
    // each does (see Multiple selections). ga puts a cursor at the start of
    // every one (in visual mode or on marked lines, every one in them), so
    // the keys typed next act at each (see Multiple cursors): g~gn changes
    // the case of each. gA selects every one, as ga then gn would, for
    // visual mode's commands at each. After any of them the matches are
    // highlighted, as after n, so where each ends shows.

    // The match of the last search in t that gn (or with `back`, gN) takes
    // from p, as { start, end, linewise }: the one p is on (one that starts
    // on its line, at p or before, and ends after p or is empty at it), or
    // else the next one (the one before), going round the text's end, as n
    // does. Null, with an error, if there's none, or with `quiet`, without
    // one, nor the message that the search went round.
    function matchRange(t, p, back, quiet) {
        if (!lastSearch) {
            if (!quiet)
                showError("E35: No previous regular expression");
            return null;
        }
        const pattern = lastSearch.pattern, re = searchRe(pattern);
        const u = withoutPrefixes(t), q = unprefixedAt(u, p);
        let m = null;
        for (let at = unprefixedAt(u, Txt.lineStart(t, p)), k; (k = re.first(u.text, at)) !== null && k.index <= q;
                at = Txt.afterMatch(u.text, k)) {
            if (k.end > q || k.index === q) {
                m = k;
                break;
            }
        }
        if (!m) {
            const s = back ? searchBackward(re, t, p, !!quiet) : searchForward(re, t, p, !!quiet);
            if (s < 0) {
                if (!quiet)
                    showError("E486: Pattern not found: " + pattern);
                return null;
            }
            m = re.first(u.text, unprefixedAt(u, s));
        }
        highlightPattern = pattern;
        const r = prefixedSpan(u, m.index, m.end);
        return { start: r.start, end: r.end, linewise: false };
    }

    // The selection of the match r (see matchRange) in t, as { anchor, pos
    // }: from its start to its last character, or its start if it's empty.
    function matchSelection(t, r) {
        return { anchor: r.start, pos: outOfPrefix(t, r.end > r.start ? Txt.charStart(t, r.end - 1) : r.start) };
    }

    // gn and gN in normal mode: visual mode, on the match (see matchRange),
    // at every cursor. There's one from each if there's one from the main
    // one, as the search goes round.
    function selectMatch(back) {
        const t = bufferText(), r = matchRange(t, cursor, back);
        if (!r)
            return;
        const extras = searchingFromMany(() => cursors.map(c => {
            const m = matchRange(t, c.pos, back, true);
            return Object.assign({}, c, m ? matchSelection(t, m) : { anchor: c.pos });
        }));
        const s = matchSelection(t, r);
        anchor = s.anchor;
        setMode("visual");
        setCursor(s.pos);
        if (extras.length)
            setCursors(extras);
    }

    // gn and gN in visual mode: each selection's end on to the end of the
    // match the next character is on, or else the next one, or back to the
    // start of the one the character before is on, or else the one before.
    function extendToMatch(back) {
        const t = bufferText();
        // Where the end of the selection that ends at p goes, or -1.
        const to = (p, quiet) => {
            const q = back ? (p > 0 ? Txt.charStart(t, p - 1) : 0) : Math.min(Txt.charEnd(t, p), t.length);
            const r = matchRange(t, q, back, quiet);
            return !r ? -1 : back || r.end <= r.start ? r.start : Txt.charStart(t, r.end - 1);
        };
        const p = to(cursor, false);
        if (p < 0)
            return;
        setCursor(p);
        if (cursors.length) {
            setCursors(searchingFromMany(() => cursors.map(c => {
                const q = to(c.pos, true);
                return q < 0 ? c : Object.assign({}, c, { pos: q });
            })));
        }
    }

    // ga: a cursor at the start of every match of the last search (in
    // visual mode, or on marked lines, every one all in them, as :'<,'>s
    // takes them, and back to normal mode), the main one at the first from
    // the cursor on, or else the first. With `selecting` (gA), a selection
    // on each one instead (see matchSelection), in visual mode. The status
    // line counts them.
    function cursorsAtMatches(selecting) {
        if (!lastSearch) {
            showError("E35: No previous regular expression");
            return;
        }
        const pattern = lastSearch.pattern, t = bufferText(), u = withoutPrefixes(t);
        const scoped = isVisual || marked.length > 0, region = scoped ? selectionScope() : null;
        if (isVisual)
            leaveVisual();
        else if (marked.length)
            unmark(marked);
        const re = patternRegExp(pattern), at = [];
        for (const m of scoped && !region ? [] : re.all(u.text, 0, u.text.length)) {
            const r = prefixedSpan(u, m.index, m.end);
            if (region && !inRegion(region, r))
                continue;
            const s = selecting ? matchSelection(t, r) : { pos: clampNormal(t, r.start) };
            if (!at.length || at[at.length - 1].pos !== s.pos)
                at.push(s);
        }
        if (!at.length) {
            showError("E486: Pattern not found: " + pattern);
            return;
        }
        const main = at[Math.max(0, at.findIndex(s => (selecting ? s.anchor : s.pos) >= cursor))];
        if (selecting) {
            anchor = main.anchor;
            setMode("visual");
        }
        setCursor(main.pos);
        wantCol = Txt.column(t, main.pos);
        setCursors(at, main.pos);
        highlightPattern = pattern;
        showMessage(selecting ? counted(at.length, "selection", "selections")
            : counted(at.length, "cursor", "cursors"));
    }

    // ---- Marked lines ------------------------------------------------------
    // m marks the cursor's line (3m: three lines from it; in visual mode,
    // the selection's lines), or unmarks them if they're all marked. While
    // lines are marked, the keys of markedActions act on them as they act
    // on a linewise selection in visual mode, as if the lines were together
    // (see executeMarked): d puts them all in its register, and c, p and J
    // put what takes their place where the first one is. Motions only move
    // the cursor, so lines far apart can be marked one by one. Using them,
    // or Esc, unmarks them, and gv marks them again (lastVisual, whose mode
    // is "marked").

    // Whether the sorted `list` has v.
    function has(list, v) {
        const i = lastAtMost(list, v);
        return i >= 0 && list[i] === v;
    }

    // Sets the marked lines (see `marked`).
    function setMarked(list) {
        marked = list;
        if (list.length)
            trackedText = bufferText();
    }

    // Marks the lines that start at `starts` (sorted), or unmarks them if
    // they're all marked.
    function toggleMarks(starts) {
        if (starts.every(ls => has(marked, ls))) {
            const gone = new Set(starts);
            setMarked(marked.filter(ls => !gone.has(ls)));
        } else {
            setMarked(sortedBy(marked.concat(starts), ls => ls).filter((ls, i, all) => i === 0 || ls !== all[i - 1]));
        }
    }

    // The starts of `count` lines of t from p's on, as far as there are.
    function lineStarts(t, p, count) {
        const starts = [];
        let ls = Txt.lineStart(t, p);
        for (let i = 0; i < count; i++) {
            starts.push(ls);
            const le = Txt.lineEnd(t, ls);
            if (le >= t.length)
                break;
            ls = le + 1;
        }
        return starts;
    }

    // The lines a key of Koil's that acts on entries (Space d) is for, from
    // 1, in order: those selected, which leaves visual mode (gv selects
    // them again), else the marked ones, which stay marked, as it may ask
    // first, else `count` from the cursor's on.
    function linesForKey(count) {
        const t = bufferText();
        const starts = isVisual ? selectedLines(t) : marked.length ? validStarts(t, marked)
            : lineStarts(t, cursor, Math.max(count, 1));
        if (isVisual) {
            lastVisual = visualState();
            leaveVisual();
        }
        return starts.map(ls => Txt.lineOf(t, ls));
    }

    // `starts` (sorted) as the starts of the lines of t they're on, once
    // each: lastVisual's may be from before an edit.
    function validStarts(t, starts) {
        const r = [];
        for (const p of starts) {
            const ls = Txt.lineStart(t, Math.min(p, t.length));
            if (!r.length || r[r.length - 1] !== ls)
                r.push(ls);
        }
        return r;
    }

    // lastVisual for the marked lines `starts`: its anchor and cursor are
    // the first and the last one, which '< and '> are (see exRange).
    function markedVisual(starts) {
        return { mode: "marked", marked: starts, anchor: starts[0], cursor: starts[starts.length - 1],
            wantCol: wantCol };
    }

    // The marked lines (`starts`) as spans of those next to each other, {
    // start, end }: from the first one's start to the last one's end
    // (before its line break).
    function markedBlocks(t, starts) {
        const blocks = [];
        for (const ls of starts) {
            const le = Txt.lineEnd(t, ls), last = blocks[blocks.length - 1];
            if (last && last.end + 1 === ls)
                last.end = le;
            else
                blocks.push({ start: ls, end: le });
        }
        return blocks;
    }

    // The edits that take `blocks` (see markedBlocks) away, each with a
    // line break: the one after it, or after the text's last line, the one
    // before it.
    function removals(t, blocks) {
        return blocks.map(b => b.end < t.length ? { start: b.start, end: b.end + 1, text: "" }
            : { start: Math.max(0, b.start - 1), end: b.end, text: "" });
    }

    // The lines of `blocks` together, as a linewise register holds them: {
    // text, entries }, with their hidden text.
    function linesText(t, blocks) {
        const r = blockText(t, blocks);
        return { text: r.text + (blocks.length ? "\n" : ""), entries: r.entries };
    }

    // Deletes the lines of t (the buffer's text) that start at `starts`
    // (sorted) into `reg`, all together, as lines (d on marked lines, :d):
    // the cursor stays on its character, or if its line goes, goes to
    // where it was, as dd leaves it. Over two are counted, but not while
    // :g runs (see globalDone).
    function deleteLines(t, starts, reg) {
        const blocks = markedBlocks(t, starts), lines = linesText(t, blocks);
        setRegister(reg, lines.text, true, false, lines.entries);
        const edits = removals(t, blocks), gone = has(starts, Txt.lineStart(t, cursor));
        const p = movedPast(cursor, edits);
        replaceRanges(edits);
        const u = bufferText();
        if (gone)
            toLine(u, Math.min(p, u.length));
        else
            setCursor(clampNormal(u, p));
        if (starts.length > 2 && !globalRun())
            showMessage(starts.length + " fewer lines");
    }

    // :[range]d [x] [count], as vim's: deletes the range's lines (the
    // cursor's, without one; '<,'> after lines were marked, those), or
    // `count` lines from its last, into register x (the unnamed one,
    // without; a digit is the count), as one change. The cursor goes to
    // the line after them.
    function deleteCommand(arg, r) {
        const m = /^([a-zA-Z"_+*\-])?\s*(\d*)$/.exec(arg.trim());
        if (!m) {
            showError("E488: Trailing characters: " + arg.trim());
            return;
        }
        const count = Number(m[2]);
        if (m[2] !== "" && count === 0) {
            showError("E939: Positive count required");
            return;
        }
        if (refusesChange())
            return;
        const t = bufferText(), n = Txt.countLines(t);
        let lines = r.lines;
        if (!lines || count) {
            let first = r.first === undefined ? Txt.lineOf(t, cursor) : r.first;
            let last = r.first === undefined ? first : r.last;
            if (first < 1 || last > n) {
                showError("E16: Invalid range");
                return;
            }
            if (count) {
                first = last;
                last = Math.min(n, first + count - 1);
            }
            lines = Array.from({ length: last - first + 1 }, (_, i) => first + i);
        }
        const starts = startsOfLines(t, lines);
        beginChange();
        setCursor(clampNormal(t, starts[0]));
        deleteLines(t, starts, m[1] || null);
        commitChange(); // during a run, with it (see commitChange)
    }

    // The starts of t's lines numbered `lines` (from 1, in order, each in
    // t), going through t once.
    function startsOfLines(t, lines) {
        const starts = [];
        let ls = 0, n = 1;
        for (const l of lines) {
            for (; n < l; n++)
                ls = t.indexOf("\n", ls) + 1;
            starts.push(ls);
        }
        return starts;
    }

    // g/ (over a motion, in visual mode, or on marked lines, which made
    // lastVisual what it went over): a search typed after vim's \%V, so it
    // finds only what's in that (see patternRegExp), which is drawn as
    // selected while it's typed (visualShown), as for :'<,'>.
    function searchInSelection() {
        visualShown = lastVisual;
        openCommandLine("/", "\\%V");
    }

    // : (and ! and g!) while lines are marked: a command line for them, as
    // : in visual mode, with the range '<,'>, which stands for them (see
    // exRange), and a ! if `bang`, then `entries` (a %, say) for their
    // entries (see openBang). They stay drawn while it's typed
    // (visualShown).
    function commandOnMarked(bang, entries) {
        lastVisual = markedVisual(marked);
        visualShown = lastVisual;
        setMarked([]);
        if (bang)
            openBang("'<,'>", entries);
        else
            openCommandLine(":", "'<,'>");
    }

    // The command line for a shell command on the lines of `range` (none
    // for the cursor's), as !, with `entries`, types it for Koil (see
    // bangEntries): a % (or a <cfile>) after it for what's on them, with
    // the cursor before it, where the command goes (:!| %).
    function openBang(range, entries) {
        openCommandLine(":", range + "!" + (entries ? " " + entries : ""));
        if (entries)
            commandCursor -= entries.length + 1;
    }

    // Runs one of markedActions on the marked lines, which it unmarks (see
    // unmark). The cursor stays on its character (on the line after its
    // own, if that's deleted), but goes where c, I and A type, and where p
    // and J put what takes the lines' place.
    function executeMarked(cmd) {
        const t = bufferText(), a = cmd.action, starts = marked;
        if (a === ":" || a === "!" || a === "g!") {
            commandOnMarked(a !== ":", a === "!" ? bangEntries : "");
            return;
        }
        // g/: a search in them, once they're the last selection, as a
        // command on them makes them (see searchInSelection).
        if (a === "g/") {
            lastVisual = markedVisual(marked);
            setMarked([]);
            searchInSelection();
            return;
        }
        // @ and Q run a macro on each one, as in visual mode (see
        // runOnLines), once they're unmarked, so its keys don't act on
        // them all. It takes its lines from a copy, as gv keeps these.
        if (a === "@" || a === "Q") {
            unmark(starts);
            runOnLines(a === "Q" ? lastRecorded : cmd.ch, starts.slice(), Math.max(cmd.count, 1));
            return;
        }
        const blocks = markedBlocks(t, starts), lines = linesText(t, blocks), n = starts.length;
        switch (a) {
        case "y":
        case "Y":
            setRegister(cmd.reg, lines.text, true, true, lines.entries);
            flashYank(cmd.reg, blocks.map(b => ({ start: b.start, end: Math.min(b.end + 1, t.length) })));
            if (n > 2)
                showMessage(n + " lines yanked");
            break;
        case "d":
        case "x":
        case "<Del>":
        case "X":
        case "D":
            deleteLines(t, starts, cmd.reg);
            break;
        case "c":
        case "s":
        case "C":
        case "R": {
            // As c on lines: the first one's prefix stays (its icon and
            // all), and an empty line to type on.
            setRegister(cmd.reg, lines.text, true, false, lines.entries);
            const first = blocks[0], from = Math.min(prefixEnd(t, first.start), first.end);
            replaceRanges([{ start: from, end: first.end, text: "" }].concat(removals(t, blocks.slice(1))));
            startInsert(1, from, null);
            insertSession.dot = null;
            break;
        }
        case ">":
        case "<":
            editMarked(t, starts, blocks.map(b => {
                const text = shiftedLines(t, b.start, b.end, a === ">" ? 1 : -1, Math.max(cmd.count, 1));
                return { start: b.start, end: b.end, text: text, entries: carriedHidden(b.start, b.end, text) };
            }), true);
            break;
        case "=":
        case "g=":
            reindentLines(blocks, a === "g=");
            break;
        case "surround":
            surroundMarked(t, starts, cmd.surround);
            break;
        case "~":
        case "g~":
        case "U":
        case "gu":
        case "gU":
        case "g?":
            editMarked(t, starts, blocks.map(b => {
                const text = caseChanged(t.slice(b.start, b.end), a[a.length - 1]);
                return { start: b.start, end: b.end, text: text, entries: carriedHidden(b.start, b.end, text) };
            }), false);
            break;
        case "<C-a>":
        case "<C-x>":
        case "g<C-a>":
        case "g<C-x>": {
            const edits = numberEdits(t, linePartsOf(t, blocks), adding[a] * Math.max(cmd.count, 1), a[0] === "g");
            if (edits.length)
                editMarked(t, starts, edits, false);
            saysChanged(edits.length, "lines");
            break;
        }
        case "r":
            // Line breaks and prefixes stay as they are.
            if (cmd.ch !== "\n") {
                editMarked(t, starts, blocks.map(b => {
                    let s = "";
                    for (let q = b.start; q < b.end; q = Txt.charEnd(t, q))
                        s += t[q] === "\n" || inPrefix(t, q) ? t.slice(q, Txt.charEnd(t, q)) : cmd.ch;
                    return { start: b.start, end: b.end, text: s, entries: carriedHidden(b.start, b.end, s) };
                }), false);
            }
            break;
        case "J":
        case "gJ":
            // One line joins the next, as J on one line selected does.
            if (n === 1) {
                setCursor(clampNormal(t, starts[0]));
                joinLines(2, a === "J");
            } else {
                joinMarked(t, starts, a === "J");
            }
            break;
        case "p":
        case "P": {
            // The register goes where the first block is, the others go,
            // and p puts them in the register.
            const r = registerToPaste(cmd.reg);
            if (!r)
                break;
            const first = blocks[0], end = Math.min(first.end + 1, t.length);
            let text = r.linewise ? r.text : r.text + "\n";
            if (end === first.end && text.endsWith("\n"))
                text = text.slice(0, -1); // the text's last line: none after it
            const x = prefixLines(first.start, end, text, r.hidden);
            replaceRanges([{ start: first.start, end: end, text: x.text, entries: x.entries }]
                .concat(removals(t, blocks.slice(1))));
            if (a === "p")
                setRegister(null, lines.text, true, false, lines.entries);
            const u = bufferText();
            setCursor(clampNormal(u, r.linewise ? firstNonBlank(u, first.start)
                : Txt.charStart(u, Math.max(first.start, first.start + x.text.length - 1))));
            break;
        }
        case "I":
        case "A":
        case "gI": {
            // A cursor on each line, at its first non-blank, its end, or
            // its start (after its prefix), the first one the main one.
            const at = starts.map(ls => a === "A" ? Txt.lineEnd(t, ls) : a === "I" ? firstNonBlank(t, ls)
                : prefixEnd(t, ls));
            // Before the insert, which may put a prefix on the first line
            // (an empty one in the listing), moving them.
            setCursors(at.slice(1).map(p => ({ pos: p })), at[0]);
            startInsert(1, at[0], null);
            insertSession.dot = null;
            // They stay marked while it types on them.
            markedInsert = true;
            return;
        }
        }
        unmark(starts);
    }

    // Unmarks the lines a command used, which were marked at `starts`
    // before it: gv marks them again where they are after it, if they're
    // all still there, else where they were, which u brings them back to.
    function unmark(starts) {
        lastVisual = markedVisual(marked.length === starts.length ? marked : starts);
        setMarked([]);
    }

    // Makes `edits` of the marked lines (`starts`) that leave them where
    // they are (a case change): the cursor stays on its character, or with
    // `toColumn` (> and <, which move it), goes to its column if its line
    // is marked, as for a line of a selection (see toLine).
    function editMarked(t, starts, edits, toColumn) {
        const line = Txt.lineOf(t, cursor), p = movedPast(cursor, edits);
        replaceRanges(edits);
        const u = bufferText();
        if (toColumn && has(starts, Txt.lineStart(t, cursor)))
            toLine(u, Txt.lineToPos(u, line));
        else
            setCursor(clampNormal(u, p));
    }

    // J and gJ on two or more marked lines (`starts`): the others are
    // joined to the first one, in order, as J joins lines (see joinLines),
    // and go. The cursor goes where the last one was joined.
    function joinMarked(t, starts, spaces) {
        const le = Txt.lineEnd(t, starts[0]), entries = [];
        const line = { filled: le > prefixEnd(t, starts[0]), last: t[le - 1] };
        let tail = "", joined = 0;
        for (const ls of starts.slice(1)) {
            const end = Txt.lineEnd(t, ls);
            // Not its prefix, which goes with it.
            const part = joinPart(t, prefixEnd(t, ls), end, spaces, line);
            joined = tail.length;
            tail += part.sep;
            for (const h of shifted(hiddenIn(hidden, part.from, end), tail.length))
                entries.push(h);
            tail += t.slice(part.from, end);
        }
        replaceRanges([{ start: le, end: le, text: tail, entries: entries }]
            .concat(removals(t, markedBlocks(t, starts.slice(1)))));
        setCursor(clampNormal(bufferText(), le + joined));
    }

    // The marked lines `list` after an edit of t that put `text` in place
    // of [start, end), as their lines move (`list` itself if none moves).
    // An edit with as many line breaks as it takes away (a change within
    // lines, like :s or >) leaves each line where it starts after the same
    // one. Otherwise, a line it takes away (all of it, and the line break
    // after it, or before the text's last line) is unmarked, and one whose
    // start it takes, but not all of it, is where the rest of it is, which
    // may be joined to the line before. Only the line it ends in can be
    // that, so lines that start in it can only go there.
    function movedMarks(list, t, start, end, text) {
        const d = text.length - (end - start);
        const i = lastAtMost(list, start - 1) + 1, j = lastAtMost(list, end) + 1;
        if (i === j && (d === 0 || j === list.length))
            return list;
        const kept = list.slice(0, i), keep = q => {
            if (!kept.length || kept[kept.length - 1] !== q)
                kept.push(q);
        };
        if (i < j) {
            const was = Txt.lineBreaks(t, start, end), now = Txt.lineBreaks(text, 0, text.length);
            for (let k = i; k < j; k++) {
                const ls = list[k];
                if (was.length === now.length) {
                    // After its line break, the n-th the edit takes away.
                    const n = ls > start ? lastAtMost(was, ls - 1) : -1;
                    keep(n < 0 ? start : start + now[n] + 1);
                    continue;
                }
                const le = Txt.lineEnd(t, ls);
                // An empty last line is left by an edit of only the lines
                // before it, which starts where one of them does.
                if (end >= le && (le < t.length ? end > le : start < ls && (end > ls || Txt.lineStart(t, start) < start)))
                    continue;
                // What's left of it starts where the edit's text ends.
                const before = text.length ? text[text.length - 1] : start > 0 ? t[start - 1] : "\n";
                keep(before === "\n" ? start + text.length : now.length ? start + now[now.length - 1] + 1
                    : Txt.lineStart(t, start));
            }
        }
        for (let k = j; k < list.length; k++)
            kept.push(list[k] + d);
        return kept;
    }

    // The texts hidden by the icons the marked lines start with (in Koil's
    // listing, their entries' IDs), for markTexts: this buffer's, or the
    // one's whose state is `state` (see leaveBuffer).
    function markedTexts(state) {
        const list = state ? state.hidden || [] : hidden, texts = [];
        for (const ls of state ? state.marked || [] : marked) {
            const i = firstAt(list, ls);
            if (i < list.length && entryAt(list, i) === ls)
                texts.push(list[i].text);
        }
        return texts;
    }

    // Marks the lines that start with an icon that hides one of `texts`,
    // and only those: Koil's listing shown again marks the entries that
    // were marked, wherever they are now (see markedTexts).
    function markTexts(texts) {
        settleHidden();
        const want = new Set(texts), t = bufferText();
        setMarked(texts.length ? hidden.filter(h => want.has(h.text) && (h.at === 0 || t[h.at - 1] === "\n"))
            .map(h => h.at) : []);
    }

    // ---- Macros ------------------------------------------------------------
    // A register holds a macro as text, with keys like Esc written "<Esc>".
    // A recorded one also keeps its keys, so typed text like "<CR>" stays text.
    // Running one (@q) runs its keys (with the macros they run) in chunks
    // (see Runs).

    function startRecording(reg) {
        recording = reg;
        recordKeys = [];
    }

    function stopRecording() {
        const reg = recording.toLowerCase();
        let ks = recordKeys;
        if (!running)
            ks = ks.slice(0, -1); // the "q" that stopped it
        // "qA" appends to register a.
        const old = recording !== reg ? registers[reg] : null;
        if (old)
            ks = (old.keys || macroKeys(old.text)).concat(ks);
        registers[reg] = { text: ks.join(""), linewise: false, hidden: [], keys: ks };
        lastRecorded = reg;
        recording = "";
        recordKeys = [];
    }

    // Splits register text into keys.
    function macroKeys(text) {
        const named = { "\n": "<CR>", "\r": "<CR>", "\t": "<Tab>", "\x1b": "<Esc>" };
        return keysIn(text).map(k => named[k] || k);
    }

    // Register text as it's written: a key's name, like <CR>, or a
    // character. A name's modifiers are in tokenFor's order (C-, M-, D-,
    // S-), M- only after C- or before D-, and S- only before a key with a
    // name: a character has Shift in it (<C-K>). Ctrl+[ is <Esc>, so
    // <C-[> is no key.
    function keysIn(text) {
        return text.match(/<(?:(?:C-(?:M-)?(?:D-)?|M-D-|D-)?(?:S-)?(?:Esc|CR|Tab|Left|Right|Up|Down|Home|End|PageUp|PageDown|F(?:[1-9]|[12]\d|3[0-5]))|BS|Del|D-BS|(?!C-\[>)(?:C-(?:M-)?(?:D-)?|M-D-|D-)[!-=?-~])>|[\s\S]/gu) || [];
    }

    // Register text (a shortcut's macro) in parts, as { text, special }:
    // the name of a key (see macroKeys), or characters, which type
    // themselves. Koil colors the names.
    function keyParts(text) {
        const parts = [];
        for (const k of keysIn(text)) {
            const special = k.length > 1 && k[0] === "<";
            const last = parts[parts.length - 1];
            if (!special && last && !last.special)
                last.text += k;
            else
                parts.push({ text: k, special: special });
        }
        return parts;
    }

    // Keys written out (a shortcut's) as Koil shows them: Space as
    // "Space", apart from the keys around it, and the rest as written
    // (" gc" is "Space gc", "<C-k>" stays).
    function keysName(text) {
        let name = "";
        for (const k of keysIn(text))
            name += k === " " ? (name && !name.endsWith(" ") ? " " : "") + "Space " : k;
        return name.trim();
    }

    // What of vim's own the keys `text` (a shortcut's) take the place of,
    // as a shortcut comes first (see commandFor), as { keys, whole }: the
    // command of vim's they are or start with (x of xa, which then waits
    // for the a), or, if they're only the start of vim's commands (z,
    // which zz starts), themselves, which those start with (`whole`
    // false). Null if vim reads them as a bad command (gc).
    function vimCommandIn(text, visual) {
        const ks = macroKeys(text);
        for (let n = 1; n <= ks.length; n++) {
            const r = parse(ks.slice(0, n), visual, false, true);
            if (r.status === "ok")
                return { keys: ks.slice(0, n).join(""), whole: true };
            if (r.status === "bad")
                return null;
        }
        return ks.length ? { keys: ks.join(""), whole: false } : null;
    }

    function runMacro(reg, count) {
        if (reg === "@") {
            if (!lastMacro) {
                showError("E748: No previously used register");
                return;
            }
            reg = lastMacro;
        }
        lastMacro = reg;
        if (reg === ":") {
            chainedRuns = 0; // a command, not keys
            const list = history[":"];
            if (!list.length) {
                showError("E30: No previous command line");
                return;
            }
            const c = list[list.length - 1].trim();
            let n = 0;
            startTask((count > 1 ? count : "") + "@:", count, () => {
                runEx(c);
                return ++n < count;
            }, () => {});
            return;
        }
        const r = getRegister(reg);
        if (r)
            runKeys(r.keys || macroKeys(r.text), count, "@" + reg, null, true);
    }

    // Runs keys as a macro's, `count` times, called `label` on the status
    // line (see Runs): a register's (`macro`), a shortcut's, or :normal's
    // (`plain` for :normal!'s). With `each`, on each of its lines (see
    // runOnLines).
    function runKeys(ks, count, label, each, macro, plain) {
        if (!ks.length)
            return;
        if (typeahead.length >= maxMacroDepth || chainedRuns > maxMacroDepth) {
            chainedRuns = 0;
            showError("E223: recursive mapping");
            return;
        }
        // A macro run from a macro goes before the rest of that one.
        const frame = { keys: ks, next: 0, runs: count, each: each || null,
            macro: !!macro || typeahead.some(f => f.macro), plain: !!plain };
        typeahead.push(frame);
        if (!running)
            startRun(label, frame, count);
    }

    // Runs a shortcut (as `shortcuts` has them) from outside vim, as its
    // keys would: Koil's list of them runs one with a click, also one with
    // no keys. In visual mode if vim is in it and the shortcut is for it,
    // else in normal mode, which vim goes to first (see toNormal).
    function runShortcut(s) {
        chainedRuns = 0;
        batched(() => {
            if (isVisual && s.visual) {
                interrupt();
                forgetKeys();
            } else {
                toNormal();
            }
            runKeys(macroKeys(s.macro), 1, s.label);
        });
    }

    // The registers q records into that hold something, the named ones
    // first, as { name, keys }: their keys as a shortcut's macro has them,
    // like ":!ls<CR>".
    function macroList() {
        const list = [];
        for (const name of "abcdefghijklmnopqrstuvwxyz0123456789\"") {
            const r = registers[name];
            if (r && r.text)
                list.push({ name: name, keys: (r.keys || macroKeys(r.text)).join("") });
        }
        return list;
    }

    // @ and Q in visual mode, as Neovim's: the macro in `reg` runs on each
    // line that starts at `starts`, in turn, `count` times, from the line's
    // start, as :'<,'>normal @q does. What it leaves half done on a line is
    // ended (endHalfDone), and a command that fails stops it only on that
    // line (see macroFails). The lines left move with the edits, as the
    // marked lines do (see moveLineRuns), so one that adds or deletes lines
    // still goes to each line it was given (:normal goes by their numbers).
    // `@:` runs the last command line on each.
    function runOnLines(reg, starts, count) {
        if (reg === "@")
            reg = lastMacro;
        if (!reg) {
            showError("E748: No previously used register");
            return;
        }
        let ks;
        if (reg === ":") {
            const list = history[":"];
            if (!list.length) {
                showError("E30: No previous command line");
                return;
            }
            ks = [":"].concat(Array.from(list[list.length - 1].trim()), ["<CR>"]);
        } else {
            const r = getRegister(reg);
            ks = r ? r.keys || macroKeys(r.text) : [];
        }
        lastMacro = reg;
        runKeys(ks, count, "@" + reg, { starts: starts, count: count, total: starts.length, due: true }, true);
    }

    // Runs the next key of the macros running (see typeahead), or for one
    // on each line that's done with one (`due`), goes to its next line.
    function macroStep() {
        const f = typeahead[typeahead.length - 1], e = f.each;
        if (!e || !e.due) {
            macroKey = !!f.macro;
            plainKey = !!f.plain;
            try {
                runKey(nextMacroKey(), null);
            } finally {
                macroKey = false;
                plainKey = false;
            }
            return;
        }
        endHalfDone();
        if (task)
            return; // an insert's repeat, which goes first (see repeatInsert)
        if (!e.starts.length) {
            typeahead.pop();
            if (e.global)
                globalDone(e.global);
            return;
        }
        const t = bufferText();
        e.due = false;
        setCursor(clampNormal(t, Txt.lineStart(t, Math.min(e.starts.shift() + (e.shift || 0), t.length))));
        wantCol = Txt.column(t, cursor);
    }

    // Ends what keys left half done (a command line, an insert, a
    // selection, a command), as :normal ends it after each line.
    function endHalfDone() {
        closeCommandLine();
        if (confirming)
            confirmDone(confirming);
        if (mode !== "normal")
            runKey("<Esc>", null);
        forgetKeys();
    }

    // A command failed: as in vim, the macros running stop, but one on each
    // line (see runOnLines) stops only on its line, and goes on with the
    // next, as :normal does, with the macros it ran. Not a :normal without
    // a range (`whole`), which fails as a command, stopping what runs it.
    function macroFails() {
        failing = true;
        let i = typeahead.length - 1;
        while (i >= 0 && !(typeahead[i].each && !typeahead[i].each.whole))
            i--;
        if (i < 0) {
            typeahead = [];
            return;
        }
        typeahead.splice(i + 1);
        const f = typeahead[i];
        f.next = 0;
        f.runs = f.each.count;
        f.each.due = true;
    }

    // The lines that macros run on each line have yet to go to, `moved`
    // as an edit moves them (see movedMarks), one that ends at `end` and
    // makes the text `d` longer. One before them all (on the line it runs
    // on, as it goes on to the lines after) moves them all alike, so it
    // adds to their `shift` (see macroStep) instead: moving each one at
    // each edit, :%norm x took 9 s more at 20,000 lines.
    function moveLineRuns(moved, end, d) {
        for (const f of typeahead) {
            const e = f.each;
            if (!e || !e.starts.length)
                continue;
            const shift = e.shift || 0;
            if (e.starts[0] + shift > end) {
                e.shift = shift + d;
                continue;
            }
            e.starts = moved(shift ? e.starts.map(p => p + shift) : e.starts);
            e.shift = 0;
        }
    }

    // The next key of the macros running (see typeahead).
    function nextMacroKey() {
        const f = typeahead[typeahead.length - 1];
        const k = f.keys[f.next++];
        if (f.next === f.keys.length) {
            f.next = 0;
            // Gone before its last key runs, so a macro that runs itself
            // last (qa…@aq) doesn't stack up. One on each line goes on to
            // its next line once its last key ran (see macroStep).
            if (--f.runs === 0 && f.each) {
                f.runs = f.each.count;
                f.each.due = true;
            } else if (f.runs === 0) {
                typeahead.pop();
            }
        }
        return k;
    }

    // ---- Runs --------------------------------------------------------------
    // A macro (its keys, see typeahead) or a long command (its steps, see
    // startTask) runs in chunks (see runChunk), after each of which the
    // editor shows its edits, and the status line how far it is. Esc or
    // Ctrl-C stops it (see handleKey). A run is one undo step, as in vim.

    // Starts a run of `frame` (a macro's, run `runs` times) or `task`,
    // called `label` on the status line.
    function startRun(label, frame, runs) {
        running = { label: label, frame: frame, runs: runs };
        // Already, so the status line doesn't follow the cursor (see
        // main.qml), which in a long text takes a while each time.
        progress = label;
        nextDraw = 0; // shown after the first chunk
        runChunk();
    }

    // Runs a long command as calls to step(), each doing a part of it and
    // returning whether there's more, then finish() (also if it's stopped).
    // As a macro's keys, they run in chunks, and before a macro's next key,
    // if a macro runs it. `steps` is about how many there are, for the
    // progress. One that's done in the first chunk is done at once.
    function startTask(label, steps, step, finish) {
        task = { steps: steps, done: 0, step: step, finish: finish };
        if (!running)
            startRun(label, null, 0);
    }

    function stepTask() {
        const t = task;
        t.done++;
        if (!t.step()) {
            task = null;
            t.finish();
        }
    }

    // Runs the run's keys and steps for chunkTime ms, editing a copy of the
    // text (`batch`) rather than the editor, where each edit has Qt go over
    // all the text (10000@q with yyp<C-a> in q took minutes, without
    // returning to Qt to free the memory it took, which ran out). Then the
    // editor gets the chunk's edits as one, and the next chunk runs once Qt
    // has drawn it and handled the keys typed meanwhile.
    function runChunk() {
        if (!running)
            return;
        const start = Date.now();
        if (drawStart) {
            nextDraw = start + Math.max(drawEvery, 4 * (start - drawStart));
            drawStart = 0;
        }
        inChunk = true;
        // A key's batch, if the key started the run (see batched).
        const own = !batch;
        if (own)
            batch = newBatch();
        try {
            while ((task || typeahead.length) && !waiting) {
                if (task)
                    stepTask();
                else
                    macroStep();
                if (Date.now() - start >= chunkTime)
                    break;
            }
        } catch (e) {
            // A bug: not the rest of it.
            typeahead = [];
            task = null;
            throw e;
        } finally {
            flush();
            if (own)
                batch = null;
            inChunk = false;
            if ((task || typeahead.length) && waiting) {
                progress = progressLabel(); // and on once it's done (endWait)
            } else if (task || typeahead.length) {
                progress = progressLabel();
                const now = Date.now(), draw = now >= nextDraw;
                if (draw)
                    drawStart = now;
                chunkTimer.interval = draw ? drawTime : 0;
                chunkTimer.start();
            } else {
                endRun();
            }
        }
    }

    // How far the run is, for the status line: "@q 34%", "5000u 34%", or
    // only "@q" once it's running a macro it ran last.
    function progressLabel() {
        const r = running, f = r.frame;
        if (!f)
            return task ? r.label + " " + Math.floor(100 * task.done / task.steps) + "%" : r.label;
        if (typeahead[0] !== f)
            return r.label;
        if (f.each) {
            const e = f.each, done = e.total - e.starts.length - (e.due ? 0 : 1);
            return r.label + " " + Math.floor(100 * Math.max(0, done) / e.total) + "%";
        }
        const done = (r.runs - f.runs) * f.keys.length + f.next;
        return r.label + " " + Math.floor(100 * done / (r.runs * f.keys.length)) + "%";
    }

    // The run ended: its keys and steps ran out, one failed, or it was
    // stopped.
    function endRun() {
        chunkTimer.stop();
        drawStart = 0;
        typeahead = [];
        if (task) {
            const t = task;
            task = null;
            t.finish();
        }
        running = null;
        progress = "";
        settleCursors();
        if (!inserting)
            commitChange();
    }

    // What vim waited for is done (see waiting). A run that waited for it
    // goes on, unless it's `stopped`. `done`, if given, shows what it did
    // first (:_!'s output, in the scratchpad), as a step of the run, which
    // goes on from there rather than being interrupted by it.
    function endWait(stopped, done) {
        waiting = "";
        if (done) {
            const was = inChunk;
            inChunk = true;
            try {
                done();
            } finally {
                inChunk = was;
            }
        }
        if (running && stopped)
            stopRun();
        else if (running)
            runChunk();
    }

    // Also drops what a macro left half typed (a command, a command line).
    function stopRun() {
        endRun();
        closeCommandLine();
        forgetKeys();
        showMessage("Interrupted");
    }

    // Called first by what changes the text or moves vim from outside (a
    // click, the find bar, main.qml): a run going on then, between its
    // chunks, would go on from somewhere else, so it stops, and so do a
    // :s's questions, whose matches would move (what it replaced stays).
    function interrupt() {
        if (running && !inChunk)
            stopRun();
        if (confirming) {
            confirming = null;
            commitChange();
            showMessage("");
        }
    }

    // ---- Batches -----------------------------------------------------------
    // While a key or a chunk of a run runs, vim edits a copy of the text
    // (`batch`), and the editor gets the edits as one after it (flush): a
    // command that edits in many places (a block's lines, at many cursors)
    // made an edit each, and each has Qt go over all the text.

    // A batch of the editor as it is.
    function newBatch() {
        const t = editorText();
        level = "";
        return { text: t, cursor: cursor, anchor: anchor, mode: mode, same: unchanged(t), touched: false };
    }

    // Runs fn (a key) in a batch.
    function batched(fn) {
        if (batch)
            return fn();
        batch = newBatch();
        try {
            return fn();
        } finally {
            flush();
            batch = null;
        }
    }

    // Runs fn, which emits a signal main.qml handles by reading or changing
    // the editor, with the editor up to date.
    function outside(fn) {
        if (!batch) {
            fn();
            return;
        }
        flush();
        batch = null;
        try {
            fn();
        } finally {
            batch = newBatch();
        }
    }

    // Gives the editor the text vim edited in its place, as one edit, and
    // vim's mode and cursor (or selection), as setMode and setCursor would
    // have: the edit doesn't scroll (it moves the editor's cursor), but the
    // cursor does, as Qt does it, with room beside it (showColumn), and a
    // new mode as setMode does. So does an edit, which may have moved the
    // editor's cursor to where vim's goes, so that setting it there doesn't
    // scroll (deleting up to the text's start from below left the view on
    // what had been below). If none of them changed, the view stays where
    // it is, even if the mouse scrolled the cursor out of it.
    function flush() {
        // The view reads `hidden` (see hiddenPending).
        settleHidden();
        // Compared only where vim edited it (see unchanged): `!==` hashes
        // all of two texts that aren't the same string.
        const b = batch, old = editorText(), d = diff(old, b.text, [], [], b.same), edited = !!d;
        if (!edited && b.cursor === cursor && b.anchor === anchor && b.mode === mode) {
            // What was typed in place of a selection was the same text (a
            // line break by Enter): it isn't selected any more, or the next
            // key would replace it.
            if (b.touched && mode === "insert") {
                syncing = true;
                editor.deselect();
                syncing = false;
            }
            return;
        }
        batch = null;
        const view = flickable && { x: flickable.contentX, y: flickable.contentY };
        // Where the view was, as far as the text still reaches: put back
        // past the end of a shorter text, it showed nothing.
        const restore = () => {
            if (view) {
                flickable.contentX = Math.min(view.x, maxScrollX());
                flickable.contentY = Math.min(view.y, maxScroll());
            }
        };
        syncing = true;
        if (edited) {
            const inserted = b.text.slice(d.start, d.end2);
            // The editor's text will be vim's (see Txt.asEdited), so it
            // can take vim's string (Editor.qml's `latest`), which V4 then
            // needn't make of the pieces again (a long text took tens of
            // milliseconds).
            const latest = editor.latest;
            if (latest)
                latest.expected = b.text;
            editing = true;
            replaceInEditor(d.start, d.end1, inserted);
            editing = false;
            if (editor.latest)
                editor.latest.expected = null;
        }
        const newMode = b.mode !== mode;
        if (!newMode)
            restore();
        editor.readOnly = mode !== "insert";
        if (isVisual)
            updateSelection();
        else
            editor.cursorPosition = Math.min(cursor, editor.length);
        if (newMode)
            restore();
        if (newMode || edited)
            showCursor();
        else if (b.cursor !== cursor)
            showColumn();
        syncing = false;
        b.text = editorText();
        b.same = unchanged(b.text);
        b.touched = false;
        b.cursor = cursor;
        b.anchor = anchor;
        b.mode = mode;
        if (tracking())
            trackedText = b.text;
        batch = b;
    }

    // ---- Editing primitives ----------------------------------------------

    // The text of the buffer vim edits: the editor's, or during a key or a
    // chunk of a run, the copy vim edits in its place (see Batches).
    function bufferText() {
        return batch ? batch.text : editorText();
    }

    // The editor's text: as one string a change, if the editor keeps one
    // (Editor.qml's `latest`), as V4 compares strings by hashing all of
    // both, unless they're the same one, else as Qt gives it.
    function editorText() {
        const latest = editor.latest;
        return latest ? latest.text : editor.text;
    }

    // How much of `t` is still the same at its start and at its end, as
    // { prefix, suffix }, for diff: all of it, until replaceRange edits it.
    // A batch and a change keep one, so their diffs don't go through all
    // of a long text (each took milliseconds a megabyte, twice a key).
    function unchanged(t) {
        return { prefix: t.length, suffix: t.length };
    }

    // `entries` are the hidden-text entries for `text`, if it has any.
    function replaceRange(start, end, text, entries) {
        if (refusesChange())
            return;
        // As the editor will have it: what puts text in made it so (see
        // getRegister), as where it ends then is known, but were it not,
        // all the hidden text after it would be on other lines.
        text = Txt.asEdited(text, keepsNbsp);
        // A space is as long as a line break, so positions stay right.
        if (singleLine)
            text = text.replace(/\n/g, " ");
        const old = bufferText(), length = old.length;
        for (const same of [batch && batch.same, change && change.same]) {
            if (same) {
                same.prefix = Math.min(same.prefix, start);
                same.suffix = Math.min(same.suffix, length - end);
            }
        }
        if (batch) {
            const t = batch.text;
            batch.text = t.slice(0, start) + text + t.slice(end);
            batch.touched = true;
            Txt.carryLines(t, batch.text, start, end, text);
        } else {
            syncing = true;
            editing = true;
            replaceInEditor(start, end, text);
            editing = false;
            syncing = false;
        }
        followEdit(old, start, end, text, entries || []);
        if (!batch && tracking())
            trackedText = editorText();
    }

    // Replaces [start, end) of the editor's text with `text`: as one edit
    // if the editor can (Editor.qml's), else as its remove and its insert,
    // two changes, between which QML has the text made again (all of a
    // long one).
    function replaceInEditor(start, end, text) {
        columnOld = true;
        if (editor.replace) {
            editor.replace(start, end, text);
            return;
        }
        if (end > start)
            editor.remove(start, end);
        if (text)
            editor.insert(start, text);
    }

    // Whether the editor's own edits must be followed (see trackEdit): they
    // move the hidden text, the extra cursors, the marked lines, the pairs
    // to close and the find bar's scope.
    function tracking() {
        return hidden.length > 0 || cursors.length > 0 || marked.length > 0 || pairs.length > 0 || findScope !== null;
    }

    function setMode(m) {
        const wasVisual = isVisual;
        mode = m;
        // Out of visual mode, the extra selections are cursors again, at
        // their ends (see Multiple selections). They all have anchors or
        // none do, so after the first edit at each, one at a time (see
        // atEveryCursor), the others don't go over them again.
        if (wasVisual && !isVisual && cursors.length && cursors[0].anchor !== undefined)
            cursors = cursors.map(pointOf);
        if (batch)
            return; // the editor gets it after the chunk (see flush)
        syncing = true;
        // Changing readOnly makes the editor scroll to where the cursor used
        // to be, then setting the cursor puts its line at the top. Keep the
        // view instead, and only scroll if the cursor is out of it.
        const view = flickable && { x: flickable.contentX, y: flickable.contentY };
        // Read-only outside insert mode, so macOS doesn't turn held keys into
        // the accent picker and nothing but vim edits the text.
        editor.readOnly = m !== "insert";
        if (wasVisual && !isVisual)
            editor.deselect();
        if (!isVisual)
            editor.cursorPosition = Math.min(cursor, bufferText().length);
        if (view) {
            flickable.contentX = view.x;
            flickable.contentY = view.y;
            showCursor();
        }
        syncing = false;
    }

    // Never in a line's prefix (see Prefixes).
    function setCursor(p) {
        cursor = outOfPrefix(bufferText(), p);
        if (batch)
            return; // as setMode
        syncing = true;
        if (isVisual)
            updateSelection();
        else
            editor.cursorPosition = cursor;
        syncing = false;
        showColumn();
    }

    function updateSelection() {
        const t = bufferText();
        const n = t.length;
        if (mode === "visualBlock") {
            // The editor's selection can't be a block: the view draws it.
            editor.deselect();
            editor.cursorPosition = Math.min(cursor, n);
        } else {
            const r = selectedRange(t, mode, anchor, cursor);
            if (cursor >= anchor)
                editor.select(r.start, r.end);
            else
                editor.select(r.end, r.start);
        }
    }

    // What visual mode `m` (not a block) selects of t from a to c, as {
    // start, end }: the characters, both included, or the lines.
    function selectedRange(t, m, a, c) {
        if (m === "visualLine") {
            return { start: Txt.lineStart(t, Math.min(a, c)),
                end: Math.min(Txt.lineEnd(t, Math.max(a, c)) + 1, t.length) };
        }
        return { start: Math.min(a, c), end: Txt.charEnd(t, Math.max(a, c)) };
    }

    // ---- Undo ------------------------------------------------------------
    // Each change (a normal-mode command, everything typed in one insert, or
    // a macro run) is stored as the span it replaced, found by diffing the
    // text around it.

    function beginChange() {
        if (!change) {
            settleHidden();
            const t = bufferText();
            change = { before: t, hidden: hidden, cursor: cursor, same: unchanged(t) };
        }
    }

    // During a run, its changes add up to one, which only ends with it,
    // unless `force` (to undo, or leave the buffer).
    function commitChange(force) {
        if (!change || running && !force)
            return;
        settleHidden();
        const before = change.before, after = bufferText();
        const typing = visualBehind !== null;
        catchUpVisual(after);
        if (typing && inserting && !tracking())
            visualBehind = after; // more is typed, after the cursor moved
        const c = change.cursor, bh = change.hidden, same = change.same, base = change.base, visual = change.visual;
        const ends = change.ends;
        change = null;
        const d = diff(before, after, bh, hidden, same);
        if (!d) {
            if (base !== undefined)
                setBase(base);
            return;
        }
        const s = d.start, e1 = d.end1, e2 = d.end2;
        undoStack.push({ start: s, removed: own(before.slice(s, e1)), inserted: own(after.slice(s, e2)),
            removedHidden: hiddenIn(bh, s, e1), insertedHidden: hiddenIn(hidden, s, e2), cursor: c, base: base,
            visual: visual, ends: ends });
        redoStack = [];
    }

    // What setBase said last of the text as it is, wherever undo and redo
    // have it: each step keeps what it said after it (its `base`). For the
    // app to go back to something of its own with the text: Koil's listing
    // was read with other changes pending in other listings (see koilAtText
    // in main.qml).
    function base() {
        return change && change.base !== undefined ? change.base : baseOf(undoStack, firstBase);
    }

    // The same for an undo stack of a buffer whose firstBase is `first`.
    function baseOf(stack, first) {
        for (let k = stack.length - 1; k >= 0; k--) {
            if (stack[k].base !== undefined)
                return stack[k].base;
        }
        return first;
    }

    // Leaves nothing to undo: an edit of Koil's that isn't the user's (the
    // listing sorted by sizes counted since).
    function forgetSteps() {
        commitChange(true);
        undoStack = [];
    }

    function setBase(n) {
        if (base() === n)
            return;
        // In a run, whose change goes on (see commitChange).
        if (change)
            change.base = n;
        else if (undoStack.length)
            undoStack[undoStack.length - 1].base = n;
        else
            firstBase = n;
    }

    // `state` (leaveBuffer's) with `n` set so in it.
    function withBase(state, n) {
        const stack = state.undoStack || [];
        if (baseOf(stack, state.base || 0) === n)
            return state;
        return Object.assign({}, state, stack.length
            ? { undoStack: stack.slice(0, -1).concat([Object.assign({}, stack[stack.length - 1], { base: n })]) }
            : { base: n });
    }

    // s as a string of its own. V4 keeps the whole string a slice was cut
    // from until the slice is read (here by charCodeAt), so each undo step
    // and register kept a copy of all the text.
    function own(s) {
        s.charCodeAt(0);
        return s;
    }

    // u, `count` times, as a long command (see startTask): each step is an
    // edit, which can be anywhere. Ctrl-R if `redoing`.
    function undo(count, redoing) {
        commitChange(true);
        let last = null, n = 0;
        // Read at each step, as the stacks are replaced (see mergeEdits).
        const from = () => redoing ? redoStack : undoStack, to = () => redoing ? undoStack : redoStack;
        // Before a step goes to the other stack without its edit.
        if (from().length && refusesChange())
            return;
        startTask((count > 1 ? count : "") + (redoing ? "^R" : "u"), count, () => {
            if (!from().length)
                return false;
            last = from().pop();
            if (redoing)
                replaceRange(last.start, last.start + last.removed.length, last.inserted, last.insertedHidden);
            else
                replaceRange(last.start, last.start + last.inserted.length, last.removed, last.removedHidden);
            if (last.ends)
                fileFormat = redoing ? last.ends.after : last.ends.before;
            // As vim's, what gv selects is as it was then.
            if (!redoing && last.visual && lastVisual && lastVisual.mode !== "marked")
                lastVisual = last.visual;
            to().push(last);
            return ++n < count && from().length > 0;
        }, () => {
            if (!last) {
                showMessage(redoing ? "Already at newest change" : "Already at oldest change");
                if (!redoing)
                    outside(() => nothingToUndo());
                return;
            }
            // Redone, on an inserted line rather than the end of the line above it.
            const p = redoing ? last.start + (last.inserted[0] === "\n" ? 1 : 0)
                : Math.min(last.cursor, bufferText().length);
            setCursor(mode === "normal" ? clampNormal(bufferText(), p) : p);
            wantCol = Txt.column(bufferText(), cursor);
        });
    }

    // ---- Registers -------------------------------------------------------

    // `entries` are the hidden-text entries for `text`, if it has any. A
    // blockwise register holds a visual block, one line of it per line.
    // With no name, a yank goes in "0, and what a change deletes in "-. If
    // that's over lines (or by a `regOne` motion), it goes in "1 instead,
    // the older ones moving up to "9, also when it has a name.
    function setRegister(name, text, linewise, isYank, entries, blockwise, regOne) {
        if (name === "_" || readOnlyRegisters.includes(name))
            return;
        entries = entries || [];
        blockwise = !!blockwise;
        // The clipboard registers are separate: writing them leaves the
        // unnamed register (what plain "p" pastes) alone. Other apps get the
        // text as shown, icons and all; Koil gets the hidden texts back from
        // its own data.
        if (name === "+" || name === "*") {
            if (clipboard)
                clipboard.setClipboardText(text, entries.length || blockwise
                    ? JSON.stringify({ text: text, hidden: entries, block: blockwise, session: clipboardSession }) : "");
            return;
        }
        const entry = { text: own(text), linewise: linewise, hidden: entries, blockwise: blockwise };
        let all = entry; // with what an uppercase name's had
        if (name && /^[A-Z]$/.test(name)) {
            const key = name.toLowerCase();
            const old = registers[key];
            if (old) {
                const sep = linewise && !old.linewise ? "\n" : "";
                all = { text: own(old.text + sep + text), linewise: linewise || old.linewise, blockwise: blockwise,
                    hidden: old.hidden.concat(shifted(entries, old.text.length + sep.length)) };
            }
            registers[key] = all;
        } else if (name && name !== "\"") {
            registers[name] = entry;
        } else if (isYank) {
            registers["0"] = entry;
        }
        if (!isYank) {
            const small = !linewise && !text.includes("\n");
            if (!small || regOne) {
                for (let i = 9; i > 1; i--)
                    registers[i] = registers[i - 1];
                registers["1"] = entry;
            }
            if (small && (!name || name === "\""))
                registers["-"] = entry;
        }
        registers["\""] = all;
    }

    // Why "! holds nothing, after a command that wrote too much to keep, or
    // what isn't text, by what lastOutput gives; "" if it holds it.
    function outputMissing(o) {
        return o?.tooLong ? "The output was too long to keep: run it with " + Txt.key(":_!")
            : o?.binary ? "The output was binary data, not text" : "";
    }

    // What register `name` holds, or null. `name` can also be what one
    // holds itself, which is then what's pasted (see putRegisters).
    function getRegister(name, quiet) {
        if (name && typeof name === "object")
            return name;
        // All of it (as :_! puts it, not only what the box showed), in
        // place of a part, which would be taken for all of it: a line as
        // characters (a hash, pasted in a line), more as lines. Unless it
        // was too long to keep, which is said, but not by :reg (`quiet`).
        if (name === "!") {
            const o = lastOutput ? lastOutput() : {};
            if (outputMissing(o) && !quiet)
                showError(outputMissing(o));
            if (!o.text)
                return null;
            const lines = o.text.includes("\n");
            return { text: lines ? o.text + "\n" : o.text, linewise: lines, hidden: [] };
        }
        if (name === "+" || name === "*") {
            if (!clipboard)
                return null;
            // What the browser gave (see asyncClipboard), unless it's what
            // Koil copied last, whose data has its entries.
            const fresh = freshClipboard;
            const others = s => {
                s = Txt.asEdited(s, keepsNbsp);
                return s ? { text: s, linewise: s.endsWith("\n"), hidden: [] } : null;
            };
            if (fresh && fresh.ok && fresh.text !== clipboard.clipboardText())
                return others(fresh.text);
            try {
                const d = JSON.parse(clipboard.clipboardData() || "null");
                if (d && typeof d.text === "string" && validHidden(d.text, d.hidden))
                    return { text: d.text, linewise: !d.block && d.text.endsWith("\n"),
                        hidden: shifted(d.hidden.filter(h => d.session === clipboardSession || h.text.startsWith("zip:")), 0),
                        blockwise: !!d.block };
            } catch (e) {
                // not ours after all: use the text
            }
            return others(clipboard.clipboardText());
        }
        if (readOnlyRegisters.includes(name)) {
            const commands = history[":"];
            const s = name === "." ? lastInsert : name === "/" ? (lastSearch ? lastSearch.pattern : "")
                : name === ":" ? (commands.length ? commands[commands.length - 1] : "") : fileName;
            return s ? { text: s, linewise: false, hidden: [] } : null;
        }
        return registers[(name || "\"").toLowerCase()] || null;
    }

    // :reg lists the registers that hold something (those in `names`, if
    // it isn't blank), in vim's order, as `{ name, type, lines, more }`
    // each: { name: "0", type: "l", lines: ["one", "two"], more: 0 }. The
    // type is c (characters), l (lines) or b (a block). `lines` are its
    // text's lines as shown, the first `registerLines` of them (one more,
    // if that's all of them), and `more` how many it has after those, as
    // a register can hold all of a long file: each cut off if it's long,
    // with a tab as spaces to its tab stop, as the editor shows it (every
    // `registerTab` columns, native.cpp's tabColumns), and its other
    // control characters written like ^M. Lines don't show the line break
    // they end with, so characters that end with one show it (^J). The
    // clipboard is listed once, as "+, which "* names too: they're the
    // same here.
    readonly property int registerLines: 5
    readonly property int registerTab: 4
    function registerList(names) {
        const all = "\"0123456789abcdefghijklmnopqrstuvwxyz-+.:%/!";
        const wanted = names.replace(/\s/g, "").toLowerCase().replace(/\*/g, "+");
        const max = 300;
        const rows = [];
        for (const name of all) {
            if (wanted && !wanted.includes(name))
                continue;
            const r = getRegister(name, true);
            if (!r || !r.text)
                continue;
            const text = r.text, ends = text.endsWith("\n"), end = ends ? text.length - 1 : text.length;
            const shown = line => line.split("\t").map(part => part.replace(/[\x00-\x1f\x7f\ufdd2]/g,
                ch => "^" + (ch === "\x7f" ? "?" : ch === "\ufdd2" ? "M" : String.fromCharCode(ch.charCodeAt(0) + 64))))
                .reduce((before, part) => before + " ".repeat(registerTab - before.length % registerTab) + part);
            const lines = [];
            let count = 0;
            for (let at = 0; ; count++) {
                let stop = text.indexOf("\n", at);
                if (stop < 0 || stop > end)
                    stop = end;
                if (lines.length <= registerLines) {
                    const cut = stop - at > max;
                    const line = shown(text.slice(at, cut ? Txt.charStart(text, at + max) : stop));
                    lines.push(cut ? line + "…" : line);
                }
                if (stop >= end)
                    break;
                at = stop + 1;
            }
            count += 1;
            if (count > registerLines + 1)
                lines.length = registerLines;
            else if (ends && !r.linewise)
                lines[lines.length - 1] += "^J";
            rows.push({ name: name, type: r.blockwise ? "b" : r.linewise ? "l" : "c", lines: lines,
                more: count - lines.length });
        }
        return rows;
    }

    // :reg: Koil lists the registers `names` (see registerList) to pick
    // from, if any holds something.
    function showRegisters(names) {
        if (registerList(names).length)
            registersRequested(names);
        else
            showMessage(names.trim() ? "Nothing in those registers" : "Nothing in the registers");
    }

    // Pastes the registers `names` after the cursor, as p does, from
    // normal mode, which it goes to first (the pick of :reg's list).
    // Several are pasted as one, each after the one before, joined as
    // appending to a register joins them ("Ayy): as lines if any of them
    // is, with one that isn't on a line of its own.
    function putRegisters(names) {
        let joined = null;
        for (const name of names) {
            const r = getRegister(name);
            if (!r || !r.text)
                continue;
            if (!joined) {
                joined = { text: r.text, linewise: !!r.linewise, hidden: r.hidden, blockwise: !!r.blockwise };
                continue;
            }
            const sep = r.linewise && !joined.linewise ? "\n" : "";
            joined = { text: own(joined.text + sep + r.text), linewise: joined.linewise || !!r.linewise,
                hidden: joined.hidden.concat(shifted(r.hidden, joined.text.length + sep.length)), blockwise: false };
        }
        if (!joined)
            return;
        // Lines end with a line break, also after characters put last.
        if (joined.linewise && !joined.text.endsWith("\n"))
            joined.text = own(joined.text + "\n");
        // One alone by its name, so . reads it again, as after "ap.
        batched(() => {
            toNormal();
            execute({ reg: names.length === 1 ? names[0] : joined, count: 0, action: "p" });
        });
    }

    // Empties the registers `names`, so they hold nothing (the clipboard
    // too, for "+ or "*), and gives those it can't, which vim fills itself
    // (see readOnlyRegisters). Set to null, not deleted (see CLAUDE.md on
    // a var property's keys). bringBackRegisters takes it back.
    function clearRegisters(names) {
        const kept = [], cleared = [];
        for (const name of names) {
            if (readOnlyRegisters.includes(name)) {
                kept.push(name);
                continue;
            }
            const held = getRegister(name, true);
            if (held?.text)
                cleared.push({ name: name, held: held });
            if (name === "+" || name === "*")
                clipboard?.setClipboardText("", "");
            else
                registers[name] = null;
        }
        if (cleared.length)
            clearedRegisters = clearedRegisters.concat([cleared]);
        return kept;
    }

    // Puts back what the last clearRegisters emptied (again, the one
    // before it), and gives { back, not }: the registers it did, and those
    // that hold something else since, which they keep. Null if there's
    // nothing to put back.
    function bringBackRegisters() {
        const last = clearedRegisters[clearedRegisters.length - 1];
        if (!last)
            return null;
        clearedRegisters = clearedRegisters.slice(0, -1);
        const done = { back: [], not: [] };
        for (const r of last) {
            if (getRegister(r.name, true)?.text) {
                done.not.push(r.name);
                continue;
            }
            if (r.name === "+" || r.name === "*")
                setRegister(r.name, r.held.text, r.held.linewise, false, r.held.hidden, r.held.blockwise);
            else
                registers[r.name] = r.held;
            done.back.push(r.name);
        }
        return done;
    }

    // `deleting` for the text a change deletes.
    // One that deletes nothing leaves the registers as they are.
    function yank(t, range, reg, deleting) {
        if (deleting && (!t.length || !range.linewise && range.end <= range.start))
            return;
        setRegister(reg, rangeText(t, range), range.linewise, !deleting, hiddenIn(hidden, range.start, range.end), false,
            range.regOne);
        if (!deleting)
            flashYank(reg, [{ start: range.start, end: range.end }]);
    }

    // Shows what a yank into `reg` took, `spans` of the text (see
    // `yanked`), for a moment, with what yanks at the other cursors took
    // in the same key (its batch is marked). Not into "_, which takes
    // nothing, nor in a macro, as Neovim's on_yank doesn't (a shortcut's
    // keys are a mapping's).
    function flashYank(reg, spans) {
        if (reg === "_" || macroKey)
            return;
        const all = sortedBy(yanked && batch && batch.yanked ? yanked.concat(spans) : spans, s => s.start);
        const list = [];
        for (const s of all) {
            const last = list[list.length - 1];
            if (last && s.start <= last.end)
                last.end = Math.max(last.end, s.end);
            else
                list.push({ start: s.start, end: s.end });
        }
        yanked = list;
        if (batch)
            batch.yanked = true;
        yankTimer.restart();
    }

    function deleteRange(t, range, reg) {
        // The last line has no line break: take the one before it.
        const cut = range.linewise ? { start: range.last ? Math.max(0, range.start - 1) : range.start, end: range.end }
            : withPrefixes(t, range, false);
        const s = cut.start;
        if (!t.length) // not `t === ""`, which hashes a long text
            return; // nor an empty line, for its register
        setRegister(reg, rangeText(t, range), range.linewise, false, hiddenIn(hidden, range.start, range.end), false,
            range.regOne);
        replaceRange(s, cut.end, "");
        const nt = bufferText();
        if (range.linewise && !range.adjusted)
            toLine(nt, Math.min(s, nt.length));
        else
            setCursor(clampNormal(nt, range.linewise ? firstNonBlank(nt, s) : s));
    }

    function paste(reg, after, count) {
        const r = registerToPaste(reg);
        if (!r)
            return;
        const t = bufferText();
        const p = cursor;
        // More than two new lines are told, as y's and d's are (vim's
        // 'report').
        const more = n => {
            if (n > 2)
                showMessage(n + " more lines");
        };
        if (r.blockwise) {
            const line = Txt.lineOf(t, p), had = Txt.countLines(t);
            const col = Txt.column(t, p) + (after && p < Txt.lineEnd(t, p) ? 1 : 0);
            putBlock(r, line, col, count);
            const nt = bufferText();
            const ls = Txt.lineToPos(nt, line);
            setCursor(clampNormal(nt, Txt.advance(nt, ls, col, Txt.lineEnd(nt, ls))));
            more(Txt.countLines(nt) - had);
            return;
        }
        let entries = repeated(r.hidden, r.text.length, count);
        if (r.linewise) {
            let body = r.text.repeat(count), down = 0;
            let at;
            if (!after) {
                at = Txt.lineStart(t, p);
            } else {
                const le = Txt.lineEnd(t, p);
                if (le < t.length) {
                    at = le + 1;
                } else {
                    at = t.length;
                    body = "\n" + body.slice(0, -1);
                    entries = shifted(entries, 1);
                    down = 1;
                }
            }
            const x = prefixLines(at, at, body, entries);
            replaceRange(at, at, x.text, x.entries);
            const nt = bufferText();
            setCursor(clampNormal(nt, firstNonBlank(nt, at + down)));
            more(Txt.lineBreaks(x.text, 0, x.text.length).length);
        } else {
            const at = after && p < Txt.lineEnd(t, p) ? Txt.charEnd(t, p) : p;
            const x = prefixLines(at, at, r.text.repeat(count), entries);
            replaceRange(at, at, x.text, x.entries);
            setCursor(clampNormal(bufferText(), pastedCursor(bufferText(), at, x.text)));
            more(Txt.lineBreaks(x.text, 0, x.text.length).length);
        }
    }

    // Where p and P leave the cursor in u, after `text` put at `at`: on its
    // last character, or if it's over lines, as vim's, on its first.
    function pastedCursor(u, at, text) {
        return text.includes("\n") ? at : Txt.charStart(u, at + Math.max(text.length - 1, 0));
    }

    // Cmd+V in insert mode: pastes `r` at every cursor, or in Koil's
    // listing, lines with an entry's icon (see pastesLines) above the
    // cursor's line, as a copied line pastes in VS Code.
    function insertPaste(r) {
        if (pastesLines(r)) {
            const text = r.text.endsWith("\n") ? r.text : r.text + "\n";
            setCursor(editAll(p => {
                const ls = Txt.lineStart(bufferText(), p);
                const x = prefixLines(ls, ls, text, r.hidden);
                replaceRange(ls, ls, x.text, x.entries);
                return p + x.text.length;
            }));
            return;
        }
        const s = editor.selectionStart, e = editor.selectionEnd;
        const put = (from, to) => {
            const x = prefixLines(from, to, r.text, r.hidden);
            replaceRange(from, to, x.text, x.entries);
            return from + x.text.length;
        };
        setCursor(cursors.length ? editAll(p => put(p, p)) : put(s, e));
    }

    // The clipboard as it pastes: in Koil's listing, files copied in
    // another app are lines that copy them (see clipboardFiles).
    function clipboardToPaste() {
        const files = clipboardFiles ? clipboardFiles() : null;
        return files === null ? getRegister("+") : files || null;
    }

    // The clipboard as Cmd+Option+V pastes it: lines that move their entries
    // here (see moveLines), and anything else as it is.
    function clipboardToMove() {
        const r = registerToPaste("+");
        return r && r.linewise ? moveLines(r) : r;
    }

    // Register `reg` (see getRegister) as it pastes: in Koil's listing,
    // text that starts with an entry's icon pastes as lines, and so do
    // files on the clipboard.
    function registerToPaste(reg) {
        const r = reg === "+" || reg === "*" ? clipboardToPaste() : getRegister(reg);
        if (!r || r.linewise || !pastesLines(r))
            return r;
        return { text: r.text.endsWith("\n") ? r.text : r.text + "\n", linewise: true, hidden: r.hidden, blockwise: false };
    }

    // Whether register `r` starts with a prefix that has an icon (an ID's,
    // or a Nerd Font one), in Koil's listing: its icon goes first on a
    // line, so it pastes as lines.
    function pastesLines(r) {
        return linePrefixes && !r.blockwise && r.text[0] !== " "
            && prefixLength(r.text, 0, q => r.hidden.some(h => h.at === q)) > 0;
    }

    // ---- Hidden text -------------------------------------------------------
    // An icon (one character, like a file's icon in Koil's listing, whose ID
    // it hides) can hide some text: the document holds the plain icon, and
    // the text is kept beside it in `hidden`, a list of { at, icon, text }
    // sorted by position. Only the text the editor is given has them (see
    // reset and replaceText); the user can't make new ones, and an icon
    // without an entry is a plain character. Every edit shifts the list:
    // vim's own in replaceRange, the editor's (typing in insert mode) by
    // diffing the text. Registers, undo steps and the clipboard carry the
    // entries for the text they hold (with `at` from its start), so an icon
    // yanks, pastes and undoes like any character. Files get the plain icon.

    // Replaced, never changed in place, so a copy of the reference is a
    // snapshot, once it's settled (see hiddenPending).
    property var hidden: []
    // While a key or a chunk of a run edits (see Batches): how far the
    // entries of `hidden` (`list`, while it's that one) from `from` on are
    // behind, as { list, from, shift }, or null. An edit moves all the
    // entries after it, so moving each one made :%norm and macros on many
    // lines of the listing take time in proportion to its lines at each
    // edit (25 s of :%norm x's 39 s at 20,000 lines): an edit in a batch
    // instead moves this shift to start after it (see shiftHidden), and
    // the entries between where it started and there, which for edits line
    // after line are one or two. The positions are read through entryAt
    // (firstAt, hiddenIn, hiddenAt), and what keeps or goes through the
    // list settles it first (settleHidden): a change's snapshot, flush,
    // leaving the buffer, :s's preview.
    property var hiddenPending: null
    // The list shiftHidden made for `hidden` in this batch, which nothing
    // else has kept (settleHidden ends that), so the edits after it change
    // it in place: a new list at each edit took 10 s of :%norm x at 20,000
    // lines. Its entries are replaced, never changed, as a list kept
    // before it has them.
    property var hiddenOwned: null
    // The text `hidden` and `cursors` match, to diff the editor's own edits
    // against.
    property string trackedText: ""
    property bool editing: false
    readonly property Connections editorEdits: Connections {
        target: vim.editor

        function onTextChanged() {
            // The editor's own edit (typing), which replaceRange doesn't
            // see: the change may differ anywhere (or its colors changed).
            if (!vim.editing && vim.change)
                vim.change.same = null;
            vim.trackEdit();
        }
    }

    // The entries of `list` whose icon is in [start, end), from start.
    function hiddenIn(list, start, end) {
        const r = [];
        for (let i = firstAt(list, start), at; i < list.length && (at = entryAt(list, i)) < end; i++) {
            const h = list[i];
            if (at + h.icon.length <= end)
                r.push({ at: at - start, icon: h.icon, text: h.text });
        }
        return r;
    }

    // Where the icon of list[i] is: its `at`, but for `hidden` while
    // hiddenPending has it behind.
    function entryAt(list, i) {
        const p = hiddenPending;
        return p && i >= p.from && list === p.list ? list[i].at + p.shift : list[i].at;
    }

    // The index of the first entry of `list` at p or after it (or its
    // length). Entries are sorted, so with thousands of them (a long
    // listing) edits look them up rather than going over them all.
    function firstAt(list, p) {
        return Txt.partition(0, list.length, i => entryAt(list, i) < p);
    }

    function shifted(list, by) {
        return list.map(h => ({ at: h.at + by, icon: h.icon, text: h.text }));
    }

    // `list` for text repeated `count` times. Pushed, not concatenated,
    // which copies all of it each time (8000p of a listing line took a
    // second).
    function repeated(list, length, count) {
        const r = [];
        for (let i = 0; i < count; i++) {
            for (const h of shifted(list, i * length))
                r.push(h);
        }
        return r;
    }

    // Whether two entries hide the same text behind the same icon.
    function sameHidden(a, b) {
        return a.icon === b.icon && a.text === b.text;
    }

    // Updates `hidden` for text [start, end) replaced by `length` characters
    // with the entries `entries`. An icon the edit touches loses its text.
    // Those after it move by how much longer it makes the text: in a batch,
    // only by hiddenPending's shift, which then starts after it, in a list
    // of its own (see hiddenOwned).
    function shiftHidden(start, end, length, entries) {
        const d = length - (end - start);
        if (!batch) {
            settleHidden();
            const list = hidden;
            let i = firstAt(list, start);
            if (i > 0 && list[i - 1].at + list[i - 1].icon.length > start)
                i--;
            const after = list.slice(firstAt(list, end));
            hidden = list.slice(0, i).concat(shifted(entries, start), d ? shifted(after, d) : after);
            return;
        }
        // What searches kept of the text and its icons (see withoutPrefixes).
        unprefixed = null;
        let list = hidden;
        const p = hiddenPending && hiddenPending.list === list ? hiddenPending : null;
        if (list !== hiddenOwned) {
            list = list.slice();
            hidden = list;
            hiddenOwned = list;
            if (p)
                p.list = list;
        }
        let i = firstAt(list, start);
        if (i > 0 && entryAt(list, i - 1) + list[i - 1].icon.length > start)
            i--;
        const j = firstAt(list, end), from = p ? p.from : list.length, shift = p ? p.shift : 0;
        // Before the edit, where they are; from its end on, `shift` behind
        // where they are (those the shift had start where it did).
        const moved = (k, by) => {
            const h = list[k];
            list[k] = { at: h.at + by, icon: h.icon, text: h.text };
        };
        for (let k = from; k < i; k++)
            moved(k, shift);
        for (let k = j; k < from; k++)
            moved(k, -shift);
        const added = shifted(entries, start);
        if (added.length > 1000 || j - i > 1000) {
            list = list.slice(0, i).concat(added, list.slice(j));
            hidden = list;
            hiddenOwned = list;
        } else if (added.length || j > i) {
            Array.prototype.splice.apply(list, [i, j - i].concat(added));
        }
        hiddenPending = shift + d ? { list: list, from: i + added.length, shift: shift + d } : null;
    }

    // `hidden` with every entry where it is (see hiddenPending), for what
    // keeps it or the view, so the next edit makes a list of its own (see
    // hiddenOwned).
    function settleHidden() {
        const p = hiddenPending;
        hiddenPending = null;
        hiddenOwned = null;
        if (p && p.list === hidden && p.shift)
            hidden = hidden.slice(0, p.from).concat(shifted(hidden.slice(p.from), p.shift));
    }

    // Edits made by the editor itself, rather than through replaceRange.
    function trackEdit() {
        if (editing || !tracking())
            return;
        // As `text` gives it, which has no no-break spaces.
        const before = Txt.asEdited(trackedText, false), after = editor.text;
        if (after.length === before.length && after === before)
            return; // only its colors changed
        trackedText = after;
        const d = diff(before, after, [], []);
        if (d)
            followEdit(before, d.start, d.end1, after.slice(d.start, d.end2), []);
    }

    // Moves what goes with the text (the hidden text, the cursors, the
    // marked lines, the lines a macro runs on, the pairs to close, the find
    // bar's scope) past an edit of `old` that put `text` in place of
    // [start, end), with `entries` its hidden text; what was yanked isn't
    // shown any more. Not the marks and pairs while replaceRanges places
    // them (see placingMarks).
    function followEdit(old, start, end, text, entries) {
        if (hidden.length || entries.length)
            shiftHidden(start, end, text.length, entries);
        shiftCursors(start, end, text.length);
        if (!placingMarks) {
            const m = marked.length ? movedMarks(marked, old, start, end, text) : marked;
            if (m !== marked)
                marked = m;
            moveLineRuns(list => movedMarks(list, old, start, end, text), end, text.length - (end - start));
            if (pairs.length)
                pairs = movedPairs([{ start: start, end: end, text: text }]);
        }
        if (findScope)
            moveScope(start, end, text.length);
        if (lastVisual && lastVisual.mode !== "marked" && !previewing) {
            // With as many selections as cursors an edit is made at each of,
            // they're all moved once it's done.
            const later = lastVisual.selections && shifting !== null;
            const behind = visualBehind !== null;
            if (!later) {
                catchUpVisual(old);
                if (change && change.visual === undefined)
                    change.visual = lastVisual; // for undo
                lastVisual = movedVisual(lastVisual, old, start, end, text);
                if (behind && !tracking())
                    visualBehind = bufferText();
            } else if (!behind) {
                visualBehind = old;
            }
        }
        if (yanked)
            yanked = null;
    }

    // The text lastVisual is of, while the editor types and nothing else
    // has its edits followed (see tracking), or an edit is made at each of
    // many cursors, else null: what was typed then moves it at once, as
    // insert mode ends (or vim makes an edit of its own), rather than
    // looking for each key's edit in a long text.
    property var visualBehind: null

    // Moves lastVisual past what was typed since visualBehind, up to t.
    function catchUpVisual(t) {
        if (visualBehind === null)
            return;
        const d = lastVisual && lastVisual.mode !== "marked" ? diff(visualBehind, t, [], []) : null;
        if (d) {
            if (change && change.visual === undefined)
                change.visual = lastVisual;
            lastVisual = movedVisual(lastVisual, visualBehind, d.start, d.end1, t.slice(d.start, d.end2));
        }
        visualBehind = null;
    }

    // lastVisual `v` after an edit of `old` that put `text` in place of
    // [start, end): each end on its line, at the column it had, as vim's '<
    // and '> are, so gv and :'<,'> aren't for other lines once some came
    // or went above. A line the edit goes over is the one after as many
    // line breaks of `text`, or the last of its lines, if it has fewer.
    // Marked lines stay where they were (see unmark).
    function movedVisual(v, old, start, end, text) {
        const d = text.length - (end - start);
        // The edit's line breaks, before and after, found once for all the
        // ends (gA can have thousands).
        let was = null, now = null;
        const at = q => {
            const p = Math.min(q, old.length), ls = Txt.lineStart(old, p);
            // After the edit, or all of it on lines before.
            if (ls >= end && (ls > start || text.endsWith("\n")))
                return p + d;
            if (Txt.lineEnd(old, p) < start)
                return p;
            if (!now) {
                was = Txt.lineBreaks(old, start, end);
                now = Txt.lineBreaks(text, 0, text.length);
            }
            // Typed at the line's start, it goes on after all of them.
            const k = ls > start ? Math.min(lastAtMost(was, ls - 1) + 1, now.length)
                : ls === start && start === end ? now.length : 0;
            const from = k ? start + now[k - 1] + 1 : Txt.lineStart(old, start);
            const to = k < now.length ? start + now[k] : Txt.lineEnd(old, end) + d;
            return Math.min(from + p - ls, to);
        };
        const r = Object.assign({}, v, { anchor: at(v.anchor), cursor: at(v.cursor) });
        if (v.selections)
            r.selections = v.selections.map(c => Object.assign({}, c, { pos: at(c.pos), anchor: at(c.anchor) }));
        return r;
    }

    // How many characters a and b have in common at their starts (or ends,
    // if `fromEnd`), up to max. It compares slices, which V4 does natively,
    // rather than characters, each of which it makes a string of (in a long
    // text, a diff took milliseconds).
    function sameLength(a, b, fromEnd, max, from) {
        let n = Math.min(from || 0, max);
        for (let step = 1024; step > 0;) {
            const same = n + step <= max && (fromEnd
                ? a.slice(a.length - n - step, a.length - n) === b.slice(b.length - n - step, b.length - n)
                : a.slice(n, n + step) === b.slice(n, n + step));
            if (same)
                n += step;
            else
                step >>= 1;
        }
        return n;
    }

    // The span that differs between two texts with their entries: `before`
    // [start, end1) became `after` [start, end2). Null if nothing differs.
    // `known`, if given, is how much is the same at their start and end for
    // sure (see unchanged), which it doesn't compare.
    function diff(before, after, beforeHidden, afterHidden, known) {
        const bh = beforeHidden, ah = afterHidden;
        const max = Math.min(before.length, after.length);
        let s = sameLength(before, after, false, max, known && known.prefix);
        const same = sameLength(before, after, true, max - s, known && known.suffix);
        let e1 = before.length - same, e2 = after.length - same;
        // An icon on both sides is only unchanged if its hidden text is too.
        for (let i = 0; ; i++) {
            const b = bh[i], a = ah[i];
            const bIn = b && b.at < s, aIn = a && a.at < s;
            if (!bIn && !aIn)
                break;
            if (bIn && aIn && b.at === a.at && sameHidden(b, a))
                continue;
            s = Math.min(bIn ? b.at : s, aIn ? a.at : s);
            break;
        }
        for (let i = 1; ; i++) {
            const b = bh[bh.length - i], a = ah[ah.length - i];
            const bIn = b && b.at >= e1, aIn = a && a.at >= e2;
            if (!bIn && !aIn)
                break;
            if (bIn && aIn && before.length - b.at === after.length - a.at && sameHidden(b, a))
                continue;
            const cut = Math.max(bIn ? b.at + b.icon.length - e1 : 0, aIn ? a.at + a.icon.length - e2 : 0);
            e1 += cut;
            e2 += cut;
            break;
        }
        if (s === e1 && s === e2)
            return null;
        return { start: s, end1: e1, end2: e2 };
    }

    // Entries for `text` replacing [start, end) with the same icons in the
    // same order (a case change or indenting), which keep their texts: the
    // k-th 🍄 of the old text is the k-th 🍄 of the new one.
    function carriedHidden(start, end, text) {
        const old = bufferText().slice(start, end);
        const r = [];
        for (const h of hiddenIn(hidden, start, end)) {
            let i = old.indexOf(h.icon), j = text.indexOf(h.icon);
            while (i >= 0 && i < h.at && j >= 0) {
                i = old.indexOf(h.icon, i + h.icon.length);
                j = text.indexOf(h.icon, j + h.icon.length);
            }
            if (i === h.at && j >= 0)
                r.push({ at: j, icon: h.icon, text: h.text });
        }
        return r;
    }

    // The entry of the icon at p, or null.
    function hiddenAt(p) {
        const list = hidden, i = firstAt(list, p);
        return i < list.length && entryAt(list, i) === p ? list[i] : null;
    }

    // Replaces the whole text with `text`, whose icons hide `entries`, as
    // one undo step (Koil's listing, read again). Only the part that differs
    // changes, so the view stays where it is. For a file read again, `ends`
    // is what its lines end in now (see fileFormat), and undo brings back
    // what they did with the text from before: else a \r\n file that another
    // program put a \n in, undone, was saved with \n alone.
    function replaceText(text, entries, ends) {
        koilsEdit(() => externalEdit(() => {
            settleHidden();
            const d = diff(bufferText(), text, hidden, entries);
            if (d)
                replaceRange(d.start, d.end1, text.slice(d.start, d.end2), hiddenIn(entries, d.start, d.end2));
            if (ends && ends !== fileFormat)
                change.ends = { before: change.ends ? change.ends.before : fileFormat, after: ends };
        }));
        if (ends)
            fileFormat = ends;
    }

    // Replaces the whole text with `text` as replaceText does, keeping the
    // hidden text of the lines that stay the same, wherever they go (the
    // first of lines that are the same takes the first's): the scratchpad,
    // read back from its file (see Document.writeScratchpad), which has the
    // icons alone.
    function replaceTextKeeping(text) {
        settleHidden();
        const t = bufferText(), list = hidden, entries = [];
        // The entries of each line that has any, by its text, in order.
        const kept = new Map();
        for (let i = 0; i < list.length;) {
            const s = t.lastIndexOf("\n", list[i].at - 1) + 1, e = Txt.lineEnd(t, s), line = t.slice(s, e);
            const j = firstAt(list, e);
            if (!kept.has(line))
                kept.set(line, []);
            kept.get(line).push(shifted(list.slice(i, j), -s));
            i = j;
        }
        for (let s = 0; kept.size && s <= text.length;) {
            const e = Txt.lineEnd(text, s), lines = kept.get(text.slice(s, e));
            for (const h of lines && lines.length ? shifted(lines.shift(), s) : [])
                entries.push(h);
            s = e + 1;
        }
        replaceText(text, entries);
    }

    // Makes `edits` ({ start, end, text, hidden }: in the text as it is, in
    // order and apart, `hidden` the entries for `text`, from its start) as
    // one edit, which isn't the user's (Koil's listing, as it changed on
    // disk): undo and redo don't take it back, but go on around it, as their
    // steps move past it: to `steps` ({ undo, redo }), if they're given, what
    // Koil made of them, else see movedSteps. With `undoable`, it's a change
    // like any other. The cursors stay on the text they were on.
    function mergeEdits(edits, undoable, steps) {
        if (!edits.length) {
            // Only what undo goes back to changed.
            if (steps) {
                commitChange(true);
                takeSteps(steps);
            }
            return;
        }
        interrupt();
        const wasInserting = inserting;
        // What was typed so far is a change of its own.
        commitChange(true);
        if (undoable)
            beginChange();
        batched(() => {
            const c = movedPast(cursor, edits), a = movedPast(anchor, edits), visual = lastVisual;
            koilsEdit(() => {
                for (let i = edits.length - 1; i >= 0; i--) {
                    const e = edits[i];
                    replaceRange(e.start, e.end, e.text, e.hidden);
                }
            });
            if (steps) {
                takeSteps(steps);
            } else if (!undoable) {
                const kept = movedSteps(undoStack, edits, true);
                firstBase = baseOf(undoStack.slice(0, undoStack.length - kept.length), firstBase);
                undoStack = kept;
                redoStack = movedSteps(redoStack, edits, false);
            }
            if (visual) {
                const v = visual;
                lastVisual = { mode: v.mode, anchor: movedPast(v.anchor, edits), cursor: movedPast(v.cursor, edits),
                    wantCol: v.wantCol };
                if (v.marked)
                    lastVisual.marked = v.marked.map(p => movedPast(p, edits));
                if (visualShown) // there's no preview while the listing syncs
                    visualShown = lastVisual;
            }
            const t = bufferText();
            anchor = Math.min(a, t.length);
            setCursor(mode === "normal" ? clampNormal(t, c) : Math.min(c, t.length));
        });
        if (undoable)
            commitChange(true);
        if (wasInserting)
            beginChange();
    }

    // The undo and redo steps that Koil gave mergeEdits.
    function takeSteps(steps) {
        undoStack = steps.undo;
        redoStack = steps.redo;
        if (steps.base !== undefined)
            firstBase = steps.base;
    }

    // Where p is after `edits` (as mergeEdits takes them, or with `length`
    // for the length of the text): past the ones before it, and in one that
    // replaces it, as far into its text as it was, at most its last
    // character.
    function movedPast(p, edits) {
        let d = 0;
        for (const e of edits) {
            if (e.start > p)
                break;
            const length = e.text !== undefined ? e.text.length : e.length;
            if (e.end <= p) {
                d += length - (e.end - e.start);
                continue;
            }
            return e.start + d + Math.min(p - e.start, Math.max(0, length - 1));
        }
        return p + d;
    }

    // An undo (or redo, if not `undoing`) stack, newest last, with its steps
    // moved past `edits` (as mergeEdits takes them), which were made to the
    // text the newest one left: each step is where its text is after them,
    // and the edits are taken back through it, to where they are in the
    // text before it, for the next one. A step that an edit touches can't be
    // undone (or redone) any more, nor can the ones after it: the stack
    // keeps only the newer ones. For the listing, Koil does it, by entries
    // rather than text (see listing::steps in Rust), but in a very long one.
    function movedSteps(stack, edits, undoing) {
        let spans = edits.map(e => ({ start: e.start, end: e.end, length: e.text.length }));
        const kept = [];
        for (let k = stack.length - 1; k >= 0; k--) {
            const step = stack[k];
            // Its text in the text as it is, and what it puts back.
            const now = (undoing ? step.inserted : step.removed).length;
            const then = (undoing ? step.removed : step.inserted).length;
            const s = step.start, e = s + now;
            let shift = 0, clash = false;
            const before = [];
            for (const x of spans) {
                if (x.end <= s) {
                    shift += x.length - (x.end - x.start);
                    before.push(x);
                } else if (x.start >= e) {
                    before.push({ start: x.start + then - now, end: x.end + then - now, length: x.length });
                } else {
                    clash = true;
                    break;
                }
            }
            if (clash)
                break;
            const moved = Object.assign({}, step, { start: s + shift });
            if (undoing)
                moved.cursor = movedPast(step.cursor, before);
            kept.push(moved);
            spans = before;
        }
        return kept.reverse();
    }

    // Entries read from the clipboard: checked, since any app could have
    // put them there.
    function validHidden(text, list) {
        if (!Array.isArray(list))
            return false;
        let next = 0; // where the next entry can start
        for (const h of list) {
            if (!h || !Number.isInteger(h.at) || h.at < next || typeof h.icon !== "string" || h.icon === ""
                    || Txt.charEnd(h.icon, 0) !== h.icon.length || !text.startsWith(h.icon, h.at)
                    || typeof h.text !== "string")
                return false;
            next = h.at + h.icon.length;
        }
        return true;
    }

    // ---- Prefixes ----------------------------------------------------------
    // In Koil's listing (linePrefixes), a line starts with a prefix: its
    // entry's icon (which hides its ID) and two spaces, or three spaces for
    // a new entry. The cursor never goes into one, as if the name started
    // the line: motions stop after it (word motions skip it like blanks),
    // and typing, joining and splitting lines keep it first on its line.
    // Whole lines (dd, yy, V) take it along. A line without one (that
    // isn't an icon or a space, then two spaces) is plain.

    // The length of the prefix that starts at ls in s, 0 if none.
    // `hidesText(i)` says whether the icon at i hides text; a Nerd Font one
    // (a rendered new entry's) is an icon too.
    function prefixLength(s, ls, hidesText) {
        if (ls >= s.length || s[ls] === "\n")
            return 0;
        const e = Txt.charEnd(s, ls);
        if (s[e] !== " " || s[e + 1] !== " ")
            return 0;
        return s[ls] === " " || Txt.isPrivateUse(s, ls) || hidesText(ls) ? e + 2 - ls : 0;
    }

    // Where the prefix of the line that starts at ls ends: ls if it has none.
    function prefixEnd(t, ls) {
        return linePrefixes ? ls + prefixLength(t, ls, hiddenAt) : ls;
    }

    // prefixEnd, for Txt's paragraphs and textObject: where a line starts
    // for them. Undefined outside the listing, where that's its start.
    function textStarts(t) {
        return linePrefixes ? ls => prefixEnd(t, ls) : undefined;
    }

    // p, or if it's in a prefix, where that ends.
    function outOfPrefix(t, p) {
        if (!linePrefixes)
            return p;
        const pe = prefixEnd(t, Txt.lineStart(t, p));
        return p < pe ? pe : p;
    }

    function inPrefix(t, p) {
        return outOfPrefix(t, p) !== p;
    }

    // t with its lines' prefixes taken out, for a search (vim's, the find
    // bar's) to see each line start at its name, as the cursor does: `^a`
    // finds the names that start with a. { text, starts, ats, cuts }: for
    // each line with a prefix, where it starts in t, where its name starts
    // in text, and its prefix's length. The last one is kept (`unprefixed`)
    // while t and the hidden text stay the same.
    function withoutPrefixes(t) {
        if (!linePrefixes)
            return { text: t, starts: [], ats: [], cuts: [] };
        const u = unprefixed;
        if (u && u.hidden === hidden && u.from === t)
            return u;
        const pieces = [], starts = [], ats = [], cuts = [];
        let i = 0, cut = 0; // where what's left of t starts; the prefixes so far
        for (let ls = 0;;) {
            const n = prefixLength(t, ls, hiddenAt);
            if (n) {
                pieces.push(t.slice(i, ls));
                starts.push(ls);
                ats.push(ls - cut);
                cuts.push(n);
                cut += n;
                i = ls + n;
            }
            const nl = t.indexOf("\n", ls);
            if (nl < 0)
                break;
            ls = nl + 1;
        }
        pieces.push(t.slice(i));
        unprefixed = { from: t, hidden: hidden, text: pieces.join(""), starts: starts, ats: ats, cuts: cuts };
        return unprefixed;
    }

    // The index of the last number in the sorted `list` that's at most v,
    // -1 if none is.
    function lastAtMost(list, v) {
        return Txt.partition(0, list.length, i => list[i] <= v) - 1;
    }

    // Where p of t is in u's text (u from withoutPrefixes(t)), at the name
    // if p is in a prefix.
    function unprefixedAt(u, p) {
        const k = lastAtMost(u.starts, p);
        return k < 0 ? p : u.ats[k] + Math.max(0, p - u.starts[k] - u.cuts[k]);
    }

    // Where q of u's text is in t.
    function prefixedAt(u, q) {
        const k = lastAtMost(u.ats, q);
        return k < 0 ? q : u.starts[k] + u.cuts[k] + q - u.ats[k];
    }

    // [start, end) of u's text (a match) in t, as { start, end }. One that
    // goes on to the next lines covers their prefixes, but one that ends
    // with a line break doesn't cover the next line's.
    function prefixedSpan(u, start, end) {
        const s = prefixedAt(u, start);
        return { start: s, end: end > start ? prefixedAt(u, end - 1) + 1 : s };
    }

    // Txt.addHighlight, leaving out the prefixes of the lines a match goes
    // on to. With `thin`, one that shows nothing (a preview's replacement
    // of nothing, or only of line breaks) is an empty span where it
    // starts, which the view draws as a thin line, so it's seen where it
    // is.
    function addHighlight(t, spans, start, end, current, thin) {
        const added = [], n = spans.length;
        Txt.addHighlight(t, added, start, end, current);
        for (const s of added) {
            s.start = outOfPrefix(t, s.start);
            if (s.end > s.start)
                spans.push(s);
        }
        if (thin && spans.length === n) {
            const p = outOfPrefix(t, start);
            spans.push({ start: p, end: p, current: current });
        }
    }

    // Normal mode keeps the cursor on a character (see Txt.clampNormal),
    // after the prefix.
    function clampNormal(t, p) {
        return outOfPrefix(t, Txt.clampNormal(t, p));
    }

    // Where the blanks after the prefix of the line that starts at ls end
    // (or the line's end): its indent's end.
    function indentEnd(t, ls) {
        let q = prefixEnd(t, ls);
        while (q < t.length && Txt.isBlank(t[q]))
            q++;
        return q;
    }

    // The first character of p's line that isn't blank, after its prefix
    // (or the line's end). Outside Koil's listing, where the cursor can be
    // on an icon, one that hides text there (the ID of an entry pasted in
    // the scratchpad) and the blanks after it are indentation too, so ^,
    // I, gg and the like go to the entry's name, as in the listing, where
    // the icon is the line's prefix. An icon that hides nothing is a
    // character like any other.
    function firstNonBlank(t, p) {
        const ls = Txt.lineStart(t, p);
        return linePrefixes ? indentEnd(t, ls) : pastIndent(t, ls, hidden);
    }

    // Where the indent of the line that starts at ls ends outside Koil's
    // listing: its blanks, then an icon that hides text (one of `list`'s,
    // sorted as `hidden` is) and the blanks after it.
    function pastIndent(t, ls, list) {
        let q = ls;
        while (q < t.length && Txt.isBlank(t[q]))
            q++;
        const i = firstAt(list, q);
        if (i < list.length && entryAt(list, i) === q) {
            q += list[i].icon.length;
            while (q < t.length && Txt.isBlank(t[q]))
                q++;
        }
        return q;
    }

    // Whether only blanks are before `at` on its line.
    function atIndent(t, at) {
        let q = at;
        while (q > 0 && Txt.isBlank(t[q - 1]))
            q--;
        return q === 0 || t[q - 1] === "\n";
    }

    // For Txt's word motions: whether t's code unit i is in an icon that's
    // indentation (see firstNonBlank), which they take as a blank, as
    // wordStep does a prefix in the listing. Null if there's none to look
    // for (in the listing, or with no hidden text).
    function iconBlanks(t) {
        const list = hidden;
        if (linePrefixes || !list.length)
            return null;
        return i => {
            const k = firstAt(list, i + 1) - 1, h = list[k];
            return !!h && i < entryAt(list, k) + h.icon.length && atIndent(t, entryAt(list, k));
        };
    }

    // The icons that are indentation (see firstNonBlank) in t, whose
    // hidden text is `list` (vim's, by default), each with its line's
    // number, from 0: { line, hidden }. In the scratchpad, the entries
    // pasted with their IDs, whose lines are colored as the listing's.
    function indentIcons(t, list) {
        if (!list)
            settleHidden();
        const r = [];
        for (const h of list || hidden) {
            if (atIndent(t, h.at))
                r.push({ line: Txt.lineOf(t, h.at) - 1, hidden: h });
        }
        return r;
    }

    // What goes with `range` of t (characters) as it's taken away, { start,
    // end }: with a line break it ends with, the next line's prefix, as
    // what's left of its line is joined to that one (as for J and Delete),
    // so its icon isn't in a name. But a whole name goes with its own
    // prefix (v$d from its start), which leaves the next entry as it is,
    // unless its line stays to type or put something on (`staying`).
    function withPrefixes(t, range, staying) {
        const start = range.start, end = range.end;
        if (!linePrefixes || end <= start || t[end - 1] !== "\n")
            return range;
        const ls = Txt.lineStart(t, start);
        return !staying && start === prefixEnd(t, ls) ? { start: ls, end: end } : { start: start, end: prefixEnd(t, end) };
    }

    // `text` (whose icons hide `entries`) to put in place of [start, end),
    // with three spaces added before each line it starts that has no
    // prefix: text from another app has none, and a line break leaves the
    // rest of its line without one. Returns { text, entries }.
    function prefixLines(start, end, text, entries) {
        const t = bufferText(), first = start === Txt.lineStart(t, start);
        if (!linePrefixes || !first && text.indexOf("\n") < 0)
            return { text: text, entries: entries };
        // The rest of the line after the text, which its last line starts.
        const rest = t.slice(end, Txt.lineEnd(t, end));
        const icons = new Set(entries.map(h => h.at));
        const pieces = text.split("\n"), added = [];
        let from = 0; // where the piece starts in text
        pieces.forEach((piece, k) => {
            const line = k === pieces.length - 1 ? piece + rest : piece;
            const hides = i => i < piece.length ? icons.has(from + i) : hiddenAt(end + i - piece.length) !== null;
            if ((k > 0 || first && piece !== "") && !prefixLength(line, 0, hides))
                added.push(from);
            from += piece.length + 1;
        });
        if (!added.length)
            return { text: text, entries: entries };
        let r = "", i = 0;
        for (const at of added) {
            r += text.slice(i, at) + blankPrefix;
            i = at;
        }
        // Each entry moves by the prefixes added before it (both sorted).
        let k = 0;
        const moved = entries.map(h => {
            while (k < added.length && added[k] <= h.at)
                k++;
            return { at: h.at + k * blankPrefix.length, icon: h.icon, text: h.text };
        });
        return { text: r + text.slice(i), entries: moved };
    }

    // A step of a word motion (Txt's `move`, from q, by WORDs if `big`),
    // stepping again while it's in a prefix, as if that were blank, as an
    // icon that's indentation is to `move` (see iconBlanks). Stuck in the
    // first line's prefix (at the text's start), it ends after it.
    function wordStep(t, q, move, big) {
        const blank = iconBlanks(t);
        let r = move(t, q, big, blank);
        while (inPrefix(t, r)) {
            const next = move(t, r, big, blank);
            if (next === r)
                return outOfPrefix(t, r);
            r = next;
        }
        return r;
    }

    // q after `count` steps of a motion (step(q)), or after the first that
    // doesn't move.
    function steps(q, count, step) {
        for (let i = 0; i < count; i++) {
            const next = step(q);
            if (next === q)
                break;
            q = next;
        }
        return q;
    }

    // A text object (see Txt.textObject; `from` and `lines` in visual
    // mode), which doesn't start in a prefix: `aw` takes the blanks before
    // a name's first word, say.
    function textObject(t, p, obj, count, from, lines) {
        if (obj.match)
            return matchRange(t, p, obj.match === "N");
        const r = Txt.textObject(t, p, obj, count, textStarts(t), from, lines);
        if (r && !r.linewise)
            r.start = Math.min(outOfPrefix(t, r.start), r.end);
        else if (r && r.to !== undefined)
            r.last = Txt.lineEnd(t, r.to) >= t.length; // as linesRange's
        return r;
    }

    // ---- Other edits -------------------------------------------------------

    // J and gJ: joins `count` lines (at least two) from the cursor's, as one
    // edit (one per line break had 4000J take two minutes).
    function joinLines(count, spaces) {
        const t = bufferText(), edits = joinEdits(t, cursor, count, spaces);
        if (!edits.length) {
            setCursor(clampNormal(t, cursor));
            macroFails(); // on the last line
            return;
        }
        // On the last line break.
        const ends = replaceRanges(edits);
        setCursor(clampNormal(bufferText(), ends[ends.length - 1] - edits[edits.length - 1].text.length));
    }

    // The edits of t that J (with `spaces`, else gJ) at p makes, in order:
    // each line break and what it takes of the next line, none on the
    // last line.
    function joinEdits(t, p, count, spaces) {
        const ls = Txt.lineStart(t, p), edits = [];
        let le = Txt.lineEnd(t, ls);
        const line = { filled: le > prefixEnd(t, ls), last: t[le - 1] };
        for (let i = 1; i < Math.max(count, 2) && le < t.length; i++) {
            const next = le + 1, end = Txt.lineEnd(t, next);
            // The next line's prefix goes with the line break.
            const part = joinPart(t, prefixEnd(t, next), end, spaces, line);
            edits.push({ start: le, end: part.from, text: part.sep, entries: [] });
            le = end;
        }
        return edits;
    }

    // What J joins of the line [s, end) (after its blanks, with `spaces`)
    // to `line`, the line joined so far ({ filled, last }: whether there's
    // more than its prefix, and its last character), which it updates: {
    // from, sep }, where sep is a space, unless `line` has nothing or ends
    // with a blank, or what's joined starts with `)`.
    function joinPart(t, s, end, spaces, line) {
        let sep = "";
        if (spaces) {
            while (s < end && Txt.isBlank(t[s]))
                s++;
            if (line.filled && s < end && t[s] !== ")" && !Txt.isBlank(line.last))
                sep = " ";
        }
        // After an empty line, what comes next gets its space also if the
        // line so far ends with one, as vim's.
        if (end > s)
            line.filled = true;
        line.last = end > s ? t[end - 1] : "";
        return { from: s, sep: sep };
    }

    // Adds `delta` to the number under or after the cursor on its line:
    // decimal (with an optional "-", see numberIn), 0x hex or 0b binary. Hex
    // and binary numbers, and decimals with leading zeros, keep their width.
    function addToNumber(delta) {
        const e = numberEdit(bufferText(), cursor, delta);
        if (!e) {
            macroFails();
            return;
        }
        replaceRange(e.start, e.end, e.text);
        setCursor(e.start + e.text.length - 1);
    }

    // The edit addToNumber makes of t at p, as { start, end, text }, or
    // null if there's no number there.
    function numberEdit(t, p, delta) {
        return numberIn(t, Txt.lineStart(t, p), Txt.lineEnd(t, p), p, delta);
    }

    // Ctrl-A and Ctrl-X in visual mode: adds `delta` to the first number of
    // what's selected on each line, or with `rising` (g Ctrl-A), `delta` to
    // the first one, twice that to the next, and so on (see numberEdits), as
    // one edit, back in normal mode, each cursor where its selection
    // started. With extra selections, on each line of each.
    function addToSelected(delta, rising) {
        const t = bufferText(), many = cursors.length > 0;
        const main = { anchor: anchor, pos: cursor, main: true };
        const all = sortedBy([main].concat(cursors), c => Math.min(c.anchor, c.pos));
        const from = c => mode === "visualLine" ? Txt.lineStart(t, Math.min(c.anchor, c.pos)) : Math.min(c.anchor, c.pos);
        const to = c => mode === "visualLine" ? Txt.lineEnd(t, Math.max(c.anchor, c.pos))
            : Txt.charEnd(t, Math.max(c.anchor, c.pos));
        const block = mode === "visualBlock" ? blockShape(t).lines : null;
        const edits = numberEdits(t, block || linePartsOf(t, all.map(c => ({ start: from(c), end: to(c) }))), delta, rising);
        const at = movedPast(block ? block[0].start : from(main), edits);
        // Each goes on from its column there, as the main one does.
        const extras = cursors.map(c => Object.assign(pointOf(c), { pos: movedPast(from(c), edits), col: undefined }));
        setMode("normal");
        if (edits.length) {
            // They're placed below.
            shifting = [];
            replaceRanges(edits);
            shifting = null;
        }
        const u = bufferText();
        setCursor(clampNormal(u, at));
        if (many)
            setCursors(extras.map(c => Object.assign(c, { pos: clampNormal(u, c.pos) })));
        saysChanged(edits.length, many ? "numbers" : "lines");
    }

    // Says how many `what` Ctrl-A changed, if it's more than two, as vim.
    function saysChanged(n, what) {
        if (n > 2)
            showMessage(n + " " + what + " changed");
    }

    // What each line of t has of `ranges` ({ start, end }, in order), after
    // its prefix, as { start, end } without its line break.
    function linePartsOf(t, ranges) {
        const parts = [];
        for (const r of ranges) {
            for (let ls = Txt.lineStart(t, r.start); ls <= r.end && ls <= t.length; ) {
                const le = Txt.lineEnd(t, ls);
                parts.push({ start: Math.max(r.start, prefixEnd(t, ls)), end: Math.min(r.end, le) });
                ls = le + 1;
            }
        }
        return parts;
    }

    // The edits that add `delta` to the first number in each of `parts` of
    // t ({ start, end }, each in one line, in order), those that have one;
    // or with `rising`, `delta` to the first of them, twice that to the
    // next, and so on, as vim's g Ctrl-A, so the same number on each
    // becomes 1, 2, 3.
    function numberEdits(t, parts, delta, rising) {
        const edits = [];
        for (const part of parts) {
            const e = numberIn(t, part.start, part.end, part.start, rising ? delta * (edits.length + 1) : delta);
            if (e)
                edits.push(e);
        }
        return edits;
    }

    // The edit that adds `delta` to the first number of [start, end), in a
    // line of t, that ends after p, as { start, end, text }, or null. A `-`
    // before it is its sign, but not right after a word (or a bracket that
    // closes): that's a hyphen, as in a file's `photo-01`, which vim takes
    // for -1, so its 2024-01-05 goes back a month.
    function numberIn(t, start, end, p, delta) {
        const re = /0[xX][0-9a-fA-F]+|0[bB][01]+|-?(?!0[xX][0-9a-fA-F]|0[bB][01])[0-9]+/g;
        const part = t.slice(start, end);
        let m;
        do
            m = re.exec(part);
        while (m && start + m.index + m[0].length <= p);
        if (!m)
            return null;
        let at = start + m.index, s = m[0], before = at - 1;
        while (t[before] === "-")
            before--;
        if (s[0] === "-" && (Txt.isWordAt(t, before) || /[)\]}]/.test(t[before] || ""))) {
            at++;
            s = s.slice(1);
        }
        let text;
        if (/^0[xXbB]/.test(s)) {
            const base = /^0[xX]/.test(s) ? 16 : 2;
            const digits = s.slice(2);
            const sum = Txt.addToDigits(digits, base, delta);
            text = (sum.negative ? "0" : sum.digits).padStart(digits.length, "0");
            const letters = digits.match(/[a-fA-F]/g);
            if (letters && /[A-F]/.test(letters[letters.length - 1]))
                text = text.toUpperCase();
            text = s.slice(0, 2) + text;
        } else {
            const digits = s.replace("-", ""), below = s[0] === "-";
            const sum = Txt.addToDigits(digits, 10, below ? -delta : delta);
            const width = digits.length > 1 && digits[0] === "0" ? digits.length : 1;
            text = (sum.negative !== below && sum.digits !== "0" ? "-" : "") + sum.digits.padStart(width, "0");
        }
        return { start: at, end: at + s.length, text: text };
    }

    // = and g=: the lines of `ranges` ({ start, end }, in order and apart,
    // as an operator's) reindented by their brackets and tags (see
    // Txt.reindent), or with `guess` by the lines around them (see
    // Txt.guessIndents), as one edit, with the cursor on the first one
    // (see toLine).
    function reindentLines(ranges, guess) {
        const t = bufferText();
        const spans = ranges.map(r => ({ from: Txt.lineStart(t, r.start),
            to: Txt.lineStart(t, Math.max(r.start, r.end - (r.end > r.start && t[r.end - 1] === "\n" ? 1 : 0))) }));
        const unit = Txt.indentUnit(t), textStart = ls => prefixEnd(t, ls);
        const edits = guess ? Txt.guessIndents(t, spans, unit, textStart) : Txt.reindent(t, spans, unit, textStart);
        replaceAll(edits);
        const u = bufferText(), lines = spans.reduce((n, s) => n + Txt.lineOf(t, s.to) - Txt.lineOf(t, s.from) + 1, 0);
        toLine(u, spans[0].from);
        if (lines > 2)
            showMessage(lines + " lines indented");
    }

    function shiftLines(range, dir, times) {
        const t = bufferText();
        const s = Txt.lineStart(t, range.start);
        const e = Txt.lineEnd(t, Math.max(range.start, range.end - 1));
        const text = shiftedLines(t, s, e, dir, times);
        replaceRange(s, e, text, carriedHidden(s, e, text));
        toLine(bufferText(), s);
    }

    // Puts the cursor on p's line as a command on whole lines leaves it
    // (dd, >>, ==, :5): in the column it was in, as j and k do, which
    // they then keep (`colKept`), as Neovim's nostartofline has it (Vim
    // goes to the first non-blank).
    function toLine(t, p) {
        setCursor(clampNormal(t, Txt.atColumn(t, Txt.lineStart(t, p), wantCol)));
        colKept = true;
    }

    // The lines of t from s (a line's start) to e (a line's end) indented
    // `times` times more (dir 1) or less (-1), after their prefixes.
    function shiftedLines(t, s, e, dir, times) {
        let ls = s;
        return t.slice(s, e).split("\n").map(whole => {
            // After the prefix, which stays first.
            const head = whole.slice(0, prefixEnd(t, ls) - ls), line = whole.slice(head.length);
            ls += whole.length + 1;
            if (dir > 0)
                return head + (line.length ? (line[0] === "\t" ? "\t" : "    ").repeat(times) + line : line);
            let k = 0, cols = 0;
            while (k < line.length && cols < 4 * times && (line[k] === " " || line[k] === "\t")) {
                cols += line[k] === "\t" ? 4 : 1;
                k++;
            }
            return head + line.slice(k);
        }).join("\n");
    }

    // how: "~" toggles the case, "u" lowers it, "U" raises it, and "?" (g?)
    // is ROT13.
    function changeCase(range, how) {
        const text = caseChanged(bufferText().slice(range.start, range.end), how);
        replaceRange(range.start, range.end, text, carriedHidden(range.start, range.end, text));
        setCursor(clampNormal(bufferText(), range.start));
    }

    function caseChanged(s, how) {
        return how === "u" ? s.toLowerCase() : how === "U" ? s.toUpperCase()
            : how === "?" ? Txt.rot13(s) : Txt.toggleCase(s);
    }

    // ---- Surround ----------------------------------------------------------
    // vim-surround's keys (see parseSurround): ys{motion}{pair} puts a pair
    // around what the motion goes over (ysiw) makes `word` `(word)`, yss
    // the line), ds{target} takes the pair around the cursor away, cs
    // {target}{pair} changes it, and S in visual mode puts one around the
    // selection. yS, ySS and cS (and S on lines, gS on characters) put the
    // pair on lines of its own, what's inside one level deeper. Pairs are
    // surroundPair's, targets surroundTarget's, and a tag is asked for
    // first (askTag). Each is one edit, of the pair's spans only
    // (replaceRanges), so what's inside keeps its hidden text, and "."
    // repeats it. Unlike vim-surround's, they leave the registers alone.

    // Opens the command line's "<", for the tag `cmd` puts in (see
    // execute), which ">" or Enter ends (see finishTag). From visual mode,
    // the selection is kept for it, and stays drawn meanwhile, as for ":".
    function askTag(cmd) {
        // The selection, or the marked lines, stay drawn while it's typed,
        // as for :.
        if (isVisual || !replaying && marked.length) {
            const visual = isVisual;
            lastVisual = visual ? visualState() : markedVisual(marked);
            cmd = Object.assign({}, cmd, { surround: Object.assign({}, cmd.surround, { selection: lastVisual }) });
            if (visual)
                leaveVisual();
            else
                setMarked([]);
            visualShown = lastVisual;
        }
        surroundTag = cmd;
        openCommandLine("<");
    }

    // The tag typed for surroundTag: runs its command with it, or nothing
    // for none.
    function finishTag(text) {
        const cmd = surroundTag;
        surroundTag = null;
        if (cmd && text.replace(/>+$/, "").trim())
            execute(Object.assign({}, cmd, { surround: Object.assign({}, cmd.surround, { tag: text }) }));
    }

    // What `s` (a command's surround) puts before and after what it goes
    // around, as { open, close }, as vim-surround's do: ) b } B ] r > a
    // their brackets, ( { [ with a space inside, s a space before, < and t
    // the tags of `s.tag` (as typed: `a href="x"` gives `<a href="x">` and
    // `</a>`, `br/` a `<br />` alone) with `attributes` (the old tag's, for
    // cs) unless it ends with >, and any other key itself on both sides.
    // With `s.pad` (a space typed first), a space inside each.
    function surroundPair(s, attributes) {
        const pairs = "b()B{}r[]a<>", k = s.with, i = pairs.indexOf(k);
        let open = k, close = k;
        if (k === "<" || k === "t") {
            const tag = s.tag.replace(/>+$/, ""), attrs = /[^>]$/.test(s.tag) && attributes || "";
            if (tag.endsWith("/")) {
                open = "<" + tag.slice(0, -1).replace(/\s+$/, "") + attrs + " />";
                close = "";
            } else {
                open = "<" + tag + attrs + ">";
                close = "</" + tag.replace(/\s[\s\S]*$/, "") + ">";
            }
        } else if (k === "s") {
            open = " ";
            close = "";
        } else if (i >= 0) {
            const space = i % 3 === 1 ? " " : "", at = i - i % 3;
            open = pairs[at + 1] + space;
            close = space + pairs[at + 2];
        }
        return s.pad ? { open: open + " ", close: " " + close } : { open: open, close: close };
    }

    // The pair around p that ds and cs take away, by its target `ch`, as
    // { o1, o2, c1, c2 }: [o1, o2) before what's inside and [c1, c2) after
    // it. ) b } B ] r > a and their opening brackets are the `count`th
    // brackets out (as a( is), t the tags (as at), a quote the quotes
    // around p on its line (or after it, as a" finds), w and W the word
    // (there's nothing to take away), and another sign the nearest ones on
    // p's line before and after p (or at it). Null if there's none.
    function surroundTarget(t, p, ch, count) {
        if (ch === "w" || ch === "W") {
            const r = Txt.textObject(t, p, { around: false, ch: ch }, 1);
            return { o1: r.start, o2: r.start, c1: r.end, c2: r.end };
        }
        if (ch === "t")
            return Txt.tagPair(t, p, count);
        if ("b()B{}r[]a<>".includes(ch)) {
            const r = Txt.textObject(t, p, { around: true, near: true, ch: { a: ">", r: "]" }[ch] || ch }, count);
            return r && { o1: r.start, o2: r.start + 1, c1: r.end - 1, c2: r.end };
        }
        if ("\"'`".includes(ch)) {
            const r = Txt.textObject(t, p, { around: false, ch: ch }, 1);
            return r && { o1: r.start - 1, o2: r.start, c1: r.end, c2: r.end + 1 };
        }
        const ls = Txt.lineStart(t, p);
        let o = p > ls ? t.lastIndexOf(ch, p - 1) : -1;
        if (o < ls) {
            if (t[p] !== ch)
                return null;
            o = p;
        }
        const c = t.indexOf(ch, o === p ? p + 1 : p);
        return c >= 0 && c < Txt.lineEnd(t, p) ? { o1: o, o2: o + 1, c1: c, c2: c + 1 } : null;
    }

    // Runs `cmd`'s surround at the cursor: ys, ds or cs (see Surround).
    function surround(cmd) {
        const t = bufferText(), s = cmd.surround, count = Math.max(cmd.count, 1);
        if (s.kind === "add") {
            let range;
            if (s.line) {
                // As vim-surround's yss: from the line's first character
                // that isn't blank, to the end of the count's last line.
                let le = Txt.lineEnd(t, cursor);
                for (let i = 1; i < count && le < t.length; i++)
                    le = Txt.lineEnd(t, le + 1);
                range = { start: firstNonBlank(t, cursor), end: le, linewise: false };
            } else {
                range = operatorRange(t, { op: "y", motion: s.motion, textObj: s.textObj, count: cmd.count }, count);
            }
            if (!range || s.line && range.end <= range.start) {
                macroFails(); // as a motion that fails
                return;
            }
            const start = range.start;
            let end = range.end;
            // Blanks at the end stay out: ysaw) makes `word ` `(word) `.
            if (!range.linewise)
                while (end > start && Txt.isBlank(t[end - 1]))
                    end--;
            surroundWith(t, { start: start, end: start }, { start: end, end: end }, surroundPair(s, ""),
                range.linewise, s.indented);
            const u = bufferText();
            setCursor(clampNormal(u, range.linewise ? firstNonBlank(u, start) : start));
            return;
        }
        const pair = surroundTarget(t, cursor, s.target, count);
        if (!pair) {
            macroFails(); // as a text object that isn't there
            return;
        }
        let b = pair.o2, c = pair.c1;
        if (s.trim) {
            while (b < c && Txt.isBlank(t[b]))
                b++;
            while (c > b && Txt.isBlank(t[c - 1]))
                c--;
        }
        if (s.kind === "change") {
            // A tag keeps its attributes (see surroundPair).
            const old = s.target === "t" ? /^<[^\s>]+([^>]*)>$/.exec(t.slice(pair.o1, pair.o2)) : null;
            surroundWith(t, { start: pair.o1, end: b }, { start: c, end: pair.c2 },
                surroundPair(s, old ? old[1] : ""), false, s.indented);
            setCursor(clampNormal(bufferText(), pair.o1));
            return;
        }
        if (pair.o1 === b && c === pair.c2)
            return; // a word: nothing to take away
        let left = { start: pair.o1, end: b }, right = { start: c, end: pair.c2 }, whole = false;
        // Over lines, a bracket alone on its line goes with the line.
        if (Txt.lineEnd(t, b) < c) {
            const alone = (from, to) => onlyBlanks(t, prefixEnd(t, Txt.lineStart(t, from)), from)
                && onlyBlanks(t, to, Txt.lineEnd(t, to));
            if (alone(left.start, left.end)) {
                left = { start: Txt.lineStart(t, left.start), end: Txt.lineEnd(t, left.end) + 1 };
                whole = true;
            }
            if (alone(right.start, right.end))
                right = { start: Txt.lineStart(t, right.start) - 1, end: Txt.lineEnd(t, right.end) };
        }
        replaceRanges(left.end <= right.start
            ? [{ start: left.start, end: left.end, text: "" }, { start: right.start, end: right.end, text: "" }]
            : [{ start: left.start, end: right.end, text: "" }]);
        const u = bufferText();
        setCursor(clampNormal(u, whole ? firstNonBlank(u, left.start) : left.start));
    }

    // replaceRanges, for edits that may be none.
    function replaceAll(edits) {
        return edits.length ? replaceRanges(edits) : [];
    }

    // Puts `pair` around what's between `left` and `right` (see
    // wrapEdits). On lines of its own a level deeper (`indented`), a
    // pair of brackets or tags then has what's inside reindented by them,
    // and its closing line, as = does (vim-surround's reindent), so it
    // comes out right however it was indented.
    function surroundWith(t, left, right, pair, lines, indented) {
        surroundAll(t, [{ left: left, right: right }], pair, lines, indented);
    }

    // surroundWith around each of `spans` ({ left, right }, in order and
    // apart: the marked lines' runs), as one edit, and one reindent.
    function surroundAll(t, spans, pair, lines, indented) {
        // Read once, as it goes through all the text.
        const unit = lines || indented ? Txt.indentUnit(t) : "";
        const groups = spans.map(s => wrapEdits(t, s.left, s.right, pair, lines, indented, unit));
        const ends = replaceAll([].concat(...groups)), open = pair.open.trim();
        if (!indented || !pair.close || !/[(\[{]$/.test(open) && !(/^<[A-Za-z][^>]*>$/.test(open) && !open.endsWith("/>")))
            return;
        // Each one's inside and its closing line: from the line after its
        // open's (its first edit, at its left.start) to its last edit's.
        const u = bufferText(), inside = [];
        let i = 0;
        for (const g of groups) {
            const from = Txt.lineEnd(u, ends[i] - g[0].text.length) + 1;
            i += g.length;
            const to = Txt.lineStart(u, ends[i - 1] - 1);
            if (from <= to)
                inside.push({ from: from, to: to });
        }
        if (inside.length)
            replaceAll(Txt.reindent(u, inside, Txt.indentUnit(u), ls => prefixEnd(u, ls)));
    }

    // Whether t has only blanks in [from, to) (a part of a line).
    function onlyBlanks(t, from, to) {
        for (let q = from; q < to; q++)
            if (!Txt.isBlank(t[q]))
                return false;
        return true;
    }

    // The edits (for replaceRanges) that put pair.open in place of [left.
    // start, left.end) and pair.close in place of [right.start, right.end),
    // around what's between. With `lines`, that's whole lines (left and
    // right empty, at their starts), and the pair goes on lines of its own
    // above and below them, at the first one's indent. With `indented`, it
    // goes on lines of its own unless it's there already, and what's
    // between one level deeper (as > indents: by `unit`, see
    // Txt.indentUnit). A space of the pair's inside goes on a line of its
    // own, and next to a line break.
    function wrapEdits(t, left, right, pair, lines, indented, unit) {
        const ls = Txt.lineStart(t, left.start), lead = t.slice(prefixEnd(t, ls), indentEnd(t, ls));
        // Whether what's between goes on to another line, and only blanks
        // are after the open's place or before the close's on their lines.
        const apart = Txt.lineEnd(t, left.end) < right.start;
        const openEnds = apart && onlyBlanks(t, left.end, Txt.lineEnd(t, left.end));
        const closeStarts = apart && onlyBlanks(t, prefixEnd(t, Txt.lineStart(t, right.start)), right.start);
        let open = pair.open, close = pair.close;
        if (lines || indented || openEnds)
            open = open.replace(/ +$/, "");
        if (lines || indented || closeStarts)
            close = close.replace(/^ +/, "");
        if (!lines && !indented)
            return [{ start: left.start, end: left.end, text: open }, { start: right.start, end: right.end, text: close }];
        const edits = [];
        let b = left.end, c = right.start;
        if (lines) {
            if (open)
                edits.push({ start: left.start, end: left.start, text: blankPrefix + lead + open + "\n" });
        } else if (openEnds) {
            edits.push({ start: left.start, end: Txt.lineEnd(t, left.end), text: open }); // its blanks go
        } else {
            while (b < c && Txt.isBlank(t[b]))
                b++;
            edits.push({ start: left.start, end: b, text: open + lineBreak + lead + unit });
        }
        if (!lines && !closeStarts)
            while (c > b && Txt.isBlank(t[c - 1]))
                c--;
        // One level deeper: each line that starts in what's between and has
        // something in it, not counting the close's.
        if (indented) {
            for (let q = lines ? left.start : Txt.lineEnd(t, left.end) + 1; q < c; q = Txt.lineEnd(t, q) + 1) {
                const f = indentEnd(t, q);
                if (f < Math.min(c, Txt.lineEnd(t, q)))
                    edits.push({ start: prefixEnd(t, q), end: prefixEnd(t, q), text: unit });
            }
        }
        if (lines) {
            if (close)
                edits.push({ start: c, end: c, text: c > 0 && t[c - 1] === "\n" ? blankPrefix + lead + close + "\n"
                    : lineBreak + lead + close });
        } else {
            edits.push({ start: c, end: right.end, text: closeStarts ? close : lineBreak + lead + close });
        }
        return edits;
    }

    // S (or gS) in visual mode, on the selection `sel` (as lastVisual
    // keeps one): around its characters, or around its lines on lines of
    // their own (S indents them, gS a selection of characters), or around
    // each line's part of a block, padded to the block's width. Marked
    // lines (mode "marked", after their tag was asked for) are marked
    // again for it, so it unmarks them as executeMarked does.
    function surroundSelection(sel, s) {
        // With extra selections (see Multiple selections), around each, as
        // one edit if it can be, in visual mode again if its tag was asked
        // for.
        if (sel.selections) {
            if (!isVisual) {
                const n = bufferText().length;
                anchor = Math.min(sel.anchor, n);
                setMode(sel.mode);
                setCursor(Math.min(sel.cursor, n));
                setCursors(sel.selections.map(c => Object.assign({}, c,
                    { pos: Math.min(c.pos, n), anchor: Math.min(c.anchor, n) })));
            }
            if (atOnce({ action: "surround", count: 0, surround: s }))
                return;
            atEveryCursor(() => {
                const one = { mode: mode, anchor: anchor, cursor: cursor };
                setMode("normal");
                surroundSelection(one, s);
            });
            return;
        }
        const t = bufferText(), pair = surroundPair(s, "");
        if (sel.mode === "marked") {
            const starts = validStarts(t, sel.marked);
            setMarked(starts);
            surroundMarked(t, starts, s);
            unmark(starts);
            return;
        }
        if (sel.mode === "visualBlock") {
            const b = blockShape(t, undefined, undefined, sel), edits = [];
            // Lines that reach the block; the others are left alone.
            for (const l of b.lines.filter(l => l.cols > b.left)) {
                const pad = b.right === Infinity ? "" : " ".repeat(Math.max(0, b.right + 1 - Txt.column(t, l.end)));
                edits.push({ start: l.start, end: l.start, text: pair.open },
                    { start: l.end, end: l.end, text: pad + pair.close });
            }
            replaceAll(edits);
            setCursor(clampNormal(bufferText(), edits.length ? edits[0].start : Math.min(sel.cursor, t.length)));
            return;
        }
        const lines = sel.mode === "visualLine";
        const lo = Math.min(sel.anchor, sel.cursor, t.length), hi = Math.min(Math.max(sel.anchor, sel.cursor), t.length);
        // Not around a line break it ends with (v$S)), which would put the
        // closing one on the next line, before its icon in the listing.
        const start = lines ? Txt.lineStart(t, lo) : lo, end = lines ? Math.min(Txt.lineEnd(t, hi) + 1, t.length)
            : t[hi] === "\n" ? hi : Txt.charEnd(t, hi);
        surroundWith(t, { start: start, end: start }, { start: end, end: end }, pair, lines, s.g !== lines);
        const u = bufferText();
        setCursor(clampNormal(u, lines ? firstNonBlank(u, start) : start));
    }

    // S (or gS) on the marked lines (`starts`): around each run of them
    // next to each other, as on those lines selected with V (see
    // surroundSelection), all as one edit. The cursor goes to the first
    // one's open.
    function surroundMarked(t, starts, s) {
        const blocks = markedBlocks(t, starts);
        surroundAll(t, blocks.map(b => {
            const end = Math.min(b.end + 1, t.length);
            return { left: { start: b.start, end: b.start }, right: { start: end, end: end } };
        }), surroundPair(s, ""), true, !s.g);
        const u = bufferText();
        setCursor(clampNormal(u, firstNonBlank(u, blocks[0].start)));
    }

    // ---- Command line ------------------------------------------------------

    // Runs `line`, a : command or a / or ? search, which with `operator`
    // (see searchOperator) is that operator's motion: d/foo deletes up to
    // foo, as dn would once the search is foo's (vim's: exclusive, and
    // fills "1). The motion keeps the search (see motion's n), so . looks
    // for foo again, whatever was searched for since, as in vim.
    function runCommandLine(line, operator) {
        const kind = line[0], body = line.slice(1);
        if (kind === ":") {
            runEx(body.trim());
            settleCursors();
            return;
        }
        const pattern = body || (lastSearch && lastSearch.pattern);
        if (!pattern)
            return;
        lastSearch = { pattern: pattern, forward: kind === "/" };
        if (operator) {
            const cmd = Object.assign({}, operator, { motion: { name: "n", search: lastSearch } });
            delete cmd.searchMotion;
            execute(cmd);
            return;
        }
        moveBy({ count: 0, motion: { name: "n" } });
    }

    // * and # in visual mode, as Neovim's: a / or ? search for what's
    // selected, as it is (a block's parts one per line, V's lines without
    // the last one's line break), without the prefixes, as searches go
    // (see withoutPrefixes). It leaves visual mode. Unlike Neovim's (from
    // the cursor), it goes on from the selection's end, or back from its
    // start, so # doesn't go to the selection itself first.
    function searchSelection(t, forward) {
        const u = withoutPrefixes(t), part = (s, e) => u.text.slice(unprefixedAt(u, s), unprefixedAt(u, e));
        const r = selectedRange(t, mode, anchor, cursor);
        const text = mode === "visualBlock" ? blockShape(t).lines.map(l => part(l.start, l.end)).join("\n")
            : part(r.start, mode === "visualLine" ? Txt.lineEnd(t, Math.max(anchor, cursor)) : r.end);
        lastVisual = visualState();
        setMode("normal");
        setCursor(clampNormal(t, forward ? Math.max(anchor, cursor) : r.start));
        const line = (forward ? "/" : "?") + Txt.escapeRegExp(text).replace(/\n/g, "\\n");
        addToHistory(line);
        runCommandLine(line);
    }

    // `confirm` is set by :confirm, which runs the command after it.
    function runEx(command, confirm) {
        if (command === "")
            return;
        const r = exRange(command);
        if (r.error) {
            showError(r.error);
            return;
        }
        const c = r.rest.trim();
        // In the command-line window, :q closes it, and what would leave
        // its buffer is refused (see commandWindowRefuses).
        if (commandWindow && r.first === undefined && /^q(?:uit)?!?$/.test(c)) {
            closeCommandWindow();
            return;
        }
        if (commandWindow && commandWindowRefuses(c)) {
            showError(commandWindowRefused);
            return;
        }
        // A range alone goes to its last line.
        if (r.first !== undefined && c === "") {
            const t = bufferText();
            const line = Math.max(1, Math.min(r.last, Txt.countLines(t)));
            if (isVisual)
                setMode("normal");
            toLine(t, Txt.lineToPos(t, line));
            return;
        }
        // :_! is Koil's: the output in the scratchpad (_ in the listing).
        const bang = /^(_\s*)?!/.exec(c);
        if (bang) {
            shellCommand(c.slice(bang[0].length), r.first === undefined ? null : r, !!bang[1]);
            return;
        }
        // So are :_, which shows the scratchpad, and :_put (:_pu), which
        // puts a register in it.
        const scratch = /^_\s*(pu|put)?(?:\s+(.*))?$/.exec(c);
        if (scratch) {
            if (r.first !== undefined)
                showError("E481: No range allowed");
            else if (scratch[1])
                scratchPut(scratch[2] || "");
            else if (scratch[2])
                showError("E488: Trailing characters: " + scratch[2]);
            else
                outside(() => scratchRequested());
            return;
        }
        const sub = substituteParts(c);
        if (sub) {
            const range = substituteRange(command, r, sub.count);
            if (sub.error || range.error)
                showError(sub.error || range.error);
            else
                substitute(range, sub);
            return;
        }
        const g = globalParts(c);
        if (g) {
            if (g.error)
                showError(g.error);
            else
                global(r, g);
            return;
        }
        // Its name (letters, and a ! for those that take one), then after
        // blanks, its argument, for those that take one.
        const m = /^([a-zA-Z]+!?)(?:\s+(.*))?$/.exec(c);
        const arg = m && m[2] || "";
        const ex = m && exCommands().find(x => x.names.test(m[1]) && (x.takesArg || !arg));
        if (r.first !== undefined && !(ex && ex.takesRange))
            showError("E481: No range allowed");
        else if (ex)
            ex.run(arg, m[1], confirm, r);
        else
            showError("E492: Not an editor command: " + c);
    }

    // Whether the Ex command `c` (without its range) leaves the buffer, which
    // the command-line window refuses, as vim does: a shell command, the
    // scratchpad (:_, :_put), and the exCommands that say so, and Koil's
    // keys. Not :h nor :reg, whose boxes give the keys back.
    function commandWindowRefuses(c) {
        if (/^(_\s*)?!/.test(c) || /^_\s*(pu|put)?(?:\s|$)/.test(c))
            return true;
        const m = /^([a-zA-Z]+!?)(?:\s|$)/.exec(c);
        const ex = m && exCommands().find(x => x.names.test(m[1]));
        return !!ex && (ex.leaves === true || ex.keys !== undefined);
    }

    // The Ex commands runEx knows but :s, :g and ! (see substituteParts,
    // globalParts and shellCommand), which take what follows them without
    // a blank between: the `names` a command's name (with a ! after it, for
    // those that take one) is one of, whether it `takesArg` and
    // `takesRange`, and what it does, given the argument, the name,
    // whether :confirm runs it and the range (see exRange). The command
    // line colors their names (see commandLineParts), and Tab completes
    // them to their `full` names, but for those of Koil's `keys` that do
    // nothing here (see commandNames). Those that `leaves` the buffer, and
    // Koil's keys, are refused in the command-line window.
    function exCommands() {
        return [
            { names: /^w(?:rite)?!?$/, full: ["write"], leaves: true,
                run: (arg, name) => outside(() => writeRequested(false, false, name.endsWith("!"))) },
            { names: /^(?:wq!?|x!?|xit|exit)$/, full: ["wq", "xit", "exit"], leaves: true,
                run: (arg, name) => outside(() => writeRequested(true, false, name.endsWith("!"))) },
            { names: /^q(?:a|uit|all)?$/, full: ["quit", "qall"], leaves: true,
                run: (arg, name, confirm) => outside(() => quitRequested(false, !!confirm, name.startsWith("qa"))) },
            { names: /^q(?:a|uit|all)?!$/, leaves: true,
                run: (arg, name) => outside(() => quitRequested(true, false, name.startsWith("qa"))) },
            { names: /^noh(?:l|lsearch)?$/, full: ["nohlsearch"], run: () => {
                highlightPattern = "";
                highlightsCleared();
            } },
            { names: /^conf(?:i|ir|irm)?$/, full: ["confirm"], takesArg: true,
                run: arg => arg ? runEx(arg, true) : showError("E471: Argument required") },
            { names: /^set?$/, full: ["set"], takesArg: true, run: arg => setOptions(arg) },
            { names: /^sy(?:n|nt|nta|ntax)?$/, full: ["syntax"], takesArg: true, run: arg => syntaxCommand(arg) },
            // vim's :spellgood, :spellwrong and :spellundo, which take regular
            // expressions too (/[A-Z]+-\d+/), and the file they're kept in.
            { names: /^spe(?:l|ll|llg|llgo|llgoo|llgood)?$/, full: ["spellgood"], takesArg: true,
                run: arg => arg ? outside(() => wordsRequested(arg, "right")) : showError("E471: Argument required") },
            { names: /^spellu(?:n|nd|ndo)?$/, full: ["spellundo"], takesArg: true,
                run: arg => arg ? outside(() => wordsRequested(arg, "forget")) : showError("E471: Argument required") },
            { names: /^spellw(?:r|ro|ron|rong)?$/, full: ["spellwrong"], takesArg: true,
                run: arg => arg ? outside(() => wordsRequested(arg, "wrong")) : showError("E471: Argument required") },
            { names: /^spellwo(?:r|rd|rds)?$/, full: ["spellwords"], leaves: true,
                run: () => outside(() => wordsFileRequested()) },
            { names: /^h(?:elp)?$/, full: ["help"], takesArg: true, run: arg => outside(() => helpRequested(arg)) },
            { names: /^e(?:d|di|dit)?!?$/, full: ["edit"], takesArg: true, leaves: true,
                run: (arg, name) => outside(() => editRequested(arg, name.endsWith("!"))) },
            { names: /^sav(?:e|ea|eas)?!?$/, full: ["saveas"], takesArg: true, leaves: true,
                run: (arg, name) => arg ? outside(() => saveAsRequested(arg, name.endsWith("!")))
                    : showError("E471: Argument required") },
            { names: /^emptyt(?:r|ra|ras|rash)?$/, full: ["emptytrash"], leaves: true,
                run: () => outside(() => emptyTrashRequested()) },
            { names: /^skips?$/, full: ["skips"], leaves: true, run: () => outside(() => skipsRequested()) },
            { names: /^(?:reg(?:i|is|ist|iste|ister|isters)?|di(?:s|sp|spl|spla|splay)?)$/,
                full: ["registers", "display"], takesArg: true, run: arg => showRegisters(arg) },
            { names: /^norm(?:a|al)?!?$/, full: ["normal"], takesArg: true, takesRange: true,
                run: (arg, name, confirm, r) => normalCommand(arg, name.endsWith("!"), r) },
            { names: /^d(?:e|el|ele|elet|elete)?$/, full: ["delete"], takesArg: true, takesRange: true,
                run: (arg, name, confirm, r) => deleteCommand(arg, r) },
            // Koil's Space keys (see commandKey): :confirm apply is Space a,
            // which always asks first, where that's a key.
            { names: /^ap(?:p|pl|ply)?$/, full: ["apply"], keys: "  ",
                run: (arg, name, confirm) => commandKey(confirm && commandKeys[" a"] ? " a" : "  ", name) },
            { names: /^undol(?:i|is|ist)?$/, full: ["undolist"], keys: " u",
                run: (arg, name) => commandKey(" u", name) },
            { names: /^rev(?:e|ea|eal)?$/, full: ["reveal"], keys: " r", run: (arg, name) => commandKey(" r", name) },
            { names: /^o(?:p|pe|pen)?$/, full: ["open"], keys: " o", run: (arg, name) => commandKey(" o", name) },
            // :openwith app is Space O, then that app (see main.qml's
            // openWith).
            { names: /^openw(?:i|it|ith)?$/, full: ["openwith"], keys: " O", takesArg: true,
                run: (arg, name) => commandKey(" O", name, arg) },
            // :z is Space j, the recent folders, and :z words goes to the
            // best that has them, as zoxide's z (see main.qml's
            // recentFolders).
            { names: /^z$/, full: ["z"], keys: " j", takesArg: true, run: (arg, name) => commandKey(" j", name, arg) },
            // :find is Space f, and :find words lists what they find at
            // once (see main.qml's startFind).
            { names: /^fin(?:d)?$/, full: ["find"], keys: " f", takesArg: true,
                run: (arg, name) => commandKey(" f", name, arg) },
            // And K, :info.
            { names: /^inf(?:o)?$/, full: ["info"], keys: "K", run: (arg, name) => commandKey("K", name) },
            // And g-, :folder (not :fo, which is vim's :fold).
            { names: /^folder$/, full: ["folder"], keys: "g-", run: (arg, name) => commandKey("g-", name) },
            // And Space p, :preview, the preview pane.
            { names: /^pre(?:v|vi|vie|view)?$/, full: ["preview"], keys: " p",
                run: (arg, name) => commandKey(" p", name) },
            // And Space P, :quicklook (:ql), Quick Look's panel.
            { names: /^(?:ql|quickl(?:o|oo|ook)?)$/, full: ["quicklook"], keys: " P",
                run: (arg, name) => commandKey(" P", name) },
            { names: /^sho(?:r|rt|rtc|rtcu|rtcut|rtcuts)?$/, full: ["shortcuts"], keys: " q",
                run: (arg, name) => commandKey(" q", name) },
            // :settings is Space , (not :se, which is :set), and with
            // arguments, :set for the saved settings.
            { names: /^sett(?:i|in|ing|ings)?$/, full: ["settings"], takesArg: true,
                run: (arg, name) => arg ? setOptions(arg, true) : commandKey(" ,", name) },
            // The web version's: :import! is Space I, a folder, and
            // :export path downloads that path.
            { names: /^imp(?:o|or|ort)?!?$/, full: ["import"], keys: " i",
                run: (arg, name) => commandKey(name.endsWith("!") ? " I" : " i", name) },
            { names: /^exp(?:o|or|ort)?$/, full: ["export"], keys: " e", takesArg: true,
                run: (arg, name) => commandKey(" e", name, arg) },
            // :rm is Space d, on the range's entries if it has one.
            { names: /^rm$/, full: ["rm"], keys: " d", takesRange: true,
                run: (arg, name, confirm, r) => commandKey(" d", name, "", r) }
        ];
    }

    // One of Koil's keys as the Ex command `name` (:apply is Space Space,
    // so a shortcut or -c can say what it does): what `keys` of commandKeys
    // run where vim is, as if they were typed with no count, so it does the
    // same as they do there (:apply in a file saves), and fails where they
    // aren't keys (:undolist in a file). `arg` is the command's argument,
    // for one that takes one (:openwith's app), and `range` its range (:rm's,
    // see exRange), if it has one.
    function commandKey(keys, name, arg, range) {
        const command = commandKeys[keys];
        if (command)
            outside(() => keyCommand(command, 0, arg || "", range && range.first !== undefined ? range : null));
        else
            showError(Txt.key(":" + name) + " does nothing here");
    }

    // :normal (:norm), as vim's: `keys` run as a macro's, written as a
    // shortcut's are (<CR>, <Esc>: Koil has no :exe to type them with),
    // and what they leave half done is ended, as if Esc were typed (see
    // endHalfDone). With a range (`r`, see exRange), on each of its lines,
    // from its start, as @q in visual mode runs one (see runOnLines), so
    // the lines go with the edits, rather than by their numbers, and a line
    // its keys fail on is skipped. Without one, keys that fail fail it, as
    // a command, unlike vim's, which stops only its keys: so -c's next
    // commands don't run (`-c 'norm _' -c 'norm ihi'` typed in the listing
    // when the scratchpad couldn't be shown). With a ! (`plain`), no
    // shortcut takes them, as no mapping takes vim's.
    function normalCommand(keys, plain, r) {
        if (!keys) {
            showError("E471: Argument required");
            return;
        }
        let starts = [];
        if (r.first !== undefined) {
            const t = bufferText();
            if (r.first < 1 || r.last > Txt.countLines(t)) {
                showError("E16: Invalid range");
                return;
            }
            const lines = r.lines || Array.from({ length: r.last - r.first + 1 }, (_, i) => r.first + i);
            starts = lines.map(l => Txt.lineToPos(t, l));
        }
        // Without a range, at the cursor, and done once its keys ran.
        const whole = r.first === undefined;
        runKeys(macroKeys(keys), 1, ":normal", { starts: starts, count: 1, total: Math.max(1, starts.length),
            due: !whole, whole: whole }, false, plain);
    }

    // Runs Ex commands one after another, each as if typed after a :, as
    // a macro does (Koil's -c on its command line, `label` on the status
    // line): one that fails stops the rest.
    function runCommands(commands, label) {
        let ks = [];
        for (const c of commands)
            ks = ks.concat([":"], Array.from(c), ["<CR>"]);
        chainedRuns = 0;
        batched(() => runKeys(ks, 1, label));
    }

    // The range an Ex command starts with, as { first, last, rest } (lines,
    // from 1), or { rest } if it has none, or { error }: one address or two
    // with a , between (a missing one is the cursor's line), or % for every
    // line. An address is a line number, . (the cursor's), $ (the last), or
    // '< or '> (the first or last of the last visual selection), with +N
    // or -N after it (+ is +1), or those alone, from the cursor's line. A
    // range backwards is turned round. '<,'> after lines were marked is
    // those lines, which `lines` has too (from 1, in order).
    function exRange(c) {
        const t = bufferText(), here = Txt.lineOf(t, cursor);
        if (c[0] === "%")
            return { first: 1, last: Txt.countLines(t), rest: c.slice(1) };
        let i = 0, error = "";
        const address = () => {
            const m = /^\s*(\d+|\.|\$|'[<>])?((?:\s*[-+]\d*)*)/.exec(c.slice(i));
            if (!m[1] && !m[2].trim())
                return null;
            i += m[0].length;
            let n = here;
            if (m[1] === "$") {
                n = Txt.countLines(t);
            } else if (m[1] && m[1][0] === "'") {
                if (!lastVisual) {
                    error = "E20: Mark not set";
                    return null;
                }
                const a = Math.min(lastVisual.anchor, lastVisual.cursor, t.length);
                const b = Math.min(Math.max(lastVisual.anchor, lastVisual.cursor), t.length);
                n = Txt.lineOf(t, m[1] === "'<" ? a : b);
            } else if (m[1] && m[1] !== ".") {
                n = parseInt(m[1], 10);
            }
            for (const o of m[2].match(/[-+]\d*/g) || [])
                n += (o[0] === "-" ? -1 : 1) * (o.length > 1 ? parseInt(o.slice(1), 10) : 1);
            return n;
        };
        const first = address();
        if (error)
            return { error: error };
        if (!/^\s*,/.test(c.slice(i)))
            return first === null ? { rest: c } : { first: first, last: first, rest: c.slice(i) };
        i = c.indexOf(",", i) + 1;
        const second = address();
        if (error)
            return { error: error };
        const a = first === null ? here : first, b = second === null ? here : second;
        if (lastVisual && lastVisual.mode === "marked" && /^\s*'<\s*,\s*'>\s*$/.test(c.slice(0, i))) {
            const lines = validStarts(t, lastVisual.marked).map(p => Txt.lineOf(t, p));
            return { first: lines[0], last: lines[lines.length - 1], lines: lines, rest: c.slice(i) };
        }
        return { first: Math.min(a, b), last: Math.max(a, b), rest: c.slice(i) };
    }

    // The parts of the command line `line` (with its :, / or ? first) that
    // are colored as it's typed, in order, as { start, end, kind }: its
    // range ("range"), the name of a command runEx knows ("command", and !
    // and _!, and a ! after them for the last one, and _ and _put), and
    // after it, a shell command's % and its modifiers ("file") and \%
    // ("escape"), :set's options ("option"), :e's path ("file"), and :s's
    // and :g's pattern and :s's replacement. A search (/ or ?) is all
    // pattern. A pattern's parts are vim's own and PCRE2's (see
    // Txt.patternParts), a replacement's as Txt.replacementParts has them.
    function commandLineParts(line) {
        const parts = [];
        const add = (start, end, kind) => {
            if (end > start)
                parts.push({ start: start, end: end, kind: kind });
        };
        // The parts of a pattern or a replacement that starts at `at`.
        const addAt = (at, some) => {
            for (const p of some)
                add(at + p.start, at + p.end, p.kind);
        };
        if (line[0] === "/" || line[0] === "?")
            addAt(1, Txt.patternParts(line.slice(1)));
        if (line[0] !== ":")
            return parts;
        const blanks = at => at + /^\s*/.exec(line.slice(at))[0].length;
        let i = blanks(1);
        const range = /^(?:%|[\d.$,+\-\s]*(?:'[<>][\d.$,+\-\s]*)*)/.exec(line.slice(i))[0].replace(/\s+$/, "");
        add(i, i + range.length, "range");
        // A command, and after :confirm, the one it runs.
        for (i = blanks(i + range.length); ; i = blanks(i)) {
            const rest = line.slice(i), bang = /^(?:_\s*)?!!?/.exec(rest);
            if (bang) {
                add(i, i + bang[0].length, "command");
                // As shell::expand reads it: \ and the character after it,
                // where \% is a % (and \<cfile> a <cfile>).
                for (let k = i + bang[0].length; k < line.length; k++) {
                    if (line[k] === "\\") {
                        const escaped = line[k + 1] === "%" ? 2 : line.startsWith("<cfile>", k + 1) ? 8 : 0;
                        add(k, k + escaped, "escape");
                        k += Math.max(escaped, 2) - 1;
                    } else if (line[k] === "%" || line.startsWith("<cfile>", k)) {
                        const file = /^(?:%|<cfile>)(?::[phtre])*/.exec(line.slice(k))[0];
                        add(k, k + file.length, "file");
                        k += file.length - 1;
                    }
                }
                return parts;
            }
            const scratch = /^_(?:\s*put?)?(?![a-zA-Z])/.exec(rest);
            if (scratch) {
                add(i, i + scratch[0].length, "command");
                return parts;
            }
            const letters = /^[a-zA-Z]*/.exec(rest)[0], sub = substituteName(rest);
            if (sub !== null) {
                add(i, i + (sub === "&" && rest[1] === "&" ? 2 : sub.length), "command");
                // Its pattern and replacement, after the delimiter that
                // follows its name (see substituteParts).
                const args = substituteNames.includes(sub) ? Txt.substituteArgs(rest.slice(sub.length)) : null;
                if (args) {
                    const at = i + sub.length + 1;
                    addAt(at, Txt.patternParts(args.pattern));
                    if (args.replacement !== null)
                        addAt(at + args.pattern.length + 1, Txt.replacementParts(args.replacement));
                }
                return parts;
            }
            // :g's name, its pattern, and the command it runs, as one of
            // its own.
            const g = globalParts(rest);
            if (g) {
                add(i, i + g.name.length, "command");
                if (!g.error)
                    addAt(i + g.patternAt, Txt.patternParts(g.pattern));
                if (g.command) {
                    for (const p of commandLineParts(":" + g.command))
                        add(i + g.at + p.start - 1, i + g.at + p.end - 1, p.kind);
                }
                return parts;
            }
            const name = letters + (rest[letters.length] === "!" ? "!" : "");
            if (!letters || !exCommands().some(x => x.names.test(name)))
                return parts;
            add(i, i + name.length, "command");
            i += name.length;
            if (/^conf/.test(name))
                continue;
            const args = blanks(i);
            if (/^set?$|^sett/.test(name)) {
                // As setOptions reads them.
                const words = /(?:\\.|\S)+/g, known = optionsFor(/^sett/.test(name));
                words.lastIndex = args;
                for (let w; (w = words.exec(line));) {
                    const m = /^(no|inv)?([a-z]+)/.exec(w[0]);
                    if (m && known.some(o => o.name === m[2] || o.short === m[2]))
                        add(w.index, w.index + m[0].length, "option");
                }
            } else if (/^e(d|di|dit)?!?$/.test(name)) {
                add(args, line.replace(/\s+$/, "").length, "file");
            }
            return parts;
        }
    }

    // ---- Command-line completion -------------------------------------------
    // Tab in a : command completes the word before the cursor as Tab in
    // the path field does (see Completion): a command's name, :set's and
    // :settings' options (with their no and inv) and after an option's
    // =, its values (sort's, theme's, the fonts) or what it is now, a
    // :help topic, :syntax's on and off, :e's and :sav's path, to a dir
    // or a file (`pathCompleter`, as the path field's to a dir), or a
    // shell command's word after :!, a command on its PATH or a path,
    // written as its shell reads it (`shellCompleter`). It fills in the only one, or
    // what they all start with, and once that adds nothing it shows them
    // (`commandCompletion`, which a CompletionList draws over the status
    // line): Tab and Shift+Tab (Down and Up, Ctrl-N and Ctrl-P) pick the
    // next or previous one, Enter takes it, Esc closes them, typing and
    // Backspace narrow them (and follow on to the next word's, as a `/`
    // in the path field does), and other keys close them and then do what
    // they do. Elsewhere (a search, a pattern) Tab is typed, as before.

    // A key while the command line's options show (see commandLineKey).
    // Returns whether it took the key.
    function commandCompletionKey(tok) {
        const c = commandCompletion;
        const step = { "<Tab>": 1, "<Down>": 1, "<C-n>": 1, "<S-Tab>": -1, "<Up>": -1, "<C-p>": -1 }[tok];
        if (step) {
            const n = c.options.length;
            commandCompletion = Object.assign({}, c, { index: (c.index + step + n) % n });
            return true;
        }
        if (tok === "<CR>") {
            takeCommandCompletion(c.index);
            return true;
        }
        // Like a lone modifier.
        if (tok === null)
            return false;
        commandCompletion = null;
        if (tok === "<Esc>")
            return true;
        if (!isSpecial(tok) || tok === "<BS>") {
            commandLineKey(tok);
            if (commandLine !== "")
                showCommandCompletions(c.options[c.index].name);
            return true;
        }
        return false;
    }

    // Tab in the command line: fills in what it can, or else shows the
    // options. False where it completes nothing, for Tab to be typed.
    function completeCommandLine() {
        const r = commandLineCompletions(commandLine, commandCursor);
        if (!r)
            return false;
        if (r.fill)
            editCommandLine(r.start, commandCursor, r.fill);
        else if (r.options.length > 1)
            commandCompletion = { start: r.start, options: r.options, index: 0 };
        return true;
    }

    // Shows the options for what's before the command line's cursor, with
    // `picked` picked if it's one of them; none if there are none, or the
    // one there is is what's written (Enter then runs it).
    function showCommandCompletions(picked) {
        const r = commandLineCompletions(commandLine, commandCursor);
        if (!r || !r.options.length
                || r.options.length === 1 && r.options[0].name === commandLine.slice(r.start, commandCursor))
            return;
        commandCompletion = { start: r.start, options: r.options,
            index: Math.max(0, r.options.findIndex(o => o.name === picked)) };
    }

    // Takes option i of those shown (Enter, or a click).
    function takeCommandCompletion(i) {
        const c = commandCompletion;
        if (c)
            editCommandLine(c.start, commandCursor, c.options[i].name);
    }

    // What Tab completes in the command line `line` (with its : first) at
    // `cursor`: { start, fill, options }, as the path field's completer
    // gives them (see Completion), each option { name, kind } (see
    // commandCompletion), read as commandLineParts reads the line. Null
    // where it completes nothing.
    function commandLineCompletions(line, cursor) {
        if (line[0] !== ":")
            return null;
        const before = line.slice(0, cursor);
        const blanks = at => at + /^\s*/.exec(before.slice(at))[0].length;
        let i = blanks(1);
        const range = /^(?:%|[\d.$,+\-\s]*(?:'[<>][\d.$,+\-\s]*)*)/.exec(before.slice(i))[0].replace(/\s+$/, "");
        // A command, and after :confirm, the one it runs.
        for (i = blanks(i + range.length); ; i = blanks(i)) {
            const rest = before.slice(i), letters = /^[a-zA-Z]*/.exec(rest)[0];
            // A shell command's word (:!, :_!, a range's filter): a
            // command's name or a path.
            const bang = /^(?:_\s*)?!!?/.exec(rest);
            if (bang) {
                if (!shellCompleter)
                    return null;
                const at = i + bang[0].length, r = shellCompleter(before.slice(at));
                return { start: at + r.start, fill: r.fill, options: r.options };
            }
            if (letters === rest)
                return completionsOf(i, letters, commandNames().map(n => ({ name: n, kind: "command" })));
            const name = letters + (rest[letters.length] === "!" ? "!" : "");
            // Its argument, after blanks.
            if (!letters || !/^\s/.test(rest.slice(name.length))
                    || !exCommands().some(x => x.takesArg && x.names.test(name)))
                return null;
            i += name.length;
            if (/^conf/.test(name))
                continue;
            const args = blanks(i), arg = before.slice(args);
            if (/^set?$|^sett/.test(name))
                return optionCompletions(before, args, /^sett/.test(name));
            if (/^h(elp)?$/.test(name))
                return completionsOf(args, arg, helpTopics.map(t => ({ name: t })));
            if (/^sy/.test(name))
                return completionsOf(args, arg, [{ name: "on" }, { name: "off" }]);
            if (/^e(d|di|dit)?!?$|^sav/.test(name) && pathCompleter) {
                const r = pathCompleter(arg, arg.length);
                return { start: args + r.start, fill: r.fill, options: r.options };
            }
            return null;
        }
    }

    // The names a command's name completes to: runEx's full ones (see
    // exCommands), but those of Koil's keys that do nothing here (see
    // commandKey), and :s's and :g's, in order.
    function commandNames() {
        const names = ["substitute", "global", "vglobal"];
        for (const x of exCommands()) {
            if (x.full && (!x.keys || commandKeys[x.keys]))
                names.push(...x.full);
        }
        return names.sort();
    }

    // What Tab completes in :set's (or with `saved`, :settings') arguments,
    // which start at `args` in `before`, the command line up to the cursor:
    // the word there, read as setOptions reads it (\ escapes a blank), is
    // an option's name, full or short, after a no or inv for one that's on
    // or off, completed to its full name, or after a name and its =, the
    // option's value: one of its values (sort's, theme's), a font, a name
    // to take out of a list (findskip-=), or else what it is, as vim's Tab puts it in, once nothing is written.
    function optionCompletions(before, args, saved) {
        const word = /(?:\\.|\S)*$/.exec(before.slice(args))[0], at = before.length - word.length;
        const known = optionsFor(saved);
        const setting = /^([a-z]+)([-+^]?)[=:]/.exec(word);
        if (setting) {
            const o = known.find(x => x.name === setting[1] || x.short === setting[1]);
            const part = word.slice(setting[0].length);
            const escaped = v => String(v).replace(/([\\ ])/g, "\\$1");
            let values = [];
            if (!o || typeof o.default === "boolean") {
                values = [];
            } else if (o.values) {
                values = o.values;
            } else if (o.list && setting[2]) {
                // Those it has, to take out.
                values = setting[2] === "-" ? Txt.namesIn(saved ? savedSettings.value(o.property) : vim[o.property]) : [];
            } else if (o.property === "fontFamily") {
                fontFamiliesNeeded();
                values = fontFamilies;
            } else if (part === "") {
                const now = saved ? savedSettings.value(o.property) : vim[o.property];
                values = now === "" || now === undefined ? [] : [now];
            }
            return completionsOf(at + setting[0].length, part, values.map(v => ({ name: escaped(v) })));
        }
        const names = known.map(o => ({ name: o.name, also: o.short, kind: "option" }));
        for (const no of ["no", "inv"]) {
            if (word.startsWith(no)) {
                for (const o of known.filter(x => typeof x.default === "boolean"))
                    names.push({ name: no + o.name, also: o.short ? no + o.short : "", kind: "option" });
            }
        }
        return completionsOf(at, word, names.sort((a, b) => a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
    }

    // The options for `part`, written from `start` in the command line, of
    // `choices` ({ name, also, kind }, `also` another name it's written
    // as: an option's short one): those whose names start with it, or
    // else that have its characters in order, as the path field's do (`vws`
    // is visualwhitespace), case ignored unless it has an uppercase letter;
    // and what Tab fills in (see Completion), if that adds something.
    function completionsOf(start, part, choices) {
        const ignoreCase = part === part.toLowerCase();
        const cased = t => ignoreCase ? t.toLowerCase() : t;
        const p = cased(part);
        const inOrder = t => {
            let k = 0;
            for (const ch of t) {
                if (k < p.length && ch === p[k])
                    k++;
            }
            return k === p.length;
        };
        let options = choices.filter(c => cased(c.name).startsWith(p) || c.also && cased(c.also).startsWith(p));
        const fuzzy = !options.length;
        if (fuzzy)
            options = choices.filter(c => inOrder(cased(c.name)));
        let shared = options.length ? options[0].name : "";
        for (const o of options) {
            let k = 0;
            while (k < shared.length && k < o.name.length && shared[k] === o.name[k])
                k++;
            shared = shared.slice(0, k);
        }
        const fills = options.length === 1 || shared.length > part.length
            && (fuzzy ? inOrder(cased(shared)) : cased(shared).startsWith(p));
        const fill = fills ? options.length === 1 ? options[0].name : shared : "";
        return { start: start, fill: fill === part ? "" : fill, options: options };
    }

    // :!command (see shellRequested), on the lines of `range` if not null,
    // its output for the scratchpad with `scratchpad`. A ! it starts with is
    // the last one (:!! runs it again).
    function shellCommand(command, range, scratchpad) {
        if (command[0] === "!") {
            if (!lastShell) {
                showError("E34: No previous command");
                return;
            }
            command = lastShell + command.slice(1);
        }
        if (!command.trim()) {
            showError("E471: Argument required");
            return;
        }
        if (range && (range.first < 1 || range.last > Txt.countLines(bufferText()))) {
            showError("E16: Invalid range");
            return;
        }
        lastShell = command;
        if (isVisual)
            leaveVisual();
        outside(() => shellRequested(command, range, scratchpad));
    }

    // The text of lines first to last (from 1), or of `lines` (from 1, in
    // order: marked ones), for a filter to take (see filterLines), each
    // without its prefix (see Prefixes) and with a line break after it.
    function filterInput(first, last, lines) {
        const t = bufferText(), text = (ls, le) => t.slice(prefixEnd(t, ls), le);
        if (!lines && !linePrefixes)
            return t.slice(Txt.lineToPos(t, first), Txt.lineEnd(t, Txt.lineToPos(t, last))) + "\n";
        const shown = [];
        for (const l of lines || Array.from({ length: last - first + 1 }, (_, k) => first + k)) {
            const ls = Txt.lineToPos(t, l);
            shown.push(text(ls, Txt.lineEnd(t, ls)));
        }
        return shown.join("\n") + "\n";
    }

    // Puts `text` in place of lines first to last (from 1), as a change of
    // its own: a filter's output (see shellRequested), its lines with a
    // prefix each (see prefixLines). For null (it wrote nothing, not even
    // a blank line, which is ""), the lines go, as with dd. The cursor goes to the first of them. With `lines` (from 1, in
    // order: marked ones), only those, as if they were together: the text
    // goes where the first one is, and the others go.
    function filterLines(first, last, text, lines) {
        if (refusesChange())
            return;
        batched(() => {
            beginChange();
            const t = bufferText();
            let s = Txt.lineToPos(t, first);
            if (lines) {
                const starts = lines.map(l => Txt.lineToPos(t, l));
                const gone = removals(t, markedBlocks(t, text === null ? starts : starts.slice(1)));
                const e = Txt.lineEnd(t, s), p = prefixLines(s, e, text ?? "", []);
                replaceRanges(text === null ? gone : [{ start: s, end: e, text: p.text, entries: p.entries }].concat(gone));
            } else {
                let e = Txt.lineEnd(t, Txt.lineToPos(t, last));
                if (text === null && e < t.length)
                    e++;
                else if (text === null && s > 0)
                    s--;
                const p = prefixLines(s, e, text ?? "", []);
                replaceRange(s, e, p.text, p.entries);
            }
            const u = bufferText();
            setCursor(clampNormal(u, firstNonBlank(u, Math.min(s, u.length))));
            commitChange(); // during a run, with it (see commitChange)
            const n = lines ? lines.length : last - first + 1;
            if (n > 2)
                showMessage(n + " lines filtered");
        });
    }

    // :_put x (Koil's, after the scratchpad's key and vim's :put): register
    // `name` (the unnamed one for none; with a " before it or not) goes
    // after the scratchpad's last line, as lines whatever it holds, as
    // vim's :put puts them. Koil puts it there (see scratchPutRequested),
    // as vim may be editing something else.
    function scratchPut(name) {
        if (name.length === 2 && name[0] === "\"")
            name = name[1];
        if (name.length > 1) {
            showError("E488: Trailing characters: " + name.slice(1));
            return;
        }
        const r = getRegister(name);
        // "! said why, if it wasn't kept.
        if (!r) {
            if (name !== "!" || !outputMissing(lastOutput?.()))
                showError("E353: Nothing in register " + (name || "\""));
            return;
        }
        const text = r.text.endsWith("\n") ? r.text : r.text + "\n";
        outside(() => scratchPutRequested(text, r.hidden || []));
    }

    // What goes at the end of the text `t` to put the lines `text` (each
    // with its line break, whose icons hide `entries`) after its last
    // line, or in place of an empty text, which is one empty line: {
    // text, entries }.
    function atEnd(t, text, entries) {
        const lead = t === "" ? "" : "\n";
        return { text: lead + text.slice(0, -1), entries: shifted(entries, lead.length) };
    }

    // Puts the lines `text` (see atEnd) after the text's last line, as a
    // change of its own, with the cursor on the last of them, as vim's
    // :$put: what :_put puts in the scratchpad, while it's shown.
    function putAtEnd(text, entries) {
        batched(() => {
            beginChange();
            const t = bufferText(), p = atEnd(t, text, entries);
            replaceRange(t.length, t.length, p.text, p.entries);
            const u = bufferText();
            setCursor(clampNormal(u, firstNonBlank(u, u.length)));
            commitChange(); // during a run, with it (see commitChange)
        });
    }

    // What putAtEnd would make of a buffer vim isn't editing (the
    // scratchpad, while something else is shown), whose text is `t` and
    // state `state` (leaveBuffer's, or null): { text, state }, for
    // enterBuffer, with the change as an undo step of its own.
    function putInState(t, state, text, entries) {
        const s = state || {}, p = atEnd(t, text, entries);
        if (p.text === "")
            return { text: t, state: state };
        const u = t + p.text, list = (s.hidden || []).concat(shifted(p.entries, t.length));
        // The last line's first non-blank, as firstNonBlank finds it in the
        // scratchpad, not in the listing vim may be in.
        const c = pastIndent(u, Txt.lineStart(u, u.length), list);
        const step = { start: t.length, removed: "", inserted: own(p.text), removedHidden: [],
            insertedHidden: p.entries, cursor: s.cursor || 0 };
        return { text: u, state: Object.assign({}, s, {
            cursor: Txt.clampNormal(u, c),
            wantCol: undefined, // the cursor's (see enterBuffer)
            undoStack: (s.undoStack || []).concat([step]),
            redoStack: [],
            hidden: list
        }) };
    }

    // Puts `text` in place of all of the text, as a change of its own: what
    // :_! ran wrote, in the scratchpad (see shellRequested). The cursor goes
    // to its start.
    function replaceWhole(text) {
        batched(() => {
            beginChange();
            replaceRange(0, bufferText().length, text);
            setCursor(clampNormal(bufferText(), 0));
            commitChange(); // during a run, with it (see commitChange)
        });
    }

    // ---- Global ------------------------------------------------------------
    // :[range]g/pattern/[command] (:global), as vim's, over every line
    // without a range: the lines a match of the pattern starts on (as /'s,
    // through the text without its prefixes, so a line starts at its
    // name), or with :g! and :v (:vglobal), the others. Without a command,
    // it marks them (see Marked lines), where vim's prints them, so the
    // keys for marked lines act on them; with one, it runs it on each, from
    // the first, as if typed there (see runOnLines): one change, which
    // leaves out a line it took away, and goes on with the next line after
    // one it fails on (vim's stops). As in vim, its :s's say nothing on
    // the way (one that finds nothing is no error), nor do its :d's, and
    // once it's done, what its :s's replaced is counted, or else how many
    // lines came or went (see globalDone).

    // Ex command c (after its range) as a :g: { name, pattern, patternAt,
    // command, at, invert }: its name as typed (with :g!'s !), the pattern
    // between the character after it (any but a letter, \, ", | and !, as
    // in vim) and the next one, unescaped (the rest, if there's none), ""
    // for the last search's, which starts at `patternAt` in c, and the
    // command after that, which starts at `at`; `invert` for :g! and :v.
    // Null if c isn't a :g, { name, error } if it has no pattern.
    function globalParts(c) {
        const word = /^[a-zA-Z]*/.exec(c)[0];
        const v = word !== "" && "vglobal".startsWith(word);
        if (!v && !(word !== "" && "global".startsWith(word)))
            return null;
        const name = word + (!v && c[word.length] === "!" ? "!" : "");
        const i = name.length + /^\s*/.exec(c.slice(name.length))[0].length, d = c[i];
        if (d === undefined)
            return { name: name, error: "E148: Regular expression missing from :global" };
        if (/[a-zA-Z\\"|!]/.test(d))
            return { name: name, error: "E146: Regular expressions can't be delimited by letters" };
        let j = i + 1;
        while (j < c.length && c[j] !== d)
            j += c[j] === "\\" ? 2 : 1;
        const after = Math.min(j + 1, c.length), at = after + /^\s*/.exec(c.slice(after))[0].length;
        return { name: name, pattern: c.slice(i + 1, Math.min(j, c.length)), patternAt: i + 1,
            command: c.slice(at).trim(), at: at, invert: v || name.endsWith("!") };
    }

    // Runs the :g `g` (see globalParts) over the range r (see exRange):
    // every line without one, or the marked ones for '<,'> after lines were
    // marked. Its pattern becomes the last search's, as in vim, but isn't
    // highlighted, as after :s (see substitute).
    function global(r, g) {
        if (globalRun()) {
            showError("E147: Cannot do " + Txt.key(":global") + " recursive");
            return;
        }
        const pattern = g.pattern || (lastSearch ? lastSearch.pattern : "");
        if (!pattern) {
            showError("E35: No previous regular expression");
            return;
        }
        const t = bufferText(), n = Txt.countLines(t);
        const first = r.first === undefined ? 1 : r.first, last = r.first === undefined ? n : r.last;
        if (first < 1 || last > n) {
            showError("E16: Invalid range");
            return;
        }
        lastSearch = { pattern: pattern, forward: lastSearch ? lastSearch.forward : true };
        highlightPattern = "";
        const lines = r.lines || Array.from({ length: last - first + 1 }, (_, i) => first + i);
        const starts = globalLines(t, startsOfLines(t, lines), pattern, g.invert);
        if (!starts.length) {
            showMessage((g.invert ? "Pattern found in every line: " : "Pattern not found: ") + pattern);
            return;
        }
        if (!g.command) {
            setMarked(starts);
            showMessage(counted(starts.length, "line", "lines") + " marked");
            return;
        }
        const counts = { lines: n, subs: 0, subLines: 0, matches: 0, matchLines: 0 };
        // Only :d, and nothing it would have to go line by line for.
        const d = /^d(?:e|el|ele|elet|elete)?(?:\s+([a-zA-Z"_+*\-]))?$/.exec(g.command);
        if (d && !unchangeable && !cursors.length && !findScope) {
            deleteEach(t, starts, d[1] || null);
            globalDone(counts);
            return;
        }
        // Its keys as :normal!'s, which no shortcut takes.
        runKeys([":"].concat(Array.from(g.command), ["<CR>"]), 1, ":g", { starts: starts, count: 1,
            total: starts.length, due: true, global: counts }, false, true);
    }

    // Deletes the lines of t (the buffer's text) that start at `starts`
    // (sorted) into `reg`, as :d on each of them would, one after another,
    // but as one edit (:g/x/d): each goes in the register alone, so "1 to
    // "9 have the last nine, and the cursor goes where the last one was.
    function deleteEach(t, starts, reg) {
        const last = starts[starts.length - 1], late = starts.slice(-9), early = starts.slice(0, -9);
        const put = lines => {
            const x = linesText(t, markedBlocks(t, lines));
            setRegister(reg, x.text, true, false, x.entries);
        };
        setCursor(clampNormal(t, starts[0]));
        beginChange();
        // An uppercase register gets all of them, the others the last ones.
        if (early.length && reg && /^[A-Z]$/.test(reg))
            put(early);
        for (const ls of late)
            put([ls]);
        const at = clampNormal(t, last), edits = removals(t, markedBlocks(t, starts));
        catchUpVisual(t);
        const visual = lastVisual && lastVisual.mode !== "marked" ? visualPastLines(lastVisual, t, starts, edits)
            : lastVisual;
        replaceRanges(edits);
        // Not where the edit from the first line to the last one took it.
        lastVisual = visual;
        const u = bufferText();
        wantCol = Txt.column(t, at);
        toLine(u, Math.min(movedPast(at, edits), u.length));
        commitChange(); // during a run, with it (see commitChange)
    }

    // Where a selection `v` (see lastVisual) of t is once the lines at
    // `starts` are deleted one after another (`edits`, all together), as
    // movedVisual has it: from a line that goes, on the line after it, at
    // its column if that's as long, or from the last one, on the line
    // before (at its end, from an empty one).
    function visualPastLines(v, t, starts, edits) {
        const at = q => {
            const p = Math.min(q, t.length);
            let ls = Txt.lineStart(t, p), col = p - ls;
            while (has(starts, ls)) {
                const le = Txt.lineEnd(t, ls);
                if (le < t.length) {
                    ls = le + 1;
                } else {
                    if (ls === le)
                        col = Infinity;
                    // Those before it that go are gone by then.
                    while (has(starts, ls)) {
                        if (ls === 0)
                            return 0;
                        ls = Txt.lineStart(t, ls - 1);
                    }
                }
                col = Math.min(col, Txt.lineEnd(t, ls) - ls);
            }
            return movedPast(ls + col, edits);
        };
        const r = Object.assign({}, v, { anchor: at(v.anchor), cursor: at(v.cursor) });
        if (v.selections)
            r.selections = v.selections.map(c => Object.assign({}, c, { pos: at(c.pos), anchor: at(c.anchor) }));
        return r;
    }

    // Those of `starts` (lines' starts in t, sorted) that a match of
    // `pattern` starts on, as / finds it, or with `invert`, the others.
    // Going through the text once, with the first match on each line: a
    // match over several lines leaves out those it goes on to (vim's tries
    // each line).
    function globalLines(t, starts, pattern, invert) {
        const u = withoutPrefixes(t), re = patternRegExp(pattern);
        const from = unprefixedAt(u, starts[0]), to = unprefixedAt(u, Txt.lineEnd(t, starts[starts.length - 1]));
        const hits = re.all(u.text, from, to, undefined, true)
            .map(m => Txt.lineStart(t, prefixedSpan(u, m.index, m.end).start));
        return starts.filter(ls => has(hits, ls) !== invert);
    }

    // What the :g running counts (see globalDone), while its command runs
    // on its lines: { lines, subs, subLines, matches, matchLines }, the
    // text's lines before it, and what its :s's replaced (or with n, found)
    // on how many lines. Null if there's none.
    function globalRun() {
        for (let i = typeahead.length - 1; i >= 0; i--) {
            const e = typeahead[i].each;
            if (e && e.global)
                return e.global;
        }
        return null;
    }

    // A :g's command ran on its last line: as in vim, what its :s's found
    // with n is counted, or else what they replaced, if over two, or else
    // how many lines came or went, if over two. Otherwise what its command
    // said last stays (an error, say).
    function globalDone(g) {
        const d = Txt.countLines(bufferText()) - g.lines;
        if (g.matches)
            showMessage(counted(g.matches, "match", "matches") + " on " + counted(g.matchLines, "line", "lines"));
        else if (g.subs > 2)
            showMessage(counted(g.subs, "substitution", "substitutions") + " on " + counted(g.subLines, "line", "lines"));
        else if (Math.abs(d) > 2)
            showMessage(Math.abs(d) + (d > 0 ? " more lines" : " fewer lines"));
    }

    // ---- Substitute --------------------------------------------------------
    // :[range]s/pattern/replacement/[flags] [count], as vim's, but its
    // pattern is a JavaScript regular expression with smart case, as /'s
    // is. Its flags: g (every match on a line, not only the first), c (ask
    // about each, see confirmSubstitute), i and I (ignore case, or not), n
    // (only count them), e (no error if there's none) and r (for :s alone
    // and :&, the last search's pattern); & first keeps the last :s's. The
    // count is that many lines from the range's last. :s alone (with flags
    // too), :&, :&& and :~ (:&r) run the last one again, and so do vim's
    // :s with flags after it (:sg, :sgi, :sI). It goes through the text
    // without its prefixes, as a search does, so a line starts at its name.
    // With the range '<,'> (as : types in visual mode), only what was
    // selected: its characters, its block, or its lines (vim's goes over
    // all of their lines).

    readonly property var substituteNames: ["s", "su", "sub", "subs", "subst", "substi", "substit",
        "substitu", "substitut", "substitute"]

    // The name of the :s that c (an Ex command, after its range) is, as
    // typed: one of substituteNames, & (:&&'s second & is a flag), ~, or
    // vim's s with flags after it, the first c, g, i, I or r (:sg is :s g),
    // but for vim's commands of those letters (:scr, :scs, :sil, :sig, :sim,
    // :sre). Null if it isn't one.
    function substituteName(c) {
        const word = /^[a-zA-Z]*/.exec(c)[0];
        if (substituteNames.includes(word) || /^s[cgiIr]/.test(word) && !/^s(?:c[rs]|i[lgm]|re)/.test(word))
            return word;
        return !word && (c[0] === "&" || c[0] === "~") ? c[0] : null;
    }

    // Ex command c (after its range) as a :s: { pattern, replacement,
    // flags, count, own }, where `own` says whether it has its own pattern
    // (:s alone, :& and :~ take the last one's, and its replacement), the
    // pattern is "" for the last search's (:~'s, r's), the replacement is
    // null while it isn't typed, and count is 0 without one. Null if c
    // isn't a :s, { error } if its flags or count are wrong or there's no
    // last :s.
    function substituteParts(c) {
        const name = substituteName(c);
        if (name === null)
            return null;
        const own = substituteNames.includes(name), rest = c.slice(name.length);
        const args = own ? Txt.substituteArgs(rest) : null;
        const last = lastSubstitute;
        if (!args && !last)
            return { error: "E35: No previous regular expression" };
        // :sg's flags are after its s.
        const typed = args ? args.flags.trim() : ((own || name[0] !== "s" ? "" : name.slice(1)) + rest).trim();
        const f = /^(&?)([cegiInr]*)\s*(\d*)$/.exec(typed);
        if (!f)
            return { error: "E488: Trailing characters: " + typed };
        if (f[3] !== "" && Number(f[3]) === 0)
            return { error: "E939: Positive count required" };
        const flags = (f[1] && last ? last.flags : "") + f[2], searched = name === "~" || flags.includes("r");
        const s = args ? { pattern: args.pattern, replacement: args.replacement, own: true }
            : { pattern: searched ? "" : last.pattern, replacement: last.replacement, own: false };
        s.flags = flags.replace(/r/g, ""); // which only picks the pattern
        s.count = Number(f[3]);
        return s;
    }

    // The lines (from 1) :s goes over, from c (an Ex command) and its range
    // r (see exRange): the cursor's line if it has none. With '<,'>, the
    // last selection's `region` (see selectionRegion). With a `count` (see
    // substituteParts), that many lines from the range's last, as far as
    // the text goes, as in vim. { first, last, region }, or { error }.
    function substituteRange(c, r, count) {
        const t = bufferText(), lines = Txt.countLines(t);
        let first = r.first, last = r.last, region = null;
        if (first === undefined) {
            first = last = Txt.lineOf(t, cursor);
        } else if (first < 1 || last > lines) {
            return { error: "E16: Invalid range" };
        } else if (/^\s*'<\s*,\s*'>/.test(c) && !count) {
            region = selectionRegion(t);
        }
        if (count)
            return { first: last, last: Math.min(last + count - 1, lines), region: null };
        return { first: first, last: last, region: region };
    }

    // The last visual selection (or `v`, one like it) as the spans :'<,'>s
    // keeps to, in order and apart: its characters, its block's part of
    // each line, or the marked lines (those next to each other together).
    // Null for lines, which its range is.
    function selectionRegion(t, v) {
        v = v || lastVisual;
        if (!v || v.mode === "visualLine")
            return null;
        if (v.mode === "marked")
            return markedBlocks(t, validStarts(t, v.marked));
        if (v.mode === "visualBlock") {
            return blockShape(t, undefined, undefined, v).lines.filter(l => l.end > l.start)
                .map(l => ({ start: l.start, end: l.end }));
        }
        const a = Math.min(v.anchor, v.cursor, t.length), b = Math.min(Math.max(v.anchor, v.cursor), t.length);
        return [{ start: a, end: Txt.charEnd(t, b) }];
    }

    // Whether the match m ({ start, end }) is all in one of region's spans.
    function inRegion(region, m) {
        // the first span that ends at m's start or after
        const k = Txt.partition(0, region.length, i => region[i].end < m.start);
        return k < region.length && region[k].start <= m.start && m.end <= region[k].end;
    }

    // ---- Find in Selection -------------------------------------------------
    // The find bar can keep to a selection (findScope), which it takes as
    // it opens with one that isn't its query, or when it's turned on.

    // What Find in Selection keeps to: the selection, or else the marked
    // lines, or else the last selection (gv's), as spans (see
    // selectionRegion), with lines from the first one's start to the last
    // one's end, and the extra selections (see Multiple selections), those
    // that overlap as one. Null if there's none.
    function selectionScope() {
        const t = bufferText();
        const v = isVisual ? visualState()
            : marked.length ? markedVisual(marked) : lastVisual;
        if (!v)
            return null;
        if (v.mode === "visualLine") {
            const a = Math.min(v.anchor, v.cursor, t.length), b = Math.min(Math.max(v.anchor, v.cursor), t.length);
            return [{ start: Txt.lineStart(t, a), end: Txt.lineEnd(t, b) }];
        }
        let region = selectionRegion(t, v);
        if (v.selections) {
            const all = sortedBy(region.concat(v.selections.map(c =>
                selectionRegion(t, { mode: "visual", anchor: c.anchor, cursor: c.pos })[0])), s => s.start);
            region = [];
            for (const s of all) {
                const last = region[region.length - 1];
                if (last && s.start < last.end)
                    last.end = Math.max(last.end, s.end);
                else
                    region.push({ start: s.start, end: s.end });
            }
        }
        return region.length ? region : null; // a block of empty lines
    }

    // Sets findScope (null for none). The marked lines it's made of are
    // used, as by a command: unmarked, for gv to mark again.
    function setFindScope(spans) {
        if (spans && marked.length && !isVisual) {
            lastVisual = markedVisual(marked);
            setMarked([]);
        }
        findScope = spans;
        if (spans)
            trackedText = bufferText();
    }

    // Moves findScope past an edit that put `length` characters in place of
    // [start, end). Text put in at a span's edge goes in it, so undoing a
    // replacement there puts it back in.
    function moveScope(start, end, length) {
        const list = findScope, d = length - (end - start);
        // the first span that ends at the edit or after
        const lo = Txt.partition(0, list.length, i => list[i].end < start);
        if (lo === list.length)
            return;
        const moved = list.slice(0, lo);
        for (let i = lo; i < list.length; i++) {
            const s = list[i];
            moved.push({
                start: s.start <= start ? s.start : s.start >= end ? s.start + d : start,
                end: s.end >= end ? s.end + d : s.end <= start ? s.end : start + length
            });
        }
        findScope = moved;
    }

    // What :s with these flags looks for: smart case, unless i or I says
    // (the last one).
    function substituteRegExp(pattern, flags) {
        const i = flags.lastIndexOf("i"), I = flags.lastIndexOf("I");
        return patternRegExp(pattern, i < 0 && I < 0 ? undefined : i > I);
    }

    // The matches of `re` (see Txt.regExp) that :s replaces in t, as
    // { start, end, match }: those that start on the lines first to last
    // (from 1), only the first on each line unless `all` (g), and only
    // those in `region`, if it's given (so the first in it on each line).
    function substituteMatches(t, first, last, region, re, all) {
        const u = withoutPrefixes(t), s = u.text;
        const from = unprefixedAt(u, Txt.lineToPos(t, first));
        const to = unprefixedAt(u, Txt.lineEnd(t, Txt.lineToPos(t, last)));
        const found = [];
        const take = m => {
            const r = prefixedSpan(u, m.index, m.end);
            if (region && !inRegion(region, r))
                return false;
            found.push({ start: r.start, end: r.end, match: m });
            return true;
        };
        if (all || !region) {
            re.all(s, from, to, undefined, !all).forEach(take);
            return found;
        }
        // A line's first in the region may come after others on it.
        for (let at = from, m; (m = re.first(s, at)) !== null && m.index <= to;) {
            at = Txt.afterMatch(s, m);
            if (!take(m))
                continue;
            const nl = s.indexOf("\n", m.index); // on to the next line
            if (nl < 0)
                break;
            at = Math.max(at, nl + 1);
        }
        return found;
    }

    // What t (the buffer's text) becomes with each of `found` (see
    // substituteMatches) replaced by what textFor gives it (for :s, see
    // Txt.substitution): { start, end, text, entries } to put in place of
    // [start, end) of t, from the first match to the end of the last (the
    // hidden text between them stays), `spans`, where each replacement is
    // in the new text, as { start, end }, and `cuts`, what each took the
    // place of in t. A line a replacement starts gets a prefix (see
    // prefixLines), and one joined to the line before, as its line break is
    // replaced, loses its own (see withPrefixes).
    function substituted(t, found, textFor) {
        const entries = [], spans = [], texts = found.map(textFor);
        let i = 0;
        const cuts = found.map((f, k) => {
            let cut = texts[k].endsWith("\n") ? f : withPrefixes(t, f, texts[k] !== "");
            if (cut.start < i) // its line was joined already
                cut = withPrefixes(t, f, true);
            i = cut.end;
            return cut;
        });
        const start = cuts[0].start;
        let text = "";
        i = start;
        cuts.forEach((f, k) => {
            for (const h of shifted(hiddenIn(hidden, i, f.start), text.length))
                entries.push(h);
            text += t.slice(i, f.start);
            const r = prefixLines(f.start, f.end, texts[k], []).text;
            spans.push({ start: start + text.length, end: start + text.length + r.length });
            text += r;
            i = f.end;
        });
        return { start: start, end: i, text: text, entries: entries, spans: spans, cuts: cuts };
    }

    // "1 line", "3 lines".
    function counted(n, one, many) {
        return n + " " + (n === 1 ? one : many);
    }

    // Runs the :s `s` (see substituteParts) over `range` (see
    // substituteRange), as a change of its own, as in vim: the cursor goes
    // to the first non-blank of the last line it changed, its pattern is
    // the last search's, and over two replacements are counted in the
    // status line. Unlike vim's, it highlights nothing after: the pattern
    // may match what replaced it (s(?=;) the s left of ss;). With n,
    // which replaces nothing, it highlights the matches it counted, as /.
    function substitute(range, s) {
        const pattern = s.pattern || (lastSearch ? lastSearch.pattern : "");
        if (!pattern) {
            showError("E35: No previous regular expression");
            return;
        }
        const replacement = s.replacement || "";
        lastSubstitute = { pattern: pattern, replacement: replacement, flags: s.flags };
        lastSearch = { pattern: pattern, forward: lastSearch ? lastSearch.forward : true };
        highlightPattern = "";
        // A :g it runs for counts what it does (see globalRun).
        const g = globalRun();
        const t = bufferText();
        const found = substituteMatches(t, range.first, range.last, range.region,
            substituteRegExp(pattern, s.flags), s.flags.includes("g"));
        if (!found.length) {
            if (!s.flags.includes("e") && !g)
                showError("E486: Pattern not found: " + pattern);
            return;
        }
        // The lines they're on, going through the text once (Txt.lineOf at
        // each of 120,000 matches took 4 s), each numbered (`line`) for c.
        let lines = 0, lineEnd = -1;
        for (const f of found) {
            if (f.start > lineEnd) {
                lines++;
                lineEnd = t.indexOf("\n", f.start);
                if (lineEnd < 0)
                    lineEnd = t.length;
            }
            f.line = lines;
        }
        if (s.flags.includes("n")) {
            highlightPattern = pattern;
            if (g) {
                g.matches += found.length;
                g.matchLines += lines;
            } else {
                showMessage(counted(found.length, "match", "matches") + " on " + counted(lines, "line", "lines"));
            }
            return;
        }
        if (refusesChange())
            return;
        const textFor = f => Txt.substitution(replacement, f.match);
        if (s.flags.includes("c")) {
            // :g's keys go on with its next line, so nothing would answer.
            if (g)
                showError("Can't ask in " + Txt.key(":g") + ": mark the lines with " + Txt.key(":g/pattern/") + ", then "
                    + Txt.key(":s") + " on them");
            else
                confirmSubstitute(found, replacement, textFor);
            return;
        }
        // In a batch, where prefixLines reads the text at each match as it's
        // kept, rather than as the editor gives it.
        batched(() => {
            const r = substituted(t, found, textFor);
            beginChange();
            replaceRange(r.start, r.end, r.text, r.entries);
            const u = bufferText();
            setCursor(clampNormal(u, firstNonBlank(u, r.spans[r.spans.length - 1].end)));
            wantCol = Txt.column(u, cursor);
            commitChange(); // during a run, with it (see commitChange)
        });
        if (g) {
            g.subs += found.length;
            g.subLines += lines;
        } else if (found.length > 2) {
            showMessage(counted(found.length, "substitution", "substitutions") + " on " + counted(lines, "line", "lines"));
        }
    }

    // A :s with the c flag: as vim's, it asks about each of `found` (see
    // substituteMatches, with their `line`s) in turn, in the status line,
    // with the cursor on it and it highlighted as the current one of those
    // left, and the keys answer (see confirmKey). Each replacement is made
    // as it's answered, and all of them are one change, which ends with the
    // questions. `textFor` gives what replaces a match, from `replacement`
    // as typed, which the question shows.
    function confirmSubstitute(found, replacement, textFor) {
        confirmAt({ found: found, index: 0, shift: 0, replacement: replacement, textFor: textFor,
            done: 0, lines: 0, line: 0, from: cursor, at: cursor }, 0);
    }

    // Asks the :s `c` (see confirming) about its match i, or if there's
    // none left, ends it.
    function confirmAt(c, i) {
        if (i >= c.found.length) {
            confirmDone(c);
            return;
        }
        confirming = Object.assign({}, c, { index: i });
        setCursor(clampNormal(bufferText(), c.found[i].start + c.shift));
        showMessage("replace with " + c.replacement + " ("
            + ["y", "n", "a", "q", "l", "^E", "^Y"].map(k => Txt.key(k)).join("/") + ")?");
    }

    // A key while a :s asks (see confirming), as in vim: y replaces the
    // match, l replaces it and stops, n leaves it, a replaces it and every
    // one after it, q, Esc and Ctrl-C stop, and Ctrl-E and Ctrl-Y scroll,
    // as far as the cursor stays in view. Other keys do nothing.
    function confirmKey(tok) {
        const c = confirming, i = c.index;
        switch (tok) {
        case "y":
            confirmAt(confirmReplace(c, i + 1), i + 1);
            break;
        case "l":
            confirmDone(confirmReplace(c, i + 1));
            break;
        case "a":
            confirmDone(confirmReplace(c, c.found.length));
            break;
        case "n":
            confirmAt(c, i + 1);
            break;
        case "q":
        case "<Esc>":
        case "<S-Esc>":
        case "<C-c>":
            confirmDone(c);
            break;
        case "<C-e>":
        case "<C-y>": {
            const y = flickable ? flickable.contentY : 0, at = cursor;
            scrollText(tok === "<C-e>" ? 1 : -1);
            if (cursor !== at) {
                flickable.contentY = y;
                setCursor(at);
            }
            break;
        }
        }
        return true;
    }

    // Replaces the matches of the :s `c` (see confirming) from the one it
    // asks about to `to`, and returns c as it is after.
    function confirmReplace(c, to) {
        const list = c.found.slice(c.index, to).map(f => ({ start: f.start + c.shift, end: f.end + c.shift,
            match: f.match, line: f.line }));
        const r = substituted(bufferText(), list, c.textFor);
        beginChange();
        replaceRange(r.start, r.end, r.text, r.entries);
        let lines = c.lines, line = c.line;
        for (const f of list) {
            if (f.line !== line) {
                lines++;
                line = f.line;
            }
        }
        return Object.assign({}, c, { shift: c.shift + r.text.length - (r.end - r.start), done: c.done + list.length,
            lines: lines, line: line, at: r.spans[r.spans.length - 1].start });
    }

    // Ends the questions of the :s `c` (see confirming): what it replaced is
    // its change, the cursor stays on the last replacement, as vim's (or
    // goes back to where it was, if there's none), and over two are
    // counted, as substitute counts them.
    function confirmDone(c) {
        confirming = null;
        const t = bufferText();
        setCursor(clampNormal(t, c.done ? c.at : c.from));
        wantCol = Txt.column(t, cursor);
        commitChange(); // during a run, with it (see commitChange)
        showMessage(c.done > 2 ? counted(c.done, "substitution", "substitutions") + " on "
            + counted(c.lines, "line", "lines") : "");
    }

    // g&: the last :s again, with its flags, but the last search's pattern,
    // over every line (vim's :%s//~/&).
    function substituteEverywhere() {
        if (!lastSubstitute) {
            showError("E35: No previous regular expression");
            return;
        }
        substitute({ first: 1, last: Txt.countLines(bufferText()), region: null },
            { pattern: "", replacement: lastSubstitute.replacement, flags: lastSubstitute.flags });
    }

    // Like neovim's 'inccommand': while a :s with a pattern of its own is
    // typed, the matches it would replace are highlighted, and once its
    // replacement is (the delimiter after the pattern is), the buffer shows
    // the text as it would make it, with what replaced them highlighted.
    // The command line closing (Esc, Enter, whatever ends it) puts the text
    // back, and then Enter runs it. Each preview is made from the text as
    // it was, put back first, in the same batch, so the editor gets one
    // edit. The view goes to the match from the cursor on, as a search's
    // does (see previewSearch). Not for a :s a macro types.
    function previewSubstitute() {
        const typing = commandLine[0] === ":" && !inChunk;
        if (!typing && !substitution)
            return;
        batched(() => {
            putBack();
            substitution = typing ? typedSubstitution() : null;
            // Before the editor gets the preview, which may scroll it.
            if (substitution && !searchView && flickable)
                searchView = { x: flickable.contentX, y: flickable.contentY };
            flush();
            previewing = !!(substitution && substitution.before);
        });
    }

    // What the :s being typed does to the buffer (see substitution), shown
    // in it once its replacement is typed. Null if the command line isn't
    // such a :s (yet), or it would do nothing.
    function typedSubstitution() {
        const c = commandLine.slice(1).trim(), r = exRange(c);
        const s = r.error ? null : substituteParts(r.rest.trim());
        if (!s || s.error || !s.own || s.pattern === "" && s.replacement === null)
            return null;
        const range = substituteRange(c, r, s.count);
        const pattern = s.pattern || (lastSearch ? lastSearch.pattern : "");
        if (range.error || !pattern)
            return null;
        const t = bufferText();
        const found = substituteMatches(t, range.first, range.last, range.region,
            substituteRegExp(pattern, s.flags), s.flags.includes("g"));
        if (!found.length)
            return null;
        const next = found.findIndex(f => f.start >= cursor);
        const target = next < 0 ? 0 : next;
        // With c, which of them it replaces is up to the answers. None of a
        // text that can't be changed.
        if (s.replacement === null || /[nc]/.test(s.flags) || unchangeable)
            return { spans: found.map(f => ({ start: f.start, end: f.end })), target: target, before: null };
        return previewed(t, found, target, f => Txt.substitution(s.replacement, f.match));
    }

    // Shows in the buffer what replacing `found` (see substituteMatches) in
    // t, its text, by what textFor gives each makes of it, near the view
    // (see previewWindow): the `substitution` that shows it, with `target`
    // the index of the match to show as current. The cursor, the selection
    // drawn and the find bar's scope stay on their characters, a
    // selection's end on the last of a replacement.
    function previewed(t, found, target, textFor) {
        settleHidden();
        const before = { text: t, hidden: hidden, cursors: cursors, cursor: cursor, marked: marked,
            pairs: pairs, findScope: findScope };
        const near = previewWindow(t, found, target), replaced = found.slice(near.from, near.to);
        const done = substituted(t, replaced, textFor);
        const shift = done.text.length - (done.end - done.start);
        previewing = true;
        replaceRange(done.start, done.end, done.text, done.entries);
        const u = bufferText(), at = (p, last) => previewedAt(u, p, done.cuts, done.spans, last);
        setCursor(clampNormal(u, at(cursor, false)));
        if (visualShown) {
            const v = lastVisual, forward = v.anchor <= v.cursor;
            visualShown = { mode: v.mode, anchor: at(v.anchor, !forward), cursor: at(v.cursor, forward),
                wantCol: v.wantCol };
            if (v.marked)
                visualShown.marked = validStarts(u, v.marked.map(p => at(p, false)));
        }
        if (before.findScope)
            findScope = before.findScope.map(s => ({ start: at(s.start, false), end: at(s.end, false) }));
        const spans = found.slice(0, near.from).map(f => ({ start: f.start, end: f.end })).concat(done.spans,
            found.slice(near.to).map(f => ({ start: f.start + shift, end: f.end + shift })));
        return { spans: spans, target: target, before: before };
    }

    // Puts back the text a preview replaced (see substitution), and what
    // was on it, in the batch.
    function putBack() {
        const before = substitution && substitution.before;
        if (!before)
            return;
        previewing = true;
        const d = diff(bufferText(), before.text, [], []);
        if (d)
            koilsEdit(() => replaceRange(d.start, d.end1, before.text.slice(d.start, d.end2)));
        hidden = before.hidden;
        cursors = before.cursors;
        marked = before.marked;
        pairs = before.pairs;
        findScope = before.findScope;
        setCursor(before.cursor);
        if (visualShown)
            visualShown = lastVisual;
    }

    // While the find bar's replace field has the keys, the buffer shows
    // what its Replace All would make of it, as a :s's preview does (see
    // FindBar.previewShown): `found`, the matches in it ({ start, end,
    // match }, as substituteMatches gives them), each replaced by what
    // textFor gives it, the one at the cursor (or after it) as the current
    // one. The bar puts the text back first (endReplacements), in the same
    // batch, so the editor gets one edit. Not while the command line is
    // open, whose :s has the preview.
    function previewReplacements(found, textFor) {
        if (!found.length || commandLine !== "" || substitution || unchangeable)
            return;
        batched(() => {
            const next = found.findIndex(f => f.start >= cursor);
            const s = previewed(bufferText(), found, next < 0 ? 0 : next, textFor);
            s.findBar = true;
            substitution = s;
        });
    }

    // Puts back the text the find bar's preview replaced (see
    // previewReplacements), if the buffer shows it.
    function endReplacements() {
        if (!substitution || !substitution.findBar)
            return;
        batched(() => {
            putBack();
            substitution = null;
            previewing = false;
        });
    }

    // Which of `found` (see substituteMatches) the preview replaces, as
    // { from, to } (indexes): Qt lays out again every line an edit changes
    // (a 20,000-line text took 400 ms a key), so in a long text only those
    // previewMargin lines or less from the view (as previewSearch leaves
    // it, showing the one at `target`), and the others are highlighted as
    // they are. All of them without a view.
    function previewWindow(t, found, target) {
        if (!flickable)
            return { from: 0, to: found.length };
        const y = Math.max(0, (searchView ? searchView.y : flickable.contentY) - textTop);
        let top = Math.floor(y / lineHeight) + 1, bottom = top + Math.ceil(flickable.height / lineHeight);
        if (wrapping) { // those are rows
            top = Txt.lineOf(t, rowStart(t, top - 1));
            bottom = Txt.lineOf(t, rowStart(t, bottom - 1));
        }
        const line = Txt.lineOf(t, found[target].start);
        const inView = line >= top && line <= bottom;
        const from = Txt.lineToPos(t, Math.max(1, (inView ? top : line) - previewMargin));
        const last = Math.min(Txt.countLines(t), (inView ? bottom : line) + previewMargin);
        const to = Txt.lineEnd(t, Txt.lineToPos(t, last));
        // the first of found that starts at p or after
        const firstFrom = p => Txt.partition(0, found.length, i => found[i].start < p);
        return { from: firstFrom(from), to: firstFrom(to + 1) };
    }

    // Where p, of the text as it was, is in u, a :s's preview, which
    // replaced `replaced` (see substituteMatches) by what's at `spans`: on
    // the same character, or in a match, on the first character of what
    // replaced it (the `last` one, for the end of a selection).
    function previewedAt(u, p, replaced, spans, last) {
        // the last one that starts at p or before
        const k = Txt.partition(0, replaced.length, i => replaced[i].start <= p) - 1;
        if (k < 0)
            return p;
        if (p >= replaced[k].end)
            return p + spans[k].end - replaced[k].end;
        return last && spans[k].end > spans[k].start ? Txt.charStart(u, spans[k].end - 1) : spans[k].start;
    }

    // Puts the text back if the buffer shows what the find bar's Replace
    // All would make of it (see previewReplacements), or closes the command
    // line if it shows what a :s being typed would (see
    // previewSubstitute), which puts it back: for main.qml, before it reads
    // the text as the user's.
    function endPreview() {
        if (substitution && substitution.findBar)
            endReplacements();
        else if (previewing)
            commandLineKey("<Esc>");
    }

    // The options :set knows: full name, short name (if any), property,
    // default, for a number option its range, and for a string option other
    // than guifont and shell the values it can have. fontsize isn't vim's
    // (gvim has guifont); its short name is vim's for fsync, which Koil
    // hasn't. guifont is only the family (gvim's also takes a size, like
    // Menlo:h14), and shell only the program (vim's can have arguments).
    // hidden, gitignore, regex, sort, sortreverse, dirsfirst, findskip
    // (names between commas, as vim's wildignore), autosave,
    // autopairs (as the plugins for vim are called), visualwhitespace,
    // spellcode, spellnames, readonly (vim's nomodifiable, see readOnly),
    // theme, confirm, shellenv, previewer and previewwidth (as vim's previewheight is its preview window's) are Koil's (vim's hidden
    // is about buffers; its sr, shiftround, Koil hasn't; autosave saves as
    // vim's autowrite and autowriteall do, and after edits; vim's confirm
    // asks rather than failing, as Koil's :confirm does), and
    // syntax is on or off (vim's is the language, which :syntax off turns
    // off). fileformat is the file's (`file`: see fileFormat), not the
    // window's. wrap wraps at a word's start, as vim's does with linebreak on,
    // and autoindent goes by brackets too, as vim's smartindent.
    readonly property var options: [
        { name: "fontsize", short: "fs", property: "fontSize", default: defaultFontSize,
            min: minFontSize, max: maxFontSize },
        { name: "guifont", short: "gfn", property: "fontFamily", default: defaultFontFamily },
        { name: "number", short: "nu", property: "number", default: defaultNumber },
        { name: "relativenumber", short: "rnu", property: "relativeNumber", default: defaultRelativeNumber },
        { name: "syntax", short: "syn", property: "syntax", default: defaultSyntax },
        { name: "wrap", property: "wrap", default: defaultWrap },
        { name: "visualwhitespace", short: "vws", property: "visualWhitespace", default: defaultVisualWhitespace },
        { name: "sidescrolloff", short: "siso", property: "sideScrollOff", default: 4, min: 0, max: 999 },
        { name: "previewwidth", short: "pvw", property: "previewWidth", default: defaultPreviewWidth,
            min: minPreviewWidth, max: maxPreviewWidth },
        { name: "shell", short: "sh", property: "shell", default: defaultShell, blank: systemShell },
        { name: "hidden", short: "hid", property: "showHidden", default: false },
        { name: "gitignore", short: "ignore", property: "gitignore", default: false },
        { name: "regex", short: "re", property: "regex", default: false },
        { name: "sort", property: finds ? "findSort" : "sort", default: finds ? "match" : "name",
            values: finds ? ["match"].concat(sorts) : sorts },
        { name: "sortreverse", short: "sr", property: finds ? "findSortReverse" : "sortReverse", default: false },
        { name: "dirsfirst", short: "df", property: "dirsFirst", default: defaultDirsFirst },
        { name: "findskip", property: "findSkip", default: defaultFindSkip, list: true },
        { name: "autosave", short: "as", property: "autoSave", default: defaultAutoSave },
        { name: "autopairs", short: "ap", property: "autoPairs", default: defaultAutoPairs },
        { name: "autoindent", short: "ai", property: "autoIndent", default: defaultAutoIndent },
        { name: "spell", property: "spell", default: defaultSpell },
        { name: "spellcode", property: "spellCode", default: defaultSpellCode },
        { name: "spellnames", property: "spellNames", default: defaultSpellNames },
        { name: "readonly", short: "ro", property: "readOnly", default: false },
        { name: "fileformat", short: "ff", property: "fileFormat", default: "unix", values: ["unix", "dos", "mac"],
            file: true },
        { name: "theme", property: "colorScheme", default: defaultColorScheme, values: ["system", "light", "dark"] },
        { name: "confirm", property: "confirmChanges", default: defaultConfirmChanges,
            values: ["always", "deleting", "never"] }
    ].concat(hasShellEnvironment ? [{ name: "shellenv", property: "shellEnvironment", default: defaultShellEnvironment }]
        : [], hasShellTerminal ? [{ name: "guipty", property: "shellTerminal", default: defaultShellTerminal }] : [],
        hasPreviewer ? [{ name: "previewer", property: "previewer", default: defaultPreviewer,
            values: ["auto", "peek", "quicklook"] }] : [])

    // An option as :set shows it, at `value`: "  nu", "nonu", "  fs=16" or
    // "  gfn=Fira Code". An empty one is its `blank`, if it has one (the
    // system's shell), and a number that isn't whole (a dragged
    // previewwidth) has one decimal.
    function optionLabel(o, value) {
        if (value === "" && o.blank)
            value = o.blank;
        if (typeof value === "number" && !Number.isInteger(value))
            value = value.toFixed(1);
        return typeof value === "boolean" ? (value ? "  " : "no") + o.name : "  " + o.name + "=" + value;
    }

    // The options :set takes, or with `saved` :settings: the saved
    // settings (see savedSettings).
    function optionsFor(saved) {
        if (!saved)
            return options;
        return savedSettings ? options.filter(o => savedSettings.saves(o.property))
            .concat(savedSettings.moreOptions()) : [];
    }

    // :set with args like "nu", "nonu", "nu!", "invnu", "nu?" or "nu&", for
    // a number option "fs=16" (or "fs:16"), "fs+=2", "fs-=2", "fs^=2"
    // (multiplies), "fs" or "fs?" (shows it) and "fs&", and for a string
    // option "gfn=Fira\ Code" (a backslash escapes a space or a backslash,
    // as in vim, and stays before anything else, as in a Windows path;
    // empty is the default) or "sort=size", "gfn", "gfn?" and "gfn&", and
    // for a list of names (`list`), "findskip+=a,b" and "findskip-=a", which
    // add names and take them out. No
    // args lists the options that aren't at their default. With `saved`,
    // :settings: the same for the saved settings (see savedSettings), which
    // it uses now too, where & is Koil's own default; an option it doesn't
    // save (:set hidden) is an error there, as a setting that's no option
    // (:settings startdir) is here.
    function setOptions(args, saved) {
        const words = args.match(/(?:\\.|\S)+/g) || [];
        const shown = [], known = optionsFor(saved);
        // What's locked is read-only whatever the option is.
        const valueOf = o => saved ? savedSettings.value(o.property)
            : o.property === "readOnly" && locked !== "" || vim[o.property];
        const defaultOf = o => saved ? savedSettings.defaultOf(o.property) : o.default;
        const change = (o, value) => {
            if (o.file && value !== vim[o.property]) {
                if (!hasFileFormat)
                    showError("Only a file has line ends to set");
                if (!hasFileFormat || refusesChange())
                    return;
            }
            if (saved)
                savedSettings.change(o.property, value);
            else
                vim[o.property] = value;
            // Where it does nothing, it says so: what's still locked, and
            // the scratchpad.
            if (o.property === "readOnly" && !value)
                refusesChange();
            else if (o.property === "readOnly" && scratchpad)
                showMessage("Files and the listing are read-only now, but not the scratchpad");
            // Those of a file with more than one kind are in its text.
            else if (o.file && (bufferText() + "\n").includes("\ufdd2\n"))
                showMessage("Some lines still end in a \\r of their own: " + Txt.key(":%s/\\r$//") + " takes them out");
        };
        if (!words.length)
            shown.push(...known.filter(o => valueOf(o) !== defaultOf(o)).map(o => optionLabel(o, valueOf(o))));
        for (const w of words) {
            const m = /^(no|inv)?([a-z]+)(?:([!?&])|([-+^]?[=:])(.*))?$/.exec(w);
            const has = list => list.find(o => o.name === m[2] || o.short === m[2]);
            const o = m && has(known);
            if (!o) {
                const other = m && has(optionsFor(!saved));
                showError((saved ? "E518: Unknown setting: " : "E518: Unknown option: ") + w
                    + (!other ? "" : saved ? " (not saved: " + Txt.key(":set " + w) + ")"
                        : " (a setting: " + Txt.key(":settings " + w) + ")"));
                return;
            }
            const prefix = m[1] || "", suffix = m[3] || "", op = m[4] || "";
            const isNumber = typeof o.default === "number", isString = typeof o.default === "string";
            if (prefix && (suffix || isNumber || isString) || op && !isNumber && !isString
                    || (isNumber || isString) && suffix === "!"
                    || isString && op.length > 1 && !(o.list && op[0] !== "^")) {
                showError("E474: Invalid argument: " + w);
                return;
            }
            if (suffix === "?" || (isNumber || isString) && !suffix && !op) {
                shown.push(optionLabel(o, valueOf(o)));
            } else if (suffix === "&") {
                change(o, defaultOf(o));
            } else if (isString && o.values) {
                const value = m[5].replace(/\\([\\ ])/g, "$1") || defaultOf(o);
                if (!o.values.includes(value)) {
                    showError("E474: Invalid argument: " + w + " (" + o.values.join(", ") + ")");
                    return;
                }
                change(o, value);
            } else if (isString && o.property !== "fontFamily") {
                // The shell, the names find skips, or the dir Koil starts in.
                const value = m[5].replace(/\\([\\ ])/g, "$1");
                change(o, op[0] === "+" ? Txt.addNames(valueOf(o), value) : op[0] === "-" ? Txt.dropNames(valueOf(o), value)
                    : value || defaultOf(o));
            } else if (isString) {
                const value = m[5].replace(/\\([\\ ])/g, "$1");
                if (value)
                    fontFamiliesNeeded();
                const family = value ? fontFamilies.find(f => f.toLowerCase() === value.toLowerCase())
                    || (fontFamilies.length ? "" : value) : defaultOf(o);
                if (!family) {
                    showError("E596: Invalid font(s): " + w);
                    return;
                }
                change(o, family);
            } else if (op) {
                if (!/^-?\d+$/.test(m[5])) {
                    showError("E521: Number required after =: " + w);
                    return;
                }
                const n = parseInt(m[5], 10), value = valueOf(o);
                const result = op[0] === "+" ? value + n : op[0] === "-" ? value - n : op[0] === "^" ? value * n : n;
                if (result < o.min || result > o.max) {
                    showError("E474: Invalid argument: " + w + " (" + o.min + " to " + o.max + ")");
                    return;
                }
                change(o, result);
            } else if (suffix === "!" || prefix === "inv") {
                change(o, !valueOf(o));
            } else {
                change(o, prefix !== "no");
            }
        }
        if (shown.length)
            showMessage(shown.join(" "));
    }

    // :syntax on (or enable) and :syntax off, which set the syntax option,
    // and :syntax alone, which shows it.
    function syntaxCommand(arg) {
        if (arg === "")
            setOptions("syntax?");
        else if (arg === "on" || arg === "enable")
            syntax = true;
        else if (arg === "off")
            syntax = false;
        else
            showError("E475: Invalid argument: " + arg);
    }

    // ---- Motions -----------------------------------------------------------
    // Each returns { pos, type: "exclusive" | "inclusive" | "linewise" } or
    // null when the motion fails, or with `failed` if it fails, but goes as
    // far as it can (which operators take). `quiet` (for extra cursors) leaves the view
    // where it is. None ends in a prefix (see Prefixes): one that would ends
    // after it, but a character found there isn't found. One that goes
    // `count` steps stops at the first that doesn't move, as no later one
    // would (99999999w took a minute), and a search stops going round its
    // matches (see search).

    function motion(t, p, m, count, explicit, forOp, quiet) {
        const r = rawMotion(t, p, m, count, explicit, forOp, quiet);
        if (r && inPrefix(t, r.pos)) {
            if (["f", "F", "t", "T", ";", ","].includes(m.name))
                return null;
            r.pos = outOfPrefix(t, r.pos);
        }
        return r;
    }

    // The motion as it would go, which motion() keeps out of prefixes.
    function rawMotion(t, p, m, count, explicit, forOp, quiet) {
        const n = t.length;
        switch (m.name) {
        case "h":
        case "<Left>":
        case "<BS>": {
            // An operator (ch, >h) can also go over nothing.
            const ls = prefixEnd(t, Txt.lineStart(t, p));
            return p > ls || forOp ? { pos: Txt.retreat(t, p, count, ls), type: "exclusive" } : null;
        }
        case "l":
        case "<Right>":
        case " ": {
            // An operator (cl) can also go over nothing, on an empty line.
            const le = Txt.lineEnd(t, p);
            return p < le || forOp ? { pos: Txt.advance(t, p, count, le), type: "exclusive" } : null;
        }
        case "j":
        case "<Down>":
            return lineMotion(t, p, count);
        case "k":
        case "<Up>":
            return lineMotion(t, p, -count);
        case "gj":
        case "gk": {
            // Not linewise, as vim's.
            const rows = m.name === "gj" ? count : -count;
            if (wrapping)
                return rowMotion(t, p, rows, quiet);
            const r = lineMotion(t, p, rows);
            return r && Object.assign(r, { type: "exclusive" });
        }
        case "+":
        case "<CR>":
        case "<S-CR>":
        case "-": {
            const r = lineMotion(t, p, m.name === "-" ? -count : count);
            return r && { pos: firstNonBlank(t, r.pos), type: "linewise" };
        }
        case "_": {
            const r = count > 1 ? lineMotion(t, p, count - 1) : { pos: p };
            return r && { pos: firstNonBlank(t, r.pos), type: "linewise" };
        }
        case "0":
        case "<Home>":
            return { pos: prefixEnd(t, Txt.lineStart(t, p)), type: "exclusive" };
        case "^":
            return { pos: firstNonBlank(t, p), type: "exclusive" };
        case "$":
        case "<End>": {
            let q = p;
            if (count > 1) {
                const r = lineMotion(t, p, count - 1);
                if (!r)
                    return null;
                q = r.pos;
            }
            return { pos: Txt.lineEnd(t, q), type: "exclusive", eol: true };
        }
        case "|": {
            // Columns count from the prefix's end, as in positionLabel.
            return { pos: Txt.atColumn(t, prefixEnd(t, Txt.lineStart(t, p)), count - 1), type: "exclusive" };
        }
        case "gg":
        case "G": {
            // G alone to the text's last character, else to the line's
            // first non-blank, as vim's startofline has it.
            if (m.name === "G" && !explicit)
                return { pos: t.length, type: "linewise" };
            const line = explicit ? Math.min(count, Txt.countLines(t)) : 1;
            return { pos: firstNonBlank(t, Txt.lineToPos(t, line)), type: "linewise" };
        }
        case "w":
        case "W": {
            const big = m.name === "W";
            let q = p, prev = p;
            for (let i = 0; i < count && (i === 0 || q !== prev); i++) {
                prev = q;
                q = wordStep(t, q, Txt.nextWordStart, big);
            }
            // "dw" on the last word of a line stops at the end of that line,
            // and on an empty line goes over only that.
            if (forOp) {
                const le = Txt.lineEnd(t, prev);
                if (q > le)
                    q = le > prev ? le : Math.min(q, outOfPrefix(t, le + 1));
            }
            // With no word left it goes to the text's end, and from there
            // it fails, which stops a macro (xw) as in vim.
            return q === p || !forOp && clampNormal(t, q) === p ? null : { pos: q, type: "exclusive" };
        }
        case "b":
        case "B":
        case "ge":
        case "gE":
        case "e":
        case "E": {
            const kind = m.name.toLowerCase(), big = m.name !== kind;
            const move = { b: Txt.prevWordStart, ge: Txt.prevWordEnd, e: Txt.wordEnd }[kind];
            const step = q => wordStep(t, q, move, big), q = steps(p, count, step);
            // With fewer words than `count`, it fails where it got to.
            const tooFew = kind === "e" ? Txt.classAt(t, q, big) === 0 || steps(p, count - 1, step) === q
                : count > 1 && steps(p, count - 1, step) === q;
            return q === p && !(forOp && kind === "e") ? null
                : { pos: q, type: kind === "b" ? "exclusive" : "inclusive", failed: tooFew };
        }
        case "f":
        case "F":
        case "t":
        case "T":
            lastFind = { kind: m.name, ch: m.ch };
            return Txt.findChar(t, p, m.name, m.ch, count, false);
        case ";":
        case ",": {
            if (!lastFind)
                return null;
            const reverse = { f: "F", F: "f", t: "T", T: "t" };
            const kind = m.name === ";" ? lastFind.kind : reverse[lastFind.kind];
            return Txt.findChar(t, p, kind, lastFind.ch, count, true);
        }
        case "%": {
            if (explicit) {
                const line = Math.min(Math.ceil(count * Txt.countLines(t) / 100), Txt.countLines(t));
                return { pos: Txt.atColumn(t, Txt.lineToPos(t, line), wantCol), type: "linewise", keepCol: true };
            }
            return Txt.matchPair(t, p);
        }
        case "}":
        case "{": {
            const q = Txt.paragraphs(t, p, count, m.name === "}", textStarts(t));
            return q < 0 ? null : { pos: q, type: "exclusive" };
        }
        case "n":
        case "N": {
            // An operator's search (d/foo, see runCommandLine), which is
            // the last one again as . repeats it.
            if (m.search)
                lastSearch = m.search;
            if (!lastSearch) {
                showError("E35: No previous regular expression");
                return null;
            }
            const forward = m.name === "n" ? lastSearch.forward : !lastSearch.forward;
            const q = search(t, lastSearch.pattern, forward, count, p);
            // One that found nothing highlights nothing, even once the text
            // has it (until n finds it).
            highlightPattern = q === null ? "" : lastSearch.pattern;
            return q === null ? null : { pos: q, type: "exclusive" };
        }
        case "*":
        case "#": {
            const w = Txt.starAt(t, p);
            if (!w) {
                showError("E348: No string under cursor");
                return null;
            }
            // Whole words, where it starts and ends with one.
            // Not where another script's goes on (`x日本`), which has no \b.
            const end = w.start + w.text.length, wordAt = i => i >= 0 && Txt.classAt(t, i) >= 2 && Txt.classAt(t, i) !== 3;
            const edge = (i, next) => wordAt(i) && !wordAt(next) ? "\\b" : "";
            lastSearch = { pattern: edge(w.start, w.start - 1) + Txt.escapeRegExp(w.text) + edge(end - 1, end),
                forward: m.name === "*" };
            highlightPattern = lastSearch.pattern;
            // From the word's start, which can be after the cursor.
            const q = search(t, lastSearch.pattern, lastSearch.forward, count, w.start);
            return q === null ? null : { pos: q, type: "exclusive" };
        }
        case "H":
        case "M":
        case "L": {
            if (!flickable)
                return null;
            if (batch)
                flush(); // for where the view is
            // The first and last rows all in view, which are lines unless
            // they wrap.
            const lines = Txt.countLines(t), f = flickable;
            const first = Math.max(0, Math.ceil((f.contentY - textTop) / lineHeight));
            const last = Math.max(first, Math.floor((f.contentY + f.height - textTop) / lineHeight) - 1);
            let top = Math.min(lines - 1, first), bottom = Math.max(top, Math.min(lines - 1, last));
            // While they wrap, the lines that start and end in view, unless
            // one line is all there is.
            if (wrapping) {
                top = Txt.lineOf(t, rowStart(t, first)) - 1;
                bottom = Txt.lineOf(t, rowStart(t, last)) - 1;
                if (top < bottom && rowOf(Txt.lineToPos(t, top + 1)) < first)
                    top++;
                if (bottom > top && rowOf(Txt.lineEnd(t, Txt.lineToPos(t, bottom + 1))) > last)
                    bottom--;
            }
            const line = m.name === "H" ? Math.min(top + count - 1, bottom)
                : m.name === "L" ? Math.max(bottom - count + 1, top) : Math.floor((top + bottom) / 2);
            return { pos: Txt.atColumn(t, Txt.lineToPos(t, line + 1), wantCol), type: "linewise", keepCol: true };
        }
        default: { // page scrolling
            if ((m.name === "<C-f>" || m.name === "<PageDown>") && flickable && !forOp && !quiet)
                return pageForward(t, count);
            const half = m.name === "<C-d>" || m.name === "<C-u>";
            const down = ["<C-d>", "<C-f>", "<PageDown>"].includes(m.name);
            const lines = (half ? Math.floor(pageLines / 2) : pageLines - 2) * (down ? 1 : -1);
            if (!forOp && !quiet) {
                scrollLines(lines);
                if (wrapping)
                    return rowMotion(t, p, lines, false); // rows, as it scrolled
            }
            return lineMotion(t, p, lines);
        }
        }
    }

    // Ctrl-F, as vim's: `count` pages down, each leaving the last two
    // lines in view at the top, or, with the last line in view, as far as
    // that at the top (past the text's end). The cursor goes to the top
    // line. With nothing left to scroll, it fails. While lines wrap, it
    // counts rows.
    function pageForward(t, count) {
        if (batch)
            flush(); // for where the view is
        const f = flickable, h = lineHeight, pad = textTop, n = wrapping ? rowOf(t.length) + 1 : Txt.countLines(t);
        const from = Math.max(0, Math.ceil((f.contentY - pad) / h - 1e-6));
        // The first line not in view (as scrollText counts them).
        let below = Math.floor((f.contentY + f.height - pad) / h + 0.25), top = from;
        for (let i = 0; i < count && top < n - 1; i++) {
            top = below >= n ? n - 1 : Math.max(top + 1, below - 2);
            below = top + pageLines;
        }
        if (top === from)
            return null;
        f.contentY = Math.min(maxScroll(), top * h); // as zt puts it
        if (wrapping)
            return { pos: onRow(t, cursor, top, false), type: "linewise", keepCol: wantCol === Infinity };
        return { pos: Txt.atColumn(t, Txt.lineToPos(t, top + 1), wantCol), type: "linewise", keepCol: true };
    }

    // The row `rows` rows down from p's (up if negative), as far as there
    // are, while lines wrap: gj and gk, and the page keys. Null if it
    // can't go. `quiet` as for motion.
    function rowMotion(t, p, rows, quiet) {
        if (batch)
            flush(); // the rows are the editor's
        const from = rowOf(p), row = Math.max(0, Math.min(rowOf(t.length), from + rows));
        if (row === from)
            return null;
        return { pos: onRow(t, p, row, quiet), type: "exclusive", keepCol: wantCol === Infinity };
    }

    // Where a cursor at p goes in row `row` (from 0): as far along it as
    // the place it had in the row it last went to one (`rowWant`, if it
    // hasn't moved since), as j and k keep wantCol, else as p, or to its
    // end after $. `quiet` (an extra cursor) doesn't keep its place. Or at
    // `at`, if that's given.
    function onRow(t, p, row, quiet, at) {
        // Not much further right than a row goes: Qt keeps an x in 64ths
        // of a pixel, in 32 bits.
        const x = at !== undefined ? at
            : rowWant && rowWant.at === p ? rowWant.x : wantCol === Infinity ? 1e6 : rowRect(p).x;
        const q = Math.min(t.length, posAt(x, textTop + (row + 0.5) * lineHeight));
        if (!quiet)
            rowWant = { at: clampNormal(t, q), x: x };
        return q;
    }

    function lineMotion(t, p, delta) {
        let ls = Txt.lineStart(t, p);
        let moved = 0;
        if (delta > 0) {
            while (moved < delta) {
                const le = Txt.lineEnd(t, ls);
                if (le >= t.length)
                    break;
                ls = le + 1;
                moved++;
            }
        } else {
            while (moved < -delta && ls > 0) {
                ls = Txt.lineStart(t, ls - 1);
                moved++;
            }
        }
        if (moved === 0)
            return null;
        return { pos: Txt.atColumn(t, ls, wantCol), type: "linewise", keepCol: true };
    }

    // Back at the first match it found, a search has gone round all of them
    // (wrapping at the end), and would go round again and again: the rounds
    // left are skipped (999999n).
    function search(t, pattern, forward, count, from) {
        const re = searchRe(pattern);
        let p = from, first = -1;
        for (let i = 0; i < count; i++) {
            const q = forward ? searchForward(re, t, p, false) : searchBackward(re, t, p, false);
            if (q < 0) {
                showError("E486: Pattern not found: " + pattern);
                return null;
            }
            if (i === 0)
                first = q;
            else if (q === first)
                i += Math.floor((count - 1 - i) / i) * i;
            p = q;
        }
        return p;
    }

    // Searches go through the text without its prefixes (see Prefixes), so
    // a line starts at its name.
    function searchForward(re, t, p, quiet) {
        const u = withoutPrefixes(t);
        let m = re.first(u.text, unprefixedAt(u, p) + 1);
        if (!m) {
            m = re.first(u.text, 0);
            if (m && !quiet)
                showMessage("search hit BOTTOM, continuing at TOP");
        }
        return m ? prefixedAt(u, m.index) : -1;
    }

    function searchBackward(re, t, p, quiet) {
        const u = withoutPrefixes(t), at = unprefixedAt(u, p);
        const found = manyBefore(re, u, at) || re.before(u.text, at);
        if (found.before < 0 && found.last >= 0 && !quiet)
            showMessage("search hit TOP, continuing at BOTTOM");
        return found.before >= 0 ? prefixedAt(u, found.before) : found.last >= 0 ? prefixedAt(u, found.last) : -1;
    }

    // Runs fn, which searches for the last search from many cursors in one
    // text (n, N, gn or gN at each), with one regular expression for them
    // all, and if they go back, its matches found once (see manyBefore).
    function searchingFromMany(fn) {
        if (manySearches)
            return fn();
        manySearches = { pattern: null };
        try {
            return fn();
        } finally {
            manySearches = null;
        }
    }

    // What a search for `pattern` looks for (see patternRegExp): from
    // many cursors (see searchingFromMany), the same one each time.
    function searchRe(pattern) {
        const s = manySearches;
        if (!s)
            return patternRegExp(pattern);
        if (s.pattern !== pattern) {
            s.pattern = pattern;
            s.re = patternRegExp(pattern);
            s.text = null;
        }
        return s.re;
    }

    // What vim's search (/, n, gn, ga, the highlights, :s, :g) looks for
    // with `pattern` (see Txt.searchRegExp; `ignoreCase` as there) in the
    // buffer's text without prefixes (see withoutPrefixes), which they all
    // search: with vim's \%V (see Txt.selectionAtom), only the matches all
    // in the selection, or else the marked lines, or else the last
    // selection, as Find in Selection keeps to (see selectionScope), and
    // none without one.
    function patternRegExp(pattern, ignoreCase) {
        const v = Txt.selectionAtom(pattern);
        const re = Txt.searchRegExp(v.pattern, ignoreCase, regexEngine);
        if (!v.inSelection)
            return re;
        const u = withoutPrefixes(bufferText());
        const spans = (selectionScope() || []).map(r => ({ start: unprefixedAt(u, r.start), end: unprefixedAt(u, r.end) }));
        return Txt.scopedRegExp(re, spans);
    }

    // What re.before(u.text, at) gives (see Txt.searchRegExp), for a
    // search back from one of many cursors (see searchingFromMany): it goes
    // through the matches from the text's start, each after the one
    // before, to the last before `at`, so from each cursor that took time
    // in proportion to the text, and N at 10,000 cursors took 44 s.
    // Instead the starts of those matches are found once, and each
    // cursor's by binary search. Null for a search from one cursor.
    function manyBefore(re, u, at) {
        const s = manySearches;
        if (!s || s.re !== re)
            return null;
        if (s.text !== u.text) {
            s.text = u.text;
            s.starts = re.all(u.text, 0, u.text.length).map(m => m.index);
        }
        const list = s.starts, k = Txt.partition(0, list.length, i => list[i] < at);
        return { before: k > 0 ? list[k - 1] : -1, last: list.length ? list[list.length - 1] : -1 };
    }

    // ---- Search preview ----------------------------------------------------

    function typedSearch() {
        const kind = commandLine[0];
        return kind === "/" || kind === "?" ? commandLine.slice(1) : null;
    }

    // Like vim's 'incsearch': while a search (or a :s, see
    // previewSubstitute) is typed, scroll to the match Enter would jump to,
    // and restore the view when the search is cancelled.
    function previewSearch() {
        if (inChunk)
            return; // not for a search a macro types
        if (batch)
            flush(); // to scroll from where the editor is
        const pattern = typedSearch();
        if (pattern === null && !substitution) {
            if (searchView && flickable) {
                flickable.contentX = searchView.x;
                flickable.contentY = searchView.y;
            }
            searchView = null;
            searchTarget = -1;
            return;
        }
        if (!searchView && flickable)
            searchView = { x: flickable.contentX, y: flickable.contentY };
        if (substitution) {
            searchTarget = substitution.spans[substitution.target].start;
        } else {
            const t = bufferText();
            const re = patternRegExp(pattern);
            searchTarget = pattern === "" ? -1
                : commandLine[0] === "/" ? searchForward(re, t, cursor, true) : searchBackward(re, t, cursor, true);
        }
        if (!flickable)
            return;
        if (searchTarget < 0) {
            flickable.contentX = searchView.x;
            flickable.contentY = searchView.y;
            return;
        }
        const r = wrapping ? rowRect(searchTarget) : rectAt(searchTarget);
        const maxX = maxScrollX();
        // Text in the left padding is under the line numbers, if they're on.
        const x = r.x < searchView.x + editor.leftPadding || r.x + r.width > searchView.x + flickable.width
            ? r.x - flickable.width / 2 : searchView.x;
        const y = r.y < searchView.y || r.y + r.height > searchView.y + flickable.height
            ? Math.min(r.y - flickable.height / 2, endScroll()) : searchView.y;
        flickable.contentX = Math.max(0, Math.min(x, maxX));
        flickable.contentY = Math.max(0, y);
    }

    // Matches of the search being typed (or else of the last search, until
    // it's cleared) that fall in the visible lines, as highlightSpans. While
    // a :s is typed (or the find bar's replace field has the keys), what it
    // would replace, or what replaced it, even with nothing. While a :s
    // asks (see confirming), the matches it has yet to ask about.
    function searchHighlights() {
        if (substitution)
            return highlightsIn(substitution.spans, substitution.target, true);
        if (confirming)
            return highlightsIn(confirming.found, confirming.index, true, confirming.index, confirming.shift);
        const typed = typedSearch();
        const pattern = typed !== null ? typed : highlightPattern;
        if (!pattern)
            return [];
        const t = bufferText(), u = withoutPrefixes(t);
        const re = patternRegExp(pattern);
        const spans = [];
        let last = -1; // where the last one starts, which can reach the next part
        for (const v of visibleParts(t)) {
            for (const m of re.all(u.text, unprefixedAt(u, v.from - v.margin), unprefixedAt(u, v.to), 5000 - spans.length)) {
                if (m.end === m.index || m.index <= last)
                    continue;
                last = m.index;
                const r = prefixedSpan(u, m.index, m.end);
                if (r.end >= v.from)
                    addHighlight(t, spans, r.start, r.end, r.start === highlightTarget);
            }
        }
        return spans;
    }

    // The spans of `list` (in order, as { start, end }) in the visible
    // lines, as highlightSpans, the one at `current` as the current one,
    // and with `thin`, an empty one as a thin line (see addHighlight). With
    // `from`, only those from that one on, `shift` characters on from
    // where they say.
    function highlightsIn(list, current, thin, from, shift) {
        const t = bufferText(), d = shift || 0, spans = [];
        let i = from || 0;
        for (const v of visibleParts(t)) {
            // the first one that ends in view
            i = Txt.partition(i, list.length, i => list[i].end + d < v.from);
            for (; i < list.length && list[i].start + d <= v.to && spans.length < 5000; i++)
                addHighlight(t, spans, list[i].start + d, list[i].end + d, i === current, thin);
        }
        return spans;
    }

    // ---- View --------------------------------------------------------------

    // Where the character at p is in the editor, and the position closest
    // to x, y in it: the editor's own, if it has them (Editor.qml's, which
    // places the long lines Qt doesn't), else Qt's.
    function rectAt(p) {
        return editor.rectAt ? editor.rectAt(p) : editor.positionToRectangle(p);
    }
    function posAt(x, y) {
        return editor.posAt ? editor.posAt(x, y) : editor.positionAt(x, y);
    }

    // The lines in view, even partly, as { top, bottom } counted from 0
    // (bottom can be past the last line).
    function visibleLines() {
        if (!flickable)
            return { top: 0, bottom: Txt.countLines(bufferText()) - 1 };
        if (wrapping) {
            const t = editorText(), f = flickable;
            return { top: Txt.lineOf(t, posAt(0, f.contentY)) - 1,
                bottom: Txt.lineOf(t, posAt(0, f.contentY + f.height)) - 1 };
        }
        const y = flickable.contentY - textTop;
        return { top: Math.max(0, Math.floor(y / lineHeight)), bottom: Math.max(0, Math.ceil((y + flickable.height) / lineHeight)) };
    }

    // The row (screen line) the character at p is on, as a rectangle as
    // tall as the row, at p's x: as Editor's cellAt gives it, from the
    // editor's text.
    function rowRect(p) {
        const r = rectAt(Math.min(p, editor.length));
        const row = Math.max(0, Math.round((r.y + r.height / 2 - textTop) / lineHeight - 0.5));
        return Qt.rect(r.x, textTop + row * lineHeight, r.width, lineHeight);
    }

    // The row of the character at p, counted from 0.
    function rowOf(p) {
        return Math.round((rowRect(p).y - textTop) / lineHeight);
    }

    // Where row `row` (from 0) starts in t, or t's end past its last.
    function rowStart(t, row) {
        return Math.min(t.length, posAt(0, textTop + (row + 0.5) * lineHeight));
    }

    // The part of the text [from, to] in the visible lines.
    function visibleRange(t) {
        const v = visibleLines();
        return { from: Txt.lineToPos(t, v.top + 1), to: Txt.lineEnd(t, Txt.lineToPos(t, v.bottom + 1)) };
    }

    // The parts of the text in the visible lines, in order, as { from, to,
    // margin }: all of them, but for one over `longLine` characters (a
    // megabyte of JSON on one line can have thousands of a search's
    // matches), of which only what's in view sideways too, or in the rows in
    // view while lines wrap. `margin` is how many characters before it a
    // match is looked for that reaches into it (`longMargin` at most).
    property int longLine: 10000 // Editor.longLength
    readonly property int longMargin: 500
    function visibleParts(t) {
        const v = visibleRange(t), f = flickable;
        if (!f || v.to - v.from <= longLine)
            return [{ from: v.from, to: v.to, margin: 0 }];
        const parts = [];
        for (let ls = v.from; ls <= v.to;) {
            const le = Txt.lineEnd(t, ls), part = parts[parts.length - 1];
            if (le - ls > longLine) {
                const row = rowRect(ls).y, y = lineHeight / 2;
                const at = posAt(f.contentX, wrapping ? Math.max(row, f.contentY) + y : row + y);
                const from = Math.min(le, Math.max(ls, at));
                const to = posAt(f.contentX + f.width, wrapping ? f.contentY + f.height + y : row + y);
                parts.push({ from: from, to: Math.min(le, Math.max(from, to + 1)), margin: Math.min(from - ls, longMargin) });
            } else if (part && part.to === ls - 1) {
                part.to = le;
            } else {
                parts.push({ from: ls, to: le, margin: 0 });
            }
            ls = le + 1;
        }
        return parts;
    }

    // How far down the view scrolls at most: into the room the editor
    // leaves below the text (Editor.qml's `scrollRoom`), as far as the last
    // line at its top, where zz, zt and Ctrl-E can take it.
    function maxScroll() {
        return Math.max(0, flickable.contentHeight + flickable.bottomMargin - flickable.height);
    }

    // How far down the view goes to show something (a search, a page):
    // the text's end at its bottom, as vim's jumps never show past it.
    function endScroll() {
        return Math.max(0, flickable.contentHeight - flickable.height);
    }

    function scrollLines(lines) {
        if (!flickable)
            return;
        if (batch)
            flush(); // the view follows the cursor only after a chunk
        const max = Math.max(endScroll(), flickable.contentY); // not back up from past the end
        flickable.contentY = Math.max(0, Math.min(flickable.contentY + lines * lineHeight, max));
    }

    // Scrolls as little as shows the cursor (sideways, as showColumn does).
    function showCursor() {
        if (!flickable || batch)
            return; // after the chunk (see flush)
        const f = flickable;
        const top = wrapping ? rowRect(cursor).y : textTop + (Txt.lineOf(bufferText(), cursor) - 1) * lineHeight;
        if (top < f.contentY)
            f.contentY = top <= textTop ? 0 : top;
        else if (top + lineHeight > f.contentY + f.height)
            f.contentY = Math.min(endScroll(), top + lineHeight - f.height);
        showColumn();
    }

    // How far right the view scrolls at most: into the room the editor
    // leaves right of the text (Editor.qml's `sideScrollRoom`), as far as the
    // notes and messages after the lines reach.
    function maxScrollX() {
        if (wrapping)
            return 0; // the content is as wide as the unwrapped text
        return Math.max(0, flickable.contentWidth + flickable.rightMargin - flickable.width);
    }

    // The columns kept in view on either side of the cursor: sideScrollOff,
    // or fewer if the view is too narrow for them.
    function sideRoom() {
        const columns = Math.floor((flickable.width - editor.leftPadding - editor.rightPadding) / charWidth);
        return Math.max(0, Math.min(sideScrollOff, Math.floor((columns - 1) / 2)));
    }

    // Where the view's left edge goes at most and at least to show the
    // cursor (see showColumn), as { left, right } contentX.
    function cursorSpan() {
        const t = bufferText(), p = Math.min(cursor, t.length), ls = Txt.lineStart(t, p);
        const r = rectAt(p), room = sideRoom() * charWidth;
        let left = r.x - room;
        if (left <= rectAt(prefixEnd(t, ls)).x)
            left = rectAt(ls).x;
        const right = (p < Txt.lineEnd(t, p) ? rectAt(Txt.charEnd(t, p)).x : r.x + charWidth)
            + room + editor.rightPadding;
        // The left edge is the padding, where the line numbers are.
        return { left: left - editor.leftPadding, right: right - flickable.width };
    }

    // Scrolls sideways as little as shows all of the character the cursor
    // is on (the editor's cursor rectangle is a bar, only as wide as a
    // line), sideScrollOff columns on either side of it (fewer if the view
    // is too narrow for them) and the padding after them. Room that
    // reaches the start of a name shows its prefix too, the icon that
    // hides its ID, so 0 scrolls all the way left.
    function showColumn() {
        if (!flickable || batch)
            return; // as showCursor
        // Qt scrolls to show its cursor past a row's end (on a space that
        // goes past the view's edge, where the row breaks).
        if (wrapping) {
            if (flickable.contentX !== 0)
                flickable.contentX = 0;
            return;
        }
        const f = flickable, span = cursorSpan();
        // If both sides can't be in view, the left one is.
        let x = f.contentX;
        if (span.right > x)
            x = span.right;
        if (span.left < x)
            x = span.left;
        x = Math.max(0, Math.min(x, maxScrollX()));
        if (x !== f.contentX)
            f.contentX = x;
    }

    // zh and zl scroll the view sideways `count` columns, zH and zL half
    // the view, as far as maxScrollX, and move the cursor only as far as
    // keeps it in view (sideScrollOff columns from the edge), as vim's do.
    // Unless its line ends before the view: then the view shows past it
    // (a long line's note or message, which vim can't), until the cursor
    // moves. zs and ze scroll the cursor to the left or right edge. Not
    // while lines wrap, as in vim.
    function scrollSideways(how, count) {
        if (!flickable || wrapping)
            return;
        if (batch)
            flush(); // as scrollLines
        const f = flickable, span = cursorSpan();
        const half = Math.max(1, Math.floor((f.width - editor.leftPadding - editor.rightPadding) / charWidth / 2));
        const by = { zh: -count, zl: count, zH: -half, zL: half }[how];
        // From where the last of these meant to scroll to, if the view is
        // still there: it scrolls by whole pixels (see below), and a column
        // is rarely a whole number of them (5.5 in Segoe UI), so going on
        // from where it is went a pixel further each zL and zH.
        const from = Math.abs(f.contentX - sideScrolledTo) <= 0.5 ? sideScrolledTo : f.contentX;
        const x = how === "zs" ? span.left : how === "ze" ? span.right : from + by * charWidth;
        sideScrolledTo = Math.max(0, Math.min(x, maxScrollX()));
        f.contentX = sideScrolledTo;
        // Half a pixel either way, as the view scrolls by whole ones (a
        // ScrollView's Flickable is pixelAligned).
        if (how === "zs" || how === "ze" || span.left >= f.contentX - 0.5 && span.right <= f.contentX + 0.5)
            return;
        // The character sideRoom from the edge the cursor is past, by where
        // it's drawn, not its column, as a tab goes on to its tab stop.
        // Going right, past where its room would reach a name's prefix,
        // which would scroll back to show all of it (see cursorSpan).
        const t = bufferText(), ls = Txt.lineStart(t, Math.min(cursor, t.length)), le = Txt.lineEnd(t, ls);
        const room = sideRoom() * charWidth, y = textTop + (Txt.lineOf(t, ls) - 0.5) * lineHeight;
        let p;
        if (span.left < f.contentX) {
            // The first one that starts there or after.
            const x = Math.max(f.contentX + editor.leftPadding, rectAt(prefixEnd(t, ls)).x + charWidth) + room - 0.5;
            p = posAt(x, y);
            if (p < le && rectAt(p).x < x)
                p = Txt.charEnd(t, p);
            if (p >= le)
                return; // the line ends before the view
        } else {
            // The last one that ends there or before.
            const x = f.contentX + f.width - editor.rightPadding - room + 0.5;
            let end = posAt(x, y);
            if (end > ls && rectAt(end).x > x)
                end = Txt.charStart(t, end - 1);
            p = end > ls ? Txt.charStart(t, end - 1) : ls;
        }
        setCursor(p);
        wantCol = Txt.column(t, cursor);
    }

    // Ctrl-E and Ctrl-Y: scrolls the view `lines` whole lines (down if
    // positive), and moves the cursor only as far as keeps it in view.
    // While lines wrap, rows.
    function scrollText(lines) {
        if (!flickable)
            return;
        if (batch)
            flush(); // as scrollLines
        const f = flickable, h = lineHeight, pad = textTop;
        const at = Math.max(0, (f.contentY - pad) / h); // the top line, maybe partly hidden
        const top = Math.max(0, lines > 0 ? Math.floor(at + 1e-6) + lines : Math.ceil(at - 1e-6) + lines);
        f.contentY = top === 0 ? 0 : Math.min(maxScroll(), pad + top * h);
        const t = bufferText(), n = wrapping ? rowOf(t.length) + 1 : Txt.countLines(t);
        const first = Math.min(n - 1, Math.max(0, Math.ceil((f.contentY - pad) / h - 1e-6)));
        // A line counts as shown with the space below its text cut off.
        const last = Math.max(first, Math.min(n - 1, Math.floor((f.contentY + f.height - pad) / h + 0.25) - 1));
        const line = wrapping ? rowOf(cursor) : Txt.lineOf(t, cursor) - 1;
        const d = line < first ? first - line : line > last ? last - line : 0;
        if (d)
            moveBy({ count: Math.abs(d), motion: { name: (wrapping ? "g" : "") + (d > 0 ? "j" : "k") } });
    }

    function scrollToCursor(where) {
        if (!flickable)
            return;
        if (batch)
            flush(); // as scrollLines
        // The cursor's row, while lines wrap.
        const r = wrapping ? rowRect(cursor) : rectAt(cursor);
        const y = where === "t" ? r.y - textTop
            : where === "b" ? r.y + r.height + editor.bottomPadding - flickable.height
            : r.y + r.height / 2 - flickable.height / 2;
        flickable.contentY = Math.max(0, Math.min(y, maxScroll()));
    }
}
