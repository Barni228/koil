pragma ComponentBehavior: Bound

import QtCore
import QtQuick
import QtQuick.Controls

import Koil

import "text.js" as Txt

// The app's window: the editor and its status line, Koil's listing and the
// path field over it, the find bar, the dialogs, the menus and the settings.
ApplicationWindow {
    id: root

    // The desktop app on macOS: its own menu bar, Finder, the `koil`
    // command.
    readonly property bool macApp: Qt.platform.os === "osx"
    // macOS's keys and their names (Cmd for Ctrl, <D-…>): the Mac app's,
    // and the web version's on a Mac, where Qt hands Koil the keys as
    // macOS's Qt does (docs/platform.md, Web).
    readonly property bool isMac: macApp || system.webOnMac()
    // The web version (docs/platform.md, Web).
    readonly property bool web: system.web()
    property string filePath: ""
    readonly property string fileName: filePath ? Txt.nameOf(filePath) : "Untitled"
    // Whether the editor shows Koil's listing of `location`, rather than a
    // file.
    property bool listing: false
    property string location: ""
    // Koil's warnings and errors about the listing, and about the path
    // field (see Editor.problems).
    property var problems: []
    property var pathProblems: []
    // Whether Koil is still looking for `problems`, as the listing has many
    // changes, or is on a share whose server is slow (see checkListing).
    property bool checking: false
    // How many changes of each kind there are to apply, also in other dirs,
    // which the status line shows, as listing::Pending: `{ text, spans }`;
    // and whether that's from before, as the listing has an error now, or
    // is another one, which Koil is still looking at.
    property var pendingKinds: ({ text: "", spans: [] })
    property bool pendingKindsOld: false
    // The editor vim edits: the listing's (or the file's), the path field,
    // or the command-line window (see activate).
    property Editor activeView: editorView
    // The command-line window's kind (":", "/" or "?"), and the editor it
    // was opened from, which it goes back to (see openCommandWindow).
    property string commandWindowKind: ":"
    property Editor commandWindowFrom: null
    // The colors of the icons the listings have shown, and of a pending
    // entry's, and the lines of the pending ones and of files that can be
    // run (see Editor.iconColors), and in the scratchpad, of the entries
    // pasted there (Editor.entryLines).
    property var iconColors: ({})
    property var pendingIconColor: ["", ""]
    property var pendingLines: []
    property var executableLines: []
    // From how many entries on a listing's pending lines are found only
    // once its edits stop, and whether they're to be (see
    // updatePendingLines).
    readonly property int longListing: 5000
    property bool pendingLate: false
    // See hiddenJson.
    property var hiddenMade: null
    property var entryLines: []
    // What the listing shows after each entry's line, by its ID: its size,
    // a date or how many items are in it, when it's sorted by one (see
    // Editor.infos). Sorted by size or items, `busyInfos` has the dirs whose sizes are being counted (see
    // pollSizes), whose notes show `infoDots` of their three dots, as
    // K's box does a dir's size it counts (see dotsTimer).
    property var infos: ({})
    property var busyInfos: ({})
    // Where the entries that are symlinks point, by their IDs (see
    // Editor.links), shown after their lines whatever it's sorted by.
    property var links: ({})
    // What the scratchpad shows of the entries pasted in it, as the
    // listing does (see updateScratchLooks): after their lines, the dir
    // each is in, if it isn't the open one (`infos`), and where a symlink
    // points (`links`), by ID, as the editor takes the listing's; and the
    // IDs of the files that can be run (`executable`, an object of them),
    // whose names are green. For the IDs in `ids`, read again only for
    // others.
    property var scratchLooks: ({ ids: "", infos: {}, links: {}, executable: {} })
    // When the first of the notes that are times changes ("5 min ago"
    // becomes "6 min ago"), by Date.now(), or 0 if none will (see
    // refreshTimes).
    property real timesDue: 0
    property bool counting: false
    property int infoDots: 1
    // How the listing shown is sorted (see showListing), and whether it
    // was sorted before every dir's size was counted, so it's sorted again
    // once they are (see sortCounted).
    property string shownSort: ""
    property bool sortedCounting: false
    // What gs and a key sort the listing by (see Vim.sort), and with the
    // key shifted the other way round: { key, by, label, first, other },
    // as the sort menu shows them (`first` and `other` are each way).
    readonly property var sorts: [
        // Only of what words find.
        { key: "b", by: "match", label: qsTr("Best Match"), first: qsTr("Best first"), other: qsTr("Worst first") },
        { key: "n", by: "name", label: qsTr("Name"), first: qsTr("A to Z"), other: qsTr("Z to A") },
        { key: "v", by: "natural", label: qsTr("Natural"), first: "a2, a10, B", other: "B, a10, a2" },
        { key: "e", by: "extension", label: qsTr("Extension"), first: qsTr("A to Z"), other: qsTr("Z to A") },
        { key: "s", by: "size", label: qsTr("Size"), first: qsTr("Largest first"), other: qsTr("Smallest first") },
        // Windows gives no size on disk with the rest of what a dir has, so
        // each is read again for it (see allocated.rs).
        { key: "d", by: "disk", label: Qt.platform.os === "windows" ? qsTr("Size on Disk (slower)") : qsTr("Size on Disk"), first: qsTr("Largest first"), other: qsTr("Smallest first") },
        // How many files and folders are in a folder, at any depth.
        { key: "i", by: "items", label: qsTr("Items Inside"), first: qsTr("Most first"), other: qsTr("Fewest first") },
        { key: "m", by: "modified", label: qsTr("Modified"), first: qsTr("Newest first"), other: qsTr("Oldest first") },
        { key: "c", by: "created", label: qsTr("Created"), first: qsTr("Newest first"), other: qsTr("Oldest first") },
        { key: "a", by: "accessed", label: qsTr("Accessed"), first: qsTr("Newest first"), other: qsTr("Oldest first") }
    // The web keeps no creation times (Rust's std reads none there), so
    // nothing would be sorted.
    ].filter(s => !(web && s.by === "created") && (finds || s.by !== "match"))
    // The keys of `sorts`, as Vim.commandKeys: "gss" is "sort:size", "gsS"
    // "sortReverse:size".
    readonly property var sortKeys: {
        const keys = {};
        for (const s of sorts) {
            keys["gs" + s.key] = "sort:" + s.by;
            keys["gs" + s.key.toUpperCase()] = "sortReverse:" + s.by;
        }
        return keys;
    }
    // The words the lines of what applying or undoing does start with
    // (listing::action_text and undo_text), and the kind of change each is,
    // which colors it (see ConfirmDialog.keywords).
    readonly property var changeKeywords: ({
        ADD: "create",
        RESTORE: "create",
        DELETE: "delete",
        TRASH: "delete",
        MOVE: "rename",
        COPY: "copy"
    })
    // The parts of the pattern in the path field (see Editor.pathSyntax), and
    // the path they're for.
    property var pathSyntax: []
    property string pathLine: ""
    // Every location listed since Koil started, oldest first, each once,
    // which k and j in the path field put back (see Vim.lineHistory).
    property var pathHistory: []
    // While the path field has words to find, in place of a path (Space f,
    // see startFind), where they're looked for, as shown (`~/src`), which a
    // label before them says, else "". And if the listing is what words
    // found, where and which, as { dir, words } (see listing::Finds), else
    // null. Words are no part of a path, so `location` is then theirs, as
    // findKey makes it, to tell it from any path, and `listedPath` the dir
    // (Koil's location, see listing::Rendered).
    property string findIn: ""
    property var finds: null
    property string listedPath: ""
    // What the words being typed find, which shows over the listing until
    // they're opened (see previewFind): how many, or null for none; and
    // the key (see findKey) of what Koil.find is waited for, or "".
    property var found: null
    property string findRequest: ""
    // The words Enter couldn't list, as findRequest has them, until they're
    // edited: why stays said, whatever comes later of what they find.
    property string findRefused: ""
    // While vim's settings are put back (see keepUsedSettings), which is no
    // change to read the listing again for.
    property bool keepsSettings: false
    // What the status line says while that's waited for, once it takes a
    // while (see findTimer): "Finding" and its dots, which come and go
    // (see infoDots), or "".
    property string findingSaid: ""
    // The words found by since Koil started, as pathHistory.
    property var findHistory: []
    // The locations the user stopped at, each once, as vim's jumplist,
    // which `[` goes back through and `]` forward again (see stepVisits):
    // { path, spot, walked, used }, the location as shown and where the
    // cursor was in its listing when it was left (see listingSpot). Going
    // to another location puts the one left and then it last, so those `]`
    // went forward to stay, before them (see onLocationChanged). Not those
    // only walked through: one gone to by Enter on a dir or `-` (`walked`;
    // `walking` is set while those open one), left the same way, with
    // nothing done in it (`used`, see usedHere), is dropped as it's left,
    // so [ goes back to where something was done, or a path was typed, not
    // through every dir on the way. `visitAt` is the one shown, and
    // `stepping` is set while [ or ] goes to one, which the location
    // changing then doesn't add. A visit is `counted` once it's a visit of
    // a recent folder (see Koil.visited): one gone to, not walked to, and
    // one walked to once something is done there (see usedHere). Not
    // before `countVisits`, so not the dir a window opens with, unless it
    // was asked for (see startUp).
    property var visits: []
    property int visitAt: -1
    property bool stepping: false
    property bool walking: false
    property bool countVisits: false
    // The recent folders File > Open Recent shows, as Koil.recentFolders
    // gives them (see loadRecentMenu).
    property var recentMenu: []
    // The recent folders forgotten in their list, newest last, for `u`
    // there to bring back (see bringBackFolders): { folders (what
    // Koil.forgetFolders gave, for Koil.bringBackFolders), what (what the
    // status line calls them) }. Kept until the window closes, not the
    // list, which going to a folder closes.
    property var forgotten: []
    // The listing's entry a file was opened from (with Enter), which `-`
    // goes back to; "" for a file opened otherwise.
    property string openedFrom: ""
    // Where the cursor was in the listing when a file was opened (see
    // listingSpot), which `-` goes back to with openedFrom.
    property var fileSpot: null
    // Whether the editor shows the scratchpad (see openScratch), and what
    // it had when it was left, for when it's back: { text, buffer (see
    // Vim.leaveBuffer), contentY }, null until it's first left. Whether vim
    // was in the path field when it opened, to go back there, or the file
    // it opened over, to go back to, as it was left: { path, text, buffer,
    // contentY, unedited, modified, openedFrom, fileSpot, zip, under }, or
    // null (see fileState).
    property bool scratchpad: false
    // What the file of the user's words was opened over (:spellwords, see
    // openWords), to go back to as it was: a file (as scratchFromFile has
    // one), the scratchpad, { scratchpad: true, fromPath, file } (its
    // scratchFromPath and scratchFromFile), or the listing, { listing:
    // true, fromPath }. Null otherwise.
    property var under: null
    // Set while openWords opens it, for loadFile.
    property bool openingWords: false
    property var scratchState: null
    property bool scratchFromPath: false
    property var scratchFromFile: null
    // The listing the scratchpad opened over, if Koil couldn't read its
    // edits (its errors, or a path in the field that can't be opened), as
    // it was left, for showHeld to show again: { text, buffer (see
    // Vim.leaveBuffer), contentY, unedited, modified, why (Koil's error) }.
    // Null otherwise. Koil has none of its edits, so whatever shows
    // something else, but the scratchpad and the words' file, goes back to
    // it first, where it fails on the errors as it does there.
    property var heldListing: null
    // While the file shown (`filePath`) is a zip, what's shown of it (see
    // showZip), which can't be changed: { at, shown, dir, names, spots }:
    // where in it (a folder's path in it, with a `/` after it, or empty for
    // its top, or a file's), that as Koil shows it (`~/a.zip/src/`), whether
    // it's a folder, the name on each line of one, and where the cursor was
    // in those shown before, by their `at`. Null otherwise. Koil does with it what it does with a file: Space r shows
    // the zip in Explorer, and `-` from its top goes back to the listing.
    property var zip: null
    // A file's unsaved changes, or the listing's edits and changes that
    // aren't applied: only while the text isn't what it was (see
    // checkModified), so not once an edit is taken back (`a` typed and
    // deleted).
    property bool modified: false
    // The text of a file as it was opened or last saved, or of the listing
    // (with its hidden text) as it was last shown, as { text, hidden },
    // which `modified` compares the editor's with. Null when that isn't
    // known (see mergeListing).
    property var unedited: null
    // Whether the listing had changes that aren't applied when it was last
    // shown (koil.hasChanges()), which make it modified whatever its text.
    property bool pendingChanges: false
    // The applies made from the question to apply (see askToApply), while
    // it's asked again after them, newest last, for `u` there to undo as if
    // they never ran (see undoApplied): { unapply (what Koil.apply gave,
    // for Koil.unapply), and the listing before it: text, hidden, buffer
    // (see Vim.leaveBuffer), spot (see listingSpot), place (the question's,
    // see ConfirmDialog.place) }. A new question starts over.
    property var appliedFrom: []
    // How far what Koil waits for is, if that changes the disk (see
    // progressTimer): what Koil.progress gave last, or null.
    property var progress: null
    // Whether something changed on disk that the listing may not show yet
    // (see syncListing), and whether what goes against the user's edits is
    // being asked about.
    property bool diskChanged: false
    // What Koil has pending elsewhere than in the listing (see koilAtText).
    property int koilBase: 0
    property bool askingConflicts: false
    // The listing Koil reads the disk again for (see syncListing), as {
    // text, hidden, started }, until what it read is shown, or null;
    // whether it has read it; and from when on it may read it again.
    property var syncing: null
    property bool syncRead: false
    // Why it couldn't be read, as the status line said, until it can (a share
    // that was out of reach for a moment).
    property string syncFailed: ""
    property double syncAfter: 0
    // Whether the user is halfway through something, under which the
    // listing mustn't change: typing a name (it could become another
    // entry's, and a question would take the next key, like `y`, for its
    // answer), a selection (an entry that came in it would be deleted with
    // it), a command, or a box that's open; or Koil waits (see
    // Koil.waiting).
    readonly property bool midway: boxOpen || askingConflicts || vim.running || vim.mode !== "normal"
        || vim.pendingKeys !== "" || vim.commandLine !== "" || vim.confirming !== null || koil.waiting !== ""
    // Whether what changed on disk can be shown now, in the listing (under
    // the command-line window, it would switch from it).
    readonly property bool canSync: listing && !midway && activeView !== commandView
    // The shell command running (see runShell), which vim waits for: {
    // line, filter, scratch }, or null.
    property var shellRun: null
    // A box over the editor that has the keys (:help, or a question), a
    // shell command vim waits for, or a :s or the find bar's replace field
    // showing what it would do in the buffer (see Vim.previewSubstitute,
    // Vim.previewReplacements), while which the menu can't open, save or
    // edit anything, and the listing doesn't sync (see also keepHelpKeys).
    readonly property bool boxOpen: help.opened || confirmDialog.opened || shellRun !== null || vim.previewing
    // A question is open, which the Edit menu waits for (see MacMenuBar).
    readonly property bool asking: confirmDialog.opened
    // :set wrap, which View > Word Wrap toggles.
    property alias wordWrap: vim.wrap
    // While :e reads the file again (see reloadFile): what the status line
    // then says (none if ""), else null.
    property var reloading: null
    // The files kept under what's shown (see keptFiles) that have unsaved
    // changes, by name, which the title shows; and whether there's anything
    // closing the window would lose: those, the file's, or the listing's
    // changes that aren't applied, shown or not, or that Koil couldn't read
    // (see heldListing).
    readonly property string keptUnsaved: keptFiles().filter(file => file.modified)
        .map(file => Txt.nameOf(file.path)).join(", ")
    readonly property bool unsavedChanges: modified || keptUnsaved !== "" || pendingChanges
        || heldListing !== null && heldListing.modified
    onUnsavedChangesChanged: system.setUnsaved(root, unsavedChanges)
    onSceneGraphInvalidated: theme.redrawShapes()
    // While quitting Koil (see quitKoil): whether a window asks about its
    // unsaved changes, which each window is told, and whether it's this
    // one, for the others to go on once it closes.
    property bool quitAsked: false
    property bool quitsAfter: false
    // Whether a quit command closes the window (see closeWindow), rather
    // than its close button or Cmd+Q.
    property bool closedByCommand: false
    readonly property int defaultFontSize: 16
    readonly property int minFontSize: 6
    readonly property int maxFontSize: 72
    // How much of the window's width the preview pane takes, in percent
    // (:set previewwidth): at first, and as much as it can.
    readonly property int defaultPreviewWidth: 40
    readonly property int minPreviewWidth: 10
    readonly property int maxPreviewWidth: 90
    // The Nerd Font Koil ships (JetBrains Mono NL), which has the icons.
    readonly property string defaultFontFamily: system.nerdFontFamily()
    // The fonts the editor offers: the installed monospaced ones. Finding
    // them loads every font, which takes a moment, so it waits until
    // they're needed (loadFontFamilies).
    property var fontFamilies: []
    // "system", "light" or "dark": vim's :set theme, the app's, which
    // every window has (see takeColorScheme).
    readonly property string colorScheme: vim.colorScheme
    // When applying asks first (see asksFirst): "always", "deleting" or
    // "never", vim's :set confirm. The settings in use are all vim's.
    readonly property string confirmChanges: vim.confirmChanges
    // Whether :! runs commands in the environment read from the user's
    // shell, on macOS (see shell.rs's `environment`), which is read once,
    // as Koil starts or it's turned on: vim's :set shellenv.
    readonly property bool shellEnvironment: vim.shellEnvironment
    // Whether :! commands write to a terminal of Koil's (a pseudo-terminal,
    // see shell.rs's `open_terminal`), as in a terminal, with its colors
    // and progress bars, where there's one (`hasShellTerminal`): vim's
    // :set guipty.
    readonly property bool shellTerminal: vim.shellTerminal
    readonly property bool hasShellTerminal: !web && Qt.platform.os !== "windows"
    // Whether the window has the theme in use (see shareColorScheme), once
    // it's open.
    property bool hasColorScheme: false
    // Whether a file is saved a moment after each edit, and as it's left
    // (see autoSaveFile): vim's :set autosave.
    readonly property bool autoSave: vim.autoSave

    onShellEnvironmentChanged: {
        if (shellEnvironment)
            system.loadShellEnvironment();
    }
    // Turned on, it saves what's unsaved now too.
    onAutoSaveChanged: {
        if (autoSave)
            autoSaveTimer.restart();
    }
    // The settings vim keeps, which :set changes (see changeSetting).
    readonly property var vimSettings: ["fontSize", "fontFamily", "number", "relativeNumber", "syntax", "wrap",
        "visualWhitespace", "shell", "dirsFirst", "findSkip", "autoSave", "autoPairs", "autoIndent", "spell",
        "spellCode", "spellNames", "colorScheme", "confirmChanges", "shellEnvironment", "shellTerminal", "previewWidth", "previewer"]
    // The shell :! runs commands in when the shell setting is empty: $SHELL,
    // or cmd.exe on Windows.
    readonly property string systemShell: system.defaultShell()
    // The user's shortcuts (see ShortcutsWindow), as saved: { name, keys,
    // macro, normal, visual, enabled }, where `keys` are those that run it,
    // written as Vim.commandKeys' are (" c" is Space c, "gc"; "" for none),
    // `macro` the keys it runs (as a register's text), and `normal` and
    // `visual` whether it runs in that mode.
    readonly property var shortcuts: readShortcuts(settings.shortcuts)
    // Koil's own keys (see Vim.commandKeys), which the shortcuts' list
    // shows under the user's, to run but not to change, as { keys, name,
    // normal, visual, where }: the modes they're in, as a shortcut's (all
    // normal mode's, and Space q and Space d visual mode's too), and where they work,
    // if not everywhere. No shortcut can have them, start with them, or be
    // their start (in the same mode), so gs, which stands for the sort keys
    // after it, keeps them all.
    readonly property var ownShortcuts: {
        const own = (keys, name, where) => ({ keys: keys, name: name, normal: true, visual: keys === " q",
            where: where || "" });
        const listing = qsTr("Listing");
        return [
            own("  ", qsTr("Apply the changes (in a file, save)")),
            own(" a", qsTr("Apply, listing the changes first"), listing),
            own(" u", qsTr("List the applies to undo"), listing),
            Object.assign(own(" d", qsTr("Permanently delete the entry, not to the trash, after asking"), listing),
                { visual: true }),
            own(" r", (macApp ? qsTr("Show the entry in Finder") : Qt.platform.os === "windows"
                ? qsTr("Show the entry in Explorer") : qsTr("Show the entry in the file manager"))
                + qsTr(" (in a file, the file)")),
            own(" o", qsTr("Open the entry in its default app (in a file, the file)")),
            own(" O", qsTr("Open the entry with an app picked from those that can (in a file, the file)")),
            own("K", qsTr("Show all about the entry: size, times, permissions… (in a file, the file)")),
            own(" p", qsTr("Show or hide the preview pane: a picture of the entry on the line"),
                qsTr("Listing, scratchpad")),
            ...(macApp ? [own(" P", qsTr("Show the entry in Quick Look, or close it (in a file, the file)"))]
                : hasQuickLook ? [own(" P", qsTr("Show the entry in PowerToys' Peek, or in QuickLook, or close that (in a file, the file)"))]
                : []),
            own(" f", qsTr("Find files and folders by words in their names, shown as you type")),
            own(" F", qsTr("Find them in all of the home folder")),
            own(" j", qsTr("Go to a folder you were in lately, picked from those you go to most")),
            own(" q", qsTr("List your shortcuts")),
            own(" ,", qsTr("Open Settings")),
            ...(web ? [own(" i", qsTr("Import files from your computer into the open dir"), listing),
                own(" I", qsTr("Import a folder from your computer into the open dir"), listing),
                own(" e", qsTr("Download the entry (in a file, the file; a dir as a .zip)"))] : []),
            own("<CR>", qsTr("Open the dir or file on the line"), listing),
            own("<S-CR>", qsTr("Update, staying in the path field"), qsTr("Path field")),
            own("-", qsTr("The dir above (in a file, back to the listing)")),
            own("g-", qsTr("The dir the entry is in, on the entry (in a file, the file's)")),
            own("[", qsTr("Back to the dir you did something in before (in a file, back to the listing)")),
            own("]", qsTr("Forward again, to the dir [ went back from"), listing),
            own("<Tab>", qsTr("Go between the listing and the path field"), listing),
            own("g.", qsTr("Toggle hidden entries"), listing),
            own("gi", qsTr("Toggle hiding what git ignores"), listing),
            own("gr", qsTr("Toggle reading the path as a regex"), listing),
            own("gs", qsTr("Sort the listing, by the key after it"), listing),
            own("_", qsTr("The scratchpad (in it, back)")),
            own("!", qsTr("Run a shell command on the entry"))
        // A browser runs no other programs: these only say so there.
        ].filter(s => !web || ![" r", " o", " O", " p", "!"].includes(s.keys));
    }
    // The keys Koil's menus (and the editor's copy, paste and undo, and
    // back and forward's Cmd+[ and Cmd+]) take before vim gets them, as vim
    // names them (see Vim.tokenFor: Cmd on macOS, with Option M-, Ctrl
    // elsewhere, and Shift in the character), which no shortcut can have,
    // as ownShortcuts are, but which the list doesn't show.
    readonly property var menuShortcuts: {
        const key = (k, name) => ({ keys: "<" + (isMac ? k.length > 1 ? "" : "D-" : "C-") + k + ">", name: name,
            normal: true, visual: true, where: "" });
        const both = [key("o", qsTr("Open…")), key("s", qsTr("Save")), key("q", qsTr("Quit")), key("f", qsTr("Find")),
            key("g", qsTr("Find Next")), key("z", qsTr("Undo")), key("c", qsTr("Copy")),
            key("O", qsTr("Open Folder…")), key("S", qsTr("Save As…")), key(",", qsTr("Settings…")),
            key("G", qsTr("Find Previous")), key("=", qsTr("Zoom In")), key("+", qsTr("Zoom In")),
            key("-", qsTr("Zoom Out")), key("0", qsTr("Actual Size")), key("Z", qsTr("Redo"))];
        // Cmd+N and Cmd+W, or Ctrl+Shift+N (vim's Ctrl-N completes), Ctrl+W
        // and Ctrl+Shift+W; none on the web.
        const windowKeys = web ? [] : [key(macApp ? "n" : "N", qsTr("New Window")),
            key("w", qsTr("Close Window")), ...(macApp ? [] : [key("W", qsTr("Close Window"))])];
        return both.concat(windowKeys, macApp ? [key("x", qsTr("Cut")), key("v", qsTr("Paste")), key("a", qsTr("Select All")),
            key("y", qsTr("Quick Look")),
            key("h", qsTr("Hide Koil")), key("[", qsTr("Back")), key("]", qsTr("Forward")),
            key("M-D-f", qsTr("Replace…")), key("M-D-v", qsTr("Move Here"))]
            : [key("h", qsTr("Replace…"))]);
    }
    // Whether the shortcuts' list shows Koil's own under the user's (saved).
    property bool showOwnShortcuts: settings.showOwnShortcuts
    // Whether this window has the preview pane (Space p, see togglePreview),
    // which none has as it opens, and shows it now: beside the listing and
    // the scratchpad, but not on the web, which has no thumbnails. And
    // what it shows (see followPreview). How wide it is is vim's
    // previewWidth (see previewPane).
    property bool preview: false
    readonly property bool previewShown: preview && !web && (listing || scratchpad)
    // Whether Space P shows a file in full: in Quick Look on macOS, in
    // PowerToys' Peek or QuickLook on Windows (see System.quickLook).
    readonly property bool hasQuickLook: macApp || Qt.platform.os === "windows"
    // Whether one of those apps is picked: vim's :set previewer.
    readonly property bool hasPreviewer: Qt.platform.os === "windows"
    // Whether a shortcut of Koil's can open what's selected in Explorer
    // (see SettingsWindow's explorerShortcut).
    readonly property bool hasExplorer: Qt.platform.os === "windows"
    property string previewSpot: ""
    // The path the pane waits for Koil.readPreview to read, whose answer
    // alone it takes (see previewRead).
    property string previewRequest: ""
    // What Quick Look's panel shows (Space P, see followQuickLook).
    property string quickLookSpot: ""
    // When Space last closed it (see quickLookKey), by Date.now(), or 0.
    property real quickLookClosedAt: 0
    // What this window shows as it opens (see startUp), as JSON (a
    // cli::Start): what the command line asked a Koil running for (see
    // System.listenForRequests), or File > New Window's (see newWindow).
    // Empty in the window `run` opens, which shows what its own command line
    // asked for.
    property string startWith: ""
    // Whether this window shows what Koil's own command line asked for.
    readonly property bool commandLine: startWith === ""
    // The command lines that wait for this window to close, `{ id, print }`
    // (see answerRequests).
    property var requests: []
    // Whether File > New Window is on: not on the web, where a page has
    // one, nor while the Shortcuts window has the keys, where Cmd+N is New
    // Shortcut, which the menu's would take first.
    readonly property bool canOpenWindow: !web && !shortcutsWindow.focused
    // Whether File > Close Window is on: not on the web, nor while this
    // window hasn't the keys (its activeFocusItem is null then), as
    // Settings, Shortcuts and the help's window have a Cmd+W of their own,
    // which macOS's menu bar would take from them.
    readonly property bool canCloseWindow: !web && activeFocusItem !== null

    // The other windows find Koil's by it (see System.callWindows).
    objectName: "koilWindow"
    width: 900
    height: 650
    visible: true
    title: (listing ? (finds ? qsTr("%1 in %2").arg(finds.words).arg(finds.dir) : location) : scratchpad ? "👻" : zip ? fileName + "/" + zip.at : fileName)
        + (modified ? " •" : "") + (keptUnsaved ? " (" + keptUnsaved + " •)" : "") + " — Koil"

    // Finder's Open With, "Open in Koil" and `koil -e` go to the window the
    // user was in last (or the one opened last, as it opens). With the
    // autoSave setting, the file is saved as another app or Koil window
    // takes the keys, even in insert mode, as what's there may read it
    // (Qt takes the window as active while one of its own, like Settings,
    // has them). Not as a quit command closes it (see onClosing).
    onActiveChanged: {
        if (active) {
            doc.watchFileOpens();
            doc.watchFinderService();
            system.takeRequests(root);
            takeWords(); // another app may have changed them
        } else if (!closedByCommand) {
            autoSaveFile();
        }
    }
    // -p's text, if this window has it (see printScratchpad), as it closes,
    // which other windows can outlive; and the command lines that wait.
    // The file is saved as it closes with the autoSave setting, unless a
    // quit command closed it, which said what to do with it (:q saved it,
    // :q! drops it). Closed any other way (its close button, the system
    // quitting Koil) with unsaved changes left, it stays, and asks (see
    // askToClose).
    onClosing: close => {
        if (!closedByCommand) {
            quitsAfter = false;
            autoSaveFile();
            if (unsavedChanges) {
                close.accepted = false;
                Qt.callLater(askToClose);
                return;
            }
        }
        if (commandLine)
            doc.printScratchpad(scratchText());
        answerRequests();
        // The quit that asked here goes on, in one of the others.
        if (quitsAfter) {
            system.callWindows(root, "setQuitAsked", "");
            system.callWindows(root, "goOnQuitting", "");
        }
    }

    // Last in the history, however it got there (the path field, Enter, -,
    // a dir renamed on disk), keeping the newest 100.
    onLocationChanged: {
        if (!location)
            return;
        // Without the one open now, and with its visit.
        Qt.callLater(loadRecentMenu);
        if (finds)
            findHistory = findHistory.filter(w => w !== finds.words).concat([finds.words]).slice(-100);
        else
            pathHistory = pathHistory.filter(p => p !== location).concat([location]).slice(-100);
        if (stepping)
            return;
        // As vim's jumplist, not a browser's history: those `]` went forward
        // to stay, and the one left goes after them, unless it was only
        // walked through (see `visits`), and then the one gone to, so `[`
        // still reaches them all. A location that's there already (back
        // where a walk started, into a dir and out again) is that visit
        // again, moved last, and a stop, as any visit left is.
        const left = visits[visitAt];
        const passed = left && left.walked && walking && !left.used;
        const again = visits.find(x => x.path === location);
        const v = visits.filter((x, i) => i !== visitAt && x.path !== location);
        if (left && !passed && left.path !== location)
            v.push(left);
        // Gone to, not walked to: a visit of a recent folder, also again.
        const jumped = !walking && countVisits;
        if (jumped)
            koil.visited();
        v.push(again ? Object.assign({}, again, { walked: false, counted: again.counted || jumped })
                     : { path: location, finds: finds, spot: null, walked: walking, used: false, counted: jumped });
        visits = v.slice(-100);
        visitAt = visits.length - 1;
    }
    // The file shown is watched for changes on disk (see checkFile).
    onFilePathChanged: {
        doc.watchFile(filePath);
        Qt.callLater(followCursor);
    }
    onDiskChangedChanged: scheduleSync()
    onCanSyncChanged: scheduleSync()
    onSyncingChanged: scheduleSync()
    // K's box and the preview pane show what's shown now (see
    // followCursor).
    onActiveViewChanged: {
        Qt.callLater(followCursor);
        Qt.callLater(dropEmptyFind);
    }
    onListingChanged: Qt.callLater(followCursor)
    onScratchpadChanged: Qt.callLater(followCursor)
    // The preview pane, once the window settles (from the scratchpad to
    // the listing, it's neither for a moment): see resetPreview.
    onPreviewShownChanged: Qt.callLater(resetPreview)

    // Shows `text` as a new document, whose icons hide the texts in
    // `entries` (see Hidden text in Vim.qml). `path` is its file, if any:
    // before the text, which is colored as it goes in, by the comments the
    // file's name says it can have (see Editor.filePath). `inZip` is what's
    // shown of it, if it's a zip (see `zip`).
    function load(text, entries, path, inZip) {
        keepScratch();
        under = null;
        // Once what's shown is settled, as that may keep some still.
        Qt.callLater(forgetKept);
        activate(editorView);
        zip = inZip || null;
        filePath = path;
        vim.fileFormat = path ? doc.lineEnds(path) : "unix";
        editorView.setText(text);
        vim.reset(entries);
        markUnedited();
        editorView.textArea.forceActiveFocus();
    }

    // Takes what the editor has as unedited (see `unedited`): a file opened
    // or saved, or the listing shown.
    function markUnedited() {
        unedited = { text: editorView.textArea.latest.text, hidden: listing ? editorView.hidden : null, ends: vim.fileFormat };
        modified = listing && pendingChanges;
    }

    // :set fileformat: the file's lines end so once it's saved, which it
    // isn't yet, as in vim, though its text is the same.
    function setLineEnds() {
        if (!vim.hasFileFormat || doc.lineEnds(filePath) === vim.fileFormat)
            return;
        doc.setLineEnds(filePath, vim.fileFormat);
        checkModified();
        if (autoSave)
            autoSaveTimer.restart();
    }

    // Whether the editor's text isn't `unedited`'s, or its line ends (see
    // setLineEnds). The texts are compared
    // only if they're as long, and by System (V4's `===` hashes all of
    // both), and the hidden text only if they're the same.
    function isEdited() {
        return !unedited || !listing && unedited.ends !== vim.fileFormat || editedSince(unedited);
    }

    // Whether the editor's text isn't what it was: `then`, as `unedited`.
    function editedSince(then) {
        const users = usersText(), t = users.text;
        if (t.length !== then.text.length || !system.sameText(t, then.text))
            return true;
        const h = users.hidden, was = then.hidden;
        return !!was && h !== was && (h.length !== was.length
            || h.some((e, i) => e.at !== was[i].at || e.icon !== was[i].icon || e.text !== was[i].text));
    }

    // The editor's text and hidden text, as { text, hidden }, without a
    // preview of what a :s or the find bar would make of it (see
    // Vim.substitution), which isn't the user's change.
    function usersText() {
        const s = vim.substitution, before = s && s.before;
        return before && activeView === editorView ? before
            : { text: editorView.textArea.latest.text, hidden: editorView.hidden };
    }

    // Works out `modified` after an edit. The scratchpad is never saved, so
    // there's nothing to ask about.
    function checkModified() {
        if (!scratchpad && !zip)
            modified = listing && pendingChanges || isEdited();
    }

    // Shows a file that was read, leaving the listing (whose edits Koil
    // keeps, if they can be read).
    function loadFile(text, path) {
        if (reloading !== null) {
            const t = editorView.textArea.latest.text, p = vim.cursor;
            const line = Txt.lineOf(t, p), column = Txt.column(t, p);
            vim.replaceText(text, [], doc.lineEnds(path));
            const u = editorView.textArea.latest.text;
            vim.jumpTo(Txt.atColumn(u, Txt.lineToPos(u, line), column));
            markUnedited();
            if (reloading)
                vim.showMessage(reloading);
            return;
        }
        const from = openingWords ? shownNow() : null;
        if (listing) {
            if (!updateListing())
                return;
            fileSpot = listingSpot();
            if (!from)
                usedHere();
        }
        listing = false;
        problems = [];
        load(text, [], path);
        under = from;
        updatePathSyntax();
    }

    // The file shown as it is, for backToFile to show it again: its unsaved
    // changes, cursor, undo history and view. Vim leaves it.
    function fileState() {
        return {
            path: filePath,
            text: editorView.textArea.latest.text,
            buffer: vim.leaveBuffer(),
            contentY: editorView.flickable.contentY,
            unedited: unedited,
            modified: modified,
            openedFrom: openedFrom,
            fileSpot: fileSpot,
            zip: zip,
            under: under
        };
    }

    // What's shown now, as `under` keeps it.
    function shownNow() {
        if (listing)
            return { listing: true, fromPath: activeView === pathView };
        if (scratchpad)
            return { scratchpad: true, fromPath: scratchFromPath, file: scratchFromFile };
        return filePath ? fileState() : null;
    }

    // The files kept as they were left, under the scratchpad or the words'
    // file (see scratchFromFile and `under`), the last left first.
    function keptFiles() {
        const files = [];
        for (let s = scratchpad ? scratchFromFile : under; s; s = s.scratchpad ? s.file : s.under) {
            if (s.path)
                files.push(s);
        }
        return files;
    }

    // Document forgets the files kept that aren't any more (see openWords).
    function forgetKept() {
        doc.keepOnly(keptFiles().map(file => file.path));
    }

    // :spellwords: opens the file of the user's words over what's shown,
    // which `-` and `[` go back to as it was (see `under`), so a file's
    // unsaved changes needn't be asked about, as with the scratchpad.
    function openWords() {
        const path = system.wordsFile();
        if (!path) {
            vim.showError("There's nowhere to save words");
            return;
        }
        // There already, or under the scratchpad.
        if (filePath === path)
            return;
        if (scratchpad && scratchFromFile && scratchFromFile.path === path) {
            leaveFile(false);
            return;
        }
        autoSaveFile();
        // What Document knows of the file, which opening another replaces.
        const file = scratchpad ? scratchFromFile?.path ?? "" : filePath;
        if (file)
            doc.keepFile(file, true);
        openingWords = true;
        const error = doc.openFile(path);
        openingWords = false;
        if (error)
            vim.showError(error);
        if (file && filePath !== path)
            doc.keepFile(file, false);
    }

    // `-`, `[` or quitting in the words' file: back to what it was opened
    // over.
    function backUnder() {
        const from = under, file = from.scratchpad ? from.file : from;
        if (file && file.path)
            doc.keepFile(file.path, false);
        if (from.scratchpad) {
            showScratch(from);
        } else if (from.listing) {
            showListing(true, "", fileSpot);
            if (from.fromPath)
                activate(pathView);
        } else {
            backToFile(from);
        }
    }

    // _ in the listing or a file: the scratchpad, a text of the user's
    // that's never saved, as it was left (its cursor, undo history and
    // view: see keepScratch), until Koil quits. Like a file, it leaves the
    // listing (whose edits Koil keeps), and _ or - goes back to where the
    // cursor was (see leaveFile), or to the file, as it was left. Edits Koil
    // can't read don't keep the user in the listing, as they do from a file
    // (whose path they decide): it's kept as it is (see heldListing).
    function openScratch() {
        const why = takeForScratch();
        if (why !== null)
            showScratch(null, why);
    }

    // Has Koil take the listing's edits, for the scratchpad to be shown in
    // its place: "" once it has (or if it isn't the listing), or why it
    // can't read them, for showScratch to keep it. Null if it's no error of
    // theirs (Esc stopped the wait for a share, or it can't be reached), so
    // the listing stays, and the status line says why.
    function takeForScratch() {
        const r = listing ? tryUpdate("", "", null, "", true) : null;
        if (!r || r.ok)
            return "";
        return unreadable(r) ? r.message : null;
    }

    // Whether an update failed (`r`, see readListing) for what the user
    // wrote: the listing's errors, or the path field's.
    function unreadable(r) {
        return r.problems.length > 0 || r.pathProblems.length > 0;
    }

    // The listing shown, as showHeld shows it again. `why` is why Koil can't
    // read it. Vim leaves it.
    function listingState(why) {
        dropFound(); // looked for again once it's back
        checkModified();
        return {
            text: editorView.textArea.latest.text,
            buffer: activeView === editorView ? vim.leaveBuffer() : editorView.saved,
            contentY: editorView.flickable.contentY,
            unedited: unedited,
            modified: modified,
            why: why
        };
    }

    // Back to the listing Koil couldn't read (see heldListing), as it was
    // left: its edits, errors, cursor, undo history and view, and the path
    // field, which nothing changed meanwhile. What changed on disk is then
    // put in it, as in any listing (see canSync). False if there's none.
    function showHeld() {
        const held = heldListing;
        if (!held)
            return false;
        heldListing = null;
        // Before it's the listing, as in showListing.
        keepScratch();
        listing = true;
        load(held.text, [], "");
        editorView.fixLineFormat();
        // Before vim's cursor, which then scrolls only if it's out of view.
        const f = editorView.flickable;
        f.contentY = Math.max(0, Math.min(held.contentY, f.contentHeight + f.bottomMargin - f.height));
        vim.enterBuffer(held.buffer);
        unedited = held.unedited;
        checkModified();
        checkListing(true);
        updatePendingLines();
        updatePathSyntax();
        previewFind();
        return true;
    }

    // The scratchpad, once Koil has the listing's edits (see openScratch;
    // at startup, there are none yet), or over the file, which it keeps as
    // it is, unsaved changes and all (see askToSave and quitCommand, which
    // ask about them), but for what the autoSave setting saves first. With
    // `back`, it's shown again, from the words' file opened over it, which
    // is left: what it was opened from (see `under`). With `unread`, why
    // Koil can't read the listing, it keeps that too (see heldListing).
    function showScratch(back, unread) {
        if (!back) {
            autoSaveFile();
            if (listing)
                fileSpot = listingSpot();
        }
        scratchFromPath = back ? back.fromPath : listing && activeView === pathView;
        if (unread)
            heldListing = listingState(unread);
        scratchFromFile = back ? back.file : filePath ? fileState() : null;
        listing = false;
        problems = [];
        executableLines = []; // the listing's, until updateScratchLooks
        entryLines = [];
        const s = scratchState || { text: "", buffer: null, contentY: 0 };
        // Its hidden text comes back with the buffer: entries pasted there
        // keep their IDs on purpose, so they can be put aside and pasted
        // back into a listing (and gh shows their paths).
        load(s.text, [], "");
        scratchpad = true;
        // Before vim's cursor, which then scrolls only if it's out of view.
        const f = editorView.flickable;
        f.contentY = Math.max(0, Math.min(s.contentY, f.contentHeight + f.bottomMargin - f.height));
        vim.enterBuffer(s.buffer);
        updatePathSyntax();
        updateScratchLooks(true);
    }

    // What the scratchpad shows of the entries pasted in it (the lines
    // that start with an icon hiding an ID), as the listing does of its
    // own (see listing::pasted_looks, `scratchLooks`): read from disk as
    // it's shown and after a shell command (`again`), and after an edit
    // only if it has other IDs than before (a paste). The lines of the
    // entries (those Vim takes as indented by their icon: see
    // Vim.indentIcons), and of those the files that can be run, are found
    // after every edit, as the listing's are (see updatePendingLines).
    function updateScratchLooks(again) {
        if (!scratchpad)
            return;
        const hidden = vim.hidden, ids = {};
        for (const h of hidden)
            ids[h.text] = true;
        const list = Object.keys(ids).sort(), key = list.join("\n");
        if (again || key !== scratchLooks.ids) {
            takeScratchLooks(key, list.length ? JSON.parse(koil.pastedLooks(list)) : { infos: {}, links: {}, executable: [] });
        }
        const icons = vim.indentIcons(editorView.textArea.latest.text);
        if (icons.length || entryLines.length)
            entryLines = icons.map(i => i.line);
        const runs = icons.filter(i => scratchLooks.executable[i.hidden.text]).map(i => i.line);
        if (runs.length || executableLines.length)
            executableLines = runs;
    }

    // Takes what the entries with the IDs `ids` (a line each) look like (see
    // Koil.pastedLooks).
    function takeScratchLooks(ids, looks) {
        const runs = {};
        for (const id of looks.executable)
            runs[id] = true;
        scratchLooks = { ids: ids, infos: looks.infos, links: looks.links, executable: runs };
    }

    // What entries pasted from a share look like, which it took a while to
    // say (see Koil.pastedLooked), if they're still those.
    function scratchLooked(ids, looks) {
        if (!scratchpad || ids !== scratchLooks.ids)
            return;
        takeScratchLooks(ids, JSON.parse(looks));
        updateScratchLooks(false);
    }

    // Keeps what the scratchpad has as it's left (anything else shown in
    // the editor goes through showListing or load), for openScratch. The
    // file it opened over is shown again (see backToFile), or else left.
    function keepScratch() {
        if (!scratchpad)
            return;
        scratchState = {
            text: editorView.textArea.latest.text,
            buffer: vim.leaveBuffer(),
            contentY: editorView.flickable.contentY
        };
        scratchpad = false;
        scratchFromFile = null;
    }

    // :_put: the lines `text` (each with its line break, whose icons hide
    // `entries`, so entries keep their IDs, as pasted there) go after the
    // scratchpad's last line, as a change `u` takes back there. It isn't
    // shown for it, so the listing isn't updated nor shown again (which
    // would start its undo history over), and the status line says how
    // many lines went, as nothing else shows it.
    function putInScratch(text, entries) {
        if (scratchpad) {
            vim.putAtEnd(text, entries);
        } else {
            const s = scratchState || { text: "", buffer: null, contentY: 0 };
            const r = vim.putInState(s.text, s.buffer, text, entries);
            scratchState = { text: r.text, buffer: r.state, contentY: s.contentY };
        }
        const n = Txt.spannedLines(text);
        vim.showMessage(n + (n === 1 ? " line" : " lines") + " put in the scratchpad");
    }

    // _ or - in the scratchpad (or the words' file) opened over a file: the
    // file `file` (see fileState), as it was left: its unsaved changes, cursor, undo
    // history and view. What changed on disk meanwhile is then read again,
    // or asked about (see checkFile), as the file wasn't watched.
    function backToFile(file) {
        executableLines = []; // the scratchpad's
        load(file.text, [], file.path, file.zip);
        under = file.under;
        unedited = file.unedited;
        modified = file.modified;
        openedFrom = file.openedFrom;
        fileSpot = file.fileSpot;
        // Before vim's cursor, which then scrolls only if it's out of view.
        const f = editorView.flickable;
        f.contentY = Math.max(0, Math.min(file.contentY, f.contentHeight + f.bottomMargin - f.height));
        vim.enterBuffer(file.buffer);
        updatePathSyntax();
        checkFile();
    }

    // The scratchpad's text, shown or kept (see keepScratch), as the user
    // has it (see usersText).
    function scratchText() {
        return scratchpad ? usersText().text : scratchState ? scratchState.text : "";
    }

    // Opens the file `path` (see loadFile), from the entry `from` of the
    // listing (see openedFrom), or says in the status line why it can't, as
    // vim does (a picture isn't text). Its copies that aren't made yet are
    // asked about first (see copyFirst).
    // A zip isn't changed, so it needs none (see openFileOrZip).
    // Over a listing Koil couldn't read, it's opened from that, which fails
    // (see heldListing). `failed`, if given, runs if it can't be opened,
    // before the status line says why.
    function readFile(path, from, failed) {
        showHeld();
        const read = () => {
            openedFrom = from || "";
            const error = openFileOrZip(path);
            if (!error)
                return;
            if (failed)
                failed();
            vim.showError(error);
        };
        if (doc.isZip(path))
            read();
        else
            copyFirst(path, read);
    }

    // Shows the file `path` (see loadFile), or if it's a zip, what it has
    // (see showZip). Why it can't, or "".
    function openFileOrZip(path) {
        return doc.isZip(path) ? showZip(path, "") : doc.openFile(path);
    }

    // Shows what's at `at` (see `zip`) in the zip `path`, as if it was a
    // folder that can't be changed, without unpacking it (see Zips in
    // docs/files.md): a folder in it as the listing shows one, with the
    // cursor on the entry `from`, or where it was when it was last shown, or
    // a file's text. Like a file, it leaves the listing (whose edits Koil
    // keeps, if they can be read). Why it can't, or "".
    function showZip(path, at, from) {
        const view = JSON.parse(doc.openZip(path, at, vim.dirsFirst));
        if (view.error)
            return view.error;
        if (listing) {
            if (!updateListing())
                return vim.message;
            fileSpot = listingSpot();
            usedHere();
        }
        const f = editorView.flickable;
        const spots = zip && filePath === path ? zip.spots : {};
        if (zip && filePath === path)
            spots[zip.at] = { cursor: vim.cursor, contentY: f.contentY };
        listing = false;
        problems = [];
        // The listing's, and the scratchpad's: none here.
        pendingLines = [];
        executableLines = [];
        iconColors = Object.assign({}, iconColors, view.colors);
        load(view.text, view.hidden, path, { at: view.at, shown: view.shown, dir: view.dir, names: view.names,
            spots: spots });
        updatePathSyntax();
        const spot = spots[view.at], line = from ? view.names.indexOf(from) : -1;
        const t = editorView.textArea.latest.text;
        if (spot && spot.cursor <= t.length) {
            // Before vim's cursor, which then scrolls only if it's out of
            // view.
            f.contentY = Math.max(0, Math.min(spot.contentY, f.contentHeight + f.bottomMargin - f.height));
            vim.jumpTo(spot.cursor);
        }
        if (view.dir && (line >= 0 || !spot))
            vim.jumpTo(Txt.atColumn(t, Txt.lineToPos(t, Math.max(0, line) + 1), 0));
        return "";
    }

    // Enter (or gf) on a line of a folder in a zip: shows that folder or
    // file. False if the line has none (the zip is empty).
    function openInZip() {
        const name = zip.names[Txt.lineOf(editorView.textArea.latest.text, vim.cursor) - 1];
        if (name === undefined)
            return false;
        const error = showZip(filePath, zip.at + name);
        if (error)
            vim.showError(error);
        return true;
    }

    // What a % in a shell command stands for in a zip (see runShell), as
    // Koil.pathsOnLines gives a listing's: the entries on `spans` ([first,
    // last] lines, from 0) of a folder in it, or the file of it shown, which
    // aren't on disk, so copies of them, unpacked for the command. Not the
    // zip: `!rm` there would be about all of it.
    function zipPaths(spans) {
        const places = zip.dir ? [] : [zip.at];
        for (const [first, last] of zip.dir ? spans : []) {
            for (const name of zip.names.slice(first, last + 1))
                places.push(zip.at + name);
        }
        return places.length ? JSON.parse(koil.unpackZip(filePath, places)) : { paths: [], message: "No entry on this line" };
    }

    // `-` in a zip: `count` folders up in it, on the one it came from, or
    // past its top, back to the listing, as from a file (see leaveFile).
    function leaveInZip(count) {
        let at = zip.at, from = "", up = Math.max(1, count || 1);
        for (; up > 0 && at !== ""; up--) {
            const parent = at.replace(/[^\/]*\/?$/, "");
            from = at.slice(parent.length);
            at = parent;
        }
        if (up > 0) {
            leaveFile(false, up);
            return;
        }
        const error = showZip(filePath, at, from);
        if (error) {
            // Its top, if that's all that's left, or the zip is gone or
            // broken, and nothing in it can be shown.
            if (showZip(filePath, ""))
                leaveFile(false);
            vim.showError(error);
            return;
        }
        // A zip in the zip is a file in its listing, without a `/`.
        if (zip.names[Txt.lineOf(editorView.textArea.latest.text, vim.cursor) - 1] !== from)
            showZip(filePath, at, from.replace(/\/$/, ""));
    }

    // Where `location` is on this computer: itself, unless it's a share
    // written as a URL (`smb://host/share/path`), which is mounted first if
    // it isn't (see Koil.mount), so it's opened as the path field and `:e`
    // open any path. Null if it can't be reached, which the status line
    // says why.
    function reach(location) {
        if (!/^\s*smb:\/\//i.test(location))
            return location;
        const r = JSON.parse(koil.mount(location.trim()));
        if (r.message)
            vim.showError(r.message);
        return r.message ? null : r.path;
    }

    // What's at `path` on disk (see Koil.kindAt): "file", "dir", "", or null
    // if the user stopped waiting for a share's, which the status line says.
    function kindAt(path) {
        const kind = koil.kindAt(path);
        if (!koil.wasStopped())
            return kind;
        vim.showError("Stopped waiting");
        return null;
    }

    // Lists the dir (or pattern) `path`: File > Open Folder, and at startup.
    // The cursor goes to the entry `from`, if given. False if it can't be
    // opened (the status line says why), also over a listing Koil couldn't
    // read, which it goes back to (see heldListing).
    function openFolder(path, from) {
        showHeld();
        if (listing)
            return updateListing(path, from);
        path = reach(path);
        if (path === null)
            return false;
        const r = JSON.parse(koil.open(path));
        if (!r.ok) {
            vim.showError(r.message);
            return false;
        }
        showListing(true, from || "");
        if (r.message)
            vim.showMessage(r.message);
        return true;
    }

    // Shows Koil's listing of what's open (see listing.rs), and its path in
    // the path field. For the same listing as before (`moved` false), the
    // new text replaces the old as an edit, which undo can take back.
    // Otherwise it starts over: undo mustn't bring back another dir's
    // entries, which Koil would read as this one's. The cursor goes to the
    // entry `from` (the dir `-` came from), or else to the first one. With
    // `keep` (see listingSpot), it goes back to where it was: the same line
    // and the same view, even if an update moved its entry (a rename, a new
    // one, which go where they sort); so it does whenever the same location
    // is shown again, as the same listing, with other entries (:set hidden,
    // gitignore), or sorted another way. With `from` too (back from a file),
    // it goes to `from`'s line, which stays where the cursor was in the
    // view, unless it's sorted another way: everything moved, and the view
    // stays instead (scrolling only to show the cursor). Then the entries
    // that were marked stay marked (see Vim.markTexts), wherever they go.
    // Vim stays in the path field or the command-line window if it was
    // there. The same listing with a text `restored` from before is one
    // that can lack what came on disk since (see followDisk).
    function showListing(moved, from, keep, restored) {
        // The listing shown was edited: something done there (the text is
        // still its own, and Koil has just read it, or it's left).
        if (listing && isEdited())
            usedHere();
        // Before it's the listing, whose prefixes vim would keep out of.
        keepScratch();
        // Vim's :set options, as one typed in a file left them: nothing of
        // the listing shown before is read now.
        const warning = moved ? koil.takeSettings() : "";
        if (warning && koil.wasStopped())
            keepUsedSettings();
        // Koil changed since what it reads for the listing shown before,
        // which mustn't hold up this one's (a share whose server is gone).
        stopSync();
        if (moved)
            syncAfter = 0;
        const r = JSON.parse(koil.render());
        const key = r.finds ? findKey(r.finds.dir, r.finds.words) : r.path;
        if (listing && !keep && (!moved || key === location))
            keep = listingSpot();
        // What's found next is sorted as any, the best first.
        finds = r.finds;
        if (!finds) {
            vim.findSort = "match";
            vim.findSortReverse = false;
        }
        const sort = sortedBy + (sortedReverse ? " reversed" : "") + (vim.dirsFirst ? "" : " mixed");
        const resorted = sort !== shownSort || sortedCounting && !r.busy.length;
        shownSort = sort;
        sortedCounting = r.busy.length > 0;
        iconColors = Object.assign({}, iconColors, r.colors);
        pendingIconColor = r.pendingColor;
        setNotes(r);
        // Where the cursor was in the location left, for [ and ] to go
        // back to (the listing's, when a file was opened over it).
        if (key !== location && visitAt >= 0)
            setVisit(visitAt, { spot: listing ? listingSpot() : fileSpot });
        listedPath = r.path;
        location = key;
        // Back in the path field or the command-line window after (a :set
        // there shows the listing again).
        const back = listing && activeView === pathView || activeView === commandView ? activeView : null;
        activate(editorView);
        if (listing && !moved) {
            if (r.changed || restored)
                followDisk(restored === true);
            vim.replaceText(r.text, r.hidden);
        } else {
            listing = true;
            load(r.text, r.hidden, "");
            koil.forgetElsewhere();
        }
        keepBase();
        // The notes' room (sorted by size or a date) before the view is
        // placed: while lines wrap, it changes the rows names go on to.
        editorView.fixLineFormat();
        vim.markTexts(keep?.marks ?? []);
        const i = from ? Txt.indexOfName(r.names, from) : -1;
        const line = i >= 0 ? i : keep ? keep.line : 0;
        const column = keep ? keep.column : 0; // 0: jumpTo puts it after the icon and two spaces
        const f = editorView.flickable, t = editorView.textArea.text;
        const ls = Txt.lineToPos(t, Math.min(line + 1, Txt.countLines(t)));
        const y = !keep ? f.contentY : resorted ? keep.contentY : editorView.cellAt(ls).y - keep.offset;
        // Before jumpTo, which then scrolls only if the line is out of view.
        // Entries that came or went above it don't move it.
        if (y !== f.contentY)
            f.contentY = Math.max(0, Math.min(y, f.contentHeight + f.bottomMargin - f.height));
        vim.jumpTo(Txt.atColumn(t, ls, column));
        // Qt scrolls to the cursor only if it moved, and while lines wrap,
        // its line can move with it where it was (the rows of the names
        // above it, sorted another way).
        vim.showCursor();
        showPath(r.path);
        pendingChanges = koil.hasChanges();
        markUnedited();
        checkListing(true);
        updatePendingLines();
        updatePathSyntax(true);
        if (back)
            activate(back);
        koil.watch();
        if (warning)
            vim.showMessage(warning);
        // What changed while a file was open.
        if (diskChanged)
            Qt.callLater(syncListing);
        // Another dir can have the cursor where it was.
        Qt.callLater(followPreview, false);
    }

    // Koil read the open dir again for what showListing shows next (sorted
    // another way, say), and found something else there: has the listing and
    // vim's undo steps say so first, as a sync would, or undoing that edit
    // took a file that came meanwhile for one the user deleted. On a share,
    // whose other computers' changes nothing tells, that can be long after.
    function followDisk(restored) {
        const followed = koil.follow(editorView.textArea.latest.text, hiddenJson(editorView.hidden),
            JSON.stringify({ undo: vim.undoStack, redo: vim.redoStack }), restored);
        if (!followed)
            return;
        const r = JSON.parse(followed);
        iconColors = Object.assign({}, iconColors, r.colors);
        vim.mergeEdits(r.edits, false, r.steps);
    }

    // Puts `path`, the location listed, in the path field (while vim edits
    // the listing), or if words found it, those (see findIn), unless it's
    // there already: then it keeps its undo history.
    function showPath(path) {
        pathProblems = [];
        findRefused = "";
        dropFound();
        const dir = finds ? finds.dir : "", text = finds ? finds.words : path;
        if (findIn === dir && pathView.textArea.text === text)
            return;
        setField(dir, text);
    }

    // Gives the path field (while vim doesn't edit it) the path `text`, or
    // with `dir`, the words to find there: a new buffer, with the cursor
    // at the end.
    function setField(dir, text) {
        findIn = dir;
        pathView.setText(text);
        pathView.saved = {
            cursor: text.length
        };
    }

    // What the path field asks for: { path, words }, the path, or with
    // words to find, where. While it has words to find, but none are typed
    // yet, what's listed.
    function fieldTarget() {
        const text = pathView.textArea.text;
        if (!findIn)
            return { path: text, words: "" };
        if (text.trim())
            return { path: findIn, words: text };
        return { path: listedPath, words: finds ? finds.words : "" };
    }

    // What `location` is for `target` (as fieldTarget gives it).
    function targetKey(target) {
        return target.words ? findKey(target.path, target.words) : target.path;
    }

    // What `location` is for the words `words` found in `dir`: no path can
    // have the NUL between them.
    function findKey(dir, words) {
        return dir + "\u0000" + words;
    }

    // Space f: the path field takes words to find files and folders by,
    // in place of the path: in the dir listed, or with `home` (Space F) in
    // the home dir, and what they find shows over the listing as they're
    // typed (see previewFind), until Enter lists it, as any pattern, or Esc
    // cancels (see cancelFind). With words there already, it goes on with
    // those. From a file or the scratchpad, it goes to the listing first.
    function startFind(home) {
        if (!listing) {
            askToSave(() => {
                if (toListing())
                    startFind(home);
            });
            return;
        }
        const dir = home ? "~" : findDir();
        activate(editorView);
        if (findIn !== dir)
            setField(dir, findIn ? pathView.textArea.text : "");
        // walked while the first word is typed (see Koil.find)
        koil.prepareFind(findIn);
        activate(pathView);
        vim.typeAtEnd();
        updatePathSyntax(true);
        previewFind();
    }

    // Where Space f finds: where the field's words are looked for, or the
    // dir listed.
    function findDir() {
        return findIn || koil.shownDir();
    }

    // Looks for the names that finding in the home dir could skip, for the
    // Settings window (see SettingsWindow.suggestSkips), which stopSkips
    // stops.
    function findSkips() {
        koil.findSkips("~", settings.findSkip);
    }
    function stopSkips() {
        koil.stopSkips();
    }

    // :skips: lists the names that finding could skip in the dir it looks in
    // now, besides those it does, as the Settings window does (its
    // showSkips), to skip those picked until Koil quits, as :set findskip+=
    // does, or with Save, to keep them in Settings.
    function listSkips() {
        const dir = findDir(), r = JSON.parse(koil.skips(dir, vim.findSkip));
        if (r.message) {
            vim.showError(r.message);
            return;
        }
        if (!r.names.length) {
            vim.showMessage("No name stands out in “" + dir + "”. " + Txt.key("gsi") + " shows which folders have the most in them.");
            return;
        }
        const count = n => n.toLocaleString(Qt.locale(), "f", 0);
        const skip = (picked, saves) => {
            const names = picked.map(i => r.names[i].name).join(",");
            const used = Txt.addNames(vim.findSkip, names);
            if (saves)
                changeSetting("findSkip", Txt.addNames(settings.findSkip, names));
            // After that, which uses the saved ones alone.
            vim.findSkip = used;
            const what = picked.length === 1 ? "“" + names + "”" : picked.length + " names";
            vim.showMessage(saves ? "Added " + what + " to Find skips in Settings"
                : "Finding skips " + what + " until Koil quits. " + Txt.key(":set findskip&") + " goes back to those saved.");
        };
        confirmDialog.ask("Which names should finding skip until Koil quits? Save keeps them in Settings. In “" + dir
            + "” it goes through " + count(r.items) + " files and folders.",
            Txt.skipLines(r.names, count, theme.directory), picked => skip(picked, false), null, null,
            { yes: "Skip", cancel: true, showRow: true, extra: { label: "Save", key: Qt.Key_S,
                tip: "Add the picked names to Find skips in Settings", action: picked => skip(picked, true) } });
    }

    // The name of the dir at `path`, as the find label has it: its last
    // part, or a root (`/`, `C:/`, `~`) whole.
    function dirName(path) {
        const name = path.split("/").filter(part => part).pop() ?? "";
        return !name || name.endsWith(":") ? path : name;
    }

    // :find words: lists what they find at once.
    function findNow(words) {
        if (!listing) {
            askToSave(() => {
                if (toListing())
                    findNow(words);
            });
            return;
        }
        if (updateListing(findDir(), "", null, words))
            activate(editorView);
    }

    // Back to the listing from a file or the scratchpad, whatever is under
    // it: the one it was opened from, where the cursor was, or else the
    // file's dir. False if that can't be listed (the status line says why).
    function toListing() {
        if (showHeld())
            return true;
        if (!scratchpad && !openedFrom && filePath) {
            const r = JSON.parse(koil.open(doc.dirOf(filePath)));
            if (!r.ok) {
                vim.showError(r.message);
                return false;
            }
        }
        showListing(true, openedFrom, fileSpot);
        return true;
    }

    // Esc in the path field while it has words to find (the first one, if
    // none are typed): back to the listing, as it was, and to its location
    // in the field.
    function cancelFind() {
        closeInfo();
        activate(editorView);
        showPath(listedPath);
        updatePathSyntax(true);
    }

    // No words to find were typed, and vim isn't typing them any more.
    function dropEmptyFind() {
        if (listing && findIn && !pathView.textArea.text.trim() && vim.mode === "normal" && activeView !== commandView)
            cancelFind();
    }

    // The find button, once it's on: from what words found to where they
    // were looked for, as `-`, or from words being typed, as Esc.
    function leaveFind() {
        if (finds)
            goUp(1);
        else
            cancelFind();
    }

    // gr with words to find in the path field: puts the regex that finds
    // the same in their place (see Koil.findRegex), to change where words
    // can't say it, and lists it. There's no way back to words.
    function findAsRegex() {
        const words = pathView.textArea.text, inPath = activeView === pathView;
        if (!words.trim())
            return;
        const at = findIn + (findIn.endsWith("/") ? "" : "/") + koil.findRegex(words);
        activate(editorView);
        dropFound();
        setField("", at);
        if (inPath)
            activate(pathView);
        if (vim.regex)
            updateListing();
        else
            vim.regex = true; // which updates it (see settingChanged)
    }

    // Shows what the words in the path field find over the listing, while
    // they aren't what's listed: as they're typed, so not what they found
    // before they changed, though that stays until Koil has found the next.
    function previewFind() {
        const t = fieldTarget(), key = targetKey(t);
        if (!listing || !findIn || key === location) {
            dropFound();
            return;
        }
        findRequest = key;
        const r = koil.find(t.path, t.words);
        if (r)
            showFound(t.path, t.words, r);
        else if (!findTimer.running)
            findTimer.start();
    }

    // The dir words are found in was walked again (see Koil.prepareFind):
    // what they find is found again, if it's shown.
    function findAgain() {
        if (found)
            previewFind();
    }

    // What Koil found of `words` in `dir` (a listing::Found).
    function showFound(dir, words, json) {
        if (findKey(dir, words) !== findRequest)
            return;
        stopFinding();
        const r = JSON.parse(json), refused = findRefused === findKey(dir, words);
        if (!refused)
            pathProblems = r.message ? [{ line: 0, column: 0, severity: "error", message: r.message }] : [];
        foundView.iconColors = Object.assign({}, foundView.iconColors, r.colors);
        foundView.setText(r.text);
        // found again (see findAgain), where it was scrolled to
        if (found?.words !== words)
            foundView.flickable.contentY = 0;
        if (!refused)
            vim.showMessage(r.message || (r.count ? r.count.toLocaleString(Qt.locale(), "f", 0) + " found" : r.nothing));
        // As it's shown, without the marks of the keys it names.
        found = { count: r.count, words: words, said: refused ? "" : vim.message };
    }

    // What an Editor that shows what `words` found highlights of them (see
    // Editor.markFound).
    function markerOf(words) {
        return names => JSON.parse(koil.foundMarks(words, JSON.stringify(names)));
    }

    // What words find shows no more, nor is it waited for.
    function dropFound() {
        if (findRequest)
            koil.stopFind();
        stopFinding();
        if (found && vim.message === found.said)
            vim.message = "";
        found = null;
    }

    // Says what words being typed find is looked for (see findTimer), with
    // as many of its dots as `infoDots` says, as they come and go, unless
    // something else is said meanwhile.
    function sayFinding() {
        if (findingSaid && vim.message !== findingSaid)
            return;
        findingSaid = "Finding" + ".".repeat(infoDots);
        vim.showMessage(findingSaid);
    }

    // What words find isn't waited for any more, nor said to be.
    function stopFinding() {
        findRequest = "";
        findTimer.stop();
        if (findingSaid && vim.message === findingSaid)
            vim.message = "";
        findingSaid = "";
    }

    // A click on the line `line` (from 0) of what words find: lists it all,
    // with the cursor on that one, as Enter does on the first. By its text:
    // the listing is of what's there now, which may be more or less than
    // what the walk had.
    function openFound(line) {
        const clicked = foundView.textArea.text.split("\n")[line];
        if (!updateListing())
            return;
        activate(editorView);
        const t = editorView.textArea.text, at = t.split("\n").indexOf(clicked);
        if (at >= 0)
            vim.jumpTo(Txt.atColumn(t, Txt.lineToPos(t, at + 1), 0));
    }

    // Reads the edited listing into Koil, then opens `open` (a dir, relative
    // to the open one) if given, else the path in the path field if it
    // changed, and shows the listing again, with the cursor on the entry
    // `from` if given, and where `keep` says (see showListing). False if
    // it can't (the problems and the status line say why).
    // With `words`, it finds those in `open` (see Koil.update).
    function updateListing(open, from, keep, words) {
        return tryUpdate(open, from, keep, words).ok;
    }

    // updateListing, giving what Koil said (see listing::Updated): `open`
    // couldn't be opened if it isn't ok, with no problems in the listing
    // or the path field. `toHold` as for readListing.
    function tryUpdate(open, from, keep, words, toHold) {
        const r = readListing(open, words, toHold);
        if (r.ok)
            showListing(r.moved, from || r.from, keep);
        if (r.ok && r.message)
            vim.showMessage(r.message);
        else if (r.ok && r.moved && finds && !editorView.textArea.length)
            vim.showMessage("Nothing found");
        return r;
    }

    // Reads the edited listing into Koil, and opens `open` (see
    // updateListing), without showing it again: what Koil said, and if it
    // isn't ok, the problems and the status line say why; but not the
    // status line with `toHold`, if it's for them (see unreadable), as the
    // listing is then kept as it is (see openScratch), which is no error
    // for a macro to stop at.
    function readListing(open, words, toHold) {
        // Not a preview (a :s's, the find bar's): the text as it was.
        vim.endPreview();
        koilAtText();
        // A share written as a URL is mounted first (see reach).
        const t = fieldTarget();
        const field = reach(t.path), target = open ? reach(open) : "";
        if (field === null || target === null)
            return { ok: false, problems: [], pathProblems: [], moved: false, from: "", message: "" };
        const r = JSON.parse(koil.update(field, editorView.textArea.text, hiddenJson(editorView.hidden), target,
            open ? words || "" : t.words));
        if (!r.ok) {
            if (r.problems.length)
                problems = r.problems;
            if (r.pathProblems.length) {
                pathProblems = r.pathProblems;
                findRefused = targetKey(t);
            }
            if (!toHold || !unreadable(r))
                vim.showError(r.message);
        } else if (!r.moved) {
            koilBase = koil.keepElsewhere();
        }
        return r;
    }

    // Has Koil read the listing as it was when it had the text it has now:
    // what an update moves out of it (a file renamed to `dir/a`) is pending
    // elsewhere from then on, and the texts undo goes back to, from before
    // that, don't say so (see Koil.keepElsewhere). Each text of vim's has
    // the number of what was pending then (Vim.base).
    function koilAtText() {
        const s = editorView.saved || {};
        const base = activeView === editorView ? vim.base() : vim.baseOf(s.undoStack || [], s.base || 0);
        if (!listing || base === koilBase || koil.waiting)
            return;
        koil.backElsewhere(base);
        koilBase = base;
    }

    // Has the text the listing has now be the one of what Koil has pending
    // elsewhere now, for koilAtText.
    function keepBase() {
        koilBase = koil.keepElsewhere();
        if (activeView === editorView)
            vim.setBase(koilBase);
        else
            editorView.saved = vim.withBase(editorView.saved || {}, koilBase);
    }

    // [ (`steps` -1, or -3 for 3[) and ] (1): the location the user
    // stopped at before the one shown (see `visits`), or the one after it,
    // which `[` came back from, as far as there are (else an error, which
    // stops a macro), with the cursor where it was there (going back up, on
    // the dir it came from, as for `-`). The one it leaves stays, whatever
    // was done there, so the other key goes back to it, and so does the
    // one it goes to, if it's walked on from. One that can't be opened any
    // more is dropped, so the next goes past it.
    function stepVisits(steps) {
        const to = Math.max(0, Math.min(visits.length - 1, visitAt + steps));
        if (to === visitAt || visitAt < 0) {
            vim.showError(steps < 0 ? "Nothing to go back to" : "Nothing to go forward to");
            return;
        }
        stepping = true;
        // showListing keeps the cursor's place in the one left first.
        const v = visits[to];
        const r = tryUpdate(v.finds ? v.finds.dir : v.path, "", v.spot, v.finds ? v.finds.words : "");
        stepping = false;
        if (r.ok) {
            visitAt = to;
            setShownVisit({ path: location, walked: false });
        } else if (!r.problems.length && !r.pathProblems.length) {
            dropVisit(to);
        }
    }

    // Changes the visit `i` (see `visits`) by `change`, as a new array:
    // compiled, a `var` property's array may be a copy.
    function setVisit(i, change) {
        visits = visits.map((v, j) => j === i ? Object.assign({}, v, change) : v);
    }

    // Changes the visit shown by `change` (with its `path`), as setVisit,
    // dropping any other visit of that location: each location is in
    // `visits` once, though the one shown can become another's, renamed on
    // disk or read again by [ or ].
    function setShownVisit(change) {
        let at = visitAt;
        const v = [];
        visits.forEach((x, i) => {
            if (i === visitAt)
                v.push(Object.assign({}, x, change));
            else if (x.path !== change.path)
                v.push(x);
            else if (i < visitAt)
                at--;
        });
        visits = v;
        visitAt = at;
    }

    // Something was done in the location shown, so [ and ] stop at it (see
    // `visits`): its listing edited, a file opened from it, an entry
    // yanked, marked or looked at (K, Space r, Space o), a shell command
    // run, changes applied or undone. So it's a visit of a recent folder,
    // if it wasn't yet (one walked to, or the one a window opened with).
    function usedHere() {
        if (visitAt < 0)
            return;
        const v = visits[visitAt];
        const count = !v.counted && countVisits;
        if (count)
            koil.visited();
        if (!v.used || count)
            setVisit(visitAt, { used: true, counted: v.counted || count });
    }

    // updateListing for Enter on a dir and `-`, which walk from a dir to
    // the next: one only walked through is no stop of [ and ] (see
    // `visits`).
    function walkTo(open, from) {
        walking = true;
        const ok = updateListing(open, from);
        walking = false;
        return ok;
    }

    // Forgets the visit `i`, which can't be opened.
    function dropVisit(i) {
        visits = visits.filter((v, j) => j !== i);
        if (visitAt > i)
            visitAt--;
    }

    // Space j and :z: lists the recent folders (see Koil.recentFolders),
    // best first, but the one open, to go to one (Enter on it, see
    // goToFolder), or forget them (d the picked ones, D the cursor's), which
    // u takes back (see bringBackFolders); y
    // with several picked opens each in a window of its own. It starts
    // with its search typed, which finds them as :z does, so `koil Enter`
    // goes where `:z koil` would. With `words`
    // (:z koil), goes to the best of them that has those, at once, as
    // zoxide's z does. `again` is ConfirmDialog.ask's, after a forget or
    // its undo, which puts the cursor on the best of the folders it brought
    // `back` (their `dir`s). With none left to list, it asks whether to
    // bring back those forgotten last, so u works there too.
    function recentFolders(words, again, back) {
        const found = JSON.parse(koil.recentFolders(words || "", words ? 1 : 0));
        if (words) {
            if (found.length)
                goToFolder(found[0].dir);
            else
                vim.showError("No recent folder matches “" + words.trim() + "”");
            return;
        }
        if (!found.length) {
            const last = forgotten[forgotten.length - 1];
            if (last)
                askToBringBack("No recent folders left", last.folders.length === 1 ? last.what
                    : "the " + last.folders.length + " forgotten last", bringBackFolders);
            else if (!again)
                vim.showError("No recent folders yet");
            return;
        }
        // The dir it's in dimmed, so its name stands out.
        const lines = found.map(f => {
            const name = f.path.lastIndexOf("/") + 1;
            return { text: f.path, picked: false, lead: { length: name < f.path.length ? name : 0, color: theme.dim } };
        });
        const question = (count, picked, highlighted) => {
            const which = highlighted ? "highlighted" : "picked";
            return !count ? "Go to a recent folder, or forget it"
                : count === 1 ? "Go to the " + which + " folder?"
                : web ? "Go to the first of the " + count + " " + which + " folders?"
                : "Open the " + count + " " + which + " folders, each in a window of its own?";
        };
        const dirs = JSON.stringify(found.map(f => f.dir));
        confirmDialog.ask(question, lines, picked => {
            for (const i of picked.slice(1))
                newWindow(found[i].dir);
            goToFolder(found[picked[0]].dir);
        }, null, null, {
            yes: "Open",
            cancel: true,
            showRow: true,
            current: true,
            cut: true,
            search: true,
            match: words => JSON.parse(koil.recentMatches(dirs, words.join(" "))),
            again: again,
            undo: () => bringBackFolders(),
            extra: { label: "Forget", key: Qt.Key_D, action: picked => forgetFolders(picked.map(i => found[i])) }
        });
        pointAt(back ? found.findIndex(f => back.includes(f.dir)) : -1);
    }

    // Goes to the recent folder `dir`, as :e goes to a dir: unsaved changes
    // are asked about first, and vim then edits the listing, from the path
    // field too. One that isn't a dir any more is forgotten, as [ drops a
    // visit that can't be opened.
    function goToFolder(dir) {
        askToSave(() => {
            if (openFolder(dir)) {
                activate(editorView);
            } else if (!koil.wasStopped() && ["file", ""].includes(kindAt(dir))) {
                koil.forgetFolders(JSON.stringify([dir]));
                loadRecentMenu();
            }
        });
    }

    // Forget in recentFolders: forgets the recent folders `folders` (as
    // Koil.recentFolders gives them), then lists the rest again.
    function forgetFolders(folders) {
        const gone = JSON.parse(koil.forgetFolders(JSON.stringify(folders.map(f => f.dir))));
        const one = folders.length === 1, what = one ? "“" + folders[0].path + "”" : folders.length + " recent folders";
        // Not those another window forgot meanwhile.
        if (gone.length)
            forgotten = forgotten.concat([{ folders: gone, what: what }]);
        vim.showMessage(what + " forgotten" + (gone.length ? " (" + Txt.key("u") + " brings " + (one ? "it" : "them") + " back)" : ""));
        loadRecentMenu();
        recentFolders("", true);
    }

    // u in recentFolders: brings back the folders forgotten last there, as
    // they ranked, then lists them all again, the cursor on the best of
    // those; again, the ones forgotten before them.
    function bringBackFolders() {
        const last = forgotten[forgotten.length - 1];
        if (last) {
            forgotten = forgotten.slice(0, -1);
            koil.bringBackFolders(JSON.stringify(last.folders));
            loadRecentMenu();
        }
        vim.showMessage(last ? last.what + " brought back" : "No forgotten folder to bring back");
        recentFolders("", true, last?.folders.map(f => f.path));
    }

    // In the place of a list to pick from with nothing left in it (`left`
    // says so), after a forget or a clear: asks whether to bring back
    // `what`, which `bringBack` does, so u works there as in the list.
    function askToBringBack(left, what, bringBack) {
        confirmDialog.ask(left + ". Bring back " + what + "?", "", () => bringBack(), null, null,
            { yes: "Bring Back", cancel: true, undo: () => bringBack() });
    }

    // The recent folders File > Open Recent shows: as the location changes
    // (the one open isn't), and as the File menu opens, as another window
    // may have added some, or forgotten them. Not only then: macOS's Help
    // menu searches the menus without opening them.
    function loadRecentMenu() {
        recentMenu = JSON.parse(koil.recentFolders("", 10));
    }

    // Shows what changed on disk in the listing (see Koil.sync), keeping the
    // user's edits, as edits undo doesn't take back. Not while a file is
    // open (showListing comes back to it), nor while the listing can't
    // change under the user (see `canSync`): then once it can (see
    // scheduleSync). Koil reads the disk while they go on, and an edit
    // stops it (see stopSync).
    function syncListing() {
        if (!diskChanged || !canSync)
            return;
        koilAtText();
        diskChanged = false;
        syncRead = false;
        syncing = { text: editorView.textArea.latest.text, hidden: editorView.hidden, started: Date.now() };
        const of = activeView === editorView ? vim : editorView.saved, undo = of?.undoStack ?? [], redo = of?.redoStack ?? [];
        if (koil.sync(syncing.text, hiddenJson(syncing.hidden), undo.length || redo.length ? JSON.stringify({ undo: undo, redo: redo }) : ""))
            syncDone();
    }

    // Has the listing sync (or show what was read for that) once it can,
    // not in the middle of a key's command. Not while the disk is read
    // already, and a pattern's walk takes a while, so it's read no more
    // than a fifth of the time.
    function scheduleSync() {
        if (canSync && (syncRead || diskChanged && !syncing)) {
            syncTimer.interval = syncRead ? 0 : Math.max(100, syncAfter - Date.now());
            syncTimer.restart();
        } else {
            syncTimer.stop();
        }
    }

    // Koil has read the disk (see syncListing).
    function syncDone() {
        if (!syncing || syncRead)
            return;
        const now = Date.now();
        syncAfter = now + 4 * (now - syncing.started);
        syncRead = true;
        showSynced();
    }

    // The listing was edited (or is shown anew): what Koil reads (or read)
    // for it is of no use, as it's how that one changes. It's read again
    // once the edits stop for a moment.
    function stopSync() {
        if (syncing) {
            koil.stopSync();
            if (!syncRead)
                syncAfter = Date.now() + 4 * (Date.now() - syncing.started);
            syncing = null;
            syncRead = false;
            diskChanged = true;
        }
        scheduleSync();
    }

    // Shows what Koil read for syncListing, unless the listing or Koil
    // changed since: then it's read again.
    function showSynced() {
        if (!syncRead || !canSync)
            return;
        const was = syncing;
        syncing = null;
        syncRead = false;
        const synced = editedSince(was) ? "" : koil.takeSync();
        if (!synced) {
            diskChanged = true;
            return;
        }
        const r = JSON.parse(synced);
        if (r.moved) {
            showListing(true, "");
        } else {
            if (!r.failed)
                setNotes(r);
            mergeListing(r, false);
            // A file that can be run now (a chmod), which changes no line.
            if (!r.edits.length)
                updatePendingLines();
            // The open dir was renamed: the same visit, by its new name.
            if (r.path !== listedPath) {
                finds = r.finds;
                const key = finds ? findKey(finds.dir, finds.words) : r.path;
                if (visitAt >= 0)
                    setShownVisit({ path: key, finds: finds });
                stepping = true;
                listedPath = r.path;
                location = key;
                stepping = false;
                showPath(r.path);
                updatePathSyntax(true);
            }
            koil.watch();
        }
        if (r.failed)
            vim.showError(r.message);
        else if (r.message)
            vim.showMessage(r.message);
        else if (syncFailed !== "" && vim.message === syncFailed)
            vim.showMessage("");
        syncFailed = r.failed ? vim.message : "";
        askConflicts(r.questions);
    }

    // Takes what the listing shows after its lines (see listing::Notes):
    // all of it, or with `sizes`, the dirs' sizes as far as they're
    // counted (see Koil.dirSizes), which change only those.
    function setNotes(notes, sizes) {
        const busy = {};
        for (const id of notes.busy)
            busy[id] = true;
        if (!sizes) {
            infos = notes.infos;
            links = notes.links;
            setTimesDue(notes);
        } else {
            // A dir that can't be read has none.
            const changed = Object.keys(busyInfos).some(id => infos[id] !== notes.infos[id]);
            if (changed) {
                const all = Object.assign({}, infos);
                for (const id in busyInfos)
                    delete all[id];
                infos = Object.assign(all, notes.infos);
            }
        }
        busyInfos = busy;
        counting = notes.busy.length > 0;
    }

    // While dirs' sizes are being counted (sizeTimer), shows them as far
    // as they are, with the dots after them coming and going, and sorts
    // the listing by them once they're all counted.
    function pollSizes() {
        if (counting)
            setNotes(JSON.parse(koil.dirSizes()), true);
        if (!counting && sortedCounting)
            sortCounted();
    }

    // Shows the times after the lines again once one of them changes
    // (timesTimer), as "just now" becomes "1 min ago".
    function refreshTimes() {
        if (Date.now() < timesDue)
            return;
        const notes = JSON.parse(koil.times());
        const ids = Object.keys(notes.infos);
        if (ids.length !== Object.keys(infos).length || ids.some(id => infos[id] !== notes.infos[id]))
            infos = notes.infos;
        setTimesDue(notes);
    }
    function setTimesDue(notes) {
        timesDue = notes.timesChange === null ? 0 : Date.now() + notes.timesChange * 1000;
    }

    // Sorts the listing again once every dir's size is counted (an update,
    // like gs), as it was sorted before they were (see sortedCounting),
    // keeping the cursor on its line. Not while the user is halfway through
    // something (it waits for that). Not if the update would do more than
    // sort it, opening a path typed in the path field, or fail on the
    // listing's errors: the next one sorts it. With nothing to undo before
    // it, there's nothing after either: the user didn't sort it, and `u`
    // after an apply, which changed some sizes, unsorted it instead of
    // asking to undo the apply.
    function sortCounted() {
        if (midway)
            return;
        // Those of the text as it is now.
        if (checkTimer.running)
            checkListing();
        if (checking)
            return;
        // showListing keeps the view, as for gs, while sortedCounting is
        // set, and then clears it.
        const steps = () => (activeView === editorView ? vim : editorView.saved || {}).undoStack || [];
        const clean = !steps().length;
        if (targetKey(fieldTarget()) !== location || problems.some(p => p.severity === "error") || !updateListing()) {
            sortedCounting = false;
        } else if (clean && steps().length) {
            if (activeView === editorView)
                vim.forgetSteps();
            else
                editorView.saved = Object.assign({}, editorView.saved, { undoStack: [] });
            keepBase();
        }
    }

    // Puts `merge`'s edits (see Koil.sync) in the listing, while vim edits
    // it (back in the path field after, if it was there). Undo takes them
    // back only if `undoable`; else they aren't the user's, and don't make
    // the listing modified: unedited, it's still unedited, but edited, what
    // it would be without the edits isn't known, so it stays modified until
    // it's shown again. They can change only what undo goes back to
    // (`steps`), as when the user renamed what was renamed on disk.
    function mergeListing(merge, undoable) {
        if (!merge.edits.length && !merge.steps) {
            keepBase();
            return;
        }
        iconColors = Object.assign({}, iconColors, merge.colors);
        const inPath = activeView === pathView, wasEdited = isEdited();
        activate(editorView);
        vim.mergeEdits(merge.edits, undoable, merge.steps);
        keepBase();
        if (inPath)
            activate(pathView);
        if (!merge.edits.length)
            return;
        if (undoable)
            checkModified();
        else if (wasEdited)
            unedited = null;
        else
            markUnedited();
        checkListing();
        updatePendingLines();
    }

    // Asks about each of `questions` (see listing::Question) in turn: Yes
    // takes the other way (Koil.resolve), as an edit undo can take back.
    function askConflicts(questions) {
        askingConflicts = questions.length > 0;
        if (!askingConflicts)
            return;
        const q = questions[0];
        confirmDialog.ask(q.text, q.details, () => {
            const r = JSON.parse(koil.resolve(editorView.textArea.text, JSON.stringify(editorView.hidden), JSON.stringify(q.conflicts)));
            mergeListing(r, true);
            pendingChanges = pendingChanges || koil.hasChanges();
            checkModified();
            koil.watch();
        }, null, () => Qt.callLater(askConflicts, questions.slice(1)), { yes: q.yes, no: q.no });
    }

    // Finds the parts of the pattern in the path field again, if the path
    // changed (or `force`, when the regex setting did).
    function updatePathSyntax(force) {
        const text = pathView.textArea.text;
        const line = !listing ? "" : findIn ? findKey(findIn, text) : text;
        if (line === pathLine && !force)
            return;
        pathLine = line;
        // "" if a share is slow to say (see Koil.pathColored): as a dir's,
        // until it does. Words to find are colored apart.
        pathSyntax = JSON.parse(!listing ? "[]" : findIn ? koil.findSyntax(text) : koil.pathSyntax(line) || "[]");
    }

    // Finds the listing's lines whose entries applying would change, and
    // those of files that can be run (see listing::pending_lines), after
    // every edit. Called later after vim's: halfway through one, its hidden
    // text isn't up to date, and coloring counts as a text change, which
    // would make it shift that text again. In a listing of `longListing`
    // entries or more, only once the edits stop (see checkTimer): it goes
    // through all of them, 0.3 s for each letter typed with 200,000.
    function updatePendingLines() {
        pendingLate = false;
        koilAtText();
        const lines = listing ? JSON.parse(koil.pendingLines(editorView.textArea.text, hiddenJson(editorView.hidden)))
            : { pending: [], executable: [] };
        pendingLines = lines.pending;
        executableLines = lines.executable;
    }

    // The hidden text `list` for Koil, made once for as long as it's the
    // same list (vim makes another for each edit): a long listing's took as
    // long as what Koil does with it.
    function hiddenJson(list) {
        if (!hiddenMade || hiddenMade.list !== list)
            hiddenMade = { list: list, json: JSON.stringify(list) };
        return hiddenMade.json;
    }

    // Finds the listing's problems, and what's pending in it. With many
    // changes, or on a share whose server takes a while to answer, they come
    // later (see listingChecked), and until then those found last stay, but
    // no problems of another listing's (`shown`: it was shown anew).
    function checkListing(shown) {
        checkTimer.stop();
        if (!listing) {
            checking = false;
            problems = [];
            return;
        }
        koilAtText();
        const found = koil.check(editorView.textArea.text, hiddenJson(editorView.hidden));
        checking = found === "";
        if (!checking) {
            takeChecked(JSON.parse(found));
        } else if (shown) {
            problems = [];
            pendingKindsOld = true;
        }
    }

    // What checkListing asked for last, which took a while to find. Edited
    // since, it's of another text, which is checked again in a moment.
    function listingChecked(found) {
        checking = false;
        if (listing && !checkTimer.running)
            takeChecked(JSON.parse(found));
    }

    // Shows what Koil found in the listing (a listing::Checked).
    function takeChecked(found) {
        problems = found.problems;
        pendingKindsOld = found.pending === null;
        if (!pendingKindsOld)
            pendingKinds = found.pending;
    }

    // Find and Replace (`replace`): in :help while it's open (its `/`),
    // else the find bar.
    function find(replace) {
        if (help.opened)
            help.startSearch("/");
        else
            findBar.open(replace);
    }

    // Find Next (`step` 1) and Previous (-1): in :help while it's open.
    function findNext(step) {
        if (help.opened)
            help.searchAgain(step > 0);
        else
            findBar.findNext(step);
    }

    // Nothing else may take the keys while :help is open: it would stay
    // open over the editor, with no key reaching it to close it. If
    // something does (boxOpen keeps the menu from it), it closes. Not when
    // the window just isn't active (another app, the Settings window).
    function keepHelpKeys() {
        if (help.opened && active && activeFocusItem && !help.holds(activeFocusItem))
            help.close();
    }

    onActiveFocusItemChanged: {
        if (help.opened)
            Qt.callLater(keepHelpKeys);
    }

    // Makes vim edit `view`: the listing's editor, the path field or the
    // command-line window. It keeps the one left's cursor and undo history
    // for when it's back (see Buffers in Vim.qml).
    function activate(view) {
        if (view === activeView)
            return;
        activeView.saved = vim.leaveBuffer();
        activeView = view; // which vim's editor follows
        vim.enterBuffer(view.saved);
        view.textArea.forceActiveFocus();
    }

    // q: (q/, q?) or Ctrl-F (see Vim.commandWindowRequested): the
    // command-line window of `kind`, with `text` (the history, then the
    // line typed) and the cursor at `cursor`, over the editor's last lines.
    // It shows while vim edits it, so whatever has vim edit another editor
    // (a click on it) closes it.
    function openCommandWindow(kind, text, cursor) {
        commandWindowFrom = activeView;
        commandWindowKind = kind;
        commandView.flickable.contentY = 0;
        commandView.setText(text);
        commandView.saved = { cursor: cursor };
        activate(commandView);
        // Once it's laid out: the line typed in view, at its bottom.
        Qt.callLater(commandView.ensureCursorVisible);
    }

    // Enter, Ctrl-C or :q there (see Vim.commandWindowDone): back in the
    // editor it was opened from, where vim runs `line`, or puts it in the
    // command line.
    function closeCommandWindow(line, how) {
        leaveCommandWindow();
        vim.endCommandWindow(commandWindowKind, line, how);
    }

    // Vim back in the editor the command-line window was opened from, if
    // it's in the window (or the listing's, if that's gone: the path field
    // with a file opened).
    function leaveCommandWindow() {
        if (activeView === commandView)
            activate(commandWindowFrom && commandWindowFrom.visible ? commandWindowFrom : editorView);
    }

    // Enter in the path field: opens the path (or reads the listing again,
    // if it didn't change), then goes to the listing. With no words to
    // find typed yet, as Esc.
    function openPath() {
        if (findIn && !pathView.textArea.text.trim())
            cancelFind();
        else if (updateListing())
            activate(editorView);
    }

    // Tab: between the listing and the path field, but from words to find
    // that aren't listed yet, as Enter, as what shows over the listing is
    // only what they would list.
    function switchView() {
        if (activeView !== pathView)
            activate(pathView);
        else if (findIn && (found || targetKey(fieldTarget()) !== location))
            openPath();
        else
            activate(editorView);
    }

    // Koil's keys in the listing and the path field, and the few in a file
    // (see Vim.commandKeys), with the argument of the Ex command that ran
    // it, if any (:openwith's app), and its range (:rm's).
    function runKeyCommand(name, count, arg, range) {
        if (name.startsWith("sort")) {
            sortBy(name.split(":")[1], name.startsWith("sortReverse"));
            return;
        }
        const commands = {
            update: () => updateListing(),
            apply: () => applyChanges(false),
            save: () => save(false),
            applyAsking: () => applyChanges(false, true),
            undoApply: () => undoApply(),
            deleteForGood: () => deleteForGood(count, range),
            reveal: () => reveal(),
            openInApp: () => openInApp(),
            openWith: () => openWith(arg),
            info: () => showInfo(),
            preview: () => togglePreview(),
            quickLook: () => toggleQuickLook(),
            parent: () => goUp(count),
            folder: () => goToEntryDir(),
            open: () => openLine(count),
            openPath: () => openPath(),
            switch: () => switchView(),
            find: () => arg ? findNow(arg) : startFind(false),
            findHome: () => startFind(true),
            cancelFind: () => cancelFind(),
            hidden: () => vim.showHidden = !vim.showHidden,
            gitignore: () => vim.gitignore = !vim.gitignore,
            regex: () => toggleRegex(),
            back: () => zip ? leaveInZip(count) : leaveFile(false, count),
            goBack: () => stepVisits(-Math.max(1, count)),
            goForward: () => stepVisits(Math.max(1, count)),
            leave: () => leaveFile(false),
            scratch: () => scratchpad ? leaveFile(false) : openScratch(),
            shell: () => bangLines(count),
            shortcuts: () => openShortcuts(true),
            settings: () => openSettings(true),
            recent: () => recentFolders(arg),
            importFiles: () => importFiles(false),
            importFolder: () => importFiles(true),
            export: () => exportEntry(arg)
        };
        if (commands[name])
            commands[name]();
    }

    // What pastes from the clipboard in the listing when it has files
    // copied in Finder or Explorer (see Vim.clipboardFiles): their lines,
    // as if they were yanked where they are, so applying copies them here,
    // or moves them, if they were cut (see movedHere).
    // Not what Koil copied, whose data has its entries.
    function copiedFiles() {
        const files = listing && activeView === editorView && !system.clipboardData() ? system.clipboardFiles() : [];
        if (!files.length)
            return null;
        // Rather than only the others.
        if (files.includes("")) {
            vim.showError("Can't find " + (files.length === 1 ? "the file" : "all of the files") + " you copied: copy "
                + (files.length === 1 ? "it" : "them") + " again");
            return "";
        }
        const r = JSON.parse(koil.copyLines(files));
        if (r.message) {
            vim.showError(r.message);
            return "";
        }
        if (!r.text)
            return null;
        // Before they're pasted, as coloring them in the middle of an edit
        // would move their hidden text.
        if (Object.keys(r.colors).some(icon => !iconColors[icon]))
            iconColors = Object.assign({}, iconColors, r.colors);
        const lines = { text: r.text, linewise: true, hidden: r.hidden, blockwise: false };
        return system.clipboardCut() ? movedHere(lines) : lines;
    }

    // The lines `r` (as a register holds them) so pasting them in the
    // listing moves their entries here, rather than copies them (see
    // Koil.movingLines): what was cut in Explorer, or what Cmd+Option+V
    // pastes (see Vim.moveLines). Those here already are left out, which
    // the status line says; "" if they all are.
    function movedHere(r) {
        const moved = JSON.parse(koil.movingLines(r.text, JSON.stringify(r.hidden)));
        if (!moved.text) {
            vim.showError(moved.message);
            return "";
        }
        // Once they're pasted, which has a message too.
        if (moved.message)
            Qt.callLater(() => vim.showMessage(moved.message));
        return { text: moved.text, linewise: true, hidden: moved.hidden, blockwise: false };
    }

    // !: the command line for a shell command on what % stands for (see
    // runShell), with the cursor before it: :!| %. With a count, or on the
    // marked lines, the range of those lines (as many as there are from
    // the cursor's), with a % for their entries in the listing, or in the
    // scratchpad a <cfile>, for the entries pasted there and the paths
    // written (see Vim.bangEntries), but in a file for vim's filter, as g!
    // types it.
    function bangLines(count) {
        if (vim.marked.length) {
            vim.commandOnMarked(true, vim.bangEntries);
        } else if (count && activeView !== pathView) {
            const t = activeView.textArea.latest.text;
            const more = Math.min(count - 1, Txt.countLines(t) - Txt.lineOf(t, vim.cursor));
            vim.openBang(more ? ".,.+" + more : ".", vim.bangEntries);
        } else {
            // On a line with an entry pasted in the scratchpad, that entry,
            // as in the listing; else the scratchpad's file.
            const t = activeView.textArea.latest.text;
            vim.openBang("", scratchpad && pastedEntryAt(t, vim.cursor).found ? "<cfile>" : "%");
        }
    }

    // gr, and its button: whether the path is read as a regex, or with
    // words to find, see findAsRegex.
    function toggleRegex() {
        if (findIn && pathView.textArea.text.trim())
            findAsRegex();
        else
            vim.regex = !vim.regex;
    }

    // What the listing is sorted by, and whether the other way round: what
    // words find apart from the others.
    readonly property string sortedBy: finds ? vim.findSort : vim.sort
    readonly property bool sortedReverse: finds ? vim.findSortReverse : vim.sortReverse

    // Sorts the listing by `by` (one of Vim.sorts), the other way round if
    // `reverse`, as :set sort and sortreverse do.
    function sortBy(by, reverse) {
        if (finds) {
            vim.findSort = by;
            vim.findSortReverse = reverse;
        } else {
            vim.sort = by;
            vim.sortReverse = reverse;
        }
    }

    // The sort button: types gs, which shows the sort menu, or hides it,
    // with the keys going to the editor vim edits.
    function toggleSortMenu() {
        vim.startCommand(sortMenu.visible ? [] : ["g", "s"]);
        activeView.textArea.forceActiveFocus();
    }

    // -: `count` levels up, where a pattern is a level of its own (see
    // Koil.up), on the entry it came from: the listing's cursor's, also
    // from the path field.
    function goUp(count) {
        // From words being typed, where they're looked for is above them.
        if (findIn && findIn !== finds?.dir) {
            const dir = findIn;
            cancelFind();
            if (listedPath !== dir && !walkTo(dir, ""))
                return;
            if (count > 1)
                goUp(count - 1);
            return;
        }
        const t = editorView.textArea.text;
        const p = activeView === editorView ? vim.cursor : editorView.saved?.cursor ?? 0;
        const up = JSON.parse(koil.up(t, hiddenJson(editorView.hidden), Txt.lineOf(t, p) - 1, count));
        walkTo(up.open, up.from);
    }

    // g-: the dir that the entry on the cursor's line is in (the
    // listing's cursor, also from the path field, as `-`), on that entry,
    // by its name on the line, even if that isn't on disk yet (see
    // Koil.folderOnLine). From words being typed, the best of what they
    // find, which is listed first. In a file, the file's dir, and in the
    // scratchpad, that of what's under the cursor (see entryOnDisk). It's
    // gone to, not walked to (see walkTo), so `[` comes back.
    function goToEntryDir() {
        if (!listing) {
            const path = entryPath();
            // Its name in the listing, which can rename it.
            const name = filePath && openedFrom ? Txt.nameOf(openedFrom) : "";
            if (path)
                askToSave(() => showFileDir(path, kindAt(path), name));
            return;
        }
        if (findIn && (found || targetKey(fieldTarget()) !== location) && !updateListing())
            return;
        // The entry is what it's for, so also from the path field, as Enter
        // there.
        activate(editorView);
        koilAtText();
        const t = editorView.textArea.text;
        const to = JSON.parse(koil.folderOnLine(t, hiddenJson(vim.hidden), Txt.lineOf(t, vim.cursor) - 1));
        if (to.message) {
            vim.showError(to.message);
        } else if (!to.open) {
            vim.showMessage("Already in its folder");
        } else {
            // As showFileDir: or it wouldn't be listed there.
            if (to.hidden)
                vim.showHidden = true;
            updateListing(to.open, to.from);
        }
    }

    // Enter in the listing, or a folder in a zip: opens the dir or file on
    // the cursor's line, and in the scratchpad, the entry pasted on it, as
    // gf does. On a line
    // without an entry it's vim's Enter.
    function openLine(count) {
        if (!(scratchpad ? openPasted() : zip ? openInZip() : openEntry()))
            vim.runMotion("<CR>", count);
    }

    // Opens the entry pasted on the cursor's line of the scratchpad, as gf
    // does (see openLink). False if the line has none.
    function openPasted() {
        if (!pastedEntryAt(editorView.textArea.latest.text, vim.cursor).found)
            return false;
        openLink(vim.cursor, "", false);
        return true;
    }

    // The entry pasted with its ID on the line of `at` in a file's or the
    // scratchpad's text `t`, where it is on disk, as { path, message,
    // found } (see Koil.pastedEntry): `message` says why it has no path,
    // and `found` is whether the line has one at all.
    function pastedEntryAt(t, at) {
        const ls = Txt.lineStart(t, at), le = Txt.lineEnd(t, at);
        const entry = JSON.parse(koil.pastedEntry(t.slice(ls, le), JSON.stringify(vim.hiddenIn(vim.hidden, ls, le))));
        entry.found = !!(entry.path || entry.message);
        return entry;
    }

    // Opens the dir or file on the cursor's line in the listing (Enter, gf),
    // creating a new file first. False if the line has no entry.
    function openEntry() {
        koilAtText();
        const t = editorView.textArea.text, line = Txt.lineOf(t, vim.cursor) - 1;
        const target = JSON.parse(koil.targetOnLine(t, hiddenJson(vim.hidden), line));
        if (!target) {
            return false;
        } else if (target.error !== undefined) {
            vim.showError(target.error);
        } else if (target.dir !== undefined) {
            walkTo(target.dir);
        } else if (target.new !== undefined) {
            createFile(target.new);
        } else if (target.copy !== undefined) {
            // Not the file it copies, whose changes the copy would get.
            createFile(target.copy);
        } else {
            // The file on disk, even if the line renames it; loadFile updates
            // the listing first.
            readFile(target.file.path, target.file.name);
        }
        return true;
    }

    // gf and gx (see Vim.linkRequested), and a click with Cmd on a link
    // (see clickLink). In the listing, the entry on the cursor's line: gf
    // opens it as Enter does, and gx as Space o (from the path field, gf
    // opens the path, and gx the open dir). In a file or the scratchpad,
    // the link at `at` (see linkTargetAt), or `text`, what visual mode
    // selected (see link.rs): gf opens a file or dir in Koil, as a drop
    // does, and gx in its default app, and either opens a URL in the
    // browser. A relative path is the file's dir's, or else the open dir's.
    function openLink(at, text, external) {
        if (listing) {
            if (external)
                openInApp();
            else if (activeView === pathView)
                openPath();
            else if (!openEntry())
                vim.showError("No entry on this line");
            return;
        }
        // In a folder of a zip's likewise, where gx opens the zip.
        if (zip && zip.dir) {
            if (external)
                openInApp();
            else if (!openInZip())
                vim.showError("No entry on this line");
            return;
        }
        const target = text ? JSON.parse(system.linkTarget(text, linkDirs()))
            : linkTargetAt(editorView.textArea.latest.text, at);
        if (target.error !== undefined) {
            vim.showError(target.error);
        } else if (target.url !== undefined) {
            if (!Qt.openUrlExternally(target.url))
                vim.showError("Can't open “" + target.url + "”");
        } else if (external) {
            // Where it can be changed, as in Koil (see copyFirst).
            copyFirst(target.path, () => {
                const why = system.openInApp(target.path);
                if (why)
                    vim.showError(why);
            });
        } else {
            openFileOrDir(target.path);
        }
    }

    // What gf opens at `at` in a file's or the scratchpad's text `t`, as
    // System.linkTarget gives it: on a line with an entry pasted with its
    // ID, wherever `at` is, where that is on disk, as <cfile> and the
    // listing's gf take it (see Koil.pastedEntry); else the URL or path
    // there, or the file name there or after it, as vim's gf takes it.
    function linkTargetAt(t, at) {
        const ls = Txt.lineStart(t, at), line = t.slice(ls, Txt.lineEnd(t, at));
        const entry = pastedEntryAt(t, at);
        if (entry.message)
            return { error: entry.message };
        if (entry.path)
            return { path: entry.path };
        const span = JSON.parse(system.linkAt(line, at - ls, true));
        return JSON.parse(system.linkTarget(span ? line.slice(span.start, span.end) : "", linkDirs()));
    }

    // Where a relative path in a file or the scratchpad is looked for, in
    // turn: the file's dir, then the open dir, as vim's `path` (.,,).
    function linkDirs() {
        return (filePath ? [doc.dirOf(filePath)] : []).concat([koil.currentDir()]);
    }

    // A click with Cmd on a link in the editor (see Editor.link), on the
    // character `at`: the cursor goes there, and it opens as gf opens it.
    function clickLink(at) {
        if (boxOpen)
            return;
        vim.jumpTo(at);
        openLink(at, "", false);
    }

    // Space r and Space o: where the entry on the cursor's line is on disk,
    // even if the line renames it, or from the path field, the open dir,
    // and in a file, the file (what % stands for in a shell command); in
    // the scratchpad, what's under the cursor, as gf takes it (what <cfile>
    // stands for); or else "", once the status line says why there's none.
    // Nor if the user stopped waiting for a share to say it's there, as what
    // shows it asks too, which nothing could stop (see kindAt).
    function entryPath() {
        const entry = entryOnDisk();
        if (entry.message)
            vim.showError(entry.message);
        return entry.path && kindAt(entry.path) === null ? "" : entry.path;
    }

    // What entryPath gives, as { path, message }: `message` says why
    // there's no path, which entryPath shows.
    function entryOnDisk() {
        // The entry pasted on the cursor's line, or the path under the
        // cursor (see linkTargetAt).
        if (scratchpad) {
            const target = linkTargetAt(editorView.textArea.latest.text, vim.cursor);
            return target.path !== undefined ? { path: target.path, message: "" }
                : { path: "", message: target.error !== undefined ? target.error
                    : "“" + target.url + "” isn't a file on disk" };
        }
        if (!listing)
            return { path: filePath, message: filePath ? "" : "Nothing here is on disk" };
        const t = editorView.textArea.text;
        const line = activeView === pathView ? -1 : Txt.lineOf(t, vim.cursor) - 1;
        return JSON.parse(koil.pathOnLine(t, hiddenJson(vim.hidden), line));
    }

    // Space r: shows the entry on the cursor's line (the file, in one) in
    // Finder (Explorer on Windows).
    function reveal() {
        const path = entryPath();
        if (path)
            usedHere();
        const why = path && system.reveal(path);
        if (why)
            vim.showError(why);
    }

    // Space i and Space I (:import, :import!), in the web version: the
    // browser's list of files to pick, or of folders (`folder`), whose
    // files go into the open dir (see Document.importFiles), then
    // `imported`.
    function importFiles(folder) {
        usedHere();
        doc.importFiles(koil.currentDir(), folder);
    }

    // What importFiles brought in (`r`: { paths, error }), now in the
    // listing, with the user's edits kept, as a change on disk is (which
    // nothing watches for on the web): a file alone opens, and a folder
    // alone is listed.
    function imported(r) {
        if (r.error) {
            vim.showError(r.error);
            return;
        }
        if (!r.paths.length) {
            vim.showMessage("Nothing to import");
            return;
        }
        diskChanged = true;
        syncListing();
        if (r.paths.length === 1) {
            edit(r.paths[0], false);
            return;
        }
        vim.showMessage(r.paths.length + " entries imported");
    }

    // Space e (:export), in the web version: downloads the entry on the
    // cursor's line, as Space o takes it (the file, in one), or the path
    // `arg` (:export path, from the open dir): a file as it is, a dir as a
    // .zip (see Document.exportPath).
    function exportEntry(arg) {
        const path = arg || entryPath();
        if (!path)
            return;
        usedHere();
        const why = doc.exportPath(koil.currentDir(), path);
        if (why)
            vim.showError(why);
    }

    // :emptytrash and File > Empty Trash…, in the web version: deletes what's
    // in the trash for good, once the user says so (see
    // Document.emptyTrash), as nothing else there can.
    function emptyTrash() {
        if (!web) {
            vim.showError(Txt.key(":emptytrash") + " is for Koil in a browser: here the system empties its trash");
            return;
        }
        const trash = JSON.parse(doc.trashContents());
        if (!trash.count) {
            vim.showMessage("The trash is empty");
            return;
        }
        const one = trash.count === 1;
        confirmDialog.ask("Empty the trash?",
            (one ? "Its item (" : "Its " + trash.count + " items (") + trash.size + ") will be permanently deleted: "
                + "undoing what put " + (one ? "it" : "them") + " there can't bring " + (one ? "it" : "them")
                + " back.", () => {
            const why = doc.emptyTrash();
            if (why)
                vim.showError(why);
            else
                vim.showMessage("The trash is empty");
        }, null, null, { yes: "Empty Trash", cancel: true });
    }

    // Files and folders dropped on the page, in the web version (see
    // Document.watchWebDrops), whose paths browsers don't give: they're
    // imported into the open dir, as Space i would (see imported), where a
    // drop on desktop opens what's dropped. Not while a dialog is open, as
    // the DropArea takes nothing then.
    property bool webDragging: false

    function webDropped(error) {
        if (error) {
            doc.forgetDropped();
            vim.showError("Can't read what was dropped: " + error);
        } else if (!dropArea.enabled) {
            doc.forgetDropped();
            vim.showError("Nothing can be dropped while a question is open");
        } else {
            usedHere();
            imported(JSON.parse(doc.importDropped(koil.currentDir())));
        }
    }

    // K: everything there is to know of the entry on the cursor's line (the
    // file, in one) where it is on disk, as Space r takes it, in K's box
    // (see info.rs), read again if it's open. The box doesn't take the keys,
    // and follows the cursor (see followInfo) until Esc closes it. A dir's
    // size is counted meanwhile, which infoTimer shows as it goes.
    function showInfo() {
        const entry = entryOnDisk();
        if (entry.path)
            usedHere();
        showInfoOf(entry, true);
    }

    // Once the cursor moved, or something else is shown (a file, the path
    // field): K's box and the preview pane show the entry it's on now.
    function followCursor() {
        followInfo();
        followPreview(false);
        followQuickLook();
    }

    // K's box, once the cursor moved, or something else is shown (a file,
    // the path field): shows what's known of the entry it's on now, as K
    // does, reading only a new path (a dir's contents can take a while).
    function followInfo() {
        if (infoBox.shown && infoSpot() !== infoBox.spot)
            showInfoOf(entryOnDisk(), false);
    }

    // What K's box follows (see followInfo): the cursor's line in the
    // listing (its number, its text and the IDs on it, as an edit can put
    // another entry there), and in the scratchpad where the cursor is in
    // it too (a path written there is the one under it), the open dir from
    // the path field, or the file shown.
    function infoSpot() {
        if (!listing && !scratchpad)
            return "file:" + filePath;
        if (activeView === pathView)
            return "dir:" + koil.currentDir();
        const t = editorView.textArea.latest.text, p = vim.cursor;
        const start = Txt.lineStart(t, p), end = Txt.lineEnd(t, p);
        return "line:" + Txt.lineOf(t, p) + ":" + (scratchpad ? p - start + ":" : "") + t.slice(start, end)
            + JSON.stringify(vim.hiddenIn(vim.hidden, start, end));
    }

    // Shows in K's box what's known of `entry.path` (see Koil.info), read
    // again if `again` or if it's new, or else why there's none
    // (`entry.message`).
    function showInfoOf(entry, again) {
        infoBox.spot = infoSpot();
        if (!entry.path) {
            closeInfoCount();
            infoBox.path = "";
            infoBox.show({ text: entry.message, spans: [] });
            return;
        }
        if (entry.path === infoBox.path && infoBox.shown && !again)
            return;
        const info = JSON.parse(koil.info(entry.path));
        infoBox.path = entry.path;
        infoBox.show(info);
        infoTimer.running = info.counting;
    }

    // What's known of `path`, which was still read as K's box showed it
    // (see Koil.info: a share's server that takes a while).
    function infoRead(path, info) {
        if (!infoBox.shown || path !== infoBox.path)
            return;
        const read = JSON.parse(info);
        infoBox.show(read);
        infoTimer.running = read.counting;
    }

    // Space p and :preview (and View > Preview): shows the preview pane
    // beside the listing and the scratchpad, or hides it, in this window
    // (see Preview). Not saved: a window opens without it, as it takes
    // room from the listing that nobody asked it for.
    function togglePreview() {
        preview = !preview;
    }

    // How wide the preview pane is when it takes `percent` of the window's
    // width: never so narrow it shows nothing, nor so wide the listing has
    // no room, unless the window is too narrow for both: then half of it.
    function paneWidth(percent) {
        const w = root.width, z = theme.zoom;
        return Math.round(Math.max(Math.min(w * percent / 100, w - 200 * z), Math.min(150 * z, w / 2)));
    }

    // The preview pane's edge, dragged: makes it `width` wide in this
    // window, as far as it can be (see paneWidth and the option's range),
    // to a tenth of a percent of the window's width, which letting go
    // saves (see previewPane).
    function resizePreview(width) {
        const percent = paneWidth(width / root.width * 100) / root.width * 100;
        vim.previewWidth = Math.max(minPreviewWidth, Math.min(maxPreviewWidth, Math.round(percent * 10) / 10));
    }

    // The preview pane, once the cursor moved, or something else is shown:
    // shows the entry on the cursor's line (what K's box would, see
    // infoSpot), a moment after the cursor stops there, so holding `j`
    // reads the listing and makes a picture only once it stops, or with
    // `now`, at once (shown again).
    function followPreview(now) {
        if (!previewShown)
            return;
        const spot = infoSpot();
        if (spot === previewSpot)
            return;
        previewSpot = spot;
        if (now) {
            previewTimer.stop();
            showPreview();
        } else {
            previewTimer.restart();
        }
    }

    // Shows in the preview pane the entry on the cursor's line where it is
    // on disk, as Space r takes it, once Koil has read it on a thread
    // (see previewRead), or why there's none, in the listing (a new
    // entry's line): not the scratchpad's, which would be vim's error on
    // every line of text there (E447). What the pane showed stays while
    // it's read, unless that takes a while (see previewLoadTimer).
    function showPreview() {
        if (!previewShown)
            return;
        const entry = entryOnDisk();
        previewRequest = entry.path;
        if (!entry.path) {
            koil.stopPreview();
            previewLoadTimer.stop();
            previewPane.show({ kind: scratchpad ? "" : "none", message: entry.message });
            return;
        }
        koil.readPreview(entry.path);
        previewLoadTimer.restart();
    }

    // What Koil.readPreview read of `path` (a preview::Preview, as JSON),
    // if it's what the pane waits for: one read before the cursor moved on
    // is dropped. An app's can come again, with its size.
    function previewRead(path, json) {
        if (!previewShown || path !== previewRequest)
            return;
        previewLoadTimer.stop();
        previewPane.show(Object.assign(JSON.parse(json), { path: path }));
    }

    // The preview pane, shown again, shows what's on the cursor's line now;
    // hidden (in a file), it lets its picture go.
    function resetPreview() {
        previewSpot = "";
        if (previewShown) {
            followPreview(true);
        } else {
            koil.stopPreview();
            previewTimer.stop();
            previewLoadTimer.stop();
            previewRequest = "";
            previewPane.show({});
        }
    }

    // Space P, :quicklook and File > Quick Look (Cmd+Y): shows the entry
    // on the cursor's line (the file, in one) in Quick Look's panel, as
    // Finder's Space does, or closes it, as Esc and Space do too (see
    // quickLookKey). Koil keeps the keys, so the panel shows what the
    // cursor moves on to (see followQuickLook). On Windows, in QuickLook,
    // likewise, or in PowerToys' Peek (:set previewer), which takes the
    // keys, so it's never shown here (System.quickLookShown).
    function toggleQuickLook() {
        if (system.quickLookShown()) {
            system.closeQuickLook();
            return;
        }
        const path = entryPath();
        if (!path)
            return;
        usedHere();
        quickLookSpot = infoSpot();
        const why = system.quickLook(path, vim.previewer);
        if (why)
            vim.showError(why);
    }

    // A key typed in normal mode, before vim has it (Vim.keyFilter):
    // Space closes Quick Look's panel at once, as in Finder, rather than
    // waiting for the key after it, which would make Space j list the
    // recent folders. A P typed right after it is dropped, as Space P
    // closes it too, and the P would paste. Whether it took the key.
    function quickLookKey(tok) {
        const after = Date.now() - quickLookClosedAt < 1000;
        quickLookClosedAt = 0;
        if (tok === "P" && after)
            return true;
        if (tok !== " " || !system.quickLookShown())
            return false;
        system.closeQuickLook();
        quickLookClosedAt = Date.now();
        return true;
    }

    // Quick Look's panel, once the cursor moved, or something else is
    // shown: shows the entry the cursor is on now, as Finder's follows
    // its selection, if it's open; at once, as Finder's does.
    function followQuickLook() {
        if (!system.quickLookShown())
            return;
        const spot = infoSpot();
        if (spot === quickLookSpot)
            return;
        quickLookSpot = spot;
        const entry = entryOnDisk();
        if (entry.path && kindAt(entry.path) !== null)
            system.quickLook(entry.path, vim.previewer);
    }

    // Esc: closes K's box.
    function closeInfo() {
        if (!infoBox.shown)
            return;
        infoBox.close();
        closeInfoCount();
    }

    // Stops counting the size of the dir K's box showed.
    function closeInfoCount() {
        if (infoTimer.running || infoBox.path)
            koil.infoClosed();
        infoTimer.stop();
    }

    // The dir's size K's box shows, as far as it's counted now, until it's
    // done.
    function refreshInfo() {
        if (!infoBox.shown || !infoBox.path) {
            closeInfoCount();
            return;
        }
        const info = JSON.parse(koil.infoAgain());
        if (info.text)
            infoBox.show(info);
        if (!info.counting)
            infoTimer.stop();
    }

    // Space o: opens the entry on the cursor's line (the file, in one) as a
    // double-click in Finder (Explorer) does: a file in its default app,
    // once its copies that aren't made yet are asked about (see copyFirst),
    // and the file shown saved, with the autoSave setting.
    function openInApp() {
        autoSaveFile();
        const path = entryPath();
        if (!path)
            return;
        usedHere();
        // Where it can be changed, as in Koil.
        copyFirst(path, () => {
            const why = system.openInApp(path);
            if (why)
                vim.showError(why);
        });
    }

    // Space O and :openwith: lists the apps that can open the entry on the
    // cursor's line (the file, in one), as Finder's (Explorer's) Open With
    // does, the default one first, and opens it with the one picked (Enter
    // on it, or y the picked ones), once its copies are asked about, as
    // Space o does. With `name` (:openwith app), with the app it names,
    // or if it could be several, lists only those, and if it names none of
    // them, with the app of that name, which the system looks for (see
    // System.appsToOpen). The file shown is saved first, as for Space o.
    function openWith(name) {
        autoSaveFile();
        const path = entryPath();
        if (!path)
            return;
        const found = JSON.parse(system.appsToOpen(path, name));
        if (found.message) {
            vim.showError(found.message);
            return;
        }
        usedHere();
        const apps = found.apps;
        const open = picked => copyFirst(path, () => {
            for (const i of picked) {
                const why = system.openWith(path, apps[i].path, apps[i].name);
                if (why) {
                    vim.showError(why);
                    return;
                }
            }
        });
        if (name && apps.length === 1) {
            open([0]);
            return;
        }
        const file = "“" + Txt.nameOf(path) + "”";
        const lines = apps.map(app => ({
            text: app.name + (app.default ? " (default)" : "") + (app.place ? " (" + app.place + ")" : ""),
            picked: false
        }));
        const question = (count, picked, highlighted) => {
            const which = highlighted ? "highlighted" : "picked";
            return !count ? "Open " + file + " with which app?"
                : count === 1 ? "Open " + file + " with the " + which + " app?"
                : "Open " + file + " with each of the " + count + " " + which + " apps?";
        };
        confirmDialog.ask(question, lines, open, null, null, {
            yes: "Open",
            cancel: true,
            showRow: true,
            current: true,
            cut: true,
            search: true
        });
    }

    // Why the editor's text isn't spell-checked, if it isn't, or "".
    function notSpelled() {
        if (activeView !== editorView)
            return "No spell checking here";
        if (!vim.spell)
            return "E756: Spell checking is off (" + Txt.key(":set spell") + ")";
        return editorView.spelling ? "" : zip ? "No spell checking here"
            : "The names of files aren't spell-checked (" + Txt.key(":set spellnames") + ")";
    }

    // Where zj and zk go (see Vim.nextMisspelled).
    function nextMisspelled(t, at, back) {
        const why = notSpelled();
        if (why)
            return why;
        const next = system.nextMisspelled(t, at, back, system.lineState(editorView.textArea.textDocument, 0),
            editorView.spelling, vim.spellNames);
        return next < 0 ? "No misspelled words" : next;
    }

    // z=, zg, zw, zug and zuw (see Vim.spellingRequested): z= and zg on the
    // misspelled word at the cursor, or the next one on its line, as vim's
    // z= does; the others on the word there, which needn't be misspelled.
    // zug and zuw both take back whichever was saved, as vim's do.
    function spell(keys, count) {
        const t = editorView.textArea.latest.text, at = vim.cursor, ls = Txt.lineStart(t, at);
        if (keys !== "z=" && keys !== "zg") {
            const word = activeView === editorView ? system.wordAt(t.slice(ls, Txt.lineEnd(t, at)), at - ls) : [];
            if (word.length)
                changeWords([savedAs(t.slice(ls + word[0], ls + word[1]))], keys === "zw" ? "wrong" : "forget");
            else
                vim.showError("No word under the cursor");
            return;
        }
        const why = notSpelled();
        if (why) {
            vim.showError(why);
            return;
        }
        const word = editorView.misspelledIn(ls, at).find(w => w.end > at);
        if (!word)
            vim.showError("No misspelled word here (" + Txt.key("zj") + " goes to the next one)");
        else if (keys === "zg")
            changeWords([savedAs(t.slice(word.start, word.end))], "right");
        else
            fixSpelling(word, count);
    }

    // `word` as it's saved: without its 's, which a saved word can have.
    function savedAs(word) {
        return word.replace(/['’]s$/, "");
    }

    // z=: lists what the misspelled `word` ({ start, end }, in the text)
    // could be, and puts in the one picked, there (Replace) or wherever
    // the text has the word it's in whole (Replace All, as a name must
    // change everywhere). With a count, that one goes in, as vim's 1z=.
    function fixSpelling(word, count) {
        if (vim.refusesChange())
            return;
        const t = editorView.textArea.latest.text, wrong = t.slice(word.start, word.end);
        const all = listing ? [word] : Txt.sameWords(t, word.start, word.end);
        // A part of a name (`recieve` in `recieve_all`), or a word alone.
        const whole = Txt.wordAround(t, word.start, word.end), name = t.slice(whole.start, whole.end);
        const isName = whole.start < word.start || whole.end > word.end;
        const found = system.spellingSuggestions(wrong, isName).slice(0, 10);
        if (!found.length) {
            vim.showError("No suggestions for “" + wrong + "” (" + Txt.key("zg") + " saves it as a word)");
            return;
        }
        const replace = (spans, i) => vim.replaceWords(spans, found[i], word.start);
        if (count) {
            if (count > found.length)
                vim.showError("“" + wrong + "” has only " + found.length + (found.length === 1 ? " suggestion" : " suggestions"));
            else
                replace([word], count - 1);
            return;
        }
        confirmDialog.ask("Replace “" + wrong + "”" + (isName ? " in `" + name + "`" : "") + " with…",
            found.map(text => ({ text: text, picked: false })), picked => replace([word], picked[0]), null, null, {
                yes: "Replace",
                cancel: true,
                showRow: true,
                current: true,
                single: true,
                cut: true,
                extra: all.length < 2 ? null
                    : { label: "Replace All (" + all.length + ")", key: Qt.Key_R, action: picked => replace(all, picked[0]) }
            });
    }

    // Saves `words` as "right" or always "wrong" (`how`), or takes them back
    // ("forget"), in every window (zg, zw, zug, :spellgood…): words, or a
    // regular expression between two /, whose matches aren't checked.
    function changeWords(words, how) {
        const saved = [], takenBack = [], not = [];
        for (const word of words) {
            const r = JSON.parse(system.changeWords(word, how));
            if (r.error) {
                vim.showError(r.error);
                return;
            }
            (r.did === "saved" ? saved : r.did ? takenBack : not).push("“" + word + "”");
        }
        takeWords();
        system.callWindows(root, "takeWords", "");
        const are = (list, what) => list.length ? [list.join(", ") + (list.length === 1 ? " is " : " are ") + what] : [];
        const done = are(saved, "saved as " + how + (how === "wrong" && !vim.spell ? " (" + Txt.key(":set spell") + " underlines it)" : ""))
            .concat(are(takenBack, how === "forget" ? "no longer saved" : "right again"));
        if (done.length)
            vim.showMessage(done.join(", "));
        else
            vim.showError(are(not, how === "forget" ? "not saved" : how + " already")[0]);
    }

    // The words saved may have changed: here, in another window (`unused`
    // is callWindows' argument), or in their file.
    function takeWords(unused) {
        editorView.wordsRevision++;
    }

    // :!command, and with a range (see Vim.shellRequested): runs it in the
    // shell (:set shell), in the dir Koil has open, while vim waits for it
    // (Esc stops it), then shows what it wrote (see shellDone). % is the
    // entry on the cursor's line (from the path field, the open dir), or
    // the file: in the scratchpad, its own, which its text is written to
    // first (see Document.writeScratchpad), and read back from after. And
    // <cfile> is the path written on the cursor's line (see
    // Koil.writtenPaths), or in the listing, as %, its entry. A range is
    // filtered: its lines go through the command (without their
    // prefixes), whose output replaces them; but one with <cfile>, or in
    // the listing with %, is run on the range's entries (or paths)
    // instead, which they stand for. With `scratch` (:_!), the output goes
    // in the scratchpad instead (see showInScratch), and a filter's lines
    // only go through it. A range of marked lines (with `lines`) is only
    // those, as if they were together. With the autoSave setting, the file
    // is saved first, as vim's autowrite does, for the command to read it.
    function runShell(command, range, scratch) {
        autoSaveFile();
        const t = activeView.textArea.latest.text;
        // A % and a <cfile> that aren't escaped (\%, \<cfile>: see
        // shell::expand).
        const percent = /(^|[^\\])%/.test(command);
        const cfile = /(^|[^\\])<cfile>/.test(command);
        // In a folder in a zip, both are its lines' entries, as in the
        // listing.
        const inZip = zip !== null, zipLines = inZip && zip.dir && (percent || cfile);
        const onLines = cfile || percent && listing || zipLines;
        const filter = !!range && !onLines;
        // Before it runs, as what it writes would go nowhere.
        if (filter && !scratch && vim.refusesChange())
            return;
        // A file's last line break ends its last line, as in vim: the empty
        // line after it isn't one to filter (:%!sort would sort it first).
        const end = Txt.countLines(t), past = l => l === end && t.endsWith("\n");
        const last = filter && range.last > range.first && past(range.last) ? range.last - 1 : range && range.last;
        // The marked lines it's for (see Vim.exRange), from 1.
        const lines = range && range.lines ? range.lines.filter((l, i) => i === 0 || !filter || !past(l)) : null;
        // The lines % stands for the entries on, as spans of lines from 0.
        const line = Txt.lineOf(t, vim.cursor) - 1;
        const spans = filter || !range ? [[line, line]] : lines ? lineSpans(lines) : [[range.first - 1, range.last - 1]];
        const hidden = JSON.stringify(editorView.hidden);
        // What they stand for, as { paths, message } (why there are none).
        const none = { paths: [], message: "" };
        const found = !onLines ? none
            : zipLines ? zipPaths(spans)
            : listing ? JSON.parse(koil.pathsOnLines(editorView.textArea.latest.text, hidden,
                JSON.stringify(activeView === pathView ? [] : spans)))
            : JSON.parse(koil.linksOnLines(t, hidden, JSON.stringify(spans),
                range ? -1 : vim.cursor - Txt.lineStart(t, vim.cursor), linkDirs()));
        const scratchFile = percent && scratchpad ? doc.writeScratchpad(t) : "";
        // It couldn't be written (the status line says why).
        if (percent && scratchpad && !scratchFile)
            return;
        const file = listing || zipLines ? found : inZip ? percent ? zipPaths([]) : none : { paths: scratchFile ? [scratchFile] : filePath ? [filePath] : [], message: "" };
        // The terminal it writes to is as big as the box (see shellTerminal).
        const size = help.outputSize();
        const request = JSON.stringify({
            shell: vim.shell || systemShell,
            command: command,
            cwd: shellDir(),
            file: file,
            cfile: cfile ? found : none,
            input: filter ? vim.filterInput(range.first, last, lines) : null,
            scratchpad: scratch,
            environment: shellEnvironment,
            terminal: shellTerminal,
            columns: size.columns,
            rows: size.rows
        });
        const run = () => {
            // Koil takes the listing's edits before leaving it for the
            // scratchpad, as _ does: before the command runs, after which
            // they might not read (an entry it deleted).
            if (scratch && listing && !updateListing())
                return;
            const r = JSON.parse(system.runShell(request));
            if (r.error) {
                vim.showError(r.error);
                return;
            }
            usedHere();
            shellRun = {
                line: r.line,
                // When it started; what it wrote so far, until the box
                // shows that (see shellOutput): its lines, the colors of
                // each (see shell::Span) and how many lines came before;
                // and whether the box shows it, or did until it was
                // closed.
                started: Date.now(),
                lines: [],
                colors: [],
                cut: 0,
                box: false,
                closed: false,
                filter: filter && !scratch ? { first: range.first, last: last, lines: lines, text: t, view: activeView,
                    listing: listing, path: filePath, scratchpad: scratchpad } : null,
                scratch: scratch,
                // What it may change on disk that's shown, unless its output
                // goes in place of the text: the scratchpad's file, which it
                // was written to, or the file (see afterShell).
                disk: filter || scratch || listing ? null : scratchFile || (scratchpad ? null : filePath)
            };
            // Until its last line takes its place (see shellOutput).
            vim.showMessage((scratch ? ":_!" : ":!") + r.line, true);
            vim.waiting = "Running";
            liveTimer.restart();
        };
        // It could change any file, so the copies applying would make are
        // made first, as they'd get its changes (see copyFirst). But not
        // under a filter of the listing's lines, which only edits them, and
        // whose lines making them would show again.
        if (filter && listing && !scratch)
            run();
        else
            copyFirst("", run);
    }

    // Line numbers (from 1, in order) as spans of lines from 0, [first,
    // last], of those next to each other.
    function lineSpans(lines) {
        const spans = [];
        for (const l of lines) {
            const last = spans[spans.length - 1];
            if (last && last[1] === l - 2)
                last[1] = l - 1;
            else
                spans.push([l - 1, l - 1]);
        }
        return spans;
    }

    // How long a command runs before the box shows what it writes as it
    // comes (ms): one that's done sooner shows it as before, a line in the
    // status line, more in the box.
    readonly property int liveDelay: 400

    // What the command running wrote since (a shell::Output). The box
    // shows it as it comes (see showLive); until it does, the status line
    // shows its last line that isn't blank, in place of the command (a
    // progress bar, moving), as it does all the while for :_!, whose output
    // goes in the scratchpad.
    function shellOutput(out) {
        const run = shellRun;
        if (!run)
            return;
        if (run.box) {
            help.addOutput(out);
            return;
        }
        if (out.reset) {
            run.lines = [];
            run.colors = [];
        }
        // As the box takes it (see help.addOutput).
        run.lines.splice(0, out.drop);
        run.colors.splice(0, out.drop);
        run.lines.splice(out.kept);
        run.colors.splice(out.kept);
        out.lines.forEach((line, i) => {
            run.lines.push(line);
            run.colors.push(out.colors[i] || []);
        });
        run.cut = out.cut;
        let last = "";
        for (let i = run.lines.length - 1; i >= 0 && !last; i--)
            last = run.lines[i];
        if (last)
            vim.showMessage(last, true);
        showLive();
    }

    // Shows what the command running wrote so far in the box, where what
    // it writes from then on is seen as it comes (help.addOutput), until
    // it's done (see shellDone): once it wrote something and has run for
    // liveDelay. Not a filter's, nor :_!'s, whose output goes elsewhere,
    // nor again once the box was closed.
    function showLive() {
        const run = shellRun;
        if (!run || run.box || run.closed || run.scratch || run.filter || confirmDialog.opened
                || Date.now() - run.started < liveDelay || !run.lines.length)
            return;
        run.box = true;
        boxShowsWritten = true;
        const title = ":!" + run.line;
        vim.showMessage(title);
        help.showRunning(title, run.started);
        help.addOutput({ reset: true, drop: 0, kept: 0, lines: run.lines, colors: run.colors, cut: run.cut });
        run.lines = [];
        run.colors = [];
    }

    // The command runShell started is done: `ran` is what it did (see
    // shell::Ran). A failed one says why in the status line, which stops
    // a macro running it. The box, if it shows what it wrote already,
    // stays, with how it ended.
    function shellDone(ran) {
        const run = shellRun, title = (run.scratch ? ":_!" : ":!") + run.line;
        shellRun = null;
        liveTimer.stop();
        // In place of the last line it wrote (see shellOutput).
        vim.showMessage(title);
        const exit = ran.code === 0 ? "" : ran.code === null ? "killed" : "shell returned " + ran.code;
        // As the box says it.
        const failed = ran.code === 0 ? "" : ran.code === null ? "Killed" : "Exit " + ran.code;
        const f = run.filter;
        if (!run.box)
            boxShowsWritten = !f;
        if (ran.stopped) {
            vim.showMessage("Interrupted");
            help.endOutput("stopped");
        } else if (ran.error) {
            vim.showError(ran.error);
            help.endOutput("failed", "Failed");
        } else if (run.scratch) {
            // A macro that ran it goes on in the scratchpad.
            vim.endWait(false, () => showInScratch(title, ran.output, exit));
            return;
        } else if (run.box) {
            help.endOutput(exit ? "failed" : "done", failed);
            if (exit)
                vim.showError(title + " (" + exit + ")");
        } else if (!f) {
            showOutput(title, ran.output, ran.cut, exit, failed, Date.now() - run.started, ran.colors);
        } else if (exit) {
            // The lines stay.
            showOutput(title, ran.errors, ran.cut, exit, failed, Date.now() - run.started, ran.colors);
        } else if (activeView !== f.view || listing !== f.listing || filePath !== f.path || scratchpad !== f.scratchpad
                || f.view.textArea.latest.text !== f.text) {
            vim.showError("The text changed while the command ran, so its output wasn't put in");
        } else {
            vim.filterLines(f.first, f.last, ran.nothing ? null : ran.output, f.lines);
            if (ran.errors)
                showOutput(title, ran.errors, ran.cut, "", "", Date.now() - run.started, ran.colors);
        }
        vim.endWait(ran.stopped, run.disk ? () => afterShell(run.disk) : null);
    }

    // What the command that's done may have changed on disk (`path`): the
    // scratchpad's file, whose text goes in place of the scratchpad's (as
    // `!echo hi >> %` writes it), or the file's (see checkFile), as a change
    // `u` takes back, before a macro that ran it goes on.
    function afterShell(path) {
        if (!scratchpad) {
            checkFile(true);
        } else if (doc.fileChange(path) === "changed") {
            doc.changeTold(path, true);
            vim.replaceTextKeeping(doc.readScratchpad());
        }
        // What it shows of its entries, which the command may have changed
        // (a chmod).
        updateScratchLooks(true);
    }

    // The file shown changed on disk (see Document.watchFile), or a shell
    // command may have changed it (`now`, see afterShell): it's read again,
    // in place of its text, as a change `u` takes back (see reloadFile),
    // but if it has unsaved changes, only once the user says so. Not while
    // they're halfway through something (it waits), but after a command,
    // at once, so a macro that ran it goes on with what it made. Gone, it
    // has unsaved changes: its text isn't on disk.
    function checkFile(now) {
        const change = listing || scratchpad || !filePath ? "" : doc.fileChange(filePath);
        if (!change)
            return;
        const busy = boxOpen || vim.running || vim.inserting || vim.isVisual || vim.commandLine !== "";
        // Not while Koil waits (see Koil.waiting): it may ask. Nor in the
        // command-line window, whose text it would replace (vim's).
        if (koil.waiting || activeView === commandView || busy && !(now && (change === "gone" || !modified))) {
            fileTimer.start();
            return;
        }
        doc.changeTold(filePath, false);
        if (change === "gone") {
            // A zip's text isn't the user's, to save.
            if (!zip)
                unedited = null;
            checkModified();
            vim.showError("“" + fileName + "” isn't on disk any more");
        } else if (!modified) {
            reloadFile(now ? "" : "“" + fileName + "” changed on disk");
        } else {
            // Theirs kept, a save doesn't ask too (see saveText), but it
            // does after Esc, which is often a second one, typed to leave
            // insert mode before this was seen.
            confirmDialog.ask("“" + fileName + "” changed on disk. Read it again, in place of your changes? `u` brings them back.",
                "", () => reloadFile(), () => doc.changeTold(filePath, true), null, { yes: "Reload", no: "Keep Mine" });
        }
    }

    // What :_! ran wrote (`text`), in place of the scratchpad's text, as a
    // change undo takes back, which shows it as _ does (from the listing,
    // Koil took its edits before it ran). Nothing changes if it wrote
    // nothing. `exit` says why it failed, if it did (see shellDone), and
    // `unread` why Koil can't read the listing, if it can't (see
    // showScratch).
    function showInScratch(title, text, exit, unread) {
        if (text && !scratchpad)
            showScratch(null, unread);
        if (text)
            vim.replaceWhole(text);
        if (exit)
            vim.showError(title + " (" + exit + ")");
        else
            vim.showMessage(title);
    }

    // The dir shell commands run in: the one Koil has open, or if it has
    // none yet, as with a file opened from the command line, the file's
    // (shown, or kept under the scratchpad).
    function shellDir() {
        const file = filePath || keptFiles()[0]?.path;
        return koil.currentDir() || (file ? doc.dirOf(file) : doc.homeDir());
    }

    // Copies what's selected in K's box or the status line's error, which
    // never take the keys, if anything is (see Editor's copyElsewhere).
    function copySelected() {
        return infoBox.copySelection() || statusLine.copySelection();
    }

    // Whether the box shows what the last command wrote, which "! holds
    // (see shell::Written), rather than what a filter wrote to stderr.
    property bool boxShowsWritten: false

    // _ in the box of a command that's done (help.scratchRequested): what
    // it wrote, in the scratchpad, as :_! would have put it, for one run
    // without it: "!, all of it, not only the lines the box shows (or a
    // filter's stderr, as the box shows it), unless it was too long to
    // keep, which is said, and the box stays. From the listing, Koil takes
    // its edits first, or it's kept as it is if they don't read (an entry
    // the command deleted), as _ does.
    function outputToScratch() {
        const o = boxShowsWritten ? JSON.parse(system.lastOutput()) : { text: help.outputShown() };
        if (vim.outputMissing(o)) {
            vim.showError(vim.outputMissing(o));
            return;
        }
        const unread = takeForScratch();
        if (unread === null)
            return;
        const title = help.heading;
        help.close();
        showInScratch(title, o.text || "", "", unread);
    }

    // What a shell command wrote (`text`, after `cut` lines that aren't
    // kept), and why it failed (`exit`, like "shell returned 1", or as the
    // box says it, `failed`: "Exit 1"): in the status line, if it's a line
    // that fits there, else in a box over the editor (the help's, where /
    // searches it), with how long it ran (`took`, in ms) and its colors
    // (the spans of each line, see shell::Span), which the status line
    // doesn't show.
    function showOutput(title, text, cut, exit, failed, took, colors) {
        const error = exit ? title + " (" + exit + ")" : "";
        if (!text) {
            if (error)
                vim.showError(error);
        } else if (!cut && !text.includes("\n") && statusLine.fits(text)) {
            if (exit)
                vim.showError(text);
            else
                vim.showMessage(text);
        } else {
            help.showText(title, text, { failed: failed, took: took, cut: cut, colors: colors });
            if (error)
                vim.showError(error);
        }
    }

    // The shells the Settings window offers: [{ name, path }].
    function shellChoices() {
        return JSON.parse(system.shells());
    }

    // Enter on a new file (`{ path, name }`), or on a copy (`{ path, name,
    // from, dir }`, see Koil.targetOnLine), which isn't the file or dir it
    // copies (whose changes it would get) until it's made: once the user
    // says so, creates or copies it (with the new dirs it's in) before the
    // other changes, which stay, and opens it.
    function createFile(target) {
        // Koil must have the new entry, and the rest of the listing.
        if (!updateListing())
            return;
        const r = JSON.parse(koil.createSteps(JSON.stringify([target.path])));
        if (r.message) {
            vim.showError(r.message);
            return;
        }
        const create = () => {
            const spot = listingSpot();
            usedHere();
            const c = JSON.parse(koil.create(JSON.stringify([target.path])));
            // From scratch, as after an apply: undo mustn't bring back its
            // line without its ID, which Koil would read as new again.
            showListing(true, "", spot);
            if (!c.ok) {
                vim.showError(c.message);
                return;
            }
            if (target.dir) {
                vim.showMessage(c.message);
                walkTo("./" + target.name); // as written: `~` is the home dir
                return;
            }
            readFile(target.path, target.name);
            // Opened, else the status line says why.
            if (!listing)
                vim.showMessage(c.message);
        };
        if (!asksFirst(false)) {
            create();
            return;
        }
        // Only the new dirs need saying.
        const details = r.steps.length > 1 ? r.steps.join("\n") : "";
        const name = target.name + (target.dir ? "/" : "");
        const question = target.from === undefined ? "Create it?" : "Copy “" + target.from + "” to it?";
        confirmDialog.ask("“" + name + "” doesn't exist yet. " + question, details, create, null, null,
            { keywords: changeKeywords, yes: target.from === undefined ? "Create" : "Copy", cancel: true });
    }

    // Runs `open`, which lets the user change the file at `path` (in Koil,
    // or in another app), once the copies applying would make of it, or of
    // a dir it's in, are made: a copy is of what's on disk when it's made,
    // so they'd get the changes too. With no `path`, every copy, before a
    // shell command, which could change any file. They're asked about as
    // the confirmChanges setting says, as a create is (No runs nothing),
    // and if one can't be made before the other changes, nothing runs. In
    // the listing, as Koil will have them once it's read, and so over one
    // it couldn't read (see heldListing), which it then goes back to: Koil
    // can't make those.
    function copyFirst(path, open) {
        const t = listing ? editorView.textArea.text : heldListing ? heldListing.text : "";
        const hidden = listing ? editorView.hidden : heldListing ? heldListing.buffer.hidden : [];
        koilAtText();
        const r = JSON.parse(koil.copiesOf(path, t, JSON.stringify(hidden)));
        if (r.message) {
            vim.showError(r.message);
            return;
        }
        if (!r.copies.paths.length) {
            open();
            return;
        }
        const copy = () => {
            // Koil must have the copies, and the rest of the listing.
            showHeld();
            if (listing && !updateListing())
                return;
            const spot = listing ? listingSpot() : null;
            const c = JSON.parse(koil.create(JSON.stringify(r.copies.paths)));
            // From scratch, as after an apply (see createFile).
            if (listing)
                showListing(true, "", spot);
            if (!c.ok) {
                vim.showError(c.message);
                return;
            }
            open();
            // It ran, else the status line says why.
            if (!vim.messageIsError)
                vim.showMessage(c.message);
        };
        if (!asksFirst(false)) {
            copy();
            return;
        }
        const one = r.copies.paths.length === 1;
        const copies = one ? "a copy" : r.copies.paths.length + " copies";
        const which = path ? copies + " of “" + Txt.nameOf(path) + "”, which would get your changes to it too"
            : copies + ", which would get what the command changes too";
        confirmDialog.ask("Applying the changes makes " + which + ". Make " + (one ? "it" : "them") + " now?",
            r.copies.steps.join("\n"), copy, null, null,
            { keywords: changeKeywords, yes: one ? "Make Copy" : "Make Copies", cancel: true });
    }

    // Whether changing files asks first, as the confirmChanges setting
    // says: always, only if something is deleted, or never. A value Koil
    // doesn't know (a newer one's, or written by hand) is always.
    function asksFirst(deletes) {
        return confirmChanges !== "never" && (confirmChanges !== "deleting" || deletes);
    }

    // `-` in a file: back to the listing it was opened from, or else its
    // dir's, with the cursor on its entry, which is a level up, so with a
    // `count` over 1 (`3-`), the others go up from there (see goUp).
    // Unsaved changes are saved (or dropped) first, if the user says so.
    // From the scratchpad (also _, with no count), back to where the cursor
    // was, in the path field if it was there, or to the file it opened over
    // (see backToFile), or the listing Koil couldn't read (see showHeld),
    // which is a level too, so `3-` is `-` twice more from there; and from
    // the words' file, back to what it was opened over
    // (see `under`), likewise.
    function leaveFile(force, count) {
        if (!force && !scratchpad) {
            askToSaveShown(() => leaveFile(true, count));
            return;
        }
        if (under && !scratchpad) {
            backUnder();
            if (count > 1 && listing)
                goUp(count - 1);
            else if (count > 1)
                leaveFile(false, count - 1);
            return;
        }
        if (scratchpad && scratchFromFile) {
            backToFile(scratchFromFile);
            if (count > 1)
                leaveFile(false, count - 1);
            return;
        }
        if (scratchpad) {
            if (!showHeld())
                showListing(true, "", fileSpot);
            if (scratchFromPath)
                activate(pathView);
            if (count > 1)
                goUp(count - 1);
            return;
        }
        if (!openedFrom) {
            const r = JSON.parse(koil.open(doc.dirOf(filePath)));
            if (!r.ok) {
                vim.showError(r.message);
                return;
            }
        }
        showListing(true, openedFrom || fileName, openedFrom ? fileSpot : null);
        if (count > 1)
            goUp(count - 1);
    }

    // Applies the listing's changes once the user confirms them (Space
    // Space, Space a, File > Apply Changes…), those they leave picked: the
    // others stay, to apply later (see Koil::apply_only), and Discard (d)
    // takes the picked ones back instead (see discardPicked). When
    // confirmChanges says not to ask (asksFirst), it applies them all,
    // unless `ask` is set (Space a, File > Apply Changes…, :confirm q).
    // With `quit` (:confirm q, ZZ), it then quits (without those left
    // out), and No quits without applying; if the listing can't be read
    // (its errors, or a path that can't be opened), it asks to quit without
    // the changes, saying why (the status line's error, which updateListing
    // just showed).
    function applyChanges(quit, ask) {
        if (!updateListing()) {
            if (quit)
                confirmDialog.ask("The changes can't be applied. Quit without them?", vim.message, () => closeWindow(), null, null,
                    { yes: "Quit", cancel: true });
            return;
        }
        const actions = JSON.parse(koil.actions());
        if (!actions.length) {
            if (quit)
                closeWindow();
            else
                vim.showMessage("Nothing to apply");
            return;
        }
        if (!ask && !asksFirst(actions.some(a => a.deletes)))
            applyPicked(actions.map((a, i) => i), quit, false);
        else
            askToApply(actions, quit);
    }

    // Lists `actions` (what Koil.actions gave last) to pick what to apply
    // (y the picked ones, Y the current one or those v selected: see
    // applyLines), or discard (d and D: see discardLines), and u
    // undoes the listing's last change, or the last apply made from it
    // (see undoInApply). Cancel leaves them all as they are; quitting,
    // there's No too, which quits without them, and no Discard nor u.
    // `keep` asks it as a question was: `{ again }`, with `row` the
    // current line at that index (see ConfirmDialog.ask); without, it's a
    // new question, whose u doesn't undo the applies of the last one.
    function askToApply(actions, quit, keep) {
        if (!keep)
            appliedFrom = [];
        const total = actions.length;
        const these = total === 1 ? "this change" : "these " + total + " changes";
        const question = picked => !picked ? "Pick what to " + (quit ? "apply before quitting" : "apply or discard")
            : (picked === total ? "Apply " + these : "Apply " + picked + " of " + these)
            + (!quit ? "?" : picked === total ? " before quitting?" : " and quit without the rest?");
        confirmDialog.ask(question, actions, lines => applyLines(lines, quit), quit ? () => closeWindow() : null, null, {
            keywords: changeKeywords,
            yes: "Apply",
            no: "Don't Apply",
            cancel: true,
            again: keep?.again,
            row: keep?.row,
            undo: quit ? null : undoInApply,
            extra: quit ? null : { label: "Discard", key: Qt.Key_D, action: discardLines }
        });
    }

    // Yes in askToApply: applies the changes `lines` (y the picked ones, Y
    // the current one or those v selected), with those they need, which
    // they can't be applied without (see Koil::apply_only); if there are
    // any, it asks first (see confirmMore).
    function applyLines(lines, quit) {
        const all = confirmDialog.picks.withNeeds(lines), more = all.length - lines.length;
        confirmMore(lines, all, "Apply these " + all.length + " changes" + (quit ? " before quitting? " : "? ")
            + (more === 1 ? "1 of them is" : more + " of them are") + " needed by the one" + (lines.length === 1 ? "" : "s")
            + " you chose.", "Apply", (all, place) => applyPicked(all, quit, true, place),
            place => askToApply(JSON.parse(koil.actions()), quit, { again: place }));
    }

    // Applies the changes `picked` (indexes into what Koil.actions gave
    // last), then quits (`quit`), or if it was asked (`asked`), asks about
    // those left, if any, as the list was (`place`, see askAgain), whose u
    // can then undo it (see appliedFrom); so it does if Esc stopped it, to
    // go on with it or undo what it did, but then it doesn't quit. What it
    // would delete for good, as it can't go to the trash (on a share), it
    // asks about first (see askForGood), and then applies them with
    // `forGood`; Cancel there asks the list again as it was.
    function applyPicked(picked, quit, asked, place, forGood) {
        const spot = listingSpot();
        // As vim starts over after it (see showListing).
        const before = asked && !quit ? {
            text: editorView.textArea.latest.text,
            hidden: editorView.hidden,
            buffer: activeView === editorView ? vim.leaveBuffer() : editorView.saved,
            spot: spot,
            place: place
        } : null;
        usedHere();
        const r = JSON.parse(koil.apply(JSON.stringify(picked), forGood === true));
        if (r.forGood.length) {
            askForGood(r.forGood, () => applyPicked(picked, quit, asked, place, true),
                asked ? () => askToApply(JSON.parse(koil.actions()), quit, { again: place || true }) : null);
            return;
        }
        if (before && r.unapply)
            appliedFrom = appliedFrom.concat([Object.assign({ unapply: r.unapply }, before)]);
        showListing(true, "", spot);
        report(r);
        if (r.ok && quit)
            closeWindow();
        else if (asked && (r.ok || r.stopped && !quit))
            askAgain(place);
    }

    // Discard in askToApply: takes the changes `lines` back (d the picked
    // ones, D the current one or those v selected), with those that
    // need them, which can't stay without them (see Koil::discard_only);
    // if there are any, it asks first (see confirmMore).
    function discardLines(lines) {
        const all = confirmDialog.picks.withDependents(lines), more = all.length - lines.length;
        confirmMore(lines, all, "Discard these " + all.length + " changes? " + (more === 1 ? "1 of them needs " : more + " of them need ")
            + (lines.length === 1 ? "the one you chose, and can't stay without it." : "the ones you chose, and can't stay without them."),
            "Discard", discardNow, place => askToApply(JSON.parse(koil.actions()), false, { again: place }));
    }

    // Does `then(all, place)`, where `all` is the lines `lines` of the
    // list asked with what comes with them (what they need, or what needs
    // them), and `place` where the list was (see ConfirmDialog.place); if
    // that's more than `lines`, it asks `question` first, listing them all,
    // where Yes is named `verb`, and Cancel asks the list again as it was
    // (`back(place)`).
    function confirmMore(lines, all, question, verb, then, back) {
        const place = confirmDialog.place(), items = confirmDialog.picks.items;
        if (all.length === lines.length) {
            then(all, place);
            return;
        }
        let done = false;
        // An empty line between them if one takes several, as in the list.
        const gap = items.some(item => item.text.includes("\n")) ? "\n\n" : "\n";
        confirmDialog.ask(question, all.map(i => items[i].text).join(gap), () => {
            done = true;
            then(all, place);
        }, null, () => {
            if (!done)
                back(place);
        }, { keywords: changeKeywords, yes: verb, cancel: true });
    }

    // Takes the changes `lines` back (see discardLines), as an edit of the
    // listing, which `u` takes back (only what it shows), then asks about
    // those left, if any, as the list was (`place`, see askAgain). If the
    // open folder, a new one, went with them, the one over it is listed anew:
    // `u` to the text before would be read as that one's, all of it deleted.
    function discardNow(lines, place) {
        const spot = listingSpot();
        const r = JSON.parse(koil.discard(JSON.stringify(lines)));
        showListing(r.moved, "", r.moved ? null : spot);
        report(r);
        if (r.ok)
            askAgain(place);
    }

    // After an apply or a discard the user picked from askToApply: asks
    // about the changes left, if any, as the listing shows them now, so
    // what's left out can be applied or discarded next, as if the question
    // never closed (or as it was before another, `place`): each line as it
    // was picked, with the current line on its line, or the next one left
    // (see ConfirmDialog.ask's `again`). One whose text changed (a move
    // inside a dir that was renamed) is left out, as what was left after
    // an apply or a discard of the picked ones was. After an apply that
    // was stopped too, whose changes left are picked still, but not after
    // one that failed, whose error the status line shows, under the listing.
    function askAgain(place) {
        const left = JSON.parse(koil.actions());
        if (left.length)
            askToApply(left.map(line => Object.assign(line, { picked: false })), false, { again: place || true });
    }

    // u in askToApply: undoes the listing's changes (a discard, say), as
    // Esc, u and Space a would, also from the path field, as far back as
    // changes what applying does: a step that doesn't (a renamed entry's
    // icon, which updating changes) would be done again by the update, so
    // u would never get past it, and past what can't be read (the line `yyp`
    // copied, not renamed yet). Koil reads the listing after each, and
    // it's shown again only after the last, as showing it is such a step.
    // Then it asks again about the changes there are now, as the question
    // was: the current line at the same place, and the lines still there
    // picked as they were (one that came back is picked, as a discarded one
    // was). Not if the listing can't be read after it, whose errors then
    // show, nor with nothing to apply. With nothing in vim to undo since
    // the last apply made from the question (after which vim started
    // over), it undoes that apply (see undoApplied).
    function undoInApply() {
        const row = confirmDialog.picks.row, inPath = activeView === pathView;
        const shown = confirmDialog.picks.items.map(item => item.text).join("\n");
        activate(editorView);
        // Not the last apply, as u with nothing to undo would (see
        // undoLast): it can't be undone while there are changes.
        let r = null, actions = null, same = true;
        while (same && vim.undoStack.length) {
            // Also while it's read-only, as Discard does there.
            vim.koilsEdit(() => vim.startCommand(["u"]));
            r = readListing("", "", true);
            // Halfway through a change of several, as a line pasted, and
            // then renamed, to copy a file.
            if (!r.ok && unreadable(r))
                continue;
            same = r.ok && !r.moved;
            if (same) {
                actions = JSON.parse(koil.actions());
                same = actions.map(a => a.text).join("\n") === shown;
            }
        }
        if (r && !r.ok && unreadable(r))
            vim.showError(r.message);
        if (same && (!r || r.ok) && appliedFrom.length) {
            undoApplied(inPath, row);
            return;
        }
        if (!r)
            vim.showMessage("Already at oldest change");
        else if (r.ok)
            showListing(r.moved, r.from);
        if (inPath)
            activate(pathView);
        if (r && !r.ok)
            return;
        actions = actions || JSON.parse(koil.actions());
        if (actions.length)
            askToApply(actions, false, { again: true, row: row });
        else
            vim.showMessage("Nothing to apply");
    }

    // u in askToApply after an apply made from it, with nothing in vim to
    // undo since (see undoInApply): undoes the apply as if it never ran
    // (Koil.unapply), its changes pending again, and brings back the
    // listing as it was before it (see appliedFrom), with vim's undo
    // history, so the next u goes on from there, then asks again as the
    // question was before it. If it can't be undone, the status line says
    // why, and the older ones can't be either; then it asks again as it
    // was, the current line at `row`. `inPath` puts vim back in the path
    // field. What it would delete for good, it asks about first (see
    // askForGood), and then undoes it with `forGood`.
    function undoApplied(inPath, row, forGood) {
        const before = appliedFrom[appliedFrom.length - 1];
        const u = JSON.parse(koil.unapply(JSON.stringify(before.unapply), forGood === true));
        if (u.forGood.length) {
            askForGood(u.forGood, () => undoApplied(inPath, row, true), () => {
                if (inPath)
                    activate(pathView);
                askToApply(JSON.parse(koil.actions()), false, { again: true, row: row });
            });
            return;
        }
        appliedFrom = u.ok ? appliedFrom.slice(0, -1) : [];
        if (u.ok && !u.moved) {
            vim.replaceText(before.text, before.hidden);
            vim.enterBuffer(Object.assign({}, before.buffer, { hidden: before.hidden }));
            koilBase = vim.base();
            // As Koil has it, which is the same, unless its sizes, say,
            // sort it another way now: as an edit, which u takes back.
            showListing(false, "", before.spot, true);
        } else {
            // From scratch: if a step failed, Koil has what's on disk, and
            // where another dir is open, the text would be read as its.
            showListing(true, "", listingSpot());
        }
        if (inPath)
            activate(pathView);
        report(u);
        const actions = JSON.parse(koil.actions());
        if (actions.length)
            askToApply(actions, false, u.ok ? { again: before.place || true } : { again: true, row: row });
    }

    // Space u: lists the applies Koil can undo, of every session (see
    // history.rs), newest first, each a heading (when it was applied, in
    // the color of how old that is, and where) over its steps, the lines
    // to pick from, so one of them can be undone without the others (with
    // the steps it needs, see Koil::undoable): none picked, the cursor on
    // all of the first apply, which Space picks, until l goes into it, on
    // one of its steps (see ConfirmDialog's groups); an apply with many
    // shows only some until then. Yes undoes the picked ones (Y the
    // current apply's or step's, or those of the rows v selected: see
    // undoLines), and Delete from History (d, D) forgets them, once
    // the user confirms it. Those that can't be undone now say why, and
    // can be picked only to delete them, which A does (those that couldn't
    // be without the others either: `stuck`, see listing::HistoryStep). `keep` asks it as a question was
    // (see askToApply).
    function undoApply(keep) {
        const history = undoHistory();
        if (!history)
            return;
        if (!history.steps.length) {
            vim.showMessage("Nothing to undo");
            return;
        }
        vim.showMessage("");
        const lines = history.steps.map(step => Object.assign({ picked: false }, step));
        const groups = history.applies.map(apply => ({
            key: apply.key,
            text: apply.text,
            lead: { length: apply.time.length, color: theme.ageColor(apply.age) },
            open: apply.open,
            note: apply.steps.length === 1 ? "1 change" : apply.steps.length + " changes"
        }));
        const any = lines.some(line => !line.blocked);
        const question = (count, picked, highlighted) => {
            const blocked = lines.filter((line, i) => line.blocked && picked[i]).length;
            const which = highlighted ? "highlighted" : "picked";
            return !count ? (any ? "Pick what to undo" : "Nothing can be undone now")
                : blocked ? (blocked < count ? blocked + " of the " + which + " changes"
                    : "The " + which + (count === 1 ? " change" : " changes")) + " can't be undone, only deleted"
                : "Undo " + count + (count === 1 ? " change?" : " changes?");
        };
        confirmDialog.ask(question, lines, undoLines, null, null, {
            keywords: changeKeywords,
            groups: groups,
            yes: "Undo",
            cancel: true,
            showRow: true,
            again: keep?.again,
            extra: { label: "Delete from History", key: Qt.Key_D, action: forgetApplies }
        });
    }

    // Yes in undoApply: undoes the steps `lines` (y the picked ones, Y the
    // current row's, or those of the rows v selected), with the ones they
    // need undone first; if there are any, it asks first (see confirmMore).
    function undoLines(lines) {
        const all = confirmDialog.picks.withNeeds(lines), more = all.length - lines.length;
        confirmMore(lines, all, "Undo these " + all.length + " changes? " + (more === 1 ? "1 of them is" : more
            + " of them are") + " needed by the one" + (lines.length === 1 ? "" : "s") + " you chose.",
            "Undo", (all, place) => undoPicked(all, () => undoApply({ again: place })), place => undoApply({ again: place }));
    }

    // Forgets the steps `picked` (indexes into the steps `Koil.history`
    // gave: d the picked ones, D the current row's, or those of the rows v
    // selected), once the user confirms it, listing them, so they can't
    // be undone; an apply keeps its others.
    function forgetApplies(picked) {
        const one = picked.length === 1, items = confirmDialog.picks.items;
        const them = one ? "this change" : "these " + picked.length + " changes";
        // An empty line between them if one takes several, as in the list.
        const gap = picked.some(i => items[i].text.includes("\n")) ? "\n\n" : "\n";
        confirmDialog.ask("Delete " + them + " from the undo history? " + (one ? "It" : "They")
            + " can't be undone after that.", picked.map(i => items[i].text).join(gap), () => {
            koil.forgetHistory(JSON.stringify(picked));
            vim.showMessage((one ? "1 change" : picked.length + " changes") + " deleted from the undo history");
        }, null, null, { keywords: changeKeywords, yes: "Delete", cancel: true });
    }

    // :reg: lists the registers `names` (all of them if blank) that hold
    // something to pick from, as the undo history's list, each with the
    // lines it holds under each other (its first ones, then how many more
    // it has: see Vim.registerList), its search typed at once, as the
    // other menus have it: it goes through a register's name and what it
    // holds, not its type (`l` would find every linewise one), and the one
    // whose name is typed (`a` or `"a`) goes first, where the cursor is,
    // then the others that have it, so `a Enter` pastes a; with
    // its keys: Yes pastes the picked ones after the cursor (y; Y the
    // current row's, or those of the rows v selected, as Enter does while
    // none is picked), several as one (see Vim.putRegisters), and Clear (d,
    // or D) empties them, which u takes back (see bringBackRegisters),
    // after which it's asked again about the others, `again` as it was, the
    // cursor on the first of those it brought `back`. With none left, it
    // asks whether to bring back those cleared last, so u works there too.
    function showRegisters(names, again, back) {
        const rows = vim.registerList(names);
        if (!rows.length) {
            const last = vim.clearedRegisters[vim.clearedRegisters.length - 1];
            if (last)
                askToBringBack(names.trim() ? "Nothing left in those registers" : "Nothing left in the registers",
                    last.length === 1 ? "`" + registerNames([last[0].name]) + "`" : "the " + last.length + " cleared last",
                    () => bringBackRegisters(names));
            return;
        }
        // Its type, dimmed, and its name, which is what's colored
        // (theme.registerName), so it stands out, then what it holds, its
        // other lines under its first. The search goes through its name
        // (`"a`) and each line it holds, each a line of its own, so `\v^r`
        // finds a line that starts with r; not its type, nor how many more
        // lines it has.
        const lines = rows.map(row => {
            const head = row.type + "  \"" + row.name + "  ";
            const searchIn = [[3, 4 + row.name.length]];
            let text = head;
            row.lines.forEach((line, i) => {
                if (i)
                    text += "\n" + " ".repeat(head.length);
                searchIn.push([text.length, text.length + line.length]);
                text += line;
            });
            if (row.more)
                text += "\n" + " ".repeat(head.length) + "… " + row.more + (row.more === 1 ? " more line" : " more lines");
            return {
                text: text,
                searchIn: searchIn,
                picked: false,
                lead: [{ length: 3, color: theme.dim }, { length: 2, color: theme.registerName }]
            };
        });
        // The register the search names (`a`, `"a`), first.
        const rank = typed => {
            const name = typed.trim().replace(/^"(?=.)/, "");
            return rows.map(row => row.name === name ? 0 : 1);
        };
        const named = picked => picked.map(i => rows[i].name);
        const question = (count, picked, highlighted) => {
            const which = highlighted ? "highlighted" : "picked";
            return !count ? "Paste a register after the cursor, or clear it"
                : count === 1 ? "Paste the " + which + " register after the cursor?"
                : "Paste the " + count + " " + which + " registers after the cursor, as one?";
        };
        confirmDialog.ask(question, lines, picked => vim.putRegisters(named(picked)), null, null, {
            yes: "Paste",
            cancel: true,
            showRow: true,
            current: true,
            cut: true,
            search: true,
            rank: rank,
            again: again,
            undo: () => bringBackRegisters(names),
            extra: { label: "Clear", key: Qt.Key_D, action: picked => clearRegisters(names, named(picked)) }
        });
        pointAt(back ? rows.findIndex(row => back.includes(row.name)) : -1);
    }

    // Puts the cursor of the question's list on its line `line`, if any.
    function pointAt(line) {
        if (line >= 0)
            confirmDialog.picks.pointRow(confirmDialog.picks.rowFrom(line));
    }

    // Registers as they're typed: `"a "b`.
    function registerNames(names) {
        return names.map(name => "\"" + name).join(" ");
    }

    // Clear in showRegisters: empties the registers `cleared` (d the
    // picked ones, D the current row's, or those of the rows v selected),
    // but those vim fills itself, and lists `names` again, if any still
    // holds something.
    function clearRegisters(names, cleared) {
        const before = vim.clearedRegisters.length;
        const kept = vim.clearRegisters(cleared), one = cleared.length === 1;
        // Not in the browser, where Koil may not have what "+ held.
        const hint = vim.clearedRegisters.length > before ? " (" + Txt.key("u") + " brings " + (one ? "it" : "them") + " back)" : "";
        if (kept.length)
            vim.showError(registerNames(kept) + (kept.length === 1 ? " is" : " are")
                + " filled by Koil, and can't be cleared");
        else
            vim.showMessage((one ? registerNames(cleared) : cleared.length + " registers") + " cleared" + hint);
        showRegisters(names, true);
    }

    // u in showRegisters: brings back what was cleared last there (see
    // Vim.bringBackRegisters), but in a register that holds something else
    // since, and lists `names` again; again, what was cleared before it.
    function bringBackRegisters(names) {
        const done = vim.bringBackRegisters();
        if (!done)
            vim.showMessage("No cleared register to bring back");
        else if (done.not.length)
            vim.showError(registerNames(done.not) + (done.not.length === 1 ? " holds something else now, and keeps it"
                : " hold something else now, and keep it"));
        else
            vim.showMessage((done.back.length === 1 ? registerNames(done.back) : done.back.length + " registers")
                + " brought back");
        showRegisters(names, true, done?.back);
    }

    // u with no change left to undo: undoes the last apply alone (the
    // newest of every session), all of it, once the user confirms it,
    // listing what undoing it does. With nothing to undo it says nothing
    // (u has already).
    function undoLast() {
        const history = undoHistory();
        if (!history?.applies.length)
            return;
        const last = history.applies[0];
        if (last.blocked) {
            vim.showError("Can't undo: " + last.blocked);
            return;
        }
        vim.showMessage("");
        // Its steps are the list's first.
        const steps = last.steps.map((step, i) => i);
        confirmDialog.ask("Undo the last apply?", last.steps.join("\n"), () => undoPicked(steps), null, null,
            { keywords: changeKeywords, yes: "Undo", cancel: true });
    }

    // The applies Koil can undo, newest first, and their steps
    // (`Koil.history`: `{ applies, steps }`), or null if the listing can't
    // be read, or nothing can be undone now (which the status line says
    // why).
    function undoHistory() {
        // Undo may have taken the listing back to before an update, which
        // Koil must see before anything can be undone.
        if (!updateListing())
            return null;
        const r = JSON.parse(koil.history());
        if (r.message) {
            vim.showError(r.message);
            return null;
        }
        return r.history;
    }

    // Undoes the steps `picked` (indexes into the steps `Koil.history`
    // gave), and shows the listing again where it was. What it would delete
    // for good, it asks about first (see askForGood), and then undoes them
    // with `forGood`; Cancel there runs `back`, if it's given.
    function undoPicked(picked, back, forGood) {
        const spot = listingSpot();
        usedHere();
        const u = JSON.parse(koil.undo(JSON.stringify(picked), forGood === true));
        if (u.forGood.length) {
            askForGood(u.forGood, () => undoPicked(picked, back, true), back);
            return;
        }
        showListing(true, "", spot);
        report(u);
    }

    // Where the cursor is in the listing (its line and column) and how far
    // it's scrolled, for showListing to keep when it shows the listing from
    // scratch (an apply, its undo, back from a file), with how far down the
    // view its line starts (`offset`), and the IDs of the entries marked
    // (`marks`, see Vim.markedTexts). The listing's, also while vim is in
    // the path field.
    function listingSpot() {
        const t = editorView.textArea.text, inListing = activeView === editorView;
        const p = inListing ? vim.cursor : editorView.saved?.cursor ?? 0;
        const contentY = editorView.flickable.contentY;
        return {
            line: Txt.lineOf(t, p) - 1,
            column: Txt.column(t, p),
            contentY: contentY,
            offset: editorView.cellAt(Txt.lineStart(t, p)).y - contentY,
            marks: vim.markedTexts(inListing ? null : editorView.saved)
        };
    }

    // Asks whether to delete `lines` for good (what applying or undoing
    // them does, as Koil lists them), as they can't go to the trash (see
    // Koil.apply; not why, as each can have its own reason): `then` does
    // it, and `back` runs on Cancel, if it's given.
    function askForGood(lines, then, back) {
        let done = false;
        const one = lines.length === 1;
        confirmDialog.ask(one ? "This can't go to the trash. Permanently delete it?"
            : "These " + lines.length + " can't go to the trash. Permanently delete them?",
            lines.join("\n"), () => {
                done = true;
                then();
            }, null, () => {
                if (!done && back)
                    back();
            }, { keywords: changeKeywords, yes: "Delete Permanently", cancel: true });
    }

    // Space d: deletes the entries on the cursor's line (and the `count` - 1
    // after it), or the marked or selected ones (see Vim.linesForKey), or
    // with :rm those of its `range`, for good, not to the trash, once the
    // user says so: always, whatever the confirmChanges setting, as nothing
    // brings them back, and with y alone, not Enter. It's done then and
    // there, where they are on disk (a line that renames one too), and the
    // other changes stay pending. The listing then shows it as it does
    // what another program deleted (see syncListing), so what the user
    // edited, and its undo, stay.
    function deleteForGood(count, range) {
        const lines = range ? range.lines : vim.linesForKey(count);
        const found = JSON.parse(koil.pathsOnLines(editorView.textArea.latest.text, hiddenJson(editorView.hidden),
            JSON.stringify(lines ? lineSpans(lines) : [[range.first - 1, range.last - 1]])));
        if (found.message) {
            vim.showError(found.message);
            return;
        }
        // Koil must have the changes, which one of them may still have to
        // copy or move something from (see Koil.deleteSteps).
        if (!updateListing())
            return;
        const paths = JSON.stringify(found.paths), r = JSON.parse(koil.deleteSteps(paths));
        if (r.message) {
            vim.showError(r.message);
            return;
        }
        const n = r.steps.length;
        confirmDialog.ask("Permanently delete " + (n === 1 ? "it" : "these " + n) + "? This can't be undone.",
            r.steps.join("\n"), () => {
                usedHere();
                report(JSON.parse(koil.deleteNow(paths)));
                diskChanged = true;
                Qt.callLater(syncListing);
            }, null, null, { keywords: changeKeywords, yes: "Delete Permanently", cancel: true, noEnter: true });
    }

    // Where the words of kinds of change are in `text` (`spans`, see
    // listing::kinds), each with its kind, which colors it.
    function kindSpans(text, spans) {
        return spans.map(([start, length]) => [start, length, changeKeywords[text.slice(start, start + length)]]);
    }

    // Shows what an apply, undo or discard did, `{ ok, message, spans }`,
    // or why it failed: the words of the kinds of change an apply or undo
    // made in their colors (`spans`, see listing::kinds), as in the list
    // it asked about.
    function report(r) {
        if (r.ok)
            vim.showMessage(r.message, false, kindSpans(r.message, r.spans || []));
        else
            vim.showError(r.message);
    }

    // :set hidden, gitignore, regex, sort, sortreverse or dirsfirst. The
    // listing is read with the settings it was shown with, and then shown
    // with the new ones. In a run (a macro's gss, -c's set sort=size), vim
    // waits for it, as a step of the run (see updateInRun).
    function settingChanged() {
        if (keepsSettings)
            return;
        if (listing && vim.running) {
            vim.waiting = "Updating";
            Qt.callLater(updateInRun);
        } else if (listing) {
            Qt.callLater(useSettings);
        }
        // Even if the listing can't be read yet.
        Qt.callLater(updatePathSyntax, true);
    }

    // The update a run's setting asks for, as a step of it, so its next
    // keys have the listing sorted, and the update doesn't stop it, as it
    // did when the run's chunk ended before it (a startup's -c after the
    // layout of `set wrap`).
    function updateInRun() {
        vim.endWait(false, () => useSettings());
    }

    // Reads the listing with the settings vim has now. False if it can't be,
    // and then they wait for its errors to be fixed, but if the user stopped
    // waiting for it, those it's shown with stay: else the sort menu had the
    // one that was stopped, and its key did nothing more.
    function useSettings() {
        const used = updateListing();
        if (!used && koil.wasStopped())
            keepUsedSettings();
        return used;
    }

    // Gives vim the settings the listing is shown with back.
    function keepUsedSettings() {
        const used = JSON.parse(koil.usedSettings());
        const names = skips => skips.split(",").map(name => name.trim()).filter(name => name).join(",");
        keepsSettings = true;
        for (const name in used) {
            if (name !== "findSkip" || names(vim.findSkip) !== used.findSkip)
                vim[name] = used[name];
        }
        keepsSettings = false;
        Qt.callLater(updatePathSyntax, true);
    }

    // Whether quitting would lose something: a file's unsaved changes, or
    // the listing's changes that aren't applied (which it reads first), or
    // that Koil can't read, shown or not (see heldListing).
    function unsaved() {
        return listing ? !updateListing() || koil.hasChanges() : modified || heldListing !== null || koil.hasChanges();
    }

    // Quits Koil, every window (File > Quit), but in the web version, which
    // a page can't end (it would be left blank): there the tab's close
    // button quits, which it says. A window with unsaved changes asks about
    // them first, this one before the others, one at a time: once it's
    // closed, the quit goes on (see onClosing), so one cancelled closes no
    // window that wasn't asked about.
    function quitKoil() {
        if (web) {
            vim.showMessage("Koil runs until its tab is closed");
            return;
        }
        if (stillWaiting("quitting"))
            return;
        setQuitAsked("");
        system.callWindows(root, "setQuitAsked", "");
        askToQuit();
        if (!quitAsked)
            system.callWindows(root, "askToQuit", "");
        if (!quitAsked)
            Qt.quit();
    }

    // See `quitAsked`: `asked` is "" for not.
    function setQuitAsked(asked) {
        quitAsked = asked !== "";
    }

    // Asks about this window's unsaved changes, if it has any and no other
    // window asks, for quitKoil. `unused` is callWindows' argument, also
    // below.
    function askToQuit(unused) {
        if (quitAsked)
            return;
        autoSaveFile();
        if (!unsavedChanges)
            return;
        setQuitAsked("yes");
        system.callWindows(root, "setQuitAsked", "yes");
        quitsAfter = true;
        Qt.callLater(askToClose);
    }

    // The window a quit asked in closed: the first of the others told goes
    // on with it, once that's gone.
    function goOnQuitting(unused) {
        if (quitAsked)
            return;
        setQuitAsked("yes");
        system.callWindows(root, "setQuitAsked", "yes");
        Qt.callLater(quitKoil);
    }

    // Why Windows can't shut down (or sign out) yet, as its own screen then
    // says, or "" if it can: what the disk is changed for, or unsaved
    // changes, once autosave has saved what it can, as closing the window
    // asks about (see onClosing). native.h's askBeforeSessionEnds asks it.
    function keepsSession() {
        if (koil.waiting && koil.changesDisk)
            return "Still " + koil.waiting.toLowerCase();
        autoSaveFile();
        return unsavedChanges ? "Some changes aren't saved or applied yet" : "";
    }

    // Whether Koil waits for something (an apply; see Koil.waiting), when
    // nothing can be asked about its changes, which the status line then
    // says is why it isn't `closing`: only macOS' menu bar does anything
    // meanwhile.
    function stillWaiting(closing) {
        if (koil.waiting)
            vim.setMessage("Not " + closing + ": still " + koil.waiting.toLowerCase(), true);
        return koil.waiting !== "";
    }

    // The window's close button, or quitting, with unsaved changes: asks
    // about them as :confirm q does, and closes it once that's answered.
    // Not over a question that's open, which is answered first, nor while
    // vim waits for a shell command.
    function askToClose() {
        if (visibility === Window.Minimized)
            showNormal();
        raise();
        requestActivate();
        if (confirmDialog.opened || stillWaiting("closing"))
            return;
        if (shellRun !== null) {
            vim.setMessage("Not closing: a command is running (" + Txt.key("Esc")
                + " stops it), and there are unsaved changes", true);
            return;
        }
        help.close();
        leaveCommandWindow();
        vim.startCommand([]);
        quitCommand(false, true, false);
    }

    // Closes this window, as :q and the like quit: Koil quits with the last
    // one (Qt's quitOnLastWindowClosed). On the web, as quitKoil.
    function closeWindow() {
        if (web) {
            quitKoil();
        } else {
            closedByCommand = true;
            root.close();
        }
    }

    // :q (see Vim.quitRequested): closes the window (see closeWindow),
    // unless what's open has unsaved changes (E37), which with `confirm`
    // (:confirm q) it asks about, and `force` (:q!) drops, and with `all`
    // (:qa!) the listing's changes too. In the scratchpad opened over a
    // file, it goes back to the file first, whose unsaved changes it kept.
    // With the autoSave setting, a file's are saved first, as vim's
    // autowriteall does, unless `force` drops them.
    function quitCommand(force, confirm, all) {
        if (force && all) {
            closeWindow();
            return;
        }
        if (scratchpad && scratchFromFile)
            leaveFile(true);
        if (!force)
            autoSaveFile();
        if (force || !unsaved()) {
            // `confirm` for what's under the words' file.
            quitApp(confirm && !force);
        } else if (!listing && !modified) {
            // The listing's changes, while a file is open.
            quitApp(confirm);
        } else if (confirm) {
            if (listing)
                applyChanges(true, true);
            else
                confirmDialog.ask("Save changes to “" + fileName + "”?", "", () => save(true, true), () => quitApp(true), null,
                    { yes: "Save", no: "Don't Save" });
        } else {
            vim.showError("E37: No write since last change (add " + Txt.key("!") + " to override)");
        }
    }

    // Quits, unless a file is open while the listing has changes that
    // aren't applied, or Koil couldn't read it (see heldListing): then it
    // goes back to the listing instead (dropping the file's unsaved
    // changes), so they aren't lost, and with `confirm` (:confirm q, ZZ)
    // asks to apply them before quitting, whatever confirmChanges says, as
    // they weren't in view. From the words' file, it goes back to what that
    // was opened over first, and quits as :q does there (:confirm q, with
    // `confirm`), whose unsaved changes a :q! in the words' file didn't
    // mean.
    function quitApp(confirm) {
        if (under && !scratchpad) {
            leaveFile(true);
            quitCommand(false, confirm, false);
            return;
        }
        const unread = heldListing ? heldListing.why : "";
        if (listing || !unread && !koil.hasChanges()) {
            closeWindow();
            return;
        }
        leaveFile(true);
        if (!listing)
            return;
        if (confirm)
            applyChanges(true, true);
        else
            vim.showMessage("Not quitting: the listing " + (unread ? "can't be read (" + unread + ")" : "has changes that aren't applied"));
    }

    // File > New Window: another window, beside this one and as big,
    // listing the same dir or pattern (as on disk: the changes stay here),
    // or if none was listed, the dir of the file shown, on it, with the
    // same :set options in use (see startUp). Each is a Koil of its own
    // from then on (its listing and changes, file, scratchpad, registers,
    // :set options), but for the saved settings, which they share (see
    // changeSetting). With `dir`, listing that dir instead (recent folders
    // picked together, see recentFolders).
    function newWindow(dir) {
        if (web)
            return;
        // In the scratchpad, or the words' file, the one kept under it.
        const kept = keptFiles(), file = kept.length ? kept[kept.length - 1].path : filePath;
        const options = {};
        for (const o of vim.options) {
            if (!o.file)
                options[o.property] = vim[o.property];
        }
        // Also while what words found is listed, whose sort :set has then.
        options.sort = vim.sort;
        options.sortReverse = vim.sortReverse;
        // A recent folder, `dir`, is gone to, a visit of it (see startUp).
        system.openWindow(root, JSON.stringify(dir ? { path: dir, reveal: false, options: options, jump: true }
            : { path: listedPath || file, reveal: !listedPath && file !== "", options: options,
                commands: finds ? ["find " + finds.words] : [] }));
    }

    // Has the command line of the request `start` (see startWith) wait for
    // this window to close, if it asked to.
    function waitFor(start) {
        if (start.request)
            requests = requests.concat([{ id: start.request, print: start.print === true }]);
    }

    // The command lines that wait for this window, as it closes: with the
    // scratchpad's text, for -p.
    function answerRequests() {
        for (const r of requests)
            system.answerRequest(r.id, JSON.stringify(r.print ? { text: scratchText() } : {}));
        requests = [];
    }

    // What the command line asked of this window, the one used last
    // (`koil -e`, see System.takeRequests), as JSON (see startWith): opened
    // as "Open in Koil" does, a file's unsaved changes asked about first,
    // the text from stdin put after the scratchpad's. In a new window
    // while this one is busy: a question or a box open, a run or a wait.
    function takeRequest(json) {
        if (!dropArea.enabled || vim.running || koil.waiting) {
            system.openWindow(root, json);
            return;
        }
        const start = JSON.parse(json);
        waitFor(start);
        if (root.visibility === Window.Minimized)
            root.showNormal();
        root.raise();
        root.requestActivate();
        Qt.callLater(() => askToSave(() => showRequest(start)));
    }

    function showRequest(start) {
        const arg = start.path && reach(start.path);
        let failed = false;
        if (arg) {
            const kind = kindAt(arg);
            if (start.reveal && kind)
                showFileDir(arg, kind);
            else if (kind === "file")
                readFile(arg, "", () => {
                    failed = true;
                    showFileDir(arg, kind);
                });
            else if (kind !== null)
                openFolder(arg);
        }
        if (typeof start.text === "string")
            putInScratch(start.text, []);
        if (start.scratchpad && !scratchpad)
            openScratch();
        // +N is the file's line, not its dir's listing's.
        shown(failed && !scratchpad ? -1 : start.line, start.commands);
    }

    // File > Open… and Open Folder…: Qt's dialogs, but on the web, where
    // they're the browser's picker, whose files Koil can't read where they
    // are (Qt gives them as weblocalfile: URLs, which only its QFile reads),
    // `:e ` is typed for a path on Koil's disk (it opens a file or lists a
    // dir); files come in from the computer with File > Import.
    function openFile() {
        if (web)
            typeExCommand("e ");
        else
            openDialog.open();
    }

    // Opens the command line with `text` typed, as `:` would, out of
    // insert or visual mode first.
    function typeExCommand(text) {
        vim.startCommand([]);
        vim.openCommandLine(":", text);
        activeView.textArea.forceActiveFocus();
    }

    // Runs `open`, which shows something else in place of the file, once
    // the file's unsaved changes are saved or dropped, as the user says
    // (Cancel keeps the file open), or saved unasked with the autoSave
    // setting. At once in the listing, whose edits Koil keeps. The files
    // kept under the scratchpad or the words' file are asked about after
    // (see keptFiles), as they're left too.
    function askToSave(open) {
        askToSaveShown(() => askAboutKept(keptFiles().filter(file => file.modified), open));
    }

    // Asks about only the file shown, for what keeps those under it.
    function askToSaveShown(open) {
        // Asked only if it can't be (see autoSaveFile).
        autoSaveFile();
        if (listing || scratchpad || !modified)
            open();
        else
            askAbout(filePath, editorView.textArea.latest.text, markUnedited, open);
    }

    // Asks about each of `files` (see fileState), one after the other.
    function askAboutKept(files, open) {
        if (!files.length) {
            open();
            return;
        }
        const file = files[0];
        askAbout(file.path, file.text, () => {
            file.unedited = { text: file.text, hidden: null, ends: doc.lineEnds(file.path) };
            file.modified = false;
        }, () => askAboutKept(files.slice(1), open));
    }

    // Asks whether to save `text`, unsaved changes to the file `path`, then
    // runs `open`, unless it's cancelled; `saved` first if they were, even
    // if what's opened next can't be.
    function askAbout(path, text, saved, open) {
        confirmDialog.ask("Save changes to “" + Txt.nameOf(path) + "”?", "", () => saveText(path, text, false, () => {
            saved();
            open();
        }), open, null, { yes: "Save", no: "Don't Save" });
    }

    // Opens a file or dir dropped on the window. A file that can't be opened
    // (a picture isn't text) is shown in its dir's listing instead, on its
    // entry, and the status line says why, as at startup (see startUp).
    function openDropped(path) {
        openFileOrDir(path, () => showFileDir(path, "file"));
    }

    // Opens the file or dir `path`, as File > Open or Open Folder would;
    // `failed` as for readFile.
    function openFileOrDir(path, failed) {
        askToSave(() => {
            const kind = kindAt(path);
            if (kind === "file")
                readFile(path, "", failed);
            else if (kind !== null)
                openFolder(path);
        });
    }

    // :e path: opens the file at `path` (see Koil.fileAt), or else lists
    // the dir or pattern, read as the path field reads it, from the open
    // dir (vim's cwd), as a drop opens one: unsaved changes are asked about
    // first, unless `force` (:e!) drops them. Vim then edits the listing,
    // also from the path field, as Enter there goes to it, so a shortcut of
    // `:e ~/src<CR>` ends in the same place wherever it's run. :e alone
    // reads what's shown again: the listing (an update, which keeps its
    // edits, as Koil does), or the file, unless it has unsaved changes,
    // which :e! drops.
    function edit(path, force) {
        if (!path) {
            if (listing)
                rereadListing();
            else if (!filePath)
                vim.showError("E32: No file name");
            else if (modified && !force)
                vim.showError("E37: No write since last change (add " + Txt.key("!") + " to override)");
            else
                reloadFile();
            return;
        }
        path = reach(path);
        if (path === null)
            return;
        const at = JSON.parse(koil.fileAt(path));
        if (at.message) {
            vim.showError(at.message);
            return;
        }
        const file = at.path;
        const open = () => {
            if (file) {
                readFile(file);
            } else if (openFolder(path)) {
                // From the path field too, as Enter there does.
                activate(editorView);
            }
        };
        if (force)
            open();
        else
            askToSave(open);
    }

    // :e in the listing: updates it, then reads what's open from disk
    // again, to show what changed there, as when the watcher tells
    // (syncListing): what no watcher can (a share's folder on Linux, a
    // change a watcher missed).
    function rereadListing() {
        if (!updateListing())
            return;
        diskChanged = true;
        syncListing();
    }

    // :e in a file (and as it changed on disk, see checkFile): reads it
    // from disk again, in place of its text as one change, so the cursor
    // stays on its line, the view stays, and `u` brings back what it had.
    // The status line then says `message`, if it isn't "", or else that
    // it was read again.
    function reloadFile(message) {
        if (zip) {
            // Its top, if where it was isn't in it any more.
            const error = showZip(filePath, zip.at) && showZip(filePath, "");
            if (error)
                vim.showError(error);
            else if (message !== "")
                vim.showMessage(message ?? "“" + fileName + "” read again");
            return;
        }
        reloading = message ?? "“" + fileName + "” read again";
        const error = doc.openFile(filePath);
        reloading = null;
        if (error) {
            // Its text isn't there any more, as a file's that's gone.
            unedited = null;
            checkModified();
            vim.showError(error);
        }
    }

    // Writes `text` to the file `path` (the one shown, or the one the
    // scratchpad keeps), and once it has, runs `saved`. If something else
    // changed the file on disk since Koil read or wrote it, or the user kept
    // theirs (see checkFile), that would be lost, as Koil may not have told
    // them (it doesn't while they type), so it asks first, as vim does,
    // unless `force` is set (:w!): the file shown can be read again instead,
    // and Cancel writes nothing, and the next save asks again. A run (a
    // macro, -c) fails rather than go on typing behind a question.
    function saveText(path, text, force, saved) {
        const result = doc.saveFile(path, text, force);
        if (result === "saved")
            saved();
        if (result !== "changed")
            return;
        const name = "“" + Txt.nameOf(path) + "”";
        if (vim.running) {
            vim.showError(name + " changed on disk since Koil read it (add " + Txt.key("!") + " to save over it)");
            return;
        }
        // By this question, not checkFile's too.
        doc.changeTold(path, false);
        const shown = path === filePath;
        confirmDialog.ask(name + " changed on disk since Koil read it. Overwrite it?"
            + (shown ? " Reload reads it again instead, and `u` brings your changes back." : ""),
            "", () => saveText(path, text, true, saved), shown ? () => reloadFile() : null, null,
            { yes: "Overwrite", no: "Reload", cancel: true });
    }

    // Saves the file (vim's E32 if there's none: nothing is shown), also
    // over what something else wrote there if `force` (:w!, see saveText),
    // then quits if `quit` is set and the save worked (see quitApp, which
    // `orQuit` is passed to). In the listing, ZZ (`orQuit`) applies its
    // changes, as Space Space does, and quits; :w only updates (as Cmd+S
    // does), and :wq then quits as :q does. Nothing is written in the
    // scratchpad: there :wq and ZZ quit as :q and :confirm q do.
    function save(quit, orQuit, force) {
        if (listing || scratchpad) {
            if (quit && orQuit && listing)
                applyChanges(true);
            else if (quit)
                quitCommand(false, orQuit, false);
            else if (listing)
                updateListing();
            else
                vim.showMessage("The scratchpad isn't saved: it's kept until its window closes");
            return;
        }
        if (!filePath) {
            vim.showError("E32: No file name");
            return;
        }
        if (zip) {
            if (quit)
                quitCommand(false, orQuit, false);
            else
                vim.showError("Koil can't change what's in a zip"
                    + (zip.dir ? "" : ": " + Txt.key(":sav") + " saves this file elsewhere"));
            return;
        }
        saveText(filePath, editorView.textArea.latest.text, force === true, () => {
            markUnedited();
            if (quit)
                quitApp(orQuit);
        });
    }

    // With the autoSave setting, saves the file shown if it has unsaved
    // changes, as :w does: a moment after an edit (see autoSaveTimer), and
    // before it's left (see askToSave, showScratch, quitCommand,
    // onClosing), a shell command runs, another app opens it (Space o,
    // Space O) or the window is left for another (onActiveChanged), where
    // what's on disk would be read otherwise. Not while a box
    // has the keys (a question may be about the file, a :s's preview isn't
    // the user's text yet) or Koil waits, nor if the file changed on disk
    // since (checkFile asks about that first, and saving would lose it: see
    // Document.saveFile),
    // or it's gone from disk: only :w, or a Save asked for, makes it
    // again, as an app may have moved it. The listing is only saved by
    // applying it, and the scratchpad never is. Whatever isn't saved here
    // is still asked about.
    function autoSaveFile() {
        if (!autoSave || listing || scratchpad || !filePath || !modified || boxOpen || koil.waiting)
            return;
        if (doc.fileChange(filePath)) {
            if (!fileTimer.running)
                fileTimer.start();
            return;
        }
        if (doc.isFile(filePath) && doc.saveFile(filePath, editorView.textArea.latest.text, false) === "saved")
            markUnedited();
    }

    // autoSaveTimer's: saves the file (see autoSaveFile) once the user
    // isn't typing (in insert mode, a save waits for Esc) nor running
    // something (a macro), or a box closes, until which it checks again.
    function autoSaveLater() {
        if (!autoSave || listing || scratchpad || !modified)
            return;
        if (vim.inserting || vim.running || boxOpen || koil.waiting)
            autoSaveTimer.restart();
        else
            autoSaveFile();
    }

    // File > Save As…: Qt's dialog, but on the web (see openFile) `:sav `
    // is typed for a path on Koil's disk.
    function saveAs() {
        if (zip && zip.dir)
            saveAsPath("");
        else if (web)
            typeExCommand("sav ");
        else
            saveDialog.open();
    }

    // Saves what's shown to the file `path` and shows that in its place, as
    // Save As does: in the scratchpad, saveScratch; else over a file
    // applying copies, once the copies are made. Whoever asks for it knows
    // that it's over another, if there's one (the dialog asked, or :sav!),
    // so this doesn't ask, as :w does (see saveText).
    function saveTo(path) {
        if (scratchpad) {
            askToSave(() => saveScratch(path));
            return;
        }
        copyFirst(path, () => {
            if (doc.saveFile(path, editorView.textArea.latest.text, true) === "saved") {
                // A file of a zip's is now one on disk, whose dir `-` lists.
                if (zip) {
                    zip = null;
                    openedFrom = "";
                }
                filePath = path;
                markUnedited();
            }
        });
    }

    // :sav path (:saveas): Save As to `arg`, a path from the open dir (see
    // Koil.pathFrom), which must not be a file already, unless `force`
    // (:sav!), as in vim. Not in the listing, which applying saves.
    function saveAsPath(arg, force) {
        if (listing) {
            vim.showError("The listing is saved by applying its changes, not as a file");
            return;
        }
        if (zip && zip.dir) {
            vim.showError("Koil can't unpack a folder: open a file in it, and " + Txt.key(":sav") + " saves that");
            return;
        }
        const path = koil.pathFrom(arg);
        if (!force && doc.isFile(path)) {
            vim.showError("E13: File exists (add " + Txt.key("!") + " to override)");
            return;
        }
        saveTo(path);
    }

    // Save As in the scratchpad: writes its text to the file `path`, and
    // opens that in its place, as File > Open would, with the cursor and
    // the view where they were. The scratchpad keeps its text. Over a
    // listing Koil couldn't read, nothing can be opened (see heldListing),
    // so it stays in the scratchpad, and says so.
    function saveScratch(path) {
        // Over a file applying copies, once the copies are made.
        copyFirst(path, () => {
            if (!doc.saveNewFile(path, editorView.textArea.latest.text))
                return;
            if (heldListing) {
                vim.showMessage("Saved as “" + Txt.nameOf(path) + "”, but not opened: the listing can't be read ("
                    + heldListing.why + ")");
                return;
            }
            const cursor = vim.cursor;
            const contentY = editorView.flickable.contentY;
            readFile(path);
            if (scratchpad)
                return;
            // Before vim's cursor, which then scrolls only if it's out of view.
            const f = editorView.flickable;
            f.contentY = Math.max(0, Math.min(contentY, f.contentHeight + f.bottomMargin - f.height));
            vim.jumpTo(cursor);
        });
    }

    function loadFontFamilies() {
        if (fontFamilies.length)
            return;
        const families = system.monospaceFamilies();
        fontFamilies = families.includes(defaultFontFamily) ? families : families.concat(defaultFontFamily).sort((a, b) => a.localeCompare(b));
    }

    function zoom(step) {
        vim.fontSize = Math.max(minFontSize, Math.min(maxFontSize, vim.fontSize + step));
    }

    // Qt 6.8 and later can override the system's light or dark mode, which
    // also changes the palette, the title bar and the menus.
    function applyColorScheme() {
        // On the web, the system's is the browser's, which Qt doesn't read
        // there (see docs/ui.md, Theme and zoom).
        if (system.followBrowserColorScheme(colorScheme !== "light" && colorScheme !== "dark"))
            return;
        Application.styleHints.colorScheme = colorScheme === "light" ? Qt.ColorScheme.Light : colorScheme === "dark" ? Qt.ColorScheme.Dark : Qt.ColorScheme.Unknown;
    }

    // The theme is the app's, so every window takes it (see
    // takeColorScheme). Not while the window opens, as its Settings reads
    // the saved one, which would undo another window's :set theme.
    onColorSchemeChanged: {
        if (!hasColorScheme)
            return;
        applyColorScheme();
        system.callWindows(root, "takeColorScheme", colorScheme);
    }

    // Has this window's :set theme be `scheme`, another window's: the theme
    // is the app's, so it's the one set last, in any window (a :set, the
    // saved one changed), until Koil quits, not until the window closes as
    // other options; one that's the same changes nothing, which ends the
    // calls.
    function takeColorScheme(scheme) {
        vim.colorScheme = scheme;
    }

    // Has the window that calls it (see callWindows) take the theme in use
    // (see takeColorScheme): one that opens, which starts with the saved
    // one. `unused` is callWindows' argument, without which it wouldn't
    // find the function.
    function shareColorScheme(unused) {
        system.callWindows(root, "takeColorScheme", colorScheme);
    }

    // Saves a setting and uses it now, in every window: one of
    // vimSettings or showOwnShortcuts; or startDir, which only the next
    // start uses, or shortcuts (as JSON, see saveShortcuts). The other
    // windows are told (see takeSetting), as each has its own Settings,
    // which reads the saved ones only as it starts.
    function changeSetting(name, value) {
        useSetting(name, value);
        system.callWindows(root, "takeSetting", JSON.stringify({ name: name, value: value }));
    }

    // A setting another window changed (see changeSetting), as JSON:
    // `{ name, value }`.
    function takeSetting(json) {
        const s = JSON.parse(json);
        useSetting(s.name, s.value);
    }

    // Saves and uses a setting in this window (see changeSetting).
    function useSetting(name, value) {
        if (vimSettings.includes(name))
            vim[name] = value;
        else if (name !== "startDir" && name !== "shortcuts" && name !== "explorerShortcut")
            root[name] = value;
        settings[name] = value;
    }

    // The saved settings as :settings changes them (see
    // Vim.savedSettings): vim's (vimSettings) and the Settings window's
    // others, but the shortcuts, which their window changes.
    QtObject {
        id: savedOptions

        function saves(property) {
            return root.vimSettings.includes(property);
        }
        function moreOptions() {
            return [{ name: "startdir", property: "startDir", default: settingsWindow.defaults().startDir, blank: "~" }];
        }
        function value(property) {
            return settings[property];
        }
        function change(property, value) {
            root.changeSetting(property, value);
        }
        function defaultOf(property) {
            return settingsWindow.defaults()[property];
        }
    }

    // The shortcuts saved as `json` (see shortcuts), leaving out what isn't
    // one, as the settings can be edited by hand.
    function readShortcuts(json) {
        let list;
        try {
            list = JSON.parse(json);
        } catch (e) {
            return [];
        }
        return Array.isArray(list) ? list.filter(s => s && typeof s.macro === "string").map(s => ({
            name: typeof s.name === "string" ? s.name : "",
            keys: typeof s.keys === "string" ? s.keys : "",
            macro: s.macro,
            normal: s.normal !== false,
            visual: s.visual === true,
            enabled: s.enabled !== false
        })) : [];
    }

    // Saves the shortcuts, which vim then runs, in every window.
    function saveShortcuts(list) {
        changeSetting("shortcuts", JSON.stringify(list));
    }

    // A shortcut as vim has it (see Vim.shortcuts).
    function vimShortcut(s) {
        return {
            keys: s.keys,
            macro: s.macro,
            label: s.keys ? vim.keysName(s.keys) : s.name || qsTr("Shortcut"),
            normal: s.normal,
            visual: s.visual
        };
    }

    // A click in the shortcuts' list: runs the shortcut in the editor vim
    // edits, as its keys would (see Vim.runShortcut), or one of Koil's own
    // (`own`, of ownShortcuts) as if they were typed in normal mode, unless
    // a box over it has the keys or vim waits for a shell command.
    function runShortcut(s, own) {
        requestActivate();
        if (boxOpen || askingConflicts)
            return;
        activeView.textArea.forceActiveFocus();
        if (own)
            vim.startCommand(vim.macroKeys(s.keys));
        else
            vim.runShortcut(vimShortcut(s));
    }

    // The mouse's back (`key` "[") or forward ("]") button, or a
    // keyboard's Back or Forward key: the key, typed in normal mode (out
    // of insert or visual mode first), where it does something (not `]` in
    // a file), as a shortcut of Koil's is run from the list (see
    // runShortcut). Not while a box has the keys or something runs, when
    // keys do nothing.
    function stepButton(key) {
        if (boxOpen || askingConflicts || vim.running || vim.waiting || !commandHere(key))
            return;
        activeView.textArea.forceActiveFocus();
        vim.startCommand([key]);
    }

    // Whether Koil's own `keys` (ownShortcuts') do something where vim is
    // now, in normal mode: they're one of commandKeys, or their start (gs).
    function commandHere(keys) {
        const ks = vim.macroKeys(keys);
        return Object.keys(vim.commandKeys).some(k => {
            const own = vim.macroKeys(k);
            return ks.length <= own.length && ks.every((t, i) => t === own[i]);
        });
    }

    // A shortcut's keys in parts, the names of keys apart (see
    // Vim.keyParts), one by one (Vim.macroKeys), and as Koil shows them
    // (Vim.keysName).
    function keyParts(text) {
        return vim.keyParts(text);
    }
    function keyTokens(text) {
        return vim.macroKeys(text);
    }
    function keysName(text) {
        return vim.keysName(text);
    }

    // A key typed in the shortcuts' window, as vim names it (see
    // Vim.tokenFor), or null.
    function keyToken(event) {
        return vim.tokenFor(event);
    }

    // What of vim's own keys a shortcut's take the place of (see
    // Vim.vimCommandIn).
    function vimCommandIn(text, visual) {
        return vim.vimCommandIn(text, visual);
    }

    // The macros recorded, which a shortcut can run (see Vim.macroList).
    function macroList() {
        return vim.macroList();
    }

    // The help on `topic` in a window of its own, for a window that has
    // no `:` to type :h in (Settings, Shortcuts): a `:h topic` in their
    // texts is a link that asks for it (see CodeLabel's links).
    function openHelp(topic) {
        helpWindow.open(topic);
    }

    // The shortcuts' window, and Settings. After a key (Space q, Space ,),
    // once it's up (or a moment later, if the keys came from a macro):
    // opened while it's down, its release goes to the window, and macOS's
    // text input, which watches a held key for its accent menu, logs
    // warnings ("TSMSendMessageToUIServer: … FAILED").
    function openShortcuts(afterKey) {
        openWindow(shortcutsWindow, afterKey);
    }

    function openSettings(afterKey) {
        openWindow(settingsWindow, afterKey);
    }

    function openWindow(window, afterKey) {
        windowAfterKey.stop();
        if (afterKey) {
            windowAfterKey.window = window;
            windowAfterKey.restart();
        } else {
            window.open();
        }
    }

    // A key let go in the editor: the window that waits for it, if one
    // does (see openShortcuts).
    function keyReleased() {
        if (windowAfterKey.running) {
            windowAfterKey.stop();
            Qt.callLater(openWindow, windowAfterKey.window, false);
        }
    }

    // The saved settings, which Koil starts with. The Settings window shows
    // and changes them (along with the ones in use), as :settings does (see
    // savedOptions); the zoom and :set change only the ones in use, until
    // Koil quits, and Cmd+0 or :set fs& goes back to the saved ones.
    Settings {
        id: settings

        // Once one of these isn't saved yet (a new version's), Qt saves them
        // all, but as they are when it finds that, while it's still loading
        // them: those after it here were reset, the shortcuts among them.
        // Any one's change has it take them all again, as they are now.
        Component.onCompleted: startDirChanged()

        property int fontSize: root.defaultFontSize
        property string fontFamily: root.defaultFontFamily
        property string colorScheme: "system"
        property string confirmChanges: "always"
        property bool number: true
        property bool relativeNumber: false
        // Whether files and the scratchpad are colored (:set syntax).
        property bool syntax: true
        // Whether long lines wrap (:set wrap).
        property bool wrap: false
        // Whether the selection shows its spaces, tabs and line breaks in
        // visual mode (:set visualwhitespace).
        property bool visualWhitespace: true
        // Whether the listing has its dirs before its files, else sorted
        // with them (:set dirsfirst).
        property bool dirsFirst: true
        // The names find leaves out, between commas (:set findskip).
        property string findSkip: ""
        // The shell :! runs commands in: a path, or a name on the PATH;
        // empty for the system's (root.systemShell).
        property string shell: ""
        // Whether :! commands get the environment the user's shell sets
        // up (root.shellEnvironment), off at first, as reading it runs
        // their rc file.
        property bool shellEnvironment: false
        // Whether :! commands write to a terminal of Koil's
        // (root.shellTerminal).
        property bool shellTerminal: true
        // Whether files are saved after each edit (:set autosave).
        property bool autoSave: false
        // Whether typing a bracket or quote puts in what closes it
        // (:set autopairs).
        property bool autoPairs: true
        // Whether a new line starts with the indent of the one above it
        // (:set autoindent).
        property bool autoIndent: true
        // Whether misspelled words are underlined (:set spell), in code
        // also those of its names and strings (:set spellcode), and in the
        // listing the names' (:set spellnames).
        property bool spell: false
        property bool spellCode: true
        property bool spellNames: false
        // The dir Koil lists when no path is given (see Document.startDir),
        // read only at startup; empty for the home dir.
        property string startDir: ""
        // The user's shortcuts, as JSON (see root.shortcuts).
        property string shortcuts: "[]"
        // Whether their list shows Koil's own too (root.showOwnShortcuts).
        property bool showOwnShortcuts: false
        // How much of the window's width the preview pane takes, in
        // percent (:set previewwidth), as its edge was last dragged to.
        property real previewWidth: root.defaultPreviewWidth
        // Which app Space P tries first on Windows (:set previewer):
        // "auto" (QuickLook if it's running, else Peek if it's on, else
        // QuickLook, see system.rs's `peek_first`), "peek"
        // or "quicklook".
        property string previewer: "auto"
        // The shortcut that opens what's selected in Explorer, on Windows,
        // on or off, which isn't saved here: Windows' registry says it (see
        // Document.explorerShortcut).
        property string explorerShortcut: "Ctrl+Shift+K"
    }

    Theme {
        id: theme

        palette: editorView.textArea.palette
        font: editorView.textArea.font
        zoom: vim.fontSize / root.defaultFontSize
    }

    System {
        id: system

        onOpenFailed: message => vim.showError(message)
        onShellDone: result => root.shellDone(JSON.parse(result))
        onShellOutput: output => root.shellOutput(JSON.parse(output))
        // The web's (see readWebClipboard and watchWebStorage).
        onClipboardRead: (text, error) => vim.clipboardReady(text, error)
        onStorageFailed: why => vim.showError(why)
    }

    // -p on the command line prints the scratchpad's text as Koil quits,
    // however it does (:q, Cmd+Q, the window closed): the first window's,
    // once (see onClosing). And the autoSave setting saves the file.
    Connections {
        target: Qt.application

        function onAboutToQuit() {
            // As it closes (see onClosing), if it didn't.
            if (!root.closedByCommand)
                root.autoSaveFile();
            if (root.commandLine)
                doc.printScratchpad(root.scratchText());
        }
    }

    Document {
        id: doc

        onImported: result => root.imported(JSON.parse(result))
        // The web's (see watchWebDrops).
        onWebDragChanged: on => root.webDragging = on
        onFilesDropped: error => root.webDropped(error)
        onLoaded: (path, text) => root.loadFile(text, path)
        onFailed: message => vim.showError(message)
        onFileChanged: {
            if (!fileTimer.running)
                fileTimer.start();
        }
        // Finder's Open With on macOS (see watchFileOpens): opened as if
        // dropped on the window, and likewise not while a dialog is open.
        // Later, so Finder isn't kept waiting.
        onFileOpened: path => {
            if (dropArea.enabled)
                Qt.callLater(root.openDropped, path);
        }
        // "Open in Koil" in Finder (see watchFinderService): Koil comes to
        // the front (macOS has launched it if it wasn't running), and opens
        // the folder as if it was dropped, or a file's, on its entry, unless
        // a dialog is open.
        onFolderRequested: (path, file) => {
            if (root.visibility === Window.Minimized)
                root.showNormal();
            root.raise();
            root.requestActivate();
            if (!dropArea.enabled)
                return;
            if (file)
                Qt.callLater(() => root.askToSave(() => root.showFileDir(path, root.kindAt(path))));
            else
                Qt.callLater(root.openDropped, path);
        }
        Component.onCompleted: {
            watchFileOpens();
            watchFinderService();
        }
    }

    Koil {
        id: koil

        showHidden: vim.showHidden
        gitignore: vim.gitignore
        regex: vim.regex
        sort: vim.sort
        sortReverse: vim.sortReverse
        findSort: vim.findSort
        findSortReverse: vim.findSortReverse
        findSkip: vim.findSkip
        dirsFirst: vim.dirsFirst

        onFound: (dir, words, found) => root.showFound(dir, words, found)
        onFindIndexed: root.findAgain()
        onSkipsFound: skips => settingsWindow.showSkips(JSON.parse(skips))
        onChangedOnDisk: root.diskChanged = true
        onSynced: root.syncDone()
        onPreviewRead: (path, preview) => root.previewRead(path, preview)
        onInfoRead: (path, info) => root.infoRead(path, info)
        onPastedLooked: (ids, looks) => root.scratchLooked(ids, looks)
        onChecked: found => root.listingChecked(found)
        onPathColored: (line, syntax) => {
            if (root.listing && line === root.pathLine)
                root.pathSyntax = JSON.parse(syntax);
        }
    }

    // Says what words being typed find is looked for, once what they found
    // hasn't shown for a while (see previewFind): from the first key whose
    // finds didn't show, so it's said while more keys come, where each key
    // put it off, and the finds of the words before showed, saying nothing.
    Timer {
        id: findTimer

        interval: 300
        onTriggered: root.sayFinding()
    }

    // Shows what a command writes as it comes, once it ran a while (see
    // showLive).
    Timer {
        id: liveTimer

        interval: root.liveDelay
        onTriggered: root.showLive()
    }

    // Syncs the listing a moment after something changed on disk (once for
    // a burst of changes; see scheduleSync).
    Timer {
        id: syncTimer

        onTriggered: root.syncRead ? root.showSynced() : root.syncListing()
    }

    // Checks the file shown a moment after it changed on disk (once for a
    // burst of changes), and again until the user isn't halfway through
    // something (see checkFile).
    Timer {
        id: fileTimer

        interval: 100
        onTriggered: root.checkFile(false)
    }

    // Saves the file a second after its last edit, with the autoSave
    // setting, or once the user is done typing (see autoSaveLater).
    Timer {
        id: autoSaveTimer

        interval: 1000
        onTriggered: root.autoSaveLater()
    }

    // Polls the dirs' sizes being counted (see pollSizes), and waits to
    // sort the listing by them.
    Timer {
        id: sizeTimer

        interval: 300
        repeat: true
        running: root.listing && (root.counting || root.sortedCounting)
        onTriggered: root.pollSizes()
    }

    // Shows the entry the cursor stopped on in the preview pane (see
    // followPreview).
    Timer {
        id: previewTimer

        interval: 50
        onTriggered: root.showPreview()
    }

    // The preview pane shows nothing while what it waits for takes a while
    // to read (a share slow to answer), rather than another entry.
    Timer {
        id: previewLoadTimer

        interval: 300
        onTriggered: previewPane.show({ path: root.previewRequest })
    }

    // Shows K's dir's size as it's counted (see refreshInfo).
    Timer {
        id: infoTimer

        interval: 300
        repeat: true
        onTriggered: root.refreshInfo()
    }

    // The dots after a size being counted come and go, in the listing's
    // notes and K's box alike, so a count that finds nothing new for a
    // while (a dir of 100,000 files is read at once) still shows it's on.
    Timer {
        id: dotsTimer

        interval: 300
        repeat: true
        running: root.listing && root.counting || infoTimer.running || root.findingSaid !== ""
        onTriggered: {
            root.infoDots = root.infoDots % 3 + 1;
            if (root.findingSaid)
                root.sayFinding();
        }
    }

    // Has the times after the lines say how long ago they were as time
    // goes on (see refreshTimes), while the listing shows them. It checks
    // the clock rather than waiting till they change, as a timer doesn't
    // count the time the computer sleeps.
    Timer {
        id: timesTimer

        interval: 5000
        repeat: true
        running: root.listing && root.timesDue > 0
        onTriggered: root.refreshTimes()
    }

    // Has the status line say how far an apply is, or an undo or a create
    // (see Koil.progress), and that it's stopping, once Esc said so.
    Timer {
        id: progressTimer

        interval: 100
        repeat: true
        running: koil.waiting !== "" && koil.changesDisk
        onTriggered: root.progress = JSON.parse(koil.progress())
        onRunningChanged: {
            if (!running)
                root.progress = null;
        }
    }

    // Checks the listing for problems once typing stops for a moment.
    Timer {
        id: checkTimer

        interval: 200
        // Not while Koil waits (see Koil.waiting): the text may be of a
        // listing it has left. In a long one, with its pending lines, which
        // weren't found at each edit.
        onTriggered: {
            if (koil.waiting) {
                restart();
                return;
            }
            root.checkListing();
            if (root.pendingLate)
                root.updatePendingLines();
        }
    }

    Vim {
        id: vim

        isMac: root.isMac
        editor: root.activeView.textArea
        flickable: root.activeView.flickable
        singleLine: root.activeView === pathView
        commandWindow: root.activeView === commandView ? root.commandWindowKind : ""
        // Tab while typing in the path field completes the dir being
        // written (see Koil.complete).
        completer: root.listing && root.activeView === pathView && !root.findIn ? (line, cursor) => JSON.parse(koil.complete(line, cursor, false)) : null
        // Of words to find, it lists what they find, as Enter.
        tabIsKey: root.activeView === pathView && root.findIn !== ""
        finds: root.finds !== null
        // And :e's path, files too, from anywhere, and :!'s, in its shell.
        pathCompleter: (line, cursor) => JSON.parse(koil.complete(line, cursor, true))
        shellCompleter: command => JSON.parse(koil.completeShell(command, vim.shell || root.systemShell,
            root.shellEnvironment))
        // Ctrl-N and Ctrl-P complete words from the other buffers too, after
        // this one's (see Word completion): the path field or the editor,
        // whichever vim isn't in, then the scratchpad if it isn't shown, or
        // the file it was opened over.
        wordSources: () => [(root.activeView === pathView ? editorView : pathView).textArea.latest?.text ?? "",
            root.scratchpad ? root.scratchFromFile?.text ?? "" : root.scratchText()]
        lineHistory: root.findIn ? root.findHistory : root.pathHistory
        linePrefixes: (root.listing || root.zip !== null && root.zip.dir) && root.activeView === editorView
        // What's in a zip can't be changed, but for what's written in the
        // command-line window over it.
        locked: root.zip && root.activeView === editorView ? "it's in a zip" : ""
        scratchpad: root.scratchpad
        bangEntries: root.listing || root.zip !== null && root.zip.dir ? "%" : root.scratchpad ? "<cfile>" : ""
        clipboard: system
        clipboardFiles: () => root.copiedFiles()
        moveLines: root.listing ? r => root.movedHere(r) : null
        regexEngine: system
        fileName: root.listing ? root.listedPath : root.filePath
        lineHeight: editorView.lineHeight
        charWidth: editorView.charWidth
        textTop: root.activeView.textTop
        number: settings.number
        defaultNumber: settings.number
        relativeNumber: settings.relativeNumber
        defaultRelativeNumber: settings.relativeNumber
        syntax: settings.syntax
        defaultSyntax: settings.syntax
        wrap: settings.wrap
        defaultWrap: settings.wrap
        visualWhitespace: settings.visualWhitespace
        defaultVisualWhitespace: settings.visualWhitespace
        dirsFirst: settings.dirsFirst
        defaultDirsFirst: settings.dirsFirst
        findSkip: settings.findSkip
        defaultFindSkip: settings.findSkip
        autoSave: settings.autoSave
        defaultAutoSave: settings.autoSave
        autoPairs: settings.autoPairs
        defaultAutoPairs: settings.autoPairs
        autoIndent: settings.autoIndent
        defaultAutoIndent: settings.autoIndent
        spell: settings.spell
        defaultSpell: settings.spell
        spellCode: settings.spellCode
        defaultSpellCode: settings.spellCode
        spellNames: settings.spellNames
        defaultSpellNames: settings.spellNames
        nextMisspelled: (t, at, back) => root.nextMisspelled(t, at, back)
        fontSize: settings.fontSize
        defaultFontSize: settings.fontSize
        minFontSize: root.minFontSize
        maxFontSize: root.maxFontSize
        previewWidth: settings.previewWidth
        defaultPreviewWidth: settings.previewWidth
        minPreviewWidth: root.minPreviewWidth
        maxPreviewWidth: root.maxPreviewWidth
        fontFamily: settings.fontFamily
        defaultFontFamily: settings.fontFamily
        fontFamilies: root.fontFamilies
        shell: settings.shell
        defaultShell: settings.shell
        systemShell: root.systemShell
        colorScheme: settings.colorScheme
        defaultColorScheme: settings.colorScheme
        confirmChanges: settings.confirmChanges
        defaultConfirmChanges: settings.confirmChanges
        shellEnvironment: settings.shellEnvironment
        defaultShellEnvironment: settings.shellEnvironment
        // The shell environment only on macOS, as in the Settings window.
        hasShellEnvironment: root.macApp
        shellTerminal: settings.shellTerminal
        defaultShellTerminal: settings.shellTerminal
        hasShellTerminal: root.hasShellTerminal
        previewer: settings.previewer
        defaultPreviewer: settings.previewer
        hasPreviewer: root.hasPreviewer
        // "!, what the last shell command wrote.
        lastOutput: () => JSON.parse(system.lastOutput())
        // In the path field, Shift+Enter updates like Enter but stays
        // there; in the listing it's vim's Enter. None in the command-line
        // window, whose Enter is its own.
        keyFilter: root.hasQuickLook ? tok => root.quickLookKey(tok) : null
        commandKeys: root.activeView === commandView ? ({}) : root.listing ? Object.assign({
            "  ": "apply",
            " a": "applyAsking",
            " u": "undoApply",
            " r": "reveal",
            " o": "openInApp",
            " O": "openWith",
            " q": "shortcuts",
            " ,": "settings",
            " j": "recent",
            " f": "find",
            " F": "findHome",
            "K": "info",
            "-": "parent",
            "g-": "folder",
            "[": "goBack",
            "]": "goForward",
            "<CR>": root.activeView === pathView ? "openPath" : "open",
            "<Tab>": "switch",
            "g.": "hidden",
            "gi": "gitignore",
            "gr": "regex",
            "_": "scratch",
            "!": "shell"
        }, root.sortKeys, root.activeView === pathView ? {
            "<S-CR>": "update"
        } : {
            " d": "deleteForGood"
        }, root.activeView === pathView && root.findIn ? {
            "<Esc>": "cancelFind"
        } : {}, root.web ? {
            " i": "importFiles",
            " I": "importFolder",
            " e": "export"
        } : {
            " p": "preview"
        }, root.hasQuickLook ? {
            " P": "quickLook"
        } : {}) : Object.assign({
            "  ": "save",
            " q": "shortcuts",
            " ,": "settings",
            " j": "recent",
            " f": "find",
            " F": "findHome",
            "!": "shell"
        }, root.filePath ? {
            " r": "reveal",
            " o": "openInApp",
            " O": "openWith",
            "K": "info",
            "-": "back",
            "g-": "folder",
            "[": "leave",
            "_": "scratch"
        } : {}, root.zip && root.zip.dir ? {
            "<CR>": "open"
        } : {}, root.filePath && root.hasQuickLook ? {
            " P": "quickLook"
        } : {}, root.filePath && root.web ? {
            " e": "export"
        } : {}, !root.filePath && root.scratchpad ? {
            " r": "reveal",
            " o": "openInApp",
            " O": "openWith",
            "K": "info",
            "-": "back",
            "g-": "folder",
            "[": "leave",
            "<CR>": "open",
            "_": "scratch"
        } : {}, !root.filePath && root.scratchpad && !root.web ? {
            " p": "preview"
        } : {}, !root.filePath && root.scratchpad && root.hasQuickLook ? {
            " P": "quickLook"
        } : {})
        // With a selection too, so the list can run a shortcut on it.
        visualCommandKeys: Object.assign({
            " q": "shortcuts"
        }, root.listing && root.activeView === editorView ? {
            " d": "deleteForGood"
        } : {})
        // So Space u in a file says it does nothing there.
        ownKeys: root.ownShortcuts.map(s => s.keys)
        savedSettings: savedOptions
        // The user's, which are on and have keys, everywhere.
        shortcuts: root.shortcuts.filter(s => s.enabled && s.keys && s.macro).map(root.vimShortcut)
        // What Tab completes after :h.
        helpTopics: help.topics

        onFontFamiliesNeeded: root.loadFontFamilies()
        onWriteRequested: (quit, confirm, force) => {
            root.quitsAfter = false;
            root.save(quit, confirm, force);
        }
        // A command's own quit, not one that asked here before.
        onQuitRequested: (force, confirm, all) => {
            root.quitsAfter = false;
            root.quitCommand(force, confirm, all);
        }
        onKeyCommand: (name, count, arg, range) => root.runKeyCommand(name, count, arg, range)
        onLinkRequested: (at, text, external) => root.openLink(at, text, external)
        onSpellingRequested: (keys, count) => root.spell(keys, count)
        // Words, or one regular expression, which can have spaces.
        onWordsRequested: (words, how) => root.changeWords(/^\/.*\/$/.test(words.trim()) ? [words.trim()]
            : words.trim().split(/\s+/), how)
        onWordsFileRequested: root.openWords()
        onEditRequested: (path, force) => root.edit(path, force)
        onSaveAsRequested: (path, force) => root.saveAsPath(path, force)
        onEmptyTrashRequested: root.emptyTrash()
        onSkipsRequested: root.listSkips()
        // On the web, `"+` and `"*` wait for the browser's clipboard (see
        // Vim.asyncClipboard).
        asyncClipboard: root.web
        inBrowser: root.web
        onClipboardWanted: system.readWebClipboard()
        onShellRequested: (command, range, scratchpad) => root.runShell(command, range, scratchpad)
        onScratchRequested: {
            if (!root.scratchpad)
                root.openScratch();
        }
        onScratchPutRequested: (text, entries) => root.putInScratch(text, entries)
        onStopRequested: system.stopShell()
        onNothingToUndo: {
            if (root.listing && root.activeView === editorView)
                root.undoLast();
        }
        // K's box follows the cursor, and Esc closes it; so does Quick
        // Look's panel, and the preview pane, which stays.
        onCursorChanged: {
            if (infoBox.shown || root.previewShown || system.quickLookShown())
                Qt.callLater(root.followCursor);
        }
        onHighlightsCleared: {
            root.closeInfo();
            system.closeQuickLook();
        }
        // An entry yanked or marked is something done in its dir, which [
        // and ] then stop at (see usedHere). Not the marks a visit gets
        // back as [ or ] shows it, before it's the one shown.
        onYankedChanged: {
            if (vim.yanked && root.listing && root.activeView === editorView)
                root.usedHere();
        }
        onMarkedChanged: {
            if (vim.marked.length && root.listing && root.activeView === editorView && !root.stepping)
                root.usedHere();
        }
        onShowHiddenChanged: root.settingChanged()
        onGitignoreChanged: root.settingChanged()
        onRegexChanged: root.settingChanged()
        onSortChanged: root.settingChanged()
        onSortReverseChanged: root.settingChanged()
        // Not as they're put back, once something else is listed.
        onFindSortChanged: if (root.finds) root.settingChanged()
        onFindSortReverseChanged: if (root.finds) root.settingChanged()
        onFindSkipChanged: {
            if (root.finds)
                root.settingChanged();
            else if (root.found || root.findRequest)
                Qt.callLater(root.previewFind); // once koil has it
        }
        onModeChanged: if (root.findIn) Qt.callLater(root.dropEmptyFind)
        onDirsFirstChanged: root.settingChanged()
        // The text without the preview can change while the editor's
        // doesn't (the find bar's Replace from its replace field).
        onSubstitutionChanged: Qt.callLater(root.checkModified)
        hasFileFormat: root.filePath !== "" && !root.listing && !root.scratchpad
        onFileFormatChanged: root.setLineEnds()
        onHelpRequested: topic => {
            if (!help.show(topic))
                vim.showError("E149: Sorry, no help for " + topic);
        }
        onRegistersRequested: names => root.showRegisters(names)
        onCommandWindowRequested: (kind, text, cursor) => root.openCommandWindow(kind, text, cursor)
        onCommandWindowDone: (line, how) => root.closeCommandWindow(line, how)
    }

    // Behind the path field and the space under it, as behind the text.
    Rectangle {
        anchors.fill: parent
        color: (editorView.textArea.background as Rectangle).color
    }

    // Over the listing, a field with the path of what's listed, which vim
    // edits like the listing (Tab goes from one to the other, Enter opens
    // the path, and Shift+Enter opens it but stays in the field), and
    // Koil's options beside it, which g., gi and gr toggle too, and the
    // sort menu's button (gs).
    Rectangle {
        id: pathBar

        visible: root.listing
        x: 8 * theme.zoom
        y: 6 * theme.zoom
        width: parent.width - 2 * x
        height: pathView.height + 6 * theme.zoom
        radius: 3 * theme.zoom
        color: theme.field
        border.color: pathView.textArea.activeFocus ? theme.accent : theme.dark ? "transparent" : "#cecece"

        // Where the words in the field are looked for, while it has those:
        // the dir's name, its path in a tip (and the window's title), as
        // the path took the words' room.
        Text {
            id: findLabel

            visible: root.findIn !== ""
            anchors.left: parent.left
            anchors.leftMargin: 8 * theme.zoom
            anchors.verticalCenter: parent.verticalCenter
            // Not 0 while hidden (pathView then isn't beside it): coming
            // from 0, the elided text's width was a binding loop.
            width: Math.min(implicitWidth, pathBar.width / 3)
            text: qsTr("Find in %1:").arg(root.dirName(root.findIn))
            textFormat: Text.PlainText
            elide: Text.ElideMiddle
            font: theme.font
            color: theme.dim

            HoverHandler {
                id: findLabelHover
            }
            // Under the bar, level with the option buttons' tips (they're
            // 22 tall, centered as the label is); none for `~` or `/`,
            // which the label has whole.
            Tip {
                theme: theme
                visible: findLabelHover.hovered && findLabel.visible && root.dirName(root.findIn) !== root.findIn
                text: root.findIn
                plain: true
                y: Math.round((findLabel.height + 22 * theme.zoom) / 2 + 6 * theme.zoom)
            }
        }

        Editor {
            id: pathView

            anchors.left: findLabel.visible ? findLabel.right : parent.left
            anchors.right: options.left
            anchors.leftMargin: 1
            anchors.rightMargin: 4 * theme.zoom
            anchors.verticalCenter: parent.verticalCenter
            height: lineHeight
            pathField: true
            vim: vim
            findBar: findBar
            theme: theme
            system: system
            pathSyntax: root.pathSyntax
            problems: root.pathProblems
            copyElsewhere: root.copySelected
            onActivated: root.activate(pathView)
            onKeyReleased: root.keyReleased()
            onEdited: {
                root.pathProblems = [];
                root.findRefused = "";
                root.updatePathSyntax();
                if (root.findIn)
                    Qt.callLater(root.previewFind);
            }
        }


        Row {
            id: options

            anchors.right: parent.right
            anchors.rightMargin: 3 * theme.zoom
            anchors.verticalCenter: parent.verticalCenter
            spacing: 1 * theme.zoom

            IconButton {
                theme: theme
                iconPath: "M11 6.75 A4.25 4.25 0 1 0 2.5 6.75 A4.25 4.25 0 1 0 11 6.75 Z M9.8 9.8 L13.8 13.8"
                checkable: true
                checked: root.findIn !== ""
                tip: qsTr("Find by Words")
                shortcuts: ["Space f"]
                onToggled: checked ? root.startFind(false) : root.leaveFind()
            }
            IconButton {
                theme: theme
                iconPath: "M1.5 8 C3.5 4.8 5.6 3.5 8 3.5 C10.4 3.5 12.5 4.8 14.5 8 C12.5 11.2 10.4 12.5 8 12.5 C5.6 12.5 3.5 11.2 1.5 8 Z M6 8 A2 2 0 1 0 10 8 A2 2 0 1 0 6 8 Z"
                checkable: true
                checked: vim.showHidden
                tip: qsTr("Show Hidden Entries")
                shortcuts: ["g."]
                onToggled: vim.showHidden = checked
            }
            IconButton {
                theme: theme
                iconPath: "M2 3.5 H14 L9.5 8.5 V13 L6.5 11.5 V8.5 Z"
                checkable: true
                checked: vim.gitignore
                tip: qsTr("Hide Ignored Entries")
                shortcuts: ["gi"]
                onToggled: vim.gitignore = checked
            }
            IconButton {
                theme: theme
                label: ".*"
                checkable: true
                // Words to find aren't read as one, but can be made one.
                checked: vim.regex && !root.findIn
                tip: qsTr("Use Regular Expression")
                shortcuts: ["gr"]
                onToggled: root.toggleRegex()
            }
            // Checked while the listing isn't sorted as by default.
            IconButton {
                id: sortButton

                theme: theme
                iconPath: "M2 4 H14 M2 8 H10 M2 12 H6"
                checked: root.sortedBy !== (root.finds ? "match" : "name") || root.sortedReverse
                tip: qsTr("Sort")
                shortcuts: ["gs"]
                onClicked: root.toggleSortMenu()
            }
        }
    }

    // Over what a zip has, where it is, where the listing has its path
    // field: not one to edit, as koil opens no path in a zip.
    Rectangle {
        id: zipBar

        visible: root.zip !== null
        x: pathBar.x
        y: pathBar.y
        width: pathBar.width
        height: pathBar.height
        radius: pathBar.radius
        color: theme.field
        border.color: pathBar.border.color

        Text {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.leftMargin: 8 * theme.zoom
            anchors.rightMargin: 8 * theme.zoom
            anchors.verticalCenter: parent.verticalCenter
            text: root.zip ? root.zip.shown : ""
            textFormat: Text.PlainText
            // Its end says where it is.
            elide: Text.ElideLeft
            font: theme.font
            color: theme.directory
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
    }

    // What gs and a key sort by, under the sort button, while gs waits for
    // the key (the button types gs too). A click on one sorts by it.
    SortMenu {
        id: sortMenu

        theme: theme
        sorts: root.sorts
        sort: root.sortedBy
        reverse: root.sortedReverse
        visible: root.listing && /gs$/.test(vim.pendingKeys)
        anchor: sortButton
        onPicked: key => vim.startCommand(["g", "s", key])
    }

    Editor {
        id: editorView

        anchors.top: root.listing ? pathBar.bottom : root.zip ? zipBar.bottom : parent.top
        // A line's height between the field and the listing's first line.
        anchors.topMargin: root.listing || root.zip ? lineHeight - textArea.topPadding : 0
        anchors.left: parent.left
        anchors.right: root.previewShown ? previewPane.left : parent.right
        anchors.bottom: parent.bottom
        vim: vim
        findBar: findBar
        theme: theme
        system: system
        // A folder in a zip looks like one, and a file in it is colored by
        // its own name.
        listing: root.listing || root.zip !== null && root.zip.dir
        filePath: root.zip ? root.zip.dir ? "" : root.zip.at : root.filePath
        iconColors: root.iconColors
        pendingIconColor: root.pendingIconColor
        pendingLines: root.pendingLines
        executableLines: root.executableLines
        entryLines: root.entryLines
        problems: root.problems
        // An ID as the path it stands for, so the hover says whose it is.
        // An entry in a zip hides its path, after "zip:" (listing::IN_ZIP).
        describeHidden: text => koil.idPath(text) || text.replace(/^zip:/, "")
        infos: root.listing ? root.infos : root.scratchpad ? root.scratchLooks.infos : ({})
        busyInfos: root.listing ? root.busyInfos : ({})
        links: root.listing ? root.links : root.scratchpad ? root.scratchLooks.links : ({})
        infoDots: root.infoDots
        // What words found has them highlighted (see Editor.markFound).
        markFound: root.listing && root.finds ? root.markerOf(root.finds.words) : null
        // Said once, not as a command's error, which would stop a macro.
        onWordsErrorChanged: {
            if (wordsError) {
                vim.showMessage(wordsError);
                vim.messageIsError = true;
                vim.messageRead = false;
            }
        }
        onActivated: root.activate(editorView)
        onKeyReleased: root.keyReleased()
        onLinkClicked: at => root.clickLink(at)
        copyElsewhere: root.copySelected
        onEdited: {
            if (root.listing) {
                root.stopSync();
                checkTimer.restart();
                if (editorView.hidden.length < root.longListing)
                    Qt.callLater(root.updatePendingLines);
                else
                    root.pendingLate = true;
                Qt.callLater(root.followCursor); // another entry can be on the line
                // Once vim has the hidden text of the editor's own edits
                // (typing: see trackEdit), which come after this.
                Qt.callLater(root.checkModified);
            } else {
                root.checkModified();
                // After vim's edit, as for the listing's lines.
                if (root.scratchpad)
                    Qt.callLater(root.updateScratchLooks);
                else if (root.autoSave)
                    autoSaveTimer.restart();
            }
        }
    }

    // Behind foundView: its text's background left the listing's scroll
    // bar showing, which macOS puts beside the text (under foundView's
    // own, if it has one).
    Rectangle {
        visible: foundView.visible
        anchors.fill: foundView
        color: (editorView.textArea.background as Rectangle).color
    }

    // Over the listing, what the words being typed in the path field find
    // (see previewFind), as the listing will have it once Enter (or a click
    // here) opens it: vim never edits it, so the listing under it, with its
    // edits, stays as it is.
    Editor {
        id: foundView

        visible: root.listing && root.found !== null
        anchors.fill: editorView
        vim: vim
        findBar: findBar
        theme: theme
        system: system
        listing: true
        markFound: root.found ? root.markerOf(root.found.words) : null

        MouseArea {
            anchors.fill: parent
            onClicked: mouse => {
                const p = mapToItem(foundView.textArea, mouse.x, mouse.y);
                const t = foundView.textArea.text;
                if (t)
                    root.openFound(Txt.lineOf(t, foundView.textArea.positionAt(p.x, p.y)) - 1);
            }
        }
    }

    // Beside the listing (or the scratchpad), a picture of the entry on the
    // cursor's line (Space p, see followPreview), :set previewwidth of the
    // window's width (see paneWidth). Its edge, dragged, resizes it, which
    // letting go saves, and uses in every window, as the Settings window
    // does, and a double-click puts back Koil's default there.
    PreviewPane {
        id: previewPane

        visible: root.previewShown
        anchors.top: editorView.top
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        width: root.paneWidth(vim.previewWidth)
        color: (editorView.textArea.background as Rectangle).color
        theme: theme
        system: system
        wrap: vim.wrap
        syntax: vim.syntax
        onWidthRequested: width => root.resizePreview(width)
        onWidthChosen: root.changeSetting("previewWidth", vim.previewWidth)
        onWidthReset: root.changeSetting("previewWidth", root.defaultPreviewWidth)
    }

    // Clips the find bar as it slides in from above the editor.
    Item {
        anchors.fill: editorView
        clip: true

        FindBar {
            id: findBar

            isMac: root.isMac
            anchors.right: parent.right
            anchors.rightMargin: 16 // clear of the scroll bar
            editor: root.activeView.textArea
            vim: vim
            theme: theme
        }
    }

    // The command-line window (see openCommandWindow): the history, a
    // command (or search) a line, in an editor of its own over the
    // editor's last lines, as many as vim's cmdwinheight (7), under a line
    // that says what it is and its keys. Shown while vim edits it.
    Rectangle {
        visible: root.activeView === commandView
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: Math.min(parent.height / 2, commandHeader.height + 7 * commandView.lineHeight
            + commandView.paddingTop + commandView.paddingBottom)
        color: (editorView.textArea.background as Rectangle).color

        // Its edge, over the editor.
        Rectangle {
            width: parent.width
            height: Math.max(1, Math.round(theme.zoom))
            color: theme.panelBorder
        }

        CodeLabel {
            id: commandHeader

            x: 8 * theme.zoom
            width: parent.width - 2 * x
            topPadding: 5 * theme.zoom
            bottomPadding: 3 * theme.zoom
            theme: theme
            markup: (root.commandWindowKind === ":" ? qsTr("Command history") : qsTr("Search history"))
                + qsTr(": `Enter` runs the line, `Ctrl-C` edits it in the command line, `:q` closes")
            font.pixelSize: Math.round(12 * theme.zoom)
            color: theme.dim
            wrapMode: Text.Wrap
        }

        Editor {
            id: commandView

            anchors.top: commandHeader.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            commandWindow: true
            commandKind: root.commandWindowKind
            vim: vim
            findBar: findBar
            theme: theme
            system: system
            copyElsewhere: root.copySelected
            onActivated: root.activate(commandView)
            onKeyReleased: root.keyReleased()
        }
    }

    // A file or dir dragged over the window: dropped, it opens (the first
    // one, if there are several; see openDropped). In the overlay, so the
    // status line takes it too. Not while a dialog is open.
    DropArea {
        id: dropArea

        // The path of what the drag would open, and its name.
        property string path: ""
        readonly property string name: Txt.nameOf(path)

        parent: root.Overlay.overlay
        anchors.fill: parent
        keys: ["text/uri-list"]
        enabled: !root.boxOpen && !root.askingConflicts

        onEntered: event => {
            dropArea.path = "";
            for (const url of event.urls) {
                dropArea.path = doc.urlToPath(url);
                if (dropArea.path)
                    break;
            }
            // Something else, like a web link.
            event.accepted = dropArea.path !== "";
        }
        onDropped: event => {
            event.accept(Qt.CopyAction);
            // Later, so the app the drag came from isn't kept waiting while
            // a long file or listing opens.
            Qt.callLater(root.openDropped, dropArea.path);
        }

        Rectangle {
            anchors.fill: parent
            visible: dropArea.containsDrag || root.webDragging && dropArea.enabled
            color: Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.08)
            border.color: theme.accent
            border.width: 2 * theme.zoom

            Panel {
                anchors.centerIn: parent
                width: dropLabel.implicitWidth
                height: dropLabel.implicitHeight
                theme: theme

                Text {
                    id: dropLabel

                    padding: 10 * theme.zoom
                    text: root.webDragging ? qsTr("Import into “%1”").arg(koil.shownDir())
                        : qsTr("Open “%1”").arg(dropArea.name)
                    font.pixelSize: Math.round(13 * theme.zoom)
                    color: theme.text
                    textFormat: Text.PlainText
                }
            }
        }
    }

    // The mouse's back and forward buttons, as in a browser: `[` and `]`
    // (see stepButton). In the overlay, so they work over the status line
    // too. Other buttons go on to what's under it.
    Item {
        parent: root.Overlay.overlay
        anchors.fill: parent

        TapHandler {
            acceptedButtons: Qt.BackButton | Qt.ForwardButton
            onTapped: (point, button) => root.stepButton(button === Qt.BackButton ? "[" : "]")
        }
    }

    // A keyboard's Back and Forward keys (a browser's), and the keys apps
    // go back and forward with, Cmd+[ and Cmd+] on macOS (Finder's, which
    // menuShortcuts has), Alt+Left and Alt+Right elsewhere (Explorer's, as
    // Ctrl+[ is vim's Esc): as the mouse's buttons, whatever has the keys in
    // this window. Qt gives Back and Forward on Windows (VK_BROWSER_BACK)
    // and Linux; macOS gives apps no key event for them, so there they do
    // nothing, as in every app. Once a press, as a button: not again while
    // held.
    Shortcut {
        sequences: ["Back", root.isMac ? "Ctrl+[" : "Alt+Left"]
        autoRepeat: false
        onActivated: root.stepButton("[")
    }
    Shortcut {
        sequences: ["Forward", root.isMac ? "Ctrl+]" : "Alt+Right"]
        autoRepeat: false
        onActivated: root.stepButton("]")
    }

    InfoBox {
        id: infoBox

        theme: theme
        system: system
        dots: root.infoDots
    }

    HelpPanel {
        id: help

        isMac: root.isMac
        web: root.web
        // Whether it had the keys as it closed: if something else took
        // them (see keepHelpKeys), that keeps them.
        property bool hadKeys

        theme: theme
        defaultFontFamily: root.defaultFontFamily
        regexEngine: system
        system: system
        onScratchRequested: root.outputToScratch()
        onAboutToHide: hadKeys = !root.activeFocusItem || holds(root.activeFocusItem)
        onClosed: {
            // Closed while the command it shows runs (something took the
            // keys): the status line shows what it writes from here.
            if (root.shellRun && root.shellRun.box) {
                root.shellRun.box = false;
                root.shellRun.closed = true;
                // What it shows, which what's written next changes.
                root.shellRun.lines = help.outputShown().split("\n");
                root.shellRun.colors = root.shellRun.lines.map(() => []);
            }
            if (hadKeys)
                root.activeView.textArea.forceActiveFocus();
        }
        onStopRequested: system.stopShell()
    }

    // :confirm q with unsaved changes, and applying the listing's changes
    // (or undoing them).
    ConfirmDialog {
        id: confirmDialog

        isMac: root.isMac
        theme: theme
        system: system
        onClosed: root.activeView.textArea.forceActiveFocus()
        onHelpRequested: topic => helpWindow.open(topic)
    }

    // The help asked for from a box that keeps the keys (a question's ?,
    // or a `:h topic` in its text, which is a link), or from another
    // window (openHelp).
    HelpWindow {
        id: helpWindow

        app: root
        theme: theme
        defaultFontFamily: root.defaultFontFamily
    }

    SettingsWindow {
        id: settingsWindow

        app: root
        settings: settings
        theme: theme
        document: doc
        system: system
    }

    ShortcutsWindow {
        id: shortcutsWindow

        isMac: root.isMac
        regexEngine: system
        app: root
        theme: theme
        document: doc
    }

    Timer {
        id: windowAfterKey

        // The window to open (see openShortcuts).
        property var window: null

        interval: 300
        onTriggered: window.open()
    }

    footer: StatusLine {
        id: statusLine

        vim: vim
        theme: theme
        waiting: root.progress ? root.progress.text : koil.waiting
        // Not once it was asked to.
        stoppable: !root.progress || !root.progress.stopping
        // Not over a file, whose they aren't.
        pending: root.listing ? root.pendingKinds.text : ""
        pendingSpans: root.kindSpans(root.pendingKinds.text, root.pendingKinds.spans)
        pendingOld: root.pendingKindsOld
    }

    // What Tab can complete in the command line, once it shows the options.
    CompletionList {
        editor: editorView
        statusLine: statusLine
        theme: theme
    }

    PathDialog {
        id: openDialog

        onPicked: chosen => {
            const path = doc.urlToPath(chosen);
            root.askToSave(() => {
                root.readFile(path);
            });
        }
    }

    PathDialog {
        id: folderDialog

        mode: "folder"
        onPicked: chosen => {
            const path = doc.urlToPath(chosen);
            root.askToSave(() => root.openFolder(path));
        }
    }

    PathDialog {
        id: saveDialog

        mode: "save"
        onPicked: chosen => root.saveTo(doc.urlToPath(chosen))
    }

    // The menus in the window, but on macOS its own (MacMenuBar.qml, see
    // Component.onCompleted).
    Component {
        id: windowMenuBar

        WindowMenuBar {
            app: root
        }
    }

    // What the menus do, but for the window's functions.
    function openFolderDialog() {
        if (web)
            typeExCommand("e ");
        else
            folderDialog.open();
    }

    // About Koil: its version (for a bug report) and where it's from, in
    // the help's box.
    // On the web, also where to get the desktop app: its GitHub releases.
    function about() {
        const rows = [["version", Qt.application.version], ["source", "`https://github.com/Barni228/koil`"]];
        if (web)
            rows.push(["download", "`https://github.com/Barni228/koil/releases/latest`"]);
        help.showPlain(qsTr("About Koil"), {
            title: "",
            intro: "Koil edits a directory as text, like oil.nvim, with vim's keys. `:h` shows the help."
                + (web ? " This is a demo, in your browser: download the full app, for macOS and Windows, below." : ""),
            keyColumns: web ? 9 : 8,
            rows: rows
        });
    }

    function actualSize() {
        vim.fontSize = settings.fontSize;
    }

    function saveOrUpdate() {
        if (listing)
            updateListing();
        else
            save();
    }

    // Windows / Linux: the menu's Zoom In is Ctrl+=; this keeps Ctrl++ too.
    // On macOS, StandardKey.ZoomIn already covers both.
    Shortcut {
        enabled: !root.macApp
        sequences: [StandardKey.ZoomIn]
        onActivated: root.zoom(1)
    }

    // Windows / Linux: the menu's Find Next and Find Previous are F3 and
    // Shift+F3; these add Ctrl+G and Ctrl+Shift+G, like Cmd+G on macOS.
    Shortcut {
        enabled: !root.macApp && !confirmDialog.opened
        sequence: "Ctrl+G"
        onActivated: root.findNext(1)
    }
    Shortcut {
        enabled: !root.macApp && !confirmDialog.opened
        sequence: "Ctrl+Shift+G"
        onActivated: root.findNext(-1)
    }

    // Windows / Linux: the menu's Close Window is Ctrl+Shift+W; this adds
    // Ctrl+W, while typing too: Ctrl+Backspace deletes a word there. A
    // property's, so it's the window's own: a box that's open keeps those
    // of what's in the window (a Shortcut, as these) from running.
    readonly property Action closeAction: Action {
        enabled: !root.macApp && root.canCloseWindow
        shortcut: "Ctrl+W"
        onTriggered: root.close()
    }

    Component.onCompleted: {
        system.deleteWhenClosed(root);
        system.takeRequests(root);
        // MacMenuBar from its file by its URL, which only macOS loads: it
        // imports Qt.labs.platform, which the web's build leaves out, with
        // the QtWidgets it needs (docs/platform.md, Web).
        if (macApp)
            Qt.createComponent("MacMenuBar.qml").createObject(root, {
                app: root,
                window: root
            });
        else
            root.menuBar = windowMenuBar.createObject(root);

        // The theme in use, which another window may have :set.
        system.callWindows(root, "shareColorScheme", "");
        applyColorScheme();
        hasColorScheme = true;
        if (shellEnvironment)
            system.loadShellEnvironment();
        // Before any text is looked through (see Txt.lineIndex).
        Txt.compareStringsWith((a, b) => system.sameString(a, b));
        // Once the editor is done: before its own onCompleted, it doesn't
        // have the line numbers' padding, and adding it then had Qt lay out
        // all of a long file or listing again while lines wrap (100,000
        // lines took a second).
        Qt.callLater(startUp);
        if (web) {
            doc.watchWebDrops();
            // After startUp, whose messages would hide one already due.
            Qt.callLater(() => system.watchWebStorage());
        }
        // The editor sits in a ScrollView, which is its own focus scope, so
        // `focus: true` alone doesn't give it the keyboard.
        editorView.textArea.forceActiveFocus();
    }

    // Shows what the command line says (see cli.rs). A file opens as a
    // file; anything else (a dir, a pattern) Koil lists, and with nothing
    // given, the dir the Settings window's "Start in" says (which, like the
    // path field, can't be a file), else the home dir. The scratchpad (-s,
    // or text from stdin) opens over that file or listing. +N puts the
    // cursor on line N of what's shown, and then -c's commands run (see
    // shown). What it says is `startWith`'s, if any: a request of another
    // command line's, or a window of File > New Window's (see newWindow),
    // which first has the :set options of the window it's from.
    function startUp() {
        const s = JSON.parse(commandLine ? doc.startup() : startWith);
        // Only those that differ, so the others still follow the saved
        // settings, as they do there.
        if (s.options) {
            for (const o of vim.options) {
                if (o.property in s.options && vim[o.property] !== s.options[o.property])
                    vim[o.property] = s.options[o.property];
            }
        }
        waitFor(s);
        // A request comes while Koil is behind the terminal it came from,
        // which macOS leaves in front of a window that only opens.
        if (!commandLine) {
            root.raise();
            root.requestActivate();
        }
        // A share's URL is reached first, once (see reach): one that can't
        // be is left out, as reading it again would connect again, and the
        // status line says why after.
        const given = s.path || "";
        // What the command line (or Open in Koil) asked for is a visit of a
        // recent folder, and a folder a window was opened for (see
        // recentFolders), but not Start in, nor where a new window copies
        // (see newWindow), until something is done there (see usedHere).
        countVisits = given !== "" && (!s.options || s.jump === true);
        const arg = given && reach(given);
        const unreached = arg === null ? vim.message : "";
        const start = arg || doc.startDir(settings.startDir);
        const scratch = s.scratchpad === true;
        const text = typeof s.text === "string" ? s.text : "";
        const line = s.line ?? -1;
        const commands = s.commands || [];
        // -r: the dir it's in, on its entry (see showFileDir), if it's on
        // disk; else it's opened as without it (one that isn't there says
        // so, and a pattern is listed).
        const kind = arg ? kindAt(arg) : "";
        const reveal = s.reveal && kind;
        const file = !reveal && kind === "file";
        if (file) {
            const error = openFileOrZip(start);
            // One it can't read: its dir, on its entry, as `-` from it
            // would show, and why.
            if (error)
                showFileDir(start, kind);
            if (scratch) {
                startScratch(error, text, line, commands);
                return;
            }
            if (error)
                vim.showError(error);
            shown(error ? -1 : line, commands);
            return;
        }
        let error = "";
        const opened = kind !== null && (reveal ? showFileDir(arg, kind) : openFolder(start || doc.homeDir()));
        if (!opened && start) {
            // Why was said. If the user stopped waiting for it (a share that
            // doesn't answer), it isn't asked again.
            const stopped = koil.wasStopped();
            error = vim.message;
            if (openFolder(doc.homeDir()) && !scratch) {
                // One that isn't there: the home dir, with it in the path
                // field and why it can't be opened, to fix like one written
                // there.
                showPath(doc.shownPath(start));
                updatePathSyntax();
                if (stopped)
                    vim.showError(error);
                else
                    updateListing();
            }
        }
        if (!scratch) {
            if (unreached)
                vim.showError(unreached);
            shown(line, commands);
            return;
        }
        // Back from it, the path field shows the listing's path, not one
        // that can't be opened, so only the status line says why.
        startScratch(error || unreached, text, line, commands);
    }

    // The scratchpad at startup (-s, or text from stdin), with `text`, over
    // what's shown, then `error` (why what was asked for can't be shown, if
    // it can't) in the status line, and +N and -c (see shown).
    function startScratch(error, text, line, commands) {
        scratchState = {
            text: text,
            buffer: null,
            contentY: 0
        };
        showScratch();
        if (error)
            vim.showError(error);
        shown(line, commands);
    }

    // What the command line asked for is shown: +N's line, if any (see
    // goToLine), then -c's commands, as a macro runs them, so a setting or
    // keys (`-c 'set sort=size'`, `-c 'norm G'`) apply to it, and Koil
    // needn't have an option for each.
    function shown(line, commands) {
        // For what's shown, not the command-line window.
        leaveCommandWindow();
        countVisits = true;
        goToLine(line ?? -1);
        vim.runCommands(commands || [], "-c");
    }

    // Lists the dir the file `path` is in, on its entry, as `-` from it
    // would: one that can't be read, at startup or dropped (see
    // openDropped), -r (which may be a dir's, given with a `/` after it),
    // and "Open in Koil" on a file (or an app, which Finder shows as one, so
    // it's a dir's). A hidden one turns hidden entries on (`:set hidden`,
    // until Koil quits), or it wouldn't be listed. `kind` is what it is (see
    // Koil.kindAt), and `as` its name in the listing, if that's not its name
    // on disk. False if it can't be opened (see openFolder).
    function showFileDir(path, kind, as) {
        const name = as || Txt.nameOf(path);
        if (doc.isHidden(path))
            vim.showHidden = true;
        return openFolder(doc.dirOf(path), kind === "dir" ? name + "/" : name);
    }

    // +N on the command line: the cursor on line `line` (the last for 0,
    // none for -1) in the middle of the view, as vim's.
    function goToLine(line) {
        if (line >= 0)
            vim.startCommand((line ? String(line).split("") : []).concat(["G", "z", "z"]));
    }

}
