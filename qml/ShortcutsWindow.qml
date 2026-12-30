pragma ComponentBehavior: Bound

import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "text.js" as Txt

// The user's shortcuts (Space q, Koil > Shortcuts…, or a button in
// Settings): each is keys (Space c, gc, <C-k>) that run keys of theirs, as
// a macro does (see Vim.shortcuts), in normal mode, visual mode or both
// (a check for each), with a name, and on or off. The list shows each by its name, else its
// keys, else the keys it runs, and under them, with the lock button on,
// Koil's own keys, which can be run but not changed, nor taken (see
// problemOf). A click on one (or
// Enter) runs it in the main window, also one with no keys (main.qml's
// runShortcut); its pencil shows all of it in a form, which Save saves,
// used at once (saveShortcuts), and + (or Cmd+N) does for a new one. The
// trash deletes it at once, which Undo, then beside what the hint says, or
// Cmd+Z takes back (undoRemove). The
// search over the list has the keys, and shows only the ones it matches:
// Up and Down pick one, and Enter runs it. Dragging one, or Alt+Up and
// Alt+Down, moves it in the list, which keeps the order (moveRow). The
// keys it runs can be typed
// or taken from a macro recorded (a register q records into). Tab goes
// through all of it (see tab). Export saves the ones picked on a page of
// their own (startExport), a list to pick from with the keys every such
// list has (a PickList), to a JSON file, a list of them as the settings
// keep it, which Import adds to another Koil's (importFrom).
Window {
    id: win

    // main.qml's window: the shortcuts, saveShortcuts, runShortcut, Koil's
    // own keys (ownShortcuts, and menuShortcuts, which the list doesn't
    // show), whether they do something where vim is (commandHere), and
    // whether the list shows them (showOwnShortcuts, saved with
    // changeSetting), the macros recorded (macroList), keys written out in
    // parts (keyParts), one by one (keyTokens) and as shown (keysName), a
    // key typed (keyToken), and what of vim's a shortcut takes the place
    // of (vimCommandIn).
    required property var app
    required property Theme theme
    // main.qml's Document, which reads and writes the files of shortcuts
    // (a var, so this file needs no `import Koil`).
    required property var document

    readonly property real zoom: theme.zoom
    // macOS's keys (see main.qml's isMac).
    property bool isMac: Qt.platform.os === "osx"
    // What runs a regex the export list's search has (main.qml's System);
    // none in the tests.
    property var regexEngine: null
    // Whether this window has the keys, which its shortcuts are only for.
    // A Shortcut takes its window as active while any of the main
    // window's has the keys (Settings, or the main one): Esc there closed
    // this one, and with Settings open too, the two Escs were ambiguous,
    // so neither did anything.
    readonly property bool focused: activeFocusItem !== null
    readonly property var shortcuts: app.shortcuts
    // The search's words, in lower case.
    readonly property var searchWords: searchField.input.text.toLowerCase().split(/\s+/).filter(w => w)
    // The shortcuts the list shows, by their index, and Koil's own (if it
    // shows them), by theirs in app.ownShortcuts: those the search matches
    // (see matches).
    readonly property var shown: shortcuts.map((s, i) => i).filter(i => matches(shortcuts[i], searchWords))
    readonly property var shownOwn: !app.showOwnShortcuts ? [] : app.ownShortcuts.map((s, i) => i)
        .filter(i => matches(app.ownShortcuts[i], searchWords))
    // The list's rows, the user's shortcuts first, as { at, shortcut, own,
    // heading }: `at` the shortcut's index (-1 for Koil's own), and
    // `heading` on the first of Koil's own, which shows one over it.
    readonly property var rows: shown.map(i => ({ at: i, shortcut: shortcuts[i], own: false, heading: false }))
        .concat(shownOwn.map((i, n) => ({ at: -1, shortcut: app.ownShortcuts[i], own: true, heading: n === 0 })))
    // Whether the form shows, and the shortcut it edits (-1 for a new one),
    // by its index, which another window's change of the list moves (see
    // onShortcutsChanged), as it was (`edited`, as JSON).
    property bool editing: false
    property int editIndex: -1
    property string edited: ""
    // The list changed under the form (a shortcut deleted, moved or saved in
    // another window): the shortcut it edits is where it is now. If it's
    // gone, or was changed there, the form is a new one's, so that saving it
    // takes no other's place.
    onShortcutsChanged: {
        if (!editing || editIndex < 0 || JSON.stringify(shortcuts[editIndex]) === edited)
            return;
        editIndex = shortcuts.findIndex(s => JSON.stringify(s) === edited);
    }
    // Whether the page that asks which shortcuts to export shows, and its
    // list to pick from (see startExport), a line a shortcut, by its
    // index: which are picked, the cursor's row, the rows v selected and
    // the search, with a list's keys. The view's current row is the
    // cursor's (see showExportRow). Its lines are the shortcuts as they were
    // when it opened (`exported`).
    property bool exporting: false
    property var exported: []
    readonly property PickList exportPicks: PickList {
        isMac: win.isMac
        regexEngine: win.regexEngine
        pageRows: Math.max(1, Math.floor(exportList.height / (30 * win.zoom)))
        onReplaced: win.showExportRow()
        onRowChanged: win.showExportRow()
        onScroll: rows => exportList.scrollBy(rows * 30 * win.zoom)
    }
    readonly property int pickedCount: exportPicks.pickedCount
    // The shortcuts Y exports, the cursor's or those v selected, rather
    // than the picked ones, by their indexes, or null.
    property var exportOnly: null
    // What an export or import did, or why it couldn't (`failed`), which
    // the list's hint shows (the export page's, while it stays), until
    // anything else is done.
    property string message
    property bool failed
    // The shortcuts deleted, newest last, for undoRemove to bring back:
    // { at (its index), shortcut }. Kept until the main window closes, as
    // one Esc closes this one.
    property var removed: []
    // Whether `message` says that one was deleted, or brought back: then
    // Undo is beside it, while there's another to bring back.
    property bool aboutRemoved: false
    onMessageChanged: aboutRemoved = false
    // What the form has, and why it can't be saved, if it can't.
    readonly property var draft: ({
        name: nameField.input.text.trim(),
        keys: keyBox.keys,
        macro: macroField.input.text,
        normal: normalBox.checked,
        visual: visualBox.checked,
        enabled: enabledBox.checked
    })
    readonly property string problem: problemOf(draft)
    // What it takes the place of, which it can be saved with.
    readonly property string note: problem ? "" : noteOf(draft)
    readonly property bool canSave: draft.macro !== "" && problem === ""

    // Whether the search's `words` all match the shortcut `s`, in any case:
    // in its name or the keys it runs, or as a word of its keys as shown
    // ("space c" matches Space c; a part of "space", like "pa", doesn't
    // match every shortcut with Space).
    function matches(s, words) {
        const text = (s.name + "\n" + (s.macro || "")).toLowerCase();
        const keyWords = s.keys ? app.keysName(s.keys).toLowerCase().split(" ") : [];
        return words.every(w => text.includes(w) || keyWords.includes(w));
    }
    // What the list calls a shortcut: its name, else its keys, else the
    // keys it runs.
    function titleOf(s) {
        return s.name || (s.keys ? app.keysName(s.keys) : s.macro);
    }
    // That in a message, cut off if it's long.
    function quoted(s) {
        const title = titleOf(s);
        return "“" + (title.length > 40 ? title.slice(0, 39) + "…" : title) + "”";
    }
    // Whether the keys `a` (as keyTokens gives them) start with `b`.
    function startsWith(a, b) {
        return b.length <= a.length && b.every((t, i) => t === a[i]);
    }
    // Whether the shortcuts `a` and `b` run in a mode both (their keys
    // can't be the same then).
    function sameMode(a, b) {
        return a.normal && b.normal || a.visual && b.visual;
    }
    // Keys written out (a shortcut's), as StyledText: the names of keys,
    // like <CR>, in `color` (the theme's for them, if not given), so they
    // stand out from the characters that type themselves.
    function styledKeys(keys, color) {
        const escape = t => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
            .replace(/ /g, "&nbsp;");
        return app.keyParts(keys).map(p => p.special ? "<font color=\"" + (color || theme.specialKey) + "\">"
            + escape(p.text) + "</font>" : escape(p.text)).join("");
    }
    function modeLabel(s) {
        return !s.enabled || !s.normal && !s.visual ? qsTr("Off") : s.normal && s.visual ? qsTr("Normal, visual")
            : s.visual ? qsTr("Visual") : qsTr("Normal");
    }
    // Why the shortcut `d` can't be saved: it runs in neither mode, its
    // keys start with a count or a
    // register, which vim reads first, or in the same mode they're Koil's
    // own (app.ownShortcuts, and the menus' Cmd keys, app.menuShortcuts,
    // which vim never gets), or another shortcut's that's on, or start
    // with those or are their start: as nothing waits to tell keys apart
    // from the longer ones they start, one of the two would never run.
    // "" if it can. Against `list` if given (an import's, with none
    // edited), else the shortcuts but the one edited.
    function problemOf(d, list) {
        if (!d.normal && !d.visual)
            return qsTr("It runs in neither mode: check Normal, Visual or both.");
        const ks = app.keyTokens(d.keys);
        if (!ks.length)
            return "";
        const name = app.keysName(d.keys);
        if (/^[1-9]$/.test(ks[0]))
            return qsTr("%1 can't start with %2, which is a count.").arg(name).arg(ks[0]);
        if (ks[0] === "\"")
            return qsTr("%1 can't start with \", which picks a register.").arg(name);
        for (const o of app.ownShortcuts.concat(app.menuShortcuts)) {
            const os = app.keyTokens(o.keys);
            if (!sameMode(o, d) || !startsWith(os, ks) && !startsWith(ks, os))
                continue;
            if (os.length === ks.length)
                return qsTr("%1 is the built-in “%2”.").arg(name).arg(o.name);
            return (os.length > ks.length ? qsTr("%1 starts the built-in %2 (“%3”).")
                : qsTr("%1 starts with the built-in %2 (“%3”).")).arg(name).arg(app.keysName(o.keys)).arg(o.name);
        }
        if (!d.enabled)
            return "";
        const skip = list ? -1 : editIndex;
        const other = (list || shortcuts).find((s, i) => i !== skip && s.enabled && s.keys && sameMode(s, d)
            && (startsWith(app.keyTokens(s.keys), ks) || startsWith(ks, app.keyTokens(s.keys))));
        if (!other)
            return "";
        const what = other.name || (other.macro.length > 40 ? other.macro.slice(0, 39) + "…" : other.macro);
        const where = other.normal && other.visual ? "" : other.normal ? qsTr(" in normal mode")
            : qsTr(" in visual mode");
        const os = app.keyTokens(other.keys);
        if (os.length === ks.length)
            return qsTr("%1 already runs “%2”%3.").arg(name).arg(what).arg(where);
        return (os.length > ks.length ? qsTr("%1 starts %2, which already runs “%3”%4.")
            : qsTr("%1 starts with %2, which already runs “%3”%4.")).arg(name).arg(app.keysName(other.keys))
            .arg(what).arg(where);
    }
    // What of vim's own the shortcut `d` takes the place of, as it comes
    // first (see app.vimCommandIn), unless Koil's own keys already did
    // (Space, which starts Koil's, no longer moves). "" if nothing.
    function noteOf(d) {
        for (const visual of [false, true]) {
            if (!d.keys || !(visual ? d.visual : d.normal))
                continue;
            const c = app.vimCommandIn(d.keys, visual);
            const cs = c ? app.keyTokens(c.keys) : [];
            if (!c || app.ownShortcuts.some(o => (visual ? o.visual : o.normal)
                    && startsWith(app.keyTokens(o.keys), cs)))
                continue;
            return (c.whole ? qsTr("It takes the place of vim's %1.")
                : qsTr("It takes the place of vim's commands that start with %1.")).arg(app.keysName(c.keys));
        }
        return "";
    }

    // Shows the window, with the list, centered near the top of the main
    // window the first time and whenever it was closed, and then on its
    // first shortcut, with no search, which has the keys: typing searches
    // at once.
    function open() {
        if (!visible) {
            x = app.x + Math.round((app.width - width) / 2);
            y = app.y + Math.round(Math.min(80 * zoom, Math.max(0, (app.height - height) / 2)));
            editing = false;
            exporting = false;
            message = "";
            searchField.input.text = "";
            shortcutList.currentIndex = rows.length ? 0 : -1;
        }
        show();
        raise();
        requestActivate();
        if (exporting)
            exportList.forceActiveFocus();
        else if (!editing)
            focusSearch();
    }
    // The keys to the search, with a shortcut picked if any is shown.
    function focusSearch(reason) {
        if (shortcutList.currentIndex < 0 && shortcutList.count)
            shortcutList.currentIndex = 0;
        searchField.input.forceActiveFocus(reason === undefined ? Qt.OtherFocusReason : reason);
    }
    // Tab and Shift+Tab: the keys to the next or previous of what the page
    // shown has, that's there and enabled. Qt's own Tab reaches only text
    // fields and lists on macOS, unless Keyboard navigation is on in
    // System Settings. From `from` if given, else from what has the keys.
    function tab(event, from) {
        const forward = event.key === Qt.Key_Tab && !(event.modifiers & Qt.ShiftModifier);
        const reason = forward ? Qt.TabFocusReason : Qt.BacktabFocusReason;
        const row = shortcutList.currentItem as ShortcutRow;
        const chain = (editing ? [nameField.input, keyBox, macroField.input, macroButton, normalBox, visualBox,
            enabledBox, deleteButton, cancelButton, saveButton]
            : exporting ? [exportList, allButton, exportCancel, exportButton]
            : [searchField.input, row ? row.editButton : null, row ? row.deleteButton : null, ownButton,
                importButton, exportStart, newButton, undoButton]).filter(i => i && i.visible && i.enabled);
        const at = chain.indexOf(from || activeFocusItem);
        const next = chain[at < 0 ? (forward ? 0 : chain.length - 1) : (at + (forward ? 1 : chain.length - 1)) % chain.length];
        if (macroList.visible) {
            macroList.close();
            requestActivate();
        }
        if (next === searchField.input)
            focusSearch(reason);
        else if (next)
            next.forceActiveFocus(reason);
        event.accepted = true;
    }
    // Runs the shortcut of the list's `row` (see rows) in the main window,
    // which this one closes for; one of Koil's own only where it does
    // something.
    function run(row) {
        if (row.own && !app.commandHere(row.shortcut.keys))
            return;
        close();
        app.runShortcut(row.shortcut, row.own);
    }
    // Back to the list from the form, on the shortcut it showed (by its
    // index), if the search shows it.
    function showList(index) {
        editing = false;
        shortcutList.currentIndex = index === undefined ? -1 : shown.indexOf(index);
        focusSearch();
    }
    // The shortcut the list's current row shows, by its index; -1 if none,
    // or one of Koil's own.
    function currentShortcut() {
        const row = rows[shortcutList.currentIndex];
        return row ? row.at : -1;
    }
    // Esc: from the form back to the list; in the list, it empties the
    // search, as in a macOS search field, or with none, it closes. While a
    // shortcut is dragged, it leaves it where it was.
    function back() {
        if (shortcutList.dragFrom >= 0) {
            shortcutList.dragFrom = -1;
        } else if (exporting) {
            // First a search being typed, the rows v selected, or the
            // search, as in every list to pick from.
            if (exportPicks.stepBack())
                return;
            exporting = false;
            message = "";
            focusSearch();
        } else if (editing) {
            showList(editIndex);
        } else if (searchField.input.text) {
            searchField.input.text = "";
            focusSearch();
        } else {
            close();
        }
    }
    // The form for the shortcut at `index`, or for a new one (-1).
    function edit(index) {
        message = "";
        const s = index < 0 ? { name: "", keys: "", macro: "", normal: true, visual: false, enabled: true }
            : shortcuts[index];
        editIndex = index;
        edited = index < 0 ? "" : JSON.stringify(s);
        nameField.input.text = s.name;
        keyBox.keys = s.keys;
        macroField.input.text = s.macro;
        // From its start, rather than scrolled to its end.
        macroField.input.cursorPosition = 0;
        normalBox.checked = s.normal;
        visualBox.checked = s.visual;
        enabledBox.checked = s.enabled;
        editing = true;
        nameField.input.forceActiveFocus();
    }
    function save() {
        if (!canSave)
            return;
        const list = shortcuts.slice(), at = editIndex < 0 ? list.length : editIndex;
        list[at] = draft;
        editing = false;
        app.saveShortcuts(list);
        showList(at);
    }
    function remove(index) {
        const row = shortcutList.currentIndex, gone = shortcuts[index];
        editing = false;
        app.saveShortcuts(shortcuts.filter((s, i) => i !== index));
        removed = removed.concat([{ at: index, shortcut: gone }]);
        // On the user's shortcuts, rather than on Koil's own after them.
        shortcutList.currentIndex = rows.length ? Math.min(row, Math.max(shown.length - 1, 0)) : -1;
        focusSearch();
        say(qsTr("Deleted %1.").arg(quoted(gone)));
        aboutRemoved = true;
    }
    // Moves the shortcut of the list's row `from` to the row `to`, both the
    // user's (see rows), past those between: with a search, also past the
    // ones it hides there. The list stays scrolled as it is, as far as the
    // shortcut shows.
    function moveRow(from, to) {
        if (from === to || Math.min(from, to) < 0 || Math.max(from, to) >= shown.length)
            return;
        const list = shortcuts.slice(), at = shown[to], y = shortcutList.contentY;
        list.splice(at, 0, list.splice(shown[from], 1)[0]);
        message = "";
        app.saveShortcuts(list);
        shortcutList.currentIndex = to;
        shortcutList.contentY = y;
        shortcutList.positionViewAtIndex(to, ListView.Contain);
    }
    // Whether Cmd+Z in the list brings back a shortcut, rather than undo
    // what was typed in the search: right after one was deleted (or
    // brought back), or with nothing typed to undo.
    function undoesRemove() {
        return !editing && !exporting && removed.length > 0 && (aboutRemoved || !searchField.input.canUndo);
    }
    // Undo: brings back the shortcut deleted last, where it was (again, the
    // one before it), and shows it. One whose keys were taken since comes
    // back off, as an import's does (see importFrom).
    function undoRemove() {
        const last = removed[removed.length - 1];
        if (!last)
            return;
        removed = removed.slice(0, -1);
        const list = shortcuts.slice(), at = Math.min(last.at, list.length);
        const s = Object.assign({}, last.shortcut);
        const taken = s.enabled && problemOf(s, list) !== "";
        if (taken)
            s.enabled = false;
        list.splice(at, 0, s);
        app.saveShortcuts(list);
        if (!shown.includes(at))
            searchField.input.text = "";
        shortcutList.currentIndex = shown.indexOf(at);
        focusSearch();
        say(taken ? qsTr("Brought back %1, but off, as its keys were taken since: edit it to change them.").arg(quoted(s))
            : qsTr("Brought back %1.").arg(quoted(s)));
        aboutRemoved = true;
    }
    // The page that asks which shortcuts to export, all of them picked, on
    // the first, which has the keys, a list's (see PickList): j and k (or
    // Up and Down) move, Space or x picks or leaves out, `a` picks all or
    // none, v selects rows, Ctrl-D, Ctrl-U and the like move by pages, /
    // searches them (by what the list shows of
    // each, its keys and the keys it runs), Enter exports the picked ones,
    // and Y the cursor's, or those v selected (see exportCurrent).
    function startExport() {
        if (!shortcuts.length)
            return;
        exported = shortcuts;
        exportPicks.load(exported.map(s => ({
            text: [s.name, s.keys ? app.keysName(s.keys) : "", s.macro].filter(part => part).join("\n")
        })), { showRow: true });
        exportOnly = null;
        message = "";
        exporting = true;
        showExportRow();
        exportList.forceActiveFocus();
    }
    // Makes the cursor's row the export page's list's current one, which
    // the view scrolls to, and which has the keys while the list does (as
    // a ListView gives them; it makes its first row that whenever its
    // rows are made again).
    function showExportRow() {
        if (exporting)
            exportList.currentIndex = Math.min(exportPicks.row, exportPicks.rows.length - 1);
    }
    // Asks where to save the ones picked (see writeExport).
    function exportPicked() {
        if (!pickedCount)
            return;
        exportOnly = null;
        chooseExportFile();
    }
    // Y: asks where to save the cursor's shortcut, or those v selected,
    // picked or not, as Y in a question takes the current line.
    function exportCurrent() {
        const lines = exportPicks.cursorLines();
        if (!lines.length)
            return;
        exportOnly = lines;
        chooseExportFile();
    }
    // Where the export goes: a file the dialog asks for, but in a browser,
    // whose files Koil can't write (see main.qml's openFile), the browser
    // downloads it, from Koil's memory.
    readonly property string webExport: "/tmp/koil_shortcuts.json"
    function chooseExportFile() {
        if (app.web)
            writeExport(webExport);
        else
            exportDialog.open();
    }
    // Import's file: the dialog's, but in a browser, the browser's picker,
    // which gives the file where it put it (see Document.pickFile).
    function chooseImportFile() {
        message = "";
        if (app.web)
            document.pickFile();
        else
            importDialog.open();
    }
    // The name of the file at `path`, as messages say it.
    function fileName(path) {
        return Txt.nameOf(path);
    }
    function say(text, failed) {
        message = text;
        win.failed = !!failed;
    }
    // Saves the shortcuts picked (or those Y took, `exportOnly`) to the
    // file at `path`, as JSON: a list of
    // them as the settings keep it (see Txt.readShortcuts), so a file can
    // be edited, or its list put in the settings, by hand. Then back to the
    // list, or if it can't, the export page says why.
    function writeExport(path) {
        const list = exported.filter((s, i) => exportOnly ? exportOnly.includes(i) : exportPicks.picked[i]);
        const error = document.writeText(path, JSON.stringify(list, null, 2) + "\n")
            || (path === webExport ? document.exportPath("", path) : "");
        if (error) {
            say(error, true);
            return;
        }
        exporting = false;
        focusSearch();
        say(list.length === 1 ? qsTr("Exported 1 shortcut to “%1”.").arg(fileName(path))
            : qsTr("Exported %1 shortcuts to “%2”.").arg(list.length).arg(fileName(path)));
    }
    // Adds the shortcuts in the file at `path` (an export's) after the
    // user's, but those already here (the same keys running the same keys
    // in the same modes). One that's on, but whose keys can't be used here
    // (see problemOf: a built-in's, another's that's on; or Cmd keys, which
    // only macOS has), comes in off, keys and all, for the user to change
    // them. The list then shows the first added, and says what it did.
    function importFrom(path) {
        const read = JSON.parse(document.readText(path));
        if (read.error) {
            say(read.error, true);
            return;
        }
        let data = null;
        try {
            data = JSON.parse(read.text);
        } catch (e) {
        }
        const name = fileName(path);
        if (!Array.isArray(data)) {
            say(qsTr("Can't import “%1”: it isn't shortcuts as Export saves them.").arg(name), true);
            return;
        }
        const found = Txt.readShortcuts(read.text);
        const list = shortcuts.slice();
        let added = 0, same = 0, off = 0;
        for (const s of found) {
            if (list.some(o => o.keys === s.keys && o.macro === s.macro && o.normal === s.normal
                    && o.visual === s.visual)) {
                same++;
                continue;
            }
            if (s.enabled && (problemOf(s, list) !== "" || !isMac && /<(?:C-)?(?:M-)?D-/.test(s.keys))) {
                s.enabled = false;
                off++;
            }
            list.push(s);
            added++;
        }
        const first = shortcuts.length;
        if (added)
            app.saveShortcuts(list);
        searchField.input.text = "";
        shortcutList.currentIndex = added ? first : shortcutList.currentIndex;
        focusSearch();
        if (!found.length) {
            say(qsTr("“%1” has no shortcuts.").arg(name));
            return;
        }
        if (!added) {
            say(qsTr("The shortcuts in “%1” are all here already.").arg(name));
            return;
        }
        let text = added === 1 ? qsTr("Imported 1 shortcut from “%1”.").arg(name)
            : qsTr("Imported %1 shortcuts from “%2”.").arg(added).arg(name);
        if (off)
            text += " " + (off === 1 ? qsTr("1 is off, as its keys can't be used here: edit it to change them.")
                : qsTr("%1 are off, as their keys can't be used here: edit them to change them.").arg(off));
        if (same)
            text += " " + (same === 1 ? qsTr("1 was here already.") : qsTr("%1 were here already.").arg(same));
        say(text);
    }

    // A key while the macros are listed, which the list's window gets
    // (else the button that shows them): Down and Up go through them,
    // Enter takes one, and Tab goes on from the button.
    function macroKey(event) {
        const last = macroList.macros.length - 1;
        if (event.key === Qt.Key_Down)
            macroList.highlighted = Math.min(last, macroList.highlighted + 1);
        else if (event.key === Qt.Key_Up)
            macroList.highlighted = Math.max(0, macroList.highlighted - 1);
        else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && macroList.highlighted >= 0)
            takeMacro(macroList.macros[macroList.highlighted]);
        else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab)
            tab(event, macroButton);
        else
            return;
        event.accepted = true;
    }
    // A macro picked from the list of them, as the keys to run.
    function takeMacro(macro) {
        macroField.input.text = macro.keys;
        macroList.close();
        // Back from the list's window, which some platforms leave active.
        requestActivate();
        macroField.input.forceActiveFocus();
    }
    // A key typed in the form's key box, which goes after its keys, as vim
    // names it (Space, g, <C-k>, <C-K>, <S-Tab>, <D-Esc>): Backspace takes the
    // last one back, and Cmd+Backspace all of them. Tab, Enter and Esc
    // alone go through the form (the window's shortcuts take Enter and
    // Esc), so with a modifier they're keys, and Shift+Tab doesn't go back.
    function typeKey(event) {
        const modifiers = event.modifiers & (Qt.ShiftModifier | Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier);
        if (event.key === Qt.Key_Tab && !modifiers) {
            tab(event);
            return;
        }
        const typed = app.keyToken(event);
        if (typed === "<BS>" || typed === "<Del>")
            keyBox.keys = app.keyTokens(keyBox.keys).slice(0, -1).join("");
        else if (typed === "<D-BS>")
            keyBox.keys = "";
        else if (typed !== null)
            keyBox.keys += typed;
        // Nor a Tab vim has no name for (AltGr's), which Qt's own Tab
        // would take somewhere.
        else if (event.key !== Qt.Key_Tab && event.key !== Qt.Key_Backtab)
            return;
        event.accepted = true;
    }

    // On the web, only hidden (see SettingsWindow's).
    onClosing: close => {
        if (app.web) {
            close.accepted = false;
            hide();
            app.requestActivate();
        }
    }

    onSceneGraphInvalidated: theme.redrawShapes()

    title: qsTr("Shortcuts")
    flags: theme.dialogFlags
    color: theme.window
    // Its size follows the zoom, so it isn't resizable; the list scrolls.
    readonly property int fitWidth: Math.ceil(480 * zoom)
    readonly property int fitHeight: Math.ceil(pages.implicitHeight + 2 * pages.y)

    onFitWidthChanged: theme.fitWindow(win, fitWidth, fitHeight)
    onFitHeightChanged: theme.fitWindow(win, fitWidth, fitHeight)
    Component.onCompleted: theme.fitWindow(win, fitWidth, fitHeight)

    // Not in the key box, which takes Cmd+W as a shortcut's key.
    Shortcut {
        sequences: [StandardKey.Close]
        enabled: win.focused && !keyBox.activeFocus
        onActivated: win.close()
    }
    // Not while the macros are listed, which Esc closes.
    Shortcut {
        sequence: "Escape"
        enabled: win.focused && !macroList.visible
        onActivated: win.back()
    }
    Shortcut {
        sequences: [StandardKey.New]
        enabled: win.focused && !win.editing && !win.exporting
        onActivated: win.edit(-1)
    }
    // The search, which has the keys most often, takes it itself.
    Shortcut {
        sequences: [StandardKey.Undo]
        enabled: win.focused && win.undoesRemove()
        onActivated: win.undoRemove()
    }
    // In the form, Enter saves, whatever has the keys (Space clicks a
    // button), as Return does a macOS dialog's default button, and on the
    // export page it exports. Not while the macros are listed, where it
    // takes one (see macroKey), nor while the export page's search is
    // typed, which it keeps.
    Shortcut {
        sequences: ["Return", "Enter"]
        enabled: win.focused && (win.editing || win.exporting && !win.exportPicks.filtering) && !macroList.visible
        onActivated: win.editing ? win.save() : win.exportPicked()
    }

    // A small button with an icon, which Tab reaches.
    component WindowButton: IconButton {
        theme: win.theme
        color: win.theme.windowText
        focusPolicy: Qt.TabFocus
        Keys.onTabPressed: event => win.tab(event)
        Keys.onBacktabPressed: event => win.tab(event)
    }

    // A checkbox of the form, which keeps what it shows.
    component FormCheck: Check {
        theme: win.theme
        checkable: true
        Keys.onTabPressed: event => win.tab(event)
        Keys.onBacktabPressed: event => win.tab(event)
    }

    component FormButton: TextButton {
        theme: win.theme
        Keys.onTabPressed: event => win.tab(event)
        Keys.onBacktabPressed: event => win.tab(event)
    }

    // A text field.
    component Field: Rectangle {
        id: field

        property alias input: fieldInput
        property string label
        property string placeholder
        // Keys, in the editor's font.
        property bool mono
        // Room on the left for an icon, and on the right for a button.
        property real leftRoom: 8 * win.zoom
        property real rightRoom: 8 * win.zoom

        // A key, before the field types it, unless this takes it.
        signal keyPressed(var event)

        implicitWidth: 200 * win.zoom
        implicitHeight: 26 * win.zoom
        radius: 4 * win.zoom
        color: win.theme.field
        border.color: fieldInput.activeFocus ? win.theme.accent : win.theme.fieldBorder

        TextInput {
            id: fieldInput

            x: field.leftRoom
            width: field.width - x - field.rightRoom
            height: field.height
            clip: true
            font.family: field.mono ? win.theme.font.family : Application.font.family
            font.pixelSize: Math.round(13 * win.zoom)
            // Keys are drawn by `keysShown` over it, in colors.
            color: field.mono ? "transparent" : win.theme.windowText
            verticalAlignment: TextInput.AlignVCenter
            selectByMouse: true
            selectionColor: win.theme.highlight
            selectedTextColor: field.mono ? "transparent" : win.theme.highlightedText
            // Qt's own cursor has the text's color, which is clear for keys.
            cursorDelegate: FieldCaret {
                input: fieldInput
                color: win.theme.windowText
            }
            Accessible.name: field.label
            Keys.onPressed: event => field.keyPressed(event)
            Keys.onTabPressed: event => win.tab(event)
            Keys.onBacktabPressed: event => win.tab(event)

            // The keys typed, with their names colored (see styledKeys),
            // where the field shows its text, as it scrolls sideways: the
            // cursor's place, less the text before it (a font of one
            // width, so the colors don't move the characters).
            Text {
                id: keysShown

                x: fieldInput.cursorRectangle.x - beforeCursor.advanceWidth
                height: fieldInput.height
                visible: field.mono
                text: field.mono ? win.styledKeys(fieldInput.text) : ""
                textFormat: Text.StyledText
                font: fieldInput.font
                color: win.theme.windowText
                verticalAlignment: Text.AlignVCenter

                TextMetrics {
                    id: beforeCursor

                    font: fieldInput.font
                    text: fieldInput.text.slice(0, fieldInput.cursorPosition)
                }
            }
            Text {
                anchors.fill: parent
                visible: !fieldInput.text
                text: field.placeholder
                font: fieldInput.font
                color: win.theme.windowText
                opacity: 0.5
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
            }
        }
    }

    // A shortcut in the list: a click runs it, as Enter does while it's the
    // current one, and its buttons edit or delete it. One of Koil's own has
    // a lock instead, says where it works, and is dimmed where vim is if
    // it does nothing there; the first of them is under a heading.
    component ShortcutRow: AbstractButton {
        id: row

        // One of `rows`. It comes with the shortcut, as the shortcuts
        // change before the list does.
        required property var modelData
        // Its row, or -1 for the one drawn under the pointer (see
        // shortcutList's dragFrom).
        required property int index
        readonly property int at: modelData.at
        readonly property var shortcut: modelData.shortcut
        readonly property bool own: modelData.own
        readonly property real headingHeight: modelData.heading ? 26 * win.zoom : 0
        readonly property bool usable: own ? win.app.commandHere(shortcut.keys) : shortcut.enabled
        readonly property Item editButton: editIcon
        readonly property Item deleteButton: deleteIcon
        // Highlighted while the keys are in the search, where Up and Down
        // move it and Enter runs it, or on its buttons.
        readonly property bool current: row.ListView.isCurrentItem
            && (searchField.input.activeFocus || editIcon.activeFocus || deleteIcon.activeFocus)

        // How far it makes room for the one dragged: it's in the row that
        // one came from, or goes to, or between.
        readonly property real shift: {
            const from = shortcutList.dragFrom, to = shortcutList.dragTo;
            return from < 0 || index < 0 ? 0 : index > from && index <= to ? -shortcutList.rowHeight
                : index < from && index >= to ? shortcutList.rowHeight : 0;
        }

        width: ListView.view.width
        implicitHeight: shortcutList.rowHeight + headingHeight
        opacity: index >= 0 && index === shortcutList.dragFrom ? 0 : 1
        transform: Translate {
            y: row.shift

            Behavior on y {
                enabled: shortcutList.dragFrom >= 0

                NumberAnimation {
                    duration: 100
                }
            }
        }
        topInset: headingHeight
        topPadding: headingHeight
        focusPolicy: Qt.NoFocus
        hoverEnabled: true
        Accessible.name: win.titleOf(shortcut)
        Accessible.description: own ? qsTr("Built-in, which runs it") : qsTr("Runs it")
        onClicked: win.run(modelData)

        background: Rectangle {
            radius: 3 * win.zoom
            color: row.current ? win.theme.checked : row.hovered && !headingArea.containsMouse ? win.theme.hover
                : "transparent"
        }
        Text {
            visible: row.headingHeight > 0
            height: row.headingHeight
            leftPadding: 6 * win.zoom
            verticalAlignment: Text.AlignVCenter
            text: qsTr("Built-in shortcuts, which can't be changed")
            font.pixelSize: Math.round(12 * win.zoom)
            color: win.theme.windowText
            opacity: 0.6

            // Not a part of the row, which a click here doesn't run.
            MouseArea {
                id: headingArea

                width: row.width
                height: parent.height
                enabled: parent.visible
                hoverEnabled: true
            }
        }
        contentItem: RowLayout {
            spacing: 8 * win.zoom

            Text {
                Layout.fillWidth: true
                leftPadding: 6 * win.zoom
                // Keys (it has no name) in the editor's font, and with
                // neither a name nor keys, the keys it runs, colored.
                readonly property bool showsKeys: !row.shortcut.name && !row.shortcut.keys
                text: showsKeys ? win.styledKeys(row.shortcut.macro) : win.titleOf(row.shortcut)
                font.family: row.shortcut.name ? Application.font.family : win.theme.font.family
                font.pixelSize: Math.round(13 * win.zoom)
                color: win.theme.windowText
                opacity: row.usable ? 1 : 0.5
                elide: Text.ElideRight
                textFormat: showsKeys ? Text.StyledText : Text.PlainText
            }
            Text {
                visible: text !== ""
                text: row.own ? row.shortcut.where : win.modeLabel(row.shortcut)
                font.pixelSize: Math.round(12 * win.zoom)
                color: win.theme.windowText
                opacity: 0.6
            }
            KeyCap {
                visible: row.shortcut.name !== "" && row.shortcut.keys !== ""
                opacity: row.usable ? 1 : 0.5
                theme: win.theme
                text: win.app.keysName(row.shortcut.keys)
                padding: 5 * win.zoom
                textColor: win.theme.windowText
            }
            WindowButton {
                id: editIcon

                visible: !row.own
                iconPath: "M10.5 3 L13 5.5 L6 12.5 L3 13 L3.5 10 Z M9 4.5 L11.5 7"
                tip: qsTr("Edit")
                onClicked: win.edit(row.at)
            }
            WindowButton {
                id: deleteIcon

                visible: !row.own
                Layout.rightMargin: 2 * win.zoom
                iconPath: "M3 4.5 H13 M6.5 4.5 V3 H9.5 V4.5 M4.5 4.5 L5.2 13 H10.8 L11.5 4.5 M6.8 7 V11 M9.2 7 V11"
                tip: qsTr("Delete")
                onClicked: win.remove(row.at)
            }
            // In the room of the two buttons, under the trash, so the
            // keys line up with the user's.
            Item {
                visible: row.own
                Layout.rightMargin: 2 * win.zoom
                implicitWidth: 52 * win.zoom
                implicitHeight: 22 * win.zoom

                Icon {
                    anchors.right: parent.right
                    anchors.rightMargin: 3 * win.zoom
                    anchors.verticalCenter: parent.verticalCenter
                    theme: win.theme
                    path: "M4 7.5 H12 V13.5 H4 Z M5.5 7.5 V5.5 A2.5 2.5 0 0 1 10.5 5.5 V7.5"
                    color: win.theme.windowText
                    opacity: 0.6

                    HoverHandler {
                        id: lockHover
                    }
                    Tip {
                        theme: win.theme
                        visible: lockHover.hovered
                        text: qsTr("Built-in: it can't be changed")
                        x: Math.round((parent.width - width) / 2)
                        y: parent.height + 9 * win.zoom
                    }
                }
            }
        }
    }

    // A shortcut on the export page (a row of its list: `{ item }`, the
    // shortcut's index), with a box that says whether it's picked: a click
    // on the row (or Space on the current one) picks it or leaves it out.
    // The current one has the keys, as a ListView gives them, which are
    // the list's, before its own (Space would click it, which picks it
    // alone, not the rows v selected).
    component ExportRow: AbstractButton {
        id: pick

        required property var modelData
        required property int index
        // None, once the page is left (the rows go after it).
        readonly property var shortcut: win.exported[modelData.item]
            ?? ({ name: "", keys: "", macro: "", normal: false, visual: false, enabled: false })
        readonly property bool picked: win.exportPicks.picked[modelData.item] === true
        readonly property bool current: win.exportPicks.rowShown && index === win.exportPicks.row
            && (exportList.activeFocus || win.exportPicks.filtering)
        // One of the rows v selected, drawn as the editor's marked lines.
        readonly property bool selected: win.exportPicks.anchor >= 0 && index >= win.exportPicks.selectedRows[0]
            && index <= win.exportPicks.selectedRows[1]

        width: ListView.view.width
        implicitHeight: 30 * win.zoom
        focusPolicy: Qt.NoFocus
        hoverEnabled: true
        Accessible.role: Accessible.CheckBox
        Accessible.name: win.titleOf(shortcut)
        Accessible.checkable: true
        Accessible.checked: picked
        Keys.onPressed: event => exportList.pressed(event)
        onClicked: {
            exportList.forceActiveFocus();
            win.exportPicks.clickRow(index);
        }

        background: Rectangle {
            radius: 3 * win.zoom
            color: pick.selected ? win.theme.marked : pick.current ? win.theme.checked
                : pick.hovered ? win.theme.hover : "transparent"
        }
        contentItem: RowLayout {
            spacing: 8 * win.zoom

            Check {
                Layout.leftMargin: 6 * win.zoom
                theme: win.theme
                checked: pick.picked
                focusPolicy: Qt.NoFocus
                Accessible.ignored: true
                onClicked: pick.clicked()
            }
            Text {
                Layout.fillWidth: true
                // As ShortcutRow shows it.
                readonly property bool showsKeys: !pick.shortcut.name && !pick.shortcut.keys
                text: showsKeys ? win.styledKeys(pick.shortcut.macro) : win.titleOf(pick.shortcut)
                font.family: pick.shortcut.name ? Application.font.family : win.theme.font.family
                font.pixelSize: Math.round(13 * win.zoom)
                color: win.theme.windowText
                elide: Text.ElideRight
                textFormat: showsKeys ? Text.StyledText : Text.PlainText
            }
            Text {
                text: win.modeLabel(pick.shortcut)
                font.pixelSize: Math.round(12 * win.zoom)
                color: win.theme.windowText
                opacity: 0.6
            }
            KeyCap {
                visible: pick.shortcut.name !== "" && pick.shortcut.keys !== ""
                Layout.rightMargin: 4 * win.zoom
                theme: win.theme
                text: win.app.keysName(pick.shortcut.keys)
                padding: 5 * win.zoom
                textColor: win.theme.windowText
            }
        }
    }

    component FormLabel: Label {
        font.pixelSize: Math.round(13 * win.zoom)
        color: win.theme.windowText
    }

    // Text that matters less, like a hint.
    component Hint: Text {
        font.pixelSize: Math.round(12 * win.zoom)
        color: win.theme.windowText
        opacity: 0.6
        wrapMode: Text.WordWrap
        textFormat: Text.PlainText
        Accessible.role: Accessible.StaticText
        Accessible.name: text
    }

    // A hint with `code` in it, where `:h topic` is a link to the help,
    // which a click shows in a window of its own (main.qml's openHelp), as
    // this one has no `:`.
    component LinkHint: CodeLabel {
        theme: win.theme
        links: true
        font.pixelSize: Math.round(12 * win.zoom)
        color: win.theme.windowText
        opacity: 0.6
        onHelpRequested: topic => win.app.openHelp(topic)
    }

    // The list and the form, as tall as the taller one.
    StackLayout {
        id: pages

        x: 20 * win.zoom
        y: 16 * win.zoom
        width: win.width - 2 * x
        height: win.height - 2 * y
        currentIndex: win.editing ? 1 : win.exporting ? 2 : 0

        ColumnLayout {
            spacing: 10 * win.zoom

            RowLayout {
                Layout.fillWidth: true
                spacing: 8 * win.zoom

                // It has the keys: Up and Down pick a shortcut, Enter runs
                // it, and Esc empties it (see back).
                Field {
                    id: searchField

                    Layout.fillWidth: true
                    label: qsTr("Search shortcuts")
                    placeholder: qsTr("Search")
                    leftRoom: searchIcon.width + 8 * win.zoom

                    Icon {
                        id: searchIcon

                        x: 5 * win.zoom
                        anchors.verticalCenter: parent.verticalCenter
                        theme: win.theme
                        path: "M3 7 A4 4 0 1 0 11 7 A4 4 0 1 0 3 7 Z M10 10 L13.5 13.5"
                        color: win.theme.windowText
                        opacity: 0.6
                    }

                    Connections {
                        target: searchField.input

                        function onTextChanged() {
                            shortcutList.currentIndex = win.rows.length ? 0 : -1;
                            win.message = "";
                        }
                    }
                    onKeyPressed: event => {
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            if (shortcutList.currentIndex >= 0)
                                win.run(win.rows[shortcutList.currentIndex]);
                        } else if ((event.key === Qt.Key_Down || event.key === Qt.Key_Up)
                                && event.modifiers & Qt.AltModifier) {
                            const row = shortcutList.currentIndex;
                            win.moveRow(row, event.key === Qt.Key_Down ? row + 1 : row - 1);
                        } else if (event.key === Qt.Key_Down)
                            shortcutList.incrementCurrentIndex();
                        else if (event.key === Qt.Key_Up)
                            shortcutList.decrementCurrentIndex();
                        else if (event.matches(StandardKey.Undo) && win.undoesRemove())
                            win.undoRemove();
                        else
                            return;
                        event.accepted = true;
                    }
                }
                // Koil's own keys (the built-in shortcuts) under the
                // user's, or not (saved).
                WindowButton {
                    id: ownButton

                    iconPath: "M4 7.5 H12 V13.5 H4 Z M5.5 7.5 V5.5 A2.5 2.5 0 0 1 10.5 5.5 V7.5"
                    tip: qsTr("Show Built-in Shortcuts")
                    checked: win.app.showOwnShortcuts
                    Accessible.checkable: true
                    Accessible.checked: checked
                    onClicked: {
                        win.app.changeSetting("showOwnShortcuts", !win.app.showOwnShortcuts);
                        // On a row still shown, if it was on one of Koil's.
                        shortcutList.currentIndex = Math.min(shortcutList.currentIndex, win.rows.length - 1);
                    }
                }
                // Shortcuts from a file another Koil exported (see
                // importFrom), and the user's to one (see startExport).
                WindowButton {
                    id: importButton

                    iconPath: "M8 2.5 V9.5 M5 6.5 L8 9.5 L11 6.5 M3 10.5 V13 H13 V10.5"
                    tip: qsTr("Import Shortcuts…")
                    onClicked: win.chooseImportFile()
                }
                WindowButton {
                    id: exportStart

                    enabled: win.shortcuts.length > 0
                    iconPath: "M8 9.5 V2.5 M5 5.5 L8 2.5 L11 5.5 M3 10.5 V13 H13 V10.5"
                    tip: qsTr("Export Shortcuts…")
                    onClicked: win.startExport()
                }
                WindowButton {
                    id: newButton

                    iconPath: "M4 8 H12 M8 4 V12"
                    tip: qsTr("New Shortcut")
                    shortcuts: [win.isMac ? "⌘N" : "Ctrl+N"]
                    onClicked: win.edit(-1)
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 4 * win.zoom
                color: win.theme.field
                border.color: win.theme.fieldBorder

                ListView {
                    id: shortcutList

                    // Without a heading.
                    readonly property real rowHeight: 30 * win.zoom
                    // The row dragged (-1 for none), one of the user's, and
                    // the one it goes to if it's dropped now: the others
                    // make room there (see ShortcutRow's shift), and the
                    // list changes only as it's dropped, as it makes its
                    // rows anew then.
                    property int dragFrom: -1
                    readonly property int dragTo: dragFrom < 0 ? -1 : dragFrom + Math.round(dragBy / rowHeight)
                    // What it shows, and where its row is.
                    property var dragged: null
                    property real dragY: 0
                    // How far from there the pointer has it, scrolled or
                    // not, among the user's rows.
                    readonly property real dragBy: Math.max(-dragFrom * rowHeight,
                        Math.min((win.shown.length - 1 - dragFrom) * rowHeight,
                        contentY - dragScroll + dragger.centroid.scenePosition.y - dragger.centroid.scenePressPosition.y))
                    // contentY as the drag started.
                    property real dragScroll: 0

                    // Starts to drag the row at `y` in the view, if it's
                    // one of the user's.
                    function drag(y) {
                        const from = indexAt(0, contentY + y);
                        if (from < 0 || from >= win.shown.length)
                            return;
                        dragged = win.rows[from];
                        dragY = itemAtIndex(from).y;
                        dragScroll = contentY;
                        dragFrom = from;
                    }
                    function drop() {
                        const from = dragFrom, to = dragTo;
                        dragFrom = -1;
                        win.moveRow(from, to);
                    }

                    anchors.fill: parent
                    anchors.margins: 4 * win.zoom
                    clip: true
                    model: win.rows
                    currentIndex: -1
                    boundsBehavior: Flickable.StopAtBounds
                    // A mouse's drag moves a row; the wheel, the trackpad
                    // and a finger scroll.
                    acceptedButtons: Qt.NoButton
                    Accessible.name: qsTr("Shortcuts")
                    ScrollIndicator.vertical: ScrollIndicator {}
                    // Changed meanwhile (another window's, a search), its
                    // rows aren't those the drag started with.
                    onModelChanged: dragFrom = -1

                    // Its positions are taken in the window, as its own are
                    // in what scrolls, and don't follow that until the
                    // pointer moves.
                    DragHandler {
                        id: dragger

                        target: null
                        xAxis.enabled: false
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        cursorShape: Qt.ClosedHandCursor
                        onActiveChanged: {
                            if (active)
                                shortcutList.drag(shortcutList.mapFromItem(null, centroid.scenePressPosition).y);
                            else if (shortcutList.dragFrom >= 0)
                                shortcutList.drop();
                        }
                    }
                    // Held by the list's top or bottom, it scrolls, as far
                    // as the user's rows go, faster the further it's held.
                    Timer {
                        readonly property real pointerY: shortcutList.mapFromItem(null, dragger.centroid.scenePosition).y
                        readonly property real edge: shortcutList.rowHeight / 2

                        interval: 16
                        repeat: true
                        running: shortcutList.dragFrom >= 0
                            && (pointerY < edge || pointerY > shortcutList.height - edge)
                        onTriggered: {
                            const list = shortcutList;
                            const past = Math.max(edge - pointerY, pointerY - list.height + edge) / edge;
                            const step = (2 + 8 * Math.min(1, past)) * win.zoom;
                            const top = list.dragY - list.dragFrom * list.rowHeight;
                            const bottom = top + win.shown.length * list.rowHeight - list.height;
                            list.contentY = pointerY < edge ? Math.min(list.contentY, Math.max(top, list.contentY - step))
                                : Math.max(list.contentY, Math.min(bottom, list.contentY + step));
                        }
                    }
                    // The row dragged, under the pointer: not the list's
                    // own, which it hides once that's scrolled out of view.
                    Loader {
                        z: 2
                        y: shortcutList.dragY + shortcutList.dragBy
                        width: shortcutList.width
                        active: shortcutList.dragFrom >= 0
                        sourceComponent: Rectangle {
                            implicitHeight: shortcutList.rowHeight
                            radius: 3 * win.zoom
                            color: win.theme.field
                            border.color: win.theme.accent

                            ShortcutRow {
                                width: parent.width
                                index: -1
                                modelData: shortcutList.dragged
                            }
                        }
                    }

                    // Picked from the search, which keeps the keys.
                    delegate: ShortcutRow {}
                    // Over Koil's own, while the user has none. The text
                    // keeps the height it wraps to (its own, bound to its
                    // implicit one, was a binding loop), which this takes.
                    header: Item {
                        width: shortcutList.width
                        height: noneYet.visible ? noneYet.implicitHeight : 0

                        Hint {
                            id: noneYet

                            width: parent.width
                            visible: !win.shortcuts.length && !win.searchWords.length && win.app.showOwnShortcuts
                            leftPadding: 6 * win.zoom
                            topPadding: 6 * win.zoom
                            bottomPadding: 6 * win.zoom
                            text: qsTr("No shortcuts of yours yet: + makes one.")
                        }
                    }

                    Hint {
                        anchors.centerIn: parent
                        width: parent.width - 40 * win.zoom
                        visible: !shortcutList.count
                        horizontalAlignment: Text.AlignHCenter
                        text: win.searchWords.length ? qsTr("No shortcut matches “%1”.").arg(searchField.input.text.trim())
                            : qsTr("No shortcuts yet: + makes one.")
                    }
                }
            }

            // Or what an export, an import or a delete did, or why it
            // couldn't (not as code: a file's name can have a backquote),
            // with Undo after a delete.
            LinkHint {
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                visible: !win.message
                markup: qsTr("`↑` and `↓` pick one, and `Enter` or a click runs it. Drag one to move it, or %1. More in `:h shortcuts`.")
                    .arg(win.isMac ? "`⌥↑` `⌥↓`" : "`Alt+↑` `Alt+↓`")
            }
            RowLayout {
                Layout.fillWidth: true
                visible: !!win.message
                spacing: 8 * win.zoom

                Hint {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: win.message
                    color: win.failed ? win.theme.error : win.theme.windowText
                    opacity: 1
                }
                FormButton {
                    id: undoButton

                    visible: win.aboutRemoved && win.removed.length > 0
                    text: qsTr("Undo")
                    keys: win.isMac ? "⌘Z" : "Ctrl+Z"
                    onClicked: win.undoRemove()
                }
            }
        }

        ColumnLayout {
            spacing: 12 * win.zoom

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 12 * win.zoom
                rowSpacing: 10 * win.zoom

                FormLabel {
                    text: qsTr("Name")
                }
                Field {
                    id: nameField

                    Layout.fillWidth: true
                    label: qsTr("Name")
                    placeholder: qsTr("Optional, like “Copy the path”")
                }

                FormLabel {
                    text: qsTr("Shortcut")
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6 * win.zoom

                    // The keys that run it, which keys typed here go after
                    // (see typeKey). None is fine: the shortcut then keeps
                    // its keys for later.
                    Rectangle {
                        id: keyBox

                        // As Vim.commandKeys' are written: " c" is Space c.
                        property string keys

                        Layout.maximumWidth: 240 * win.zoom
                        implicitWidth: Math.max(40 * win.zoom, keyText.implicitWidth + 16 * win.zoom)
                        implicitHeight: 26 * win.zoom
                        radius: 4 * win.zoom
                        color: win.theme.field
                        border.color: activeFocus ? win.theme.accent : win.theme.fieldBorder
                        activeFocusOnTab: true
                        Accessible.role: Accessible.EditableText
                        Accessible.name: qsTr("Shortcut keys")
                        Accessible.description: keys ? win.app.keysName(keys) : ""
                        Keys.onPressed: event => win.typeKey(event)

                        // The last keys, if they don't all fit.
                        Text {
                            id: keyText

                            anchors.centerIn: parent
                            width: Math.min(implicitWidth, keyBox.width - 16 * win.zoom)
                            text: keyBox.keys ? win.app.keysName(keyBox.keys) : qsTr("None")
                            font.family: keyBox.keys ? win.theme.font.family : Application.font.family
                            font.pixelSize: Math.round(13 * win.zoom)
                            color: win.theme.windowText
                            opacity: keyBox.keys ? 1 : 0.5
                            elide: Text.ElideLeft
                            textFormat: Text.PlainText
                        }
                        TapHandler {
                            onTapped: keyBox.forceActiveFocus()
                        }
                    }
                    Hint {
                        Layout.fillWidth: true
                        visible: keyBox.activeFocus
                        text: qsTr("Type the keys, like gc (Backspace takes one back)")
                        elide: Text.ElideRight
                        wrapMode: Text.NoWrap
                    }
                }

                FormLabel {
                    text: qsTr("Runs")
                }
                Field {
                    id: macroField

                    Layout.fillWidth: true
                    label: qsTr("Keys it runs")
                    mono: true
                    rightRoom: macroButton.width + 4 * win.zoom
                    placeholder: Qt.platform.os === "osx" ? ":!echo %:p | pbcopy<CR>"
                        : Qt.platform.os === "windows" ? ":!echo %:p | clip<CR>" : ":!echo %:p<CR>"

                    WindowButton {
                        id: macroButton

                        anchors.right: parent.right
                        anchors.rightMargin: 2 * win.zoom
                        anchors.verticalCenter: parent.verticalCenter
                        iconPath: "M5 6.5 L8 9.5 L11 6.5"
                        tip: qsTr("Recorded Macros")
                        onClicked: macroList.visible ? macroList.close() : macroList.open()
                        Keys.onPressed: event => {
                            if (macroList.visible)
                                win.macroKey(event);
                        }
                    }

                    // The registers q records into that hold something,
                    // in its own window, as Settings' font list.
                    DropList {
                        id: macroList

                        property var macros: []
                        // The one Enter takes.
                        property int highlighted: -1

                        theme: win.theme
                        field: macroField
                        maxHeight: 240 * win.zoom
                        model: macros
                        // Its window gets the keys while it's open (see
                        // macroKey).
                        takesKeys: true
                        emptyText: qsTr("No macros recorded: qa records one in a, and q stops.")
                        emptySize: Math.round(12 * win.zoom)
                        onKeyPressed: event => win.macroKey(event)
                        onAboutToShow: {
                            macros = win.app.macroList();
                            highlighted = macros.length ? 0 : -1;
                        }
                        onHighlightedChanged: {
                            if (highlighted >= 0)
                                view.positionViewAtIndex(highlighted, ListView.Contain);
                        }

                        delegate: DropOption {
                            id: macro

                            required property var modelData
                            required property int index
                            readonly property bool highlighted: macroList.highlighted === index

                            theme: win.theme
                            lit: highlighted
                            Accessible.name: "\"" + modelData.name + " " + modelData.keys
                            onHoveredChanged: if (hovered) macroList.highlighted = index
                            onClicked: win.takeMacro(modelData)

                            // The register, dimmed, then its keys.
                            contentItem: Row {
                                leftPadding: 4 * win.zoom
                                rightPadding: 4 * win.zoom
                                spacing: 10 * win.zoom

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: "\"" + macro.modelData.name
                                    font.family: win.theme.font.family
                                    font.pixelSize: Math.round(13 * win.zoom)
                                    color: macro.highlighted ? win.theme.highlightedText : win.theme.dim
                                    textFormat: Text.PlainText
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: macro.width - x - 4 * win.zoom
                                    text: win.styledKeys(macro.modelData.keys, macro.highlighted
                                        ? win.theme.highlightedText : undefined)
                                    font.family: win.theme.font.family
                                    font.pixelSize: Math.round(13 * win.zoom)
                                    color: macro.highlighted ? win.theme.highlightedText : win.theme.windowText
                                    elide: Text.ElideRight
                                    textFormat: Text.StyledText
                                }
                            }
                        }
                    }
                }

                // One line, so the form is as tall before it's first laid
                // out (when the window's height is worked out) as after.
                Item {}
                LinkHint {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.topMargin: -4 * win.zoom
                    markup: qsTr("Keys as `q` records them, like `<CR>`: see `:h keynames`.")
                    wrapMode: TextEdit.NoWrap
                    clip: true
                }

                FormLabel {
                    text: qsTr("Mode")
                }
                // Where it runs: a check for each mode, rather than one of
                // Normal, Visual and Both.
                Row {
                    spacing: 16 * win.zoom

                    FormCheck {
                        id: normalBox

                        text: qsTr("Normal")
                        Accessible.name: qsTr("Normal mode")
                    }
                    FormCheck {
                        id: visualBox

                        text: qsTr("Visual")
                        Accessible.name: qsTr("Visual mode")
                    }
                }

                Item {}
                FormCheck {
                    id: enabledBox

                    text: qsTr("Enabled")
                }
            }

            // Why it can't be saved, or else what of vim's it takes the
            // place of, in room kept for two lines, so the window doesn't
            // change size.
            Hint {
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                Layout.preferredHeight: Math.ceil(2 * problemMetrics.height)
                text: win.problem || win.note
                color: win.problem ? win.theme.error : win.theme.severityColor("warning")
                opacity: 1
                verticalAlignment: Text.AlignTop

                FontMetrics {
                    id: problemMetrics

                    font.pixelSize: Math.round(12 * win.zoom)
                }
            }

            Item {
                Layout.fillHeight: true
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8 * win.zoom

                FormButton {
                    id: deleteButton

                    visible: win.editIndex >= 0
                    text: qsTr("Delete")
                    onClicked: win.remove(win.editIndex)
                }
                Item {
                    Layout.fillWidth: true
                }
                FormButton {
                    id: cancelButton

                    text: qsTr("Cancel")
                    onClicked: win.showList(win.editIndex)
                }
                FormButton {
                    id: saveButton

                    primary: true
                    text: win.editIndex < 0 ? qsTr("Create") : qsTr("Save")
                    enabled: win.canSave
                    onClicked: win.save()
                }
            }
        }

        // Which shortcuts to export (see startExport), each with a box.
        ColumnLayout {
            spacing: 10 * win.zoom

            LinkHint {
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                markup: qsTr("Pick the shortcuts to export to a file, which Import adds to Koil elsewhere. The list's keys are in `:h pick`.")
                opacity: 1
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 4 * win.zoom
                color: win.theme.field
                border.color: exportList.activeFocus ? win.theme.accent : win.theme.fieldBorder

                // Its keys, which its current row has (see ExportRow),
                // or with no row, itself: a list's (see PickList.key), and
                // Y (see exportCurrent).
                ListView {
                    id: exportList

                    // Ctrl-E and Ctrl-Y: `dy` down, as far as it goes.
                    function scrollBy(dy) {
                        contentY = Math.max(originY, Math.min(originY + Math.max(0, contentHeight - height), contentY + dy));
                    }
                    function pressed(event) {
                        if (win.exportPicks.key(event))
                            event.accepted = true;
                        else if (event.key === Qt.Key_Y && event.modifiers === Qt.ShiftModifier) {
                            win.exportCurrent();
                            event.accepted = true;
                        }
                    }

                    anchors.fill: parent
                    anchors.margins: 4 * win.zoom
                    anchors.bottomMargin: 4 * win.zoom + exportSearch.height
                    clip: true
                    model: win.exporting ? win.exportPicks.rows : []
                    currentIndex: -1
                    keyNavigationEnabled: false
                    boundsBehavior: Flickable.StopAtBounds
                    Accessible.name: qsTr("Shortcuts to export")
                    ScrollIndicator.vertical: ScrollIndicator {}
                    Keys.onTabPressed: event => win.tab(event, exportList)
                    Keys.onBacktabPressed: event => win.tab(event, exportList)
                    Keys.onPressed: event => pressed(event)

                    delegate: ExportRow {}
                }

                // The search's line, once / types one.
                ListSearch {
                    id: exportSearch

                    anchors.bottom: parent.bottom
                    anchors.left: parent.left
                    anchors.right: parent.right
                    theme: win.theme
                    picks: win.exportPicks
                    owner: exportList
                    color: win.theme.windowText
                    inset: 10 * win.zoom
                }
            }

            // Why it couldn't export, while the page stays.
            Hint {
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                visible: win.message !== ""
                text: win.message
                color: win.failed ? win.theme.error : win.theme.windowText
                opacity: 1
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8 * win.zoom

                FormButton {
                    id: allButton

                    text: win.exportPicks.allPicked ? qsTr("Select None") : qsTr("Select All")
                    onClicked: win.exportPicks.clickAll()
                }
                Hint {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: qsTr("%1 of %2").arg(win.pickedCount).arg(win.exported.length)
                    wrapMode: Text.NoWrap
                    elide: Text.ElideRight
                }
                FormButton {
                    id: exportCancel

                    text: qsTr("Cancel")
                    onClicked: win.back()
                }
                FormButton {
                    id: exportButton

                    primary: true
                    text: qsTr("Export…")
                    enabled: win.pickedCount > 0
                    onClicked: win.exportPicked()
                }
            }
        }
    }

    // Where the shortcuts picked go, and the file of them to import. The
    // window has the keys again after either, which a native dialog takes.
    PathDialog {
        id: exportDialog

        mode: "save"
        title: qsTr("Export Shortcuts")
        nameFilters: [qsTr("Shortcuts (*.json)")]
        defaultSuffix: "json"
        selectedFile: StandardPaths.writableLocation(StandardPaths.DocumentsLocation) + "/koil_shortcuts.json"
        onPicked: chosen => {
            win.requestActivate();
            win.writeExport(win.document.urlToPath(chosen));
        }
        onRejected: win.requestActivate()
    }
    // The browser's picker's file (see chooseImportFile).
    Connections {
        target: win.document
        enabled: win.app.web
        ignoreUnknownSignals: true

        function onFilePicked(result) {
            const r = JSON.parse(result);
            win.requestActivate();
            if (r.error)
                win.say(r.error, true);
            else if (r.path)
                win.importFrom(r.path);
        }
    }
    PathDialog {
        id: importDialog

        title: qsTr("Import Shortcuts")
        nameFilters: [qsTr("Shortcuts (*.json)"), qsTr("All files (*)")]
        onPicked: chosen => {
            win.requestActivate();
            win.importFrom(win.document.urlToPath(chosen));
        }
        onRejected: win.requestActivate()
    }
}
