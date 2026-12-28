import QtQuick
import QtTest

import "../qml"

// The menu bar in the window (WindowMenuBar), which takes the keys, and has
// to give them back.
//   QT_QPA_PLATFORM=offscreen qmltestrunner -input tests
TestCase {
    id: tc

    name: "Menus"
    width: 500
    height: 300
    when: windowShown

    // main.qml, as far as the menus need it.
    QtObject {
        id: app

        readonly property bool web: false
        readonly property bool canOpenWindow: true
        readonly property bool canCloseWindow: true
        readonly property bool boxOpen: false
        readonly property bool asking: false
        readonly property bool listing: true
        readonly property bool hasQuickLook: false
        readonly property var recentMenu: []
        readonly property bool preview: false
        property bool wordWrap: false
        readonly property QtObject activeView: QtObject {
            readonly property Item textArea: text
        }

        function loadRecentMenu() {
        }
        function zoom(step) {
            zoomed += step;
        }
        property int zoomed: 0
    }

    WindowMenuBar {
        id: bar

        parent: tc.Window.contentItem // as the TestCase isn't shown
        width: tc.width
        app: app
    }
    TextInput {
        id: text

        parent: tc.Window.contentItem
        y: 100
        width: 200
    }
    // What a box has the keys with.
    TextInput {
        id: field

        parent: tc.Window.contentItem
        y: 150
        width: 200
    }

    function init() {
        text.text = "";
        field.text = "";
        app.zoomed = 0;
        text.forceActiveFocus();
    }
    function cleanup() {
        for (let i = 0; i < bar.count; i++)
            bar.menuAt(i).close();
        tryVerify(() => !openMenu());
        mouseMove(tc, 250, 250);
    }

    function openMenu() {
        for (let i = 0; i < bar.count; i++) {
            if (bar.menuAt(i).visible)
                return bar.menuAt(i).title;
        }
        return "";
    }
    // The menus' names lit in the bar.
    function lit() {
        const names = [];
        for (let i = 0; i < bar.count; i++) {
            if (bar.itemAt(i).highlighted)
                names.push(bar.itemAt(i).text);
        }
        return names;
    }
    // Alt alone, as Windows gives it.
    function tapAlt() {
        keyPress(Qt.Key_Alt, Qt.AltModifier);
        keyRelease(Qt.Key_Alt, Qt.AltModifier);
    }
    // Alt, which has to give the bar the keys: only where the system's menus
    // do so, which Qt asks its platform (not macOS, nor offscreen).
    function altToBar() {
        tapAlt();
        if (!bar.activeFocus)
            skip("Alt doesn't go to menus here");
    }

    // Alt goes to the menu bar, and Esc or Alt again back to what had the
    // keys. They were nobody's: no key did anything until a click.
    function test_altAndBack_data() {
        return [
            { tag: "Esc", key: () => keyClick(Qt.Key_Escape), item: text },
            { tag: "Alt", key: tapAlt, item: text },
            { tag: "Esc, a field", key: () => keyClick(Qt.Key_Escape), item: field },
            { tag: "Alt, a field", key: tapAlt, item: field }
        ];
    }
    function test_altAndBack(data) {
        data.item.forceActiveFocus();
        for (let i = 0; i < 2; i++) {
            altToBar();
            compare(lit(), ["&File"]);
            data.key();
            tryVerify(() => data.item.activeFocus);
            compare(lit(), []);
            keyClick("x");
            compare(data.item.text, "x".repeat(i + 1));
        }
        compare(openMenu(), "");
    }

    // A menu opened from the bar, then another beside it: Esc, or an item of
    // it picked, gives the text the keys back.
    function test_menuAndBack() {
        for (const key of [Qt.Key_Escape, Qt.Key_Return]) {
            altToBar();
            keyClick(Qt.Key_Down);
            tryVerify(() => openMenu() === "&File");
            keyClick(Qt.Key_Right);
            keyClick(Qt.Key_Right);
            tryVerify(() => openMenu() === "&View");
            wait(0);
            verify(!text.activeFocus);
            keyClick(Qt.Key_Down);
            keyClick(key);
            tryVerify(() => !openMenu());
            tryVerify(() => text.activeFocus);
            compare(lit(), []);
            keyClick("x");
        }
        compare(text.text, "xx");
        compare(app.zoomed, 1);
    }

    // A click on an open menu's name closes it, and one on another item
    // does what it says: the text has the keys after either.
    function test_clicksAndBack() {
        // With windows, Qt puts a MenuBar's menus in the Mac's own menu bar,
        // so a click in the window opens none (Koil has MacMenuBar there);
        // offscreen they're in the window on a Mac too.
        if (Qt.platform.pluginName === "cocoa")
            skip("The menus are in the Mac's menu bar here");
        const click = item => mouseClick(item, item.width / 2, item.height / 2);
        for (let i = 1; i <= 2; i++) {
            click(bar.itemAt(2));
            tryVerify(() => bar.menuAt(2).opened);
            click(bar.itemAt(2));
            tryVerify(() => !openMenu());
            tryVerify(() => text.activeFocus);
            keyClick("x");
            compare(text.text, "x".repeat(i));
        }
        click(bar.itemAt(2));
        tryVerify(() => bar.menuAt(2).opened);
        click(bar.menuAt(2).itemAt(0));
        compare(app.zoomed, 1);
        tryVerify(() => text.activeFocus);
        keyClick("y");
        compare(text.text, "xxy");
    }
}
