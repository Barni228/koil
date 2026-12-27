pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls

// The menus on Windows and Linux: a menu bar in the window, with the items
// MacMenuBar has on macOS.
MenuBar {
    id: menus

    // The window (main.qml), which has what the items do.
    required property var app

    // What had the keys before the bar or a menu took them, to give them
    // back to: the text, or a box over it. Qt lets go of them on Esc
    // without giving them to anything, so no key did a thing until a click
    // in the text, and leaves them to the bar after Alt again, and as a
    // menu closes that the bar opened, or a click on its name closed.
    property Item before: null
    // Whether a menu has shown since, or is about to.
    property bool shown: false
    // Whether Alt was pressed with the keys here, which lets go of them.
    property bool altAgain: false

    // Whether `item` is the bar, or in it.
    function has(item) {
        while (item && item !== menus)
            item = item.parent;
        return !!item;
    }
    function showsMenu() {
        for (let i = 0; i < count; i++) {
            if (menuAt(i) && menuAt(i).visible)
                return true;
        }
        return false;
    }
    // Gives the keys back, with no menu's name lit but the one the pointer
    // is on. The bar takes it for its current one, which nothing here can
    // set: it lets go of it as its menu hides. Only not lit, it stayed the
    // current one, which the next Alt didn't light, nor a click open.
    function leave() {
        for (let i = 0; i < count; i++) {
            const title = itemAt(i) as MenuBarItem;
            if (title && title.highlighted)
                menuAt(i).aboutToHide();
        }
        shown = false;
        (before && before.visible ? before : app.activeView.textArea).forceActiveFocus();
    }
    // Once the keys have settled, as they go through the bar from a menu to
    // the next: leaves if they're nobody's (the window's own item has them
    // then), or the bar's after a menu.
    function settle() {
        const item = menus.Window.activeFocusItem;
        if (!item || showsMenu())
            return;
        if (item === menus.Window.contentItem || shown && has(item)) {
            leave();
        } else if (!has(item)) {
            before = item;
            shown = false;
        }
    }

    Component.onCompleted: {
        for (let i = 0; i < count; i++)
            menuAt(i).aboutToShow.connect(() => shown = true);
    }
    Window.onActiveFocusItemChanged: {
        const item = menus.Window.activeFocusItem;
        if (item && item !== menus.Window.contentItem && !shown && !has(item))
            before = item;
        Qt.callLater(settle);
    }
    Keys.onPressed: event => {
        altAgain = event.key === Qt.Key_Alt;
        if (event.key === Qt.Key_Escape) {
            event.accepted = true;
            leave();
        }
    }
    // After the bar has lit a menu's name for it.
    Keys.onReleased: event => {
        if (event.key === Qt.Key_Alt && altAgain)
            Qt.callLater(leave);
        altAgain = false;
    }

    Menu {
        title: qsTr("&File")

        onAboutToShow: menus.app.loadRecentMenu()

        // Ctrl+Shift+N, as in VS Code: vim's Ctrl-N completes a word. Not
        // in the web version, whose page is its one window.
        MenuItem {
            visible: !menus.app.web
            height: visible ? implicitHeight : 0
            action: Action {
                text: qsTr("&New Window")
                enabled: menus.app.canOpenWindow
                shortcut: "Ctrl+Shift+N"
                onTriggered: menus.app.newWindow()
            }
        }
        MenuSeparator {
            visible: !menus.app.web
            height: visible ? implicitHeight : 0
        }
        Action {
            text: qsTr("&Open…")
            enabled: !menus.app.boxOpen
            shortcut: StandardKey.Open
            onTriggered: menus.app.openFile()
        }
        Action {
            text: qsTr("Open &Folder…")
            enabled: !menus.app.boxOpen
            shortcut: "Ctrl+Shift+O"
            onTriggered: menus.app.openFolderDialog()
        }
        // As on macOS (see MacMenuBar).
        Menu {
            id: recentMenu

            title: qsTr("Open Re&cent")
            enabled: !menus.app.boxOpen && menus.app.recentMenu.length > 0

            Instantiator {
                model: menus.app.recentMenu
                delegate: MenuItem {
                    required property var modelData

                    text: modelData.path.replace(/&/g, "&&")
                    onTriggered: menus.app.goToFolder(modelData.dir)
                }
                onObjectAdded: (index, object) => recentMenu.insertItem(index, object)
                onObjectRemoved: (index, object) => recentMenu.removeItem(object)
            }
            MenuSeparator {}
            Action {
                text: qsTr("&More…")
                onTriggered: menus.app.recentFolders("")
            }
        }
        // Space f (see main.qml's startFind).
        Action {
            text: qsTr("Find Fi&les…")
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.startFind(false)
        }
        Action {
            text: menus.app.listing ? qsTr("&Update") : qsTr("&Save")
            enabled: !menus.app.boxOpen
            shortcut: StandardKey.Save
            onTriggered: menus.app.saveOrUpdate()
        }
        Action {
            text: qsTr("A&pply Changes…")
            enabled: menus.app.listing && !menus.app.boxOpen
            onTriggered: menus.app.applyChanges(false, true)
        }
        Action {
            text: qsTr("Save &As…")
            enabled: !menus.app.listing && !menus.app.boxOpen
            shortcut: StandardKey.SaveAs
            onTriggered: menus.app.saveAs()
        }
        // Space P: the entry in PowerToys' Peek, or QuickLook (see
        // System.quickLook), only on Windows, with no shortcut: Ctrl+Y is
        // vim's. Hidden items keep their height in a menu, so it loses it
        // too.
        MenuItem {
            text: qsTr("&Quick Look")
            visible: menus.app.hasQuickLook
            height: visible ? implicitHeight : 0
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.toggleQuickLook()
        }
        // The web version's: files in and out of the browser's storage
        // (see main.qml's importFiles and exportEntry). Hidden items keep
        // their height in a menu, so they lose it too.
        MenuSeparator {
            visible: menus.app.web
            height: visible ? implicitHeight : 0
        }
        MenuItem {
            text: qsTr("&Import File…")
            visible: menus.app.web
            height: visible ? implicitHeight : 0
            enabled: menus.app.listing && !menus.app.boxOpen
            onTriggered: menus.app.importFiles(false)
        }
        MenuItem {
            text: qsTr("Import Fol&der…")
            visible: menus.app.web
            height: visible ? implicitHeight : 0
            enabled: menus.app.listing && !menus.app.boxOpen
            onTriggered: menus.app.importFiles(true)
        }
        MenuItem {
            text: qsTr("&Export…")
            visible: menus.app.web
            height: visible ? implicitHeight : 0
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.exportEntry("")
        }
        MenuItem {
            text: qsTr("Empty T&rash…")
            visible: menus.app.web
            height: visible ? implicitHeight : 0
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.emptyTrash()
        }
        MenuSeparator {}
        Action {
            text: qsTr("Se&ttings")
            // Preferences and Quit have no Ctrl binding on Windows.
            shortcut: "Ctrl+,"
            onTriggered: menus.app.openSettings()
        }
        Action {
            text: qsTr("S&hortcuts…")
            onTriggered: menus.app.openShortcuts(false)
        }
        // Not in the web version, which the tab's close button quits.
        MenuSeparator {
            visible: !menus.app.web
            height: visible ? implicitHeight : 0
        }
        // As macOS's (see MacMenuBar), on Ctrl+Shift+W, as in VS Code, and
        // on Ctrl+W (main.qml's).
        MenuItem {
            visible: !menus.app.web
            height: visible ? implicitHeight : 0
            action: Action {
                text: qsTr("Close &Window")
                enabled: menus.app.canCloseWindow
                shortcut: "Ctrl+Shift+W"
                onTriggered: menus.app.close()
            }
        }
        MenuItem {
            visible: !menus.app.web
            height: visible ? implicitHeight : 0
            action: Action {
                text: qsTr("E&xit")
                shortcut: "Ctrl+Q"
                onTriggered: menus.app.quitKoil()
            }
        }
    }
    Menu {
        title: qsTr("&Edit")

        Action {
            text: qsTr("&Find")
            enabled: !menus.app.asking
            shortcut: StandardKey.Find
            onTriggered: menus.app.find(false)
        }
        Action {
            text: qsTr("&Replace")
            enabled: !menus.app.asking
            shortcut: StandardKey.Replace // Ctrl+H, as in VS Code
            onTriggered: menus.app.find(true)
        }
        // F3, plus Ctrl+G from main.qml's Shortcut. Written out, since
        // an Action takes only the first of a StandardKey's keys.
        Action {
            text: qsTr("Find &Next")
            enabled: !menus.app.asking
            shortcut: "F3"
            onTriggered: menus.app.findNext(1)
        }
        Action {
            text: qsTr("Find &Previous")
            enabled: !menus.app.asking
            shortcut: "Shift+F3"
            onTriggered: menus.app.findNext(-1)
        }
    }
    Menu {
        title: qsTr("&View")

        Action {
            text: qsTr("Zoom &In")
            // StandardKey.ZoomIn is only Ctrl++ (Ctrl+Shift+=) here;
            // main.qml's Shortcut adds that.
            shortcut: "Ctrl+="
            onTriggered: menus.app.zoom(1)
        }
        Action {
            text: qsTr("Zoom &Out")
            shortcut: StandardKey.ZoomOut
            onTriggered: menus.app.zoom(-1)
        }
        Action {
            text: qsTr("&Actual Size")
            shortcut: "Ctrl+0" // no StandardKey for this
            onTriggered: menus.app.actualSize()
        }
        MenuSeparator {}
        // As on macOS (see MacMenuBar).
        Action {
            text: qsTr("&Word Wrap")
            shortcut: "Alt+Z"
            checkable: true
            checked: menus.app.wordWrap
            onTriggered: {
                menus.app.wordWrap = checked;
                checked = Qt.binding(() => menus.app.wordWrap);
            }
        }
        // Not in the web version, which has no thumbnails (see
        // main.qml's previewShown).
        MenuItem {
            text: qsTr("&Preview")
            visible: !menus.app.web
            height: visible ? implicitHeight : 0
            checkable: true
            checked: menus.app.preview
            onTriggered: {
                menus.app.togglePreview();
                checked = Qt.binding(() => menus.app.preview);
            }
        }
    }
    // On macOS, About is in the app's menu.
    Menu {
        title: qsTr("&Help")

        Action {
            text: qsTr("&About Koil")
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.about()
        }
    }
}
