pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtTest

import "../qml"
import "../qml/text.js" as Txt

// The Shortcuts window with the keys alone: Tab goes through all of it
// (which Qt's own Tab doesn't on macOS, unless Keyboard navigation is on).
//   QT_QPA_PLATFORM=offscreen qmltestrunner -input tests
TestCase {
    id: tc

    name: "Shortcuts"
    width: 100
    height: 100
    when: windowShown

    TextArea {
        id: editor
    }

    Theme {
        id: theme

        palette: editor.palette
        font: editor.font
    }

    // main.qml, as far as the window needs it.
    QtObject {
        id: app

        // Koil in a browser (see test_webImportExport).
        property bool web: false
        property var shortcuts: []
        readonly property var ownShortcuts: [
            { keys: "  ", name: "Apply", normal: true, visual: false, where: "" },
            { keys: " q", name: "List your shortcuts", normal: true, visual: true, where: "" },
            { keys: "g.", name: "Toggle hidden", normal: true, visual: false, where: "Listing" },
            { keys: "-", name: "Up", normal: true, visual: false, where: "" }
        ]
        readonly property var menuShortcuts: [{ keys: "<D-s>", name: "Save", normal: true, visual: true, where: "" }]
        property bool showOwnShortcuts: false
        // Koil's own keys that do something where vim is.
        property var here: ["  ", " q", "-"]
        // The keys of the shortcuts run (Koil's own as "own:" and theirs).
        property var ran: []
        property real x: 0
        property real y: 0
        property real width: 900
        property real height: 600

        function saveShortcuts(list) {
            shortcuts = list;
        }
        function runShortcut(s, own) {
            ran = ran.concat([own ? "own:" + s.keys : s.macro]);
        }
        function commandHere(keys) {
            return here.includes(keys);
        }
        function changeSetting(name, value) {
            if (name === "showOwnShortcuts")
                showOwnShortcuts = value;
        }
        function keyParts(text) {
            return text.split(/(<CR>)/).filter(t => t).map(t => ({ text: t, special: t === "<CR>" }));
        }
        function keyTokens(text) {
            return text.match(/<[A-Za-z-]+>|[\s\S]/g) || [];
        }
        // As Vim.keysName.
        function keysName(text) {
            let name = "";
            for (const k of keyTokens(text))
                name += k === " " ? (name && !name.endsWith(" ") ? " " : "") + "Space " : k;
            return name.trim();
        }
        function keyToken(event) {
            if (event.key === Qt.Key_Backspace)
                return "<BS>";
            if (event.key === Qt.Key_K && event.modifiers & Qt.MetaModifier)
                return "<C-k>";
            if (event.key === Qt.Key_Backtab)
                return "<S-Tab>";
            // Esc and Enter with Cmd or Shift
            const named = { [Qt.Key_Escape]: "Esc", [Qt.Key_Return]: "CR" }[event.key];
            if (named)
                return event.modifiers & Qt.ControlModifier ? "<D-" + named + ">"
                    : event.modifiers & Qt.ShiftModifier ? "<S-" + named + ">" : "<" + named + ">";
            // Cmd
            if (event.key >= Qt.Key_A && event.key <= Qt.Key_Z && event.modifiers & Qt.ControlModifier)
                return "<D-" + String.fromCharCode(event.key - Qt.Key_A + 97) + ">";
            return event.text || null;
        }
        // Vim's x, and z, which only starts its commands.
        function vimCommandIn(text, visual) {
            return text[0] === "x" ? { keys: "x", whole: true } : text === "z" ? { keys: "z", whole: false } : null;
        }
        function macroList() {
            return [{ name: "q", keys: ":!ls<CR>" }, { name: "w", keys: "dd" }];
        }
    }

    // Document, as far as the window needs it: files are kept here, by
    // their path.
    QtObject {
        id: doc

        property var files: ({})
        // What the web's Export downloaded, and what its picker gives.
        property var downloaded: []
        property string picked: ""

        signal filePicked(string result)

        function exportPath(dir, path) {
            downloaded.push(path);
            return "";
        }
        function pickFile() {
            filePicked(JSON.stringify(picked === "denied" ? { path: "", error: "Can't read what was picked: denied" }
                : { path: picked, error: "" }));
        }
        function readText(path) {
            return JSON.stringify(path in files ? { text: files[path] } : { error: "Can't open `" + path + "`" });
        }
        function writeText(path, text) {
            if (path.startsWith("/locked/"))
                return "Can't save `" + path + "`";
            files[path] = text;
            return "";
        }
    }

    ShortcutsWindow {
        id: win

        app: app
        theme: theme
        document: doc
    }

    // The list the macros (and Settings' fonts and shells) are in, with
    // its rows made in another file, as the windows' are.
    DropList {
        id: drop

        theme: theme
        field: editor
        model: ["a", "b"]

        delegate: DropOption {
            required property string modelData

            // Not `theme`: in here, that's this row's own.
            theme: drop.theme
            text: modelData
        }
    }

    function init() {
        app.shortcuts = [
            { name: "Copy", keys: " c", macro: "yy", normal: true, visual: false, enabled: true },
            { name: "", keys: " e", macro: "dd", normal: true, visual: true, enabled: true }
        ];
        app.ran = [];
        app.showOwnShortcuts = false;
        app.web = false;
        doc.files = {};
        doc.downloaded = [];
        doc.picked = "";
        win.removed = [];
        win.open();
        tryVerify(hasKeys);
        tryVerify(() => focused() !== "none");
    }

    function cleanup() {
        drop.close();
        // Its window is done closing only once the events are gone
        // through, and it gives the keys to the window it was in (this
        // TestCase's) then: after the next test opened `win`, without this,
        // whose keys went nowhere (offscreen, where nothing else is slow
        // enough to hide it). It has to be done before `win` closes too.
        wait(0);
        win.close();
    }

    // What has the keys, by its accessible name (a row's is its title).
    function focused() {
        keepKeys();
        const f = win.activeFocusItem;
        return f ? f.Accessible.name || String(f).split("(")[0] : "none";
    }

    // Gives the window the keys back if it lost them. macOS takes the
    // app's activation away once, about half a second after it starts,
    // while another app is in front (the one the tests were started from),
    // and won't give it back for the window asking: then no window has the
    // keys, and keys sent go nowhere. Showing the window again, in front,
    // gives it the keys (the app stays inactive, but the keys sent are
    // Qt's own), and keeps what it shows.
    function keepKeys() {
        if (win.visible && !hasKeys()) {
            if (!win.active) {
                win.hide();
                win.show();
                win.raise();
                win.requestActivate();
            }
            tryVerify(hasKeys);
        }
    }

    // Whether the window has the keys. Not only whether it's active: a
    // window is active while the one it's transient for (this TestCase's)
    // is, as it was on Windows from when it opened until the system gave
    // it the keys, a moment after, and the keys sent meanwhile went to
    // this TestCase's window. That one's active focus is gone once it has
    // them.
    function hasKeys() {
        return win.active && !tc.Window.window.contentItem.activeFocus;
    }

    // A key, to the window (see keepKeys).
    function press(key, modifiers) {
        keepKeys();
        keyClick(key, modifiers);
    }

    function tab(n) {
        for (let i = 0; i < (n || 1); i++)
            press(Qt.Key_Tab);
    }

    function type(text) {
        for (const ch of text)
            press(ch);
    }

    function back(n) {
        for (let i = 0; i < (n || 1); i++)
            press(Qt.Key_Backtab, Qt.ShiftModifier);
    }

    // The search has the keys: typing searches, Up and Down pick a
    // shortcut, Enter runs it, and Tab goes to the picked one's buttons,
    // then +.
    function test_list() {
        compare(focused(), "Search shortcuts");
        compare(win.currentShortcut(), 0);
        const order = [];
        for (let i = 0; i < 6; i++) {
            tab();
            order.push(focused());
        }
        compare(order, ["Edit", "Delete", "Show Built-in Shortcuts", "Import Shortcuts…", "Export Shortcuts…",
            "New Shortcut"]);
        tab();
        back();
        compare(focused(), "New Shortcut");
        tab();
        // letters search, rather than move
        type("jk");
        compare(win.shown, []);
        press(Qt.Key_Escape);
        verify(win.visible);
        compare(win.shown, [0, 1]);
        press(Qt.Key_Down);
        compare(win.currentShortcut(), 1);
        press(Qt.Key_Down);
        compare(win.currentShortcut(), 1);
        press(Qt.Key_Up);
        compare(win.currentShortcut(), 0);
        // the picked one's trash
        press(Qt.Key_Down);
        tab(2);
        compare(focused(), "Delete");
        press(Qt.Key_Space);
        compare(app.shortcuts.map(s => s.name), ["Copy"]);
        compare(focused(), "Search shortcuts");
        press(Qt.Key_Return);
        compare(app.ran, ["yy"]);
        verify(!win.visible);
    }

    // The form, from the pencil: Tab through it both ways, the checkboxes
    // (a mode each, and Enabled) and the buttons with Space, the key, a
    // macro picked, and Enter, which saves from anything.
    function test_form() {
        press(Qt.Key_Down);
        tab();
        compare(focused(), "Edit");
        press(Qt.Key_Return);
        verify(win.editing);
        compare(focused(), "Name");
        const order = [];
        for (let i = 0; i < 10; i++) {
            tab();
            order.push(focused());
        }
        compare(order, ["Shortcut keys", "Keys it runs", "Recorded Macros", "Normal mode", "Visual mode",
            "Enabled", "Delete", "Cancel", "Save", "Name"]);
        back();
        compare(focused(), "Save");
        tab(5);
        compare(focused(), "Normal mode");
        verify(win.draft.normal);
        verify(win.draft.visual);
        press(Qt.Key_Space);
        verify(!win.draft.normal);
        verify(win.draft.visual);
        // in neither mode, it can't be saved
        tab();
        press(Qt.Key_Space);
        compare(win.problem, "It runs in neither mode: check Normal, Visual or both.");
        verify(!win.canSave);
        press(Qt.Key_Return);
        verify(win.editing);
        press(Qt.Key_Space);
        compare(win.problem, "");
        tab();
        press(Qt.Key_Space);
        compare(win.draft.enabled, false);
        press(Qt.Key_Space);
        compare(win.draft.enabled, true);
        // the macros, with the keys
        back(3);
        compare(focused(), "Recorded Macros");
        press(Qt.Key_Space);
        press(Qt.Key_Return);
        compare(win.draft.macro, ":!ls<CR>");
        compare(focused(), "Keys it runs");
        verify(win.editing);
        tab();
        press(Qt.Key_Space);
        press(Qt.Key_Down);
        press(Qt.Key_Return);
        compare(win.draft.macro, "dd");
        // Tab while they're listed goes on from the button
        tab();
        press(Qt.Key_Space);
        tab();
        compare(focused(), "Normal mode");
        back(3);
        compare(focused(), "Shortcut keys");
        // after the keys it had
        press("x");
        compare(win.draft.keys, " ex");
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        compare(win.draft.keys, " ");
        press(Qt.Key_Space);
        press("x");
        compare(win.draft.keys, "  x");
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        press("x");
        tab(8);
        compare(focused(), "Save");
        press(Qt.Key_Space);
        verify(!win.editing);
        compare(app.shortcuts[1].keys, " x");
        verify(!app.shortcuts[1].normal);
        verify(app.shortcuts[1].visual);
        compare(focused(), "Search shortcuts");
        compare(win.currentShortcut(), 1);
    }

    // Enter saves from anything in the form, not only a field.
    // Another window changes the list while a shortcut's form shows (each
    // has its own Shortcuts window): Save and Delete are still for that
    // shortcut, wherever it is now, and once it's gone, Save adds it.
    function test_changedElsewhere() {
        const s = name => ({ name: name, keys: "", macro: name, normal: true, visual: false, enabled: true });
        const names = () => app.shortcuts.map(s => s.name).join(" ");
        app.shortcuts = ["one", "two", "three", "four"].map(s);
        win.edit(1);
        app.shortcuts = ["two", "three", "four"].map(s);
        compare(win.editIndex, 0);
        win.activeFocusItem.text = "TWO";
        win.save();
        compare(names(), "TWO three four");
        verify(!win.editing);
        win.edit(2);
        app.shortcuts = ["four", "TWO", "three"].map(s);
        win.remove(win.editIndex);
        compare(names(), "TWO three");
        win.edit(0);
        app.shortcuts = ["three"].map(s);
        compare(win.editIndex, -1);
        win.save();
        compare(names(), "three TWO");
        // The export's list is as it was when it opened.
        win.startExport();
        app.shortcuts = ["TWO"].map(s);
        win.writeExport("/shared.json");
        compare(JSON.parse(doc.files["/shared.json"]).map(s => s.name), ["three", "TWO"]);
    }

    function test_enterSaves() {
        tab();
        press(Qt.Key_Return);
        verify(win.editing);
        tab(4);
        compare(focused(), "Normal mode");
        press(Qt.Key_Space);
        tab();
        press(Qt.Key_Space);
        press(Qt.Key_Return);
        verify(!win.editing);
        verify(!app.shortcuts[0].normal);
        verify(app.shortcuts[0].visual);
        tab();
        press(Qt.Key_Return);
        tab(6);
        compare(focused(), "Enabled");
        press(Qt.Key_Space);
        press(Qt.Key_Enter);
        verify(!win.editing);
        compare(app.shortcuts[0].enabled, false);
        // and Cancel and Delete still do what they say, with Space
        tab();
        press(Qt.Key_Return);
        tab(8);
        compare(focused(), "Cancel");
        press(Qt.Key_Space);
        verify(!win.editing);
        compare(app.shortcuts.length, 2);
    }

    // Keys written out, with the names of keys in their color, and the
    // rest as it is.
    function test_styledKeys() {
        compare(win.styledKeys("a  b<CR>&<x>", "#ff0000"),
            "a&nbsp;&nbsp;b<font color=\"#ff0000\">&lt;CR&gt;</font>&amp;&lt;x&gt;");
    }

    // With the lock button on, Koil's own keys are listed under the user's
    // shortcuts, to run but not to change: Tab goes from one to the
    // button, and Enter runs one only where it does something.
    function test_own() {
        compare(win.rows.map(r => r.at), [0, 1]);
        back(4);
        compare(focused(), "Show Built-in Shortcuts");
        press(Qt.Key_Space);
        verify(app.showOwnShortcuts);
        compare(win.rows.map(r => r.own ? "own:" + r.shortcut.keys : r.at), [0, 1, "own:  ", "own: q", "own:g.",
            "own:-"]);
        compare(win.rows.map(r => r.heading), [false, false, true, false, false, false]);
        tab(4);
        compare(focused(), "Search shortcuts");
        press(Qt.Key_Down);
        press(Qt.Key_Down);
        press(Qt.Key_Down);
        press(Qt.Key_Down);
        compare(win.currentShortcut(), -1);
        tab();
        compare(focused(), "Show Built-in Shortcuts");
        tab(4);
        // g. only in the listing
        press(Qt.Key_Return);
        compare(app.ran, []);
        verify(win.visible);
        press(Qt.Key_Up);
        press(Qt.Key_Return);
        compare(app.ran, ["own: q"]);
        verify(!win.visible);
    }

    // With none of the user's shortcuts, Koil's own are all the list has,
    // and the search goes through them.
    function test_ownOnly() {
        app.shortcuts = [];
        compare(win.rows.length, 0);
        // with the hint over them, which once was a binding loop
        failOnWarning(/Binding loop/);
        app.showOwnShortcuts = true;
        compare(win.rows.length, 4);
        compare(win.currentShortcut(), -1);
        type("toggle");
        compare(win.shown, []);
        compare(win.shownOwn, [2]);
        press(Qt.Key_Return);
        compare(app.ran, []);
    }

    // Any keys can run a shortcut, except Koil's own, keys that start them
    // or start with them, and another shortcut's (that's on, in the same
    // mode), as one of the two would never run; nor keys that start with a
    // count or a register. Keys of vim's can, but it says so.
    function test_keys() {
        press(Qt.Key_N, Qt.ControlModifier);
        tab(2);
        type("d");
        back();
        compare(focused(), "Shortcut keys");
        verify(win.canSave);
        compare(win.problem, "");
        type("gc");
        compare(win.draft.keys, "gc");
        compare(win.problem, "");
        compare(win.note, "");
        verify(win.canSave);
        press(Qt.Key_K, Qt.MetaModifier);
        compare(win.draft.keys, "gc<C-k>");
        press(Qt.Key_Backspace);
        // Cmd+W too, rather than closing the window
        press(Qt.Key_W, Qt.ControlModifier);
        verify(win.visible);
        compare(win.draft.keys, "gc<D-w>");
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        // the menus' keys, which vim never gets
        press(Qt.Key_S, Qt.ControlModifier);
        compare(win.problem, "<D-s> is the built-in “Save”.");
        press(Qt.Key_Backspace);
        type("g");
        compare(win.problem, "g starts the built-in g. (“Toggle hidden”).");
        verify(!win.canSave);
        type(".x");
        compare(win.problem, "g.x starts with the built-in g. (“Toggle hidden”).");
        press(Qt.Key_Backspace);
        compare(win.problem, "g. is the built-in “Toggle hidden”.");
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        press(Qt.Key_Space);
        compare(win.problem, "Space starts the built-in Space Space (“Apply”).");
        press("c");
        compare(win.problem, "Space c already runs “Copy” in normal mode.");
        press("x");
        compare(win.problem, "Space cx starts with Space c, which already runs “Copy” in normal mode.");
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        press("e");
        compare(win.problem, "Space e already runs “dd”.");
        // Koil's - is normal mode's, and Space c is too
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        press("-");
        compare(win.problem, "- is the built-in “Up”.");
        tab(3);
        press(Qt.Key_Space);
        tab();
        press(Qt.Key_Space);
        verify(!win.draft.normal);
        verify(win.draft.visual);
        compare(win.problem, "");
        back(4);
        press(Qt.Key_Backspace);
        press(Qt.Key_Space);
        press("c");
        compare(win.problem, "");
        // nor if it's off
        tab(3);
        press(Qt.Key_Space);
        compare(win.problem, "Space c already runs “Copy” in normal mode.");
        tab(2);
        press(Qt.Key_Space);
        compare(win.draft.enabled, false);
        compare(win.problem, "");
        back(5);
        compare(focused(), "Shortcut keys");
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        type("2x");
        compare(win.problem, "2x can't start with 2, which is a count.");
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        // vim's
        type("xa");
        compare(win.problem, "");
        compare(win.note, "It takes the place of vim's x.");
        verify(win.canSave);
        press(Qt.Key_Backspace);
        press(Qt.Key_Backspace);
        type("z");
        compare(win.note, "It takes the place of vim's commands that start with z.");
        press(Qt.Key_Return);
        verify(!win.editing);
        compare(app.shortcuts[2].keys, "z");
    }

    // In the key box, Tab, Esc and Enter with a modifier are keys, and so
    // is Shift+Tab, rather than going back; alone, Tab goes on, Enter
    // saves and Esc goes back to the list.
    function test_modifiedKeys() {
        press(Qt.Key_N, Qt.ControlModifier);
        tab();
        compare(focused(), "Shortcut keys");
        press(Qt.Key_Backtab, Qt.ShiftModifier);
        compare(focused(), "Shortcut keys");
        press(Qt.Key_Escape, Qt.ControlModifier);
        press(Qt.Key_Return, Qt.ControlModifier);
        press(Qt.Key_Escape, Qt.ShiftModifier);
        compare(win.draft.keys, "<S-Tab><D-Esc><D-CR><S-Esc>");
        verify(win.editing);
        tab();
        compare(focused(), "Keys it runs");
        type("x");
        back();
        compare(focused(), "Shortcut keys");
        press(Qt.Key_Return);
        verify(!win.editing);
        compare(app.shortcuts[2].keys, "<S-Tab><D-Esc><D-CR><S-Esc>");
        press(Qt.Key_N, Qt.ControlModifier);
        tab();
        press(Qt.Key_Escape);
        verify(!win.editing);
        compare(app.shortcuts.length, 3);
    }

    // Typing searches the names, keys and keys run, which every word must
    // match. Esc empties the search, and with none, closes.
    function test_search() {
        type("dd");
        compare(win.shown, [1]);
        compare(win.currentShortcut(), 1);
        press(Qt.Key_Escape);
        verify(win.visible);
        compare(win.shown, [0, 1]);
        type("Cop");
        compare(win.shown, [0]);
        type(" zz");
        compare(win.shown, []);
        press(Qt.Key_Escape);
        // a key matches as a word, not as a part of "space"
        type("pa");
        compare(win.shown, []);
        press(Qt.Key_Escape);
        type("space E");
        compare(win.shown, [1]);
        press(Qt.Key_Escape);
        // Koil's own too, under the user's, if they're shown
        type("space");
        compare(win.shownOwn, []);
        app.showOwnShortcuts = true;
        compare(win.shownOwn, [0, 1]);
        app.showOwnShortcuts = false;
        press(Qt.Key_Escape);
        // Up and Down pick a match, and Enter runs it
        type("space");
        compare(win.shown, [0, 1]);
        press(Qt.Key_Down);
        press(Qt.Key_Return);
        compare(app.ran, ["dd"]);
        verify(!win.visible);
    }

    // Esc with no search closes the window.
    function test_close() {
        press(Qt.Key_Escape);
        verify(!win.visible);
    }

    // Cmd+N (Ctrl+N) adds one, as + does.
    function test_add() {
        press(Qt.Key_N, Qt.ControlModifier);
        verify(win.editing);
        compare(focused(), "Name");
        type("New");
        tab(2);
        type("x");
        press(Qt.Key_Return);
        verify(!win.editing);
        compare(app.shortcuts.map(s => s.name), ["Copy", "", "New"]);
        compare(focused(), "Search shortcuts");
        compare(win.currentShortcut(), 2);
    }

    // A DropList's rows are made: an inline component of DropList.qml,
    // which binds them to it (ComponentBehavior: Bound), Qt made none from
    // another file, so the lists were empty.
    function test_dropRows() {
        drop.open();
        tryVerify(() => drop.opened);
        tryVerify(() => drop.view.itemAtIndex(1) !== null);
        const row = drop.view.itemAtIndex(1) as DropOption;
        compare(row.text, "b");
    }

    // Export asks which to export, all picked at first: Space picks the
    // current one or leaves it out, `a` all or none, Tab goes to the
    // buttons, Esc back to the list. They're saved as the settings keep
    // them (a dialog asks where; writeExport is what it calls).
    function test_export() {
        back(2);
        compare(focused(), "Export Shortcuts…");
        press(Qt.Key_Space);
        verify(win.exporting);
        // its current row, which a ListView gives the keys
        compare(focused(), "Copy");
        const picks = win.exportPicks;
        compare(picks.picked, [true, true]);
        verify(picks.rowShown);
        press(Qt.Key_Space);
        compare(picks.picked, [false, true]);
        press(Qt.Key_A);
        compare(picks.picked, [true, true]);
        press(Qt.Key_A);
        compare(picks.picked, [false, false]);
        compare(win.pickedCount, 0);
        press(Qt.Key_Down);
        press(Qt.Key_Space);
        compare(picks.picked, [false, true]);
        const order = [];
        for (let i = 0; i < 4; i++) {
            tab();
            order.push(focused());
        }
        compare(order, ["Select All", "Cancel", "Export…", "Space e"]);
        // A file that can't be written says why, on the page.
        win.writeExport("/locked/s.json");
        verify(win.exporting);
        compare(win.message, "Can't save `/locked/s.json`");
        verify(win.failed);
        win.writeExport("/x/s.json");
        verify(!win.exporting);
        compare(JSON.parse(doc.files["/x/s.json"]), [app.shortcuts[1]]);
        compare(win.message, "Exported 1 shortcut to “s.json”.");
        verify(!win.failed);
        compare(focused(), "Search shortcuts");
        // Esc leaves the page, exporting nothing.
        win.startExport();
        press(Qt.Key_Escape);
        verify(!win.exporting);
        verify(win.visible);
        compare(win.message, "");
    }

    // The export page's list has the keys of every list to pick from (see
    // PickList), as a question's: j, k, g and G move, x picks, v selects
    // rows, / searches, and Esc ends a selection or a search before it
    // leaves the page.
    function test_exportListKeys() {
        win.startExport();
        const picks = win.exportPicks;
        compare(picks.rows.length, 2);
        compare(picks.row, 0);
        press(Qt.Key_J);
        compare(picks.row, 1);
        press(Qt.Key_K);
        compare(picks.row, 0);
        press(Qt.Key_G, Qt.ShiftModifier);
        compare(picks.row, 1);
        press(Qt.Key_G);
        compare(picks.row, 0);
        press(Qt.Key_X);
        compare(picks.picked, [false, true]);
        // Ctrl-D, Ctrl-F and PageDown go down by pages, as far as the last
        // row, and Ctrl-U, Ctrl-B and PageUp back up; End and Home go to
        // the last and first.
        const ctrl = Qt.platform.os === "osx" ? Qt.MetaModifier : Qt.ControlModifier;
        verify(picks.pageRows > 2);
        for (const [down, up] of [[Qt.Key_D, Qt.Key_U], [Qt.Key_F, Qt.Key_B]]) {
            press(down, ctrl);
            compare(picks.row, 1);
            press(up, ctrl);
            compare(picks.row, 0);
        }
        press(Qt.Key_PageDown);
        compare(picks.row, 1);
        press(Qt.Key_PageUp);
        compare(picks.row, 0);
        press(Qt.Key_End);
        compare(picks.row, 1);
        press(Qt.Key_Home);
        compare(picks.row, 0);
        // Ctrl-E and Ctrl-Y scroll, leaving the cursor.
        press(Qt.Key_E, ctrl);
        press(Qt.Key_Y, ctrl);
        compare(picks.row, 0);
        compare(picks.picked, [false, true]);
        // v selects both rows, and Space picks them, as one is left out.
        press(Qt.Key_V);
        press(Qt.Key_J);
        compare(picks.selectedRows, [0, 1]);
        press(Qt.Key_Space);
        compare(picks.picked, [true, true]);
        compare(picks.anchor, -1);
        // Esc ends a selection, and stays on the page.
        press(Qt.Key_V);
        press(Qt.Key_Escape);
        compare(picks.anchor, -1);
        verify(win.exporting);
        // / searches: only the shortcuts that have what's typed show, and
        // Enter keeps the search rather than exporting.
        press(Qt.Key_Slash);
        verify(picks.filtering);
        type("dd");
        compare(picks.rows.map(row => row.item), [1]);
        press(Qt.Key_Return);
        verify(!picks.filtering);
        verify(win.exporting);
        compare(focused(), "Space e");
        // `a` leaves out those that show; the other stays picked.
        press(Qt.Key_A);
        compare(picks.picked, [true, false]);
        // Esc shows them all again, and the next one leaves the page.
        press(Qt.Key_Escape);
        compare(picks.filter, "");
        compare(picks.rows.length, 2);
        verify(win.exporting);
        // Y takes the cursor's shortcut, picked or not.
        win.exportOnly = [1];
        win.writeExport("/x/one.json");
        compare(JSON.parse(doc.files["/x/one.json"]), [app.shortcuts[1]]);
        win.startExport();
        compare(win.exportOnly, null);
        press(Qt.Key_Escape);
        verify(!win.exporting);
    }

    // Import adds the shortcuts of a file after the user's, but those
    // already here; one whose keys can't be used here (taken, by the
    // user's or Koil's) comes in off. A file that isn't shortcuts, or
    // can't be read, says why.
    function test_import() {
        doc.files["/in.json"] = JSON.stringify([
            { name: "Copy", keys: " c", macro: "yy", normal: true, visual: false, enabled: true },
            { name: "Same keys", keys: " c", macro: "p", normal: true, visual: false, enabled: true },
            { name: "Save", keys: "<D-s>", macro: ":w<CR>", normal: true, visual: false, enabled: true },
            { name: "New", keys: " n", macro: "o", normal: true, visual: false, enabled: true },
            { name: "Visual", keys: " c", macro: "y", normal: false, visual: true, enabled: true }
        ]);
        win.importFrom("/in.json");
        compare(app.shortcuts.map(s => s.name), ["Copy", "", "Same keys", "Save", "New", "Visual"]);
        compare(app.shortcuts.map(s => s.enabled), [true, true, false, false, true, true]);
        compare(win.message, "Imported 4 shortcuts from “in.json”. 2 are off, as their keys can't be used here: "
            + "edit them to change them. 1 was here already.");
        compare(win.currentShortcut(), 2);
        win.importFrom("/in.json");
        compare(app.shortcuts.length, 6);
        compare(win.message, "The shortcuts in “in.json” are all here already.");
        doc.files["/bad.json"] = "{ \"shortcuts\": 1 }";
        win.importFrom("/bad.json");
        compare(win.message, "Can't import “bad.json”: it isn't shortcuts as Export saves them.");
        verify(win.failed);
        win.importFrom("/gone.json");
        compare(win.message, "Can't open `/gone.json`");
        verify(win.failed);
        // Typing a search drops the message.
        type("c");
        compare(win.message, "");
    }

    // In a browser, Export downloads the file, from Koil's memory, and
    // Import takes the one the browser's picker gives.
    function test_webImportExport() {
        app.web = true;
        try {
            win.startExport();
            win.exportPicked();
            verify(!win.exporting);
            compare(doc.downloaded, ["/tmp/koil_shortcuts.json"]);
            compare(JSON.parse(doc.files["/tmp/koil_shortcuts.json"]).length, app.shortcuts.length);
            compare(win.message, "Exported " + app.shortcuts.length + " shortcuts to “koil_shortcuts.json”.");
            doc.files["/tmp/koil-import/in.json"] = JSON.stringify([
                { name: "Web", keys: " w", macro: "yy", normal: true, visual: false, enabled: true }
            ]);
            doc.picked = "/tmp/koil-import/in.json";
            win.chooseImportFile();
            compare(app.shortcuts[app.shortcuts.length - 1].name, "Web");
            compare(win.message, "Imported 1 shortcut from “in.json”.");
            // nothing picked, or it can't be read
            doc.picked = "";
            win.chooseImportFile();
            compare(win.message, "");
            doc.picked = "denied";
            win.chooseImportFile();
            compare(win.message, "Can't read what was picked: denied");
            verify(win.failed);
        } finally {
            app.web = false;
        }
    }

    // A deleted shortcut comes back where it was, with Undo or Cmd+Z, the
    // last one first, also once the window was closed; off, if its keys
    // were taken since. Cmd+Z undoes what's typed in the search instead,
    // if that came after.
    function test_undoDelete() {
        const all = app.shortcuts, names = () => app.shortcuts.map(s => s.name || s.keys);
        press(Qt.Key_Z, Qt.ControlModifier);
        compare(app.shortcuts, all);
        win.remove(0);
        compare(names(), [" e"]);
        compare(win.message, "Deleted “Copy”.");
        verify(win.aboutRemoved);
        compare(focused(), "Search shortcuts");
        back();
        compare(focused(), "Undo");
        press(Qt.Key_Space);
        compare(app.shortcuts, all);
        compare(win.message, "Brought back “Copy”.");
        compare(win.currentShortcut(), 0);
        compare(focused(), "Search shortcuts");
        // None left to undo, so no button.
        back();
        compare(focused(), "New Shortcut");
        tab();

        // One that a search found: Cmd+Z brings it back first, then
        // undoes the search.
        type("dd");
        win.remove(1);
        press(Qt.Key_Z, Qt.ControlModifier);
        compare(app.shortcuts, all);
        compare(win.shown, [1]);
        press(Qt.Key_Z, Qt.ControlModifier);
        compare(win.shown, [0, 1]);

        // Both, then the window closed.
        win.remove(1);
        win.remove(0);
        press(Qt.Key_Escape);
        verify(!win.visible);
        win.open();
        tryVerify(hasKeys);
        compare(win.message, "");
        press(Qt.Key_Z, Qt.ControlModifier);
        compare(names(), ["Copy"]);
        press(Qt.Key_Z, Qt.ControlModifier);
        compare(app.shortcuts, all);

        // Its keys taken since.
        win.remove(0);
        app.shortcuts = app.shortcuts.concat([Object.assign({}, all[0], { name: "Other", macro: "p" })]);
        win.undoRemove();
        compare(names(), ["Copy", " e", "Other"]);
        compare(app.shortcuts.map(s => s.enabled), [false, true, true]);
        compare(win.message, "Brought back “Copy”, but off, as its keys were taken since: edit it to change them.");
    }

    // `n` shortcuts, named 0, 1, 2 and so on.
    function numbered(n) {
        return Array.from({ length: n }, (v, i) => ({ name: String(i), keys: "", macro: "m" + i, normal: true,
            visual: false, enabled: true }));
    }

    function names() {
        return app.shortcuts.map(s => s.name).join(" ");
    }

    // Alt+Down and Alt+Up move the current shortcut, as far as the user's
    // go; with a search, past the next one it shows.
    function test_moveKeys() {
        app.shortcuts = numbered(4);
        app.showOwnShortcuts = true;
        press(Qt.Key_Up, Qt.AltModifier);
        compare(names(), "0 1 2 3");
        press(Qt.Key_Down, Qt.AltModifier);
        compare(names(), "1 0 2 3");
        compare(win.currentShortcut(), 1);
        compare(focused(), "Search shortcuts");
        press(Qt.Key_Down, Qt.AltModifier);
        press(Qt.Key_Down, Qt.AltModifier);
        press(Qt.Key_Down, Qt.AltModifier);
        compare(names(), "1 2 3 0");
        compare(win.currentShortcut(), 3);
        // Koil's own stay where they are.
        press(Qt.Key_Down);
        compare(win.currentShortcut(), -1);
        press(Qt.Key_Up, Qt.AltModifier);
        press(Qt.Key_Down, Qt.AltModifier);
        compare(names(), "1 2 3 0");
        app.showOwnShortcuts = false;

        app.shortcuts = numbered(5).map((s, i) => Object.assign(s, { macro: i % 2 ? "odd" : "even" }));
        type("even");
        compare(win.shown, [0, 2, 4]);
        press(Qt.Key_Down, Qt.AltModifier);
        compare(names(), "1 2 0 3 4");
        compare(app.shortcuts[win.currentShortcut()].name, "0");
        press(Qt.Key_Down, Qt.AltModifier);
        compare(names(), "1 2 3 4 0");
        press(Qt.Key_Up, Qt.AltModifier);
        press(Qt.Key_Up, Qt.AltModifier);
        compare(names(), "1 0 2 3 4");
        compare(app.shortcuts[win.currentShortcut()].name, "0");
    }

    // The list the shortcuts are in, shown.
    function shortcutList() {
        const list = findList(win.contentItem);
        tryVerify(() => list.itemAtIndex(0) !== null);
        waitForRendering(win.contentItem);
        return list;
    }
    function findList(item) {
        if (item instanceof ListView && item.Accessible.name === "Shortcuts")
            return item;
        for (const child of item.children) {
            const found = findList(child);
            if (found)
                return found;
        }
        return null;
    }

    // Presses the list's row `from`, scrolled to if it's out of view (the
    // list is short where the hint under it wraps, as without fonts), and
    // moves the pointer by `rows` rows.
    function dragRow(list, from, rows) {
        list.positionViewAtIndex(from, ListView.Contain);
        tryVerify(() => list.itemAtIndex(from) !== null);
        const y = list.itemAtIndex(from).y - list.contentY + list.rowHeight / 2;
        mousePress(list, 60, y);
        for (let i = 1; i <= 10; i++)
            mouseMove(list, 60, y + rows * list.rowHeight * i / 10, -1, Qt.LeftButton);
        return y + rows * list.rowHeight;
    }

    // Dragging one moves it to where it's dropped, which runs nothing; Esc
    // leaves it where it was. The user's stay over Koil's own, which don't
    // move.
    function test_drag() {
        app.shortcuts = numbered(4);
        app.showOwnShortcuts = true;
        const list = shortcutList();
        let y = dragRow(list, 0, 2);
        compare(list.dragFrom, 0);
        compare(list.dragTo, 2);
        compare(names(), "0 1 2 3");
        // the others make room
        tryVerify(() => list.itemAtIndex(1).transform[0].y === -list.rowHeight);
        compare(list.itemAtIndex(3).transform[0].y, 0);
        mouseRelease(list, 60, y);
        compare(list.dragFrom, -1);
        compare(names(), "1 2 0 3");
        compare(win.currentShortcut(), 2);
        compare(focused(), "Search shortcuts");
        waitForRendering(win.contentItem);
        y = dragRow(list, 2, -5);
        mouseRelease(list, 60, y);
        compare(names(), "0 1 2 3");
        waitForRendering(win.contentItem);
        // not among Koil's own
        y = dragRow(list, 1, 5);
        compare(list.dragTo, 3);
        mouseRelease(list, 60, y);
        compare(names(), "0 2 3 1");
        waitForRendering(win.contentItem);
        y = dragRow(list, 5, -3);
        compare(list.dragFrom, -1);
        mouseRelease(list, 60, y);
        compare(names(), "0 2 3 1");
        y = dragRow(list, 0, 2);
        press(Qt.Key_Escape);
        compare(list.dragFrom, -1);
        mouseRelease(list, 60, y);
        compare(names(), "0 2 3 1");
        verify(win.visible);
        compare(app.ran, []);
        // and a click still runs one
        mouseClick(list, 60, list.rowHeight / 2);
        compare(app.ran, ["m0"]);
    }

    // Held by the list's bottom, a long list scrolls, to its end, and it
    // stays scrolled there once it's dropped.
    function test_dragScrolls() {
        app.shortcuts = numbered(20);
        const list = shortcutList();
        verify(list.contentHeight > 2 * list.height);
        dragRow(list, 1, Math.floor(list.height / list.rowHeight) - 2);
        mouseMove(list, 60, list.height - 2, -1, Qt.LeftButton);
        tryCompare(list, "dragTo", 19);
        tryCompare(list, "contentY", list.contentHeight - list.height);
        // The pointer moving then goes by where it is in what's scrolled.
        mouseMove(list, 60, list.height - 2 - 3 * list.rowHeight, -1, Qt.LeftButton);
        compare(list.dragTo, 16);
        mouseMove(list, 60, list.height - 2, -1, Qt.LeftButton);
        compare(list.dragTo, 19);
        mouseRelease(list, 60, list.height - 2);
        compare(app.shortcuts[19].name, "1");
        compare(app.shortcuts[1].name, "2");
        compare(win.currentShortcut(), 19);
        waitForRendering(win.contentItem);
        compare(list.contentY, list.contentHeight - list.height);
        // Alt+Up from there leaves it so, while the row shows.
        press(Qt.Key_Up, Qt.AltModifier);
        compare(app.shortcuts[18].name, "1");
        waitForRendering(win.contentItem);
        compare(list.contentY, list.contentHeight - list.height);
        // and back to the top
        dragRow(list, 18, -3);
        mouseMove(list, 60, 2, -1, Qt.LeftButton);
        tryCompare(list, "contentY", 0);
        mouseRelease(list, 60, 2);
        compare(app.shortcuts[0].name, "1");
        compare(app.shortcuts.length, 20);
    }

    // The shortcuts as format 1 has them (see docs/formats.md), which users
    // have in their settings and in what they exported: if this fails, the
    // format changed, and needs a migration, not other shortcuts here.
    function test_readsFormat1() {
        const saved = '[{"name":"Sort","keys":" c","macro":"Vip:sort<CR>","normal":true,"visual":false,"enabled":true},'
            + '{"name":"","keys":"<C-k>","macro":"dd","normal":false,"visual":true,"enabled":false}]';
        compare(JSON.stringify(Txt.readShortcuts(saved)), saved);
        // By hand: what's left out is as it is at first, and what isn't a
        // shortcut goes.
        compare(Txt.readShortcuts('[{"macro":"dd"}, {"keys":"x"}, null, 1]'),
            [{ name: "", keys: "", macro: "dd", normal: true, visual: false, enabled: true }]);
        compare(Txt.readShortcuts('{"macro":"dd"}'), []);
        compare(Txt.readShortcuts("[{"), []);
    }

    // + makes a new one, and Esc goes back to the list.
    function test_new() {
        back();
        compare(focused(), "New Shortcut");
        press(Qt.Key_Return);
        verify(win.editing);
        verify(!win.draft.macro);
        press(Qt.Key_Escape);
        verify(!win.editing);
        compare(focused(), "Search shortcuts");
        compare(app.shortcuts.length, 2);
    }
}
