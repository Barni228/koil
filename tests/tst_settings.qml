pragma ComponentBehavior: Bound

import QtCore
import QtQuick
import QtQuick.Controls
import QtTest

import "../qml"

// The Settings window's Restore Defaults, which asks first, and the names
// it suggests for Find skips.
//   QT_QPA_PLATFORM=offscreen qmltestrunner -input tests
TestCase {
    id: tc

    name: "Settings"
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

    // The settings a version of Koil saves, and those the next one does,
    // which has one more, before the others, as main.qml's has them. In a
    // file of their own, each run apart in it.
    readonly property url savedFile: StandardPaths.writableLocation(StandardPaths.TempLocation) + "/koil-tst-settings.ini"
    readonly property string savedRun: "run" + Date.now()
    Component {
        id: olderSettings

        Settings {
            location: tc.savedFile
            category: tc.savedRun
            property string startDir: ""
            property string shortcuts: "[]"
        }
    }
    Component {
        id: newerSettings

        Settings {
            location: tc.savedFile
            category: tc.savedRun
            property bool spell: false
            property string startDir: ""
            property string shortcuts: "[]"
            Component.onCompleted: startDirChanged()
        }
    }

    // A new version's setting doesn't reset those saved before, which Qt's
    // Settings did the next time Koil started (see main.qml's).
    function test_newSetting() {
        const started = component => {
            const s = component.createObject(tc);
            const values = [s.startDir, s.shortcuts];
            return { settings: s, values: values, quit: () => { s.destroy(); wait(0); } };
        };
        const older = started(olderSettings);
        older.settings.startDir = "~/src";
        older.settings.shortcuts = "[1]";
        older.quit();
        for (let i = 0; i < 3; i++) {
            const newer = started(newerSettings);
            compare(newer.values, ["~/src", "[1]"], "start " + i);
            newer.quit();
        }
    }

    // The saved settings, those the window shows.
    QtObject {
        id: saved

        property string fontFamily
        property real fontSize
        property bool number
        property bool relativeNumber
        property bool syntax
        property bool wrap
        property bool visualWhitespace
        property string colorScheme
        property bool dirsFirst
        property string findSkip
        property real previewWidth
        property bool autoSave
        property bool autoPairs
        property bool autoIndent
        property bool spell
        property bool spellCode
        property bool spellNames
        property string confirmChanges
        property string startDir
        property string shell
        property bool shellEnvironment
        property bool shellTerminal
        property string previewer
    }

    // main.qml, as far as the window needs it.
    QtObject {
        id: app

        readonly property bool isMac: Qt.platform.os === "osx"
        readonly property bool macApp: false
        readonly property bool web: false
        readonly property bool hasPreviewer: false
        readonly property bool hasShellTerminal: true
        readonly property var shortcuts: []
        readonly property var fontFamilies: ["Mono"]
        readonly property var shellChoices: []
        readonly property string systemShell: "/bin/zsh"
        readonly property string defaultFontFamily: "Mono"
        readonly property real defaultFontSize: 13
        readonly property real minFontSize: 6
        readonly property real maxFontSize: 72
        readonly property real defaultPreviewWidth: 50
        readonly property real minPreviewWidth: 10
        readonly property real maxPreviewWidth: 90
        property real x: 0
        property real y: 0
        property real width: 900
        property real height: 600

        function changeSetting(name, value) {
            saved[name] = value;
        }
        function loadFontFamilies() {
        }
        // How many times names to skip were looked for, and that was stopped.
        property int skipsFound: 0
        property int skipsStopped: 0
        function findSkips() {
            skipsFound++;
        }
        function stopSkips() {
            skipsStopped++;
        }
        function openHelp(topic) {
        }
    }

    // Document, as far as the window needs it.
    QtObject {
        id: doc

        signal commandChanged(string error)

        function commandStatus() {
            return "";
        }
        function finderServiceShortcut() {
            return "";
        }
        function shownPath(path) {
            return path;
        }
    }

    SettingsWindow {
        id: win

        app: app
        settings: saved
        theme: theme
        document: doc
    }

    // The window's size follows the zoom, and is never out of its own
    // limits, not even between two of its steps: Windows refuses that.
    function test_zoomSize() {
        let bad = 0;
        const check = () => {
            if (win.width < win.minimumWidth || win.width > win.maximumWidth
                    || win.height < win.minimumHeight || win.height > win.maximumHeight)
                bad++;
        };
        const changes = [win.widthChanged, win.heightChanged, win.minimumWidthChanged, win.maximumWidthChanged,
            win.minimumHeightChanged, win.maximumHeightChanged];
        for (const s of changes)
            s.connect(check);
        for (const zoom of [1.3, 0.8, 1]) {
            theme.zoom = zoom;
            tryVerify(() => win.width === win.fitWidth && win.height === win.fitHeight);
            compare([win.minimumWidth, win.maximumWidth, win.minimumHeight, win.maximumHeight],
                [win.fitWidth, win.fitWidth, win.fitHeight, win.fitHeight]);
        }
        for (const s of changes)
            s.disconnect(check);
        compare(bad, 0);
    }

    function init() {
        theme.zoom = 1;
        app.skipsFound = 0;
        app.skipsStopped = 0;
        win.restoreDefaults();
        win.open();
        tryVerify(hasKeys);
    }

    function cleanup() {
        win.close();
    }

    // As tst_shortcuts.qml's, which say why.
    function hasKeys() {
        return win.active && !tc.Window.window.contentItem.activeFocus;
    }
    function press(key) {
        if (!hasKeys()) {
            if (!win.active) {
                win.hide();
                win.show();
                win.raise();
                win.requestActivate();
            }
            tryVerify(hasKeys);
        }
        keyClick(key);
    }

    // The button with the text `text`, in `item`.
    function button(item, text) {
        if (item.text === text && item.clicked)
            return item;
        for (const child of item.children) {
            const found = button(child, text);
            if (found)
                return found;
        }
        return null;
    }

    // Restore Defaults is off until a setting is changed, and asks before
    // it resets them: Esc answers no, and leaves the window open, and
    // Enter resets them all.
    function test_restoreDefaults() {
        const restore = button(win.contentItem, "Restore Defaults"), dialog = win.confirm;
        verify(restore);
        verify(!restore.enabled);
        saved.wrap = true;
        verify(restore.enabled);
        restore.click();
        tryCompare(dialog, "opened", true);
        compare(dialog.text, "Restore the default of the setting you changed? This can't be undone. Your shortcuts stay.");
        press(Qt.Key_Escape);
        tryCompare(dialog, "opened", false);
        verify(win.visible);
        verify(saved.wrap);

        saved.fontSize = 20;
        restore.click();
        tryCompare(dialog, "opened", true);
        compare(dialog.text, "Restore the defaults of the 2 settings you changed? This can't be undone. Your shortcuts stay.");
        press(Qt.Key_Return);
        tryCompare(dialog, "opened", false);
        verify(!saved.wrap);
        compare(saved.fontSize, 13);
        verify(!restore.enabled);
        press(Qt.Key_Escape);
        verify(!win.visible);
    }

    // Find skips' button looks for names in the home dir, and lists them to
    // pick from: those picked go after the ones it has.
    function test_suggestSkips() {
        const dialog = win.confirm;
        saved.findSkip = "backups, *.tmp,";
        win.suggestSkips();
        compare(app.skipsFound, 1);
        compare(win.skipsNote(), "Looking through your home folder…");
        const names = [
            { name: "target", items: 24592, folders: 2, ignored: true, biggest: "koil/target" },
            { name: "site-packages", items: 864, folders: 1, ignored: true, biggest: "tts/Lib/site-packages" },
            { name: "images", items: 500, folders: 12, ignored: false, biggest: "web/images" }
        ];
        win.showSkips({ items: 30000, names: names, message: "" });
        tryCompare(dialog, "opened", true);
        compare(win.skipsNote(), "");
        const count = n => n.toLocaleString(Qt.locale(), "f", 0);
        compare(dialog.text, "Which names should finding skip? In your home folder it goes through " + count(30000) + " files and folders.");
        const big = count(24592), pad = text => text.padStart(big.length);
        compare(dialog.picks.items.map(item => item.text), [
            "target         " + big + " items\n2 folders, ignored by git",
            "site-packages  " + pad("864") + " items\n1 folder, ignored by git",
            "images         " + pad("500") + " items\n12 folders, most in web/images"
        ]);
        // None is picked, so Enter has nothing to skip.
        press(Qt.Key_Return);
        verify(dialog.opened);
        compare(dialog.picks.pickedCount, 0);
        press(Qt.Key_Space);
        press(Qt.Key_J);
        press(Qt.Key_J);
        press(Qt.Key_Space);
        press(Qt.Key_Y);
        tryCompare(dialog, "opened", false);
        compare(saved.findSkip, "backups, *.tmp, target, images");
        verify(win.visible);
    }

    // What there's nothing to list for is said under the field, and names
    // found once the window closed, or as it asks something else, aren't
    // listed.
    function test_noSkips() {
        const none = { items: 3, names: [], message: "" };
        const some = { items: 300, names: [{ name: "out", items: 200, folders: 1, ignored: true, biggest: "out" }], message: "" };
        win.suggestSkips();
        win.showSkips(none);
        verify(win.skipsNote().startsWith("No name stands out in your home folder."), win.skipsNote());
        win.suggestSkips();
        win.showSkips({ items: 0, names: [], message: "It can't be read" });
        compare(win.skipsNote(), "It can't be read");
        verify(!win.confirm.opened);
        compare(saved.findSkip, "");

        saved.wrap = true;
        win.suggestSkips();
        win.askToRestore();
        tryCompare(win.confirm, "opened", true);
        win.showSkips(some);
        verify(win.confirm.text.startsWith("Restore"));
        press(Qt.Key_Escape);
        tryCompare(win.confirm, "opened", false);

        win.suggestSkips();
        const stopped = app.skipsStopped;
        win.close();
        compare(app.skipsStopped, stopped + 1);
        win.showSkips(some);
        verify(!win.confirm.opened);
        win.open();
        compare(win.skipsNote(), "");
    }

    // On Windows, its title bar has Koil's icon only with this flag. As the
    // shortcuts' window, by the same flags.
    function test_windowMenu() {
        compare((win.flags & Qt.WindowSystemMenuHint) !== 0, Qt.platform.os === "windows");
        compare(win.flags & Qt.WindowType_Mask, Qt.Dialog);
    }

    // Closed with the question open, the window opens without it.
    function test_closedWhileAsked() {
        saved.wrap = true;
        win.askToRestore();
        tryCompare(win.confirm, "opened", true);
        win.close();
        win.open();
        tryVerify(hasKeys);
        tryCompare(win.confirm, "opened", false);
        verify(saved.wrap);
    }
}
