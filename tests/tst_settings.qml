pragma ComponentBehavior: Bound

import QtCore
import QtQuick
import QtQuick.Controls
import QtTest

import "../qml"

// The Settings window's Restore Defaults, which asks first.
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

    function init() {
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
