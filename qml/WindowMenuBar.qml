pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls

// The menus on Windows and Linux: a menu bar in the window, with the items
// MacMenuBar has on macOS.
MenuBar {
    id: menus

    // The window (main.qml), which has what the items do.
    required property var app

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
                text: qsTr("&Close Window")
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
