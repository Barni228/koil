pragma ComponentBehavior: Bound

import QtQuick
import Qt.labs.platform as Platform

// The menus on macOS: its native menu bar. The About, Quit and Preferences
// roles have Qt move those items into the app's ("Koil") menu.
// WindowMenuBar has the same items elsewhere (About in a Help menu). Each
// of Koil's windows has its own (its `window`), which macOS shows while
// that window is in front, and still while one of its own (Settings,
// which has none) is.
Platform.MenuBar {
    id: menus

    // The window (main.qml), which has what the items do.
    required property var app

    Platform.Menu {
        title: qsTr("File")

        onAboutToShow: menus.app.loadRecentMenu()

        Platform.MenuItem {
            text: qsTr("New Window")
            enabled: menus.app.canOpenWindow
            // None while it's off, as Close Window's: Cmd+N is New Shortcut
            // in the Shortcuts window.
            shortcut: menus.app.canOpenWindow ? StandardKey.New : ""
            onTriggered: menus.app.newWindow()
        }
        Platform.MenuSeparator {}
        Platform.MenuItem {
            text: qsTr("Open…")
            enabled: !menus.app.boxOpen
            shortcut: StandardKey.Open
            onTriggered: menus.app.openFile()
        }
        Platform.MenuItem {
            text: qsTr("Open Folder…")
            enabled: !menus.app.boxOpen
            shortcut: "Ctrl+Shift+O"
            onTriggered: menus.app.openFolderDialog()
        }
        // The recent folders, best first (see main.qml's recentFolders),
        // read again as the File menu opens. More… lists them all.
        Platform.Menu {
            id: recentMenu

            title: qsTr("Open Recent")
            enabled: !menus.app.boxOpen && menus.app.recentMenu.length > 0

            Instantiator {
                model: menus.app.recentMenu
                delegate: Platform.MenuItem {
                    required property var modelData

                    // A `&` alone would be read as a mnemonic's.
                    text: modelData.path.replace(/&/g, "&&")
                    onTriggered: menus.app.goToFolder(modelData.dir)
                }
                onObjectAdded: (index, object) => recentMenu.insertItem(index, object)
                onObjectRemoved: (index, object) => recentMenu.removeItem(object)
            }
            Platform.MenuSeparator {}
            Platform.MenuItem {
                text: qsTr("More…")
                onTriggered: menus.app.recentFolders("")
            }
        }
        // Space f (see main.qml's startFind).
        Platform.MenuItem {
            text: qsTr("Find Files…")
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.startFind(false)
        }
        // As its close button does, asking about unsaved changes (see
        // main.qml's onClosing).
        Platform.MenuItem {
            text: qsTr("Close Window")
            enabled: menus.app.canCloseWindow
            // None while it's off: macOS takes the key all the same, which
            // Settings, Shortcuts and the help's window close with.
            shortcut: menus.app.canCloseWindow ? StandardKey.Close : ""
            onTriggered: menus.app.close()
        }
        // In the listing, Cmd+S updates; applying is its own item,
        // which always asks first, as Space a does.
        Platform.MenuItem {
            text: menus.app.listing ? qsTr("Update") : qsTr("Save")
            enabled: !menus.app.boxOpen
            shortcut: StandardKey.Save
            onTriggered: menus.app.saveOrUpdate()
        }
        Platform.MenuItem {
            text: qsTr("Apply Changes…")
            enabled: menus.app.listing && !menus.app.boxOpen
            onTriggered: menus.app.applyChanges(false, true)
        }
        Platform.MenuItem {
            text: qsTr("Save As…")
            enabled: !menus.app.listing && !menus.app.boxOpen
            shortcut: StandardKey.SaveAs
            onTriggered: menus.app.saveAs()
        }
        // Space P: the entry on the cursor's line (the file, in one) in
        // Quick Look, or it closed, on Finder's Cmd+Y.
        Platform.MenuItem {
            text: qsTr("Quick Look")
            enabled: !menus.app.boxOpen
            shortcut: "Ctrl+Y" // Qt maps Ctrl to Cmd
            onTriggered: menus.app.toggleQuickLook()
        }
        // The web version's, which never has this menu bar (see
        // WindowMenuBar), but would show them here.
        Platform.MenuSeparator {
            visible: menus.app.web
        }
        Platform.MenuItem {
            text: qsTr("Import File…")
            visible: menus.app.web
            enabled: menus.app.listing && !menus.app.boxOpen
            onTriggered: menus.app.importFiles(false)
        }
        Platform.MenuItem {
            text: qsTr("Import Folder…")
            visible: menus.app.web
            enabled: menus.app.listing && !menus.app.boxOpen
            onTriggered: menus.app.importFiles(true)
        }
        Platform.MenuItem {
            text: qsTr("Export…")
            visible: menus.app.web
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.exportEntry("")
        }
        Platform.MenuItem {
            text: qsTr("Empty Trash…")
            visible: menus.app.web
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.emptyTrash()
        }
        // First in the app menu, as macOS puts About.
        Platform.MenuItem {
            text: qsTr("About Koil")
            role: Platform.MenuItem.AboutRole
            enabled: !menus.app.boxOpen
            onTriggered: menus.app.about()
        }
        Platform.MenuItem {
            text: qsTr("Settings…")
            role: Platform.MenuItem.PreferencesRole
            shortcut: StandardKey.Preferences
            onTriggered: menus.app.openSettings()
        }
        // In the app menu, under Settings.
        Platform.MenuItem {
            text: qsTr("Shortcuts…")
            role: Platform.MenuItem.ApplicationSpecificRole
            onTriggered: menus.app.openShortcuts(false)
        }
        Platform.MenuItem {
            text: qsTr("Quit Koil")
            role: Platform.MenuItem.QuitRole
            shortcut: StandardKey.Quit
            onTriggered: menus.app.quitKoil()
        }
    }
    Platform.Menu {
        title: qsTr("Edit")

        Platform.MenuItem {
            text: qsTr("Find")
            enabled: !menus.app.asking
            shortcut: StandardKey.Find
            onTriggered: menus.app.find(false)
        }
        Platform.MenuItem {
            text: qsTr("Replace")
            enabled: !menus.app.asking
            shortcut: "Ctrl+Alt+F" // Cmd+Option+F, as in VS Code
            onTriggered: menus.app.find(true)
        }
        Platform.MenuItem {
            text: qsTr("Find Next")
            enabled: !menus.app.asking
            shortcut: StandardKey.FindNext
            onTriggered: menus.app.findNext(1)
        }
        Platform.MenuItem {
            text: qsTr("Find Previous")
            enabled: !menus.app.asking
            shortcut: StandardKey.FindPrevious
            onTriggered: menus.app.findNext(-1)
        }
    }
    Platform.Menu {
        title: qsTr("View")

        Platform.MenuItem {
            text: qsTr("Zoom In")
            shortcut: StandardKey.ZoomIn
            onTriggered: menus.app.zoom(1)
        }
        Platform.MenuItem {
            text: qsTr("Zoom Out")
            shortcut: StandardKey.ZoomOut
            onTriggered: menus.app.zoom(-1)
        }
        Platform.MenuItem {
            text: qsTr("Actual Size")
            shortcut: "Ctrl+0" // no StandardKey; Qt maps Ctrl to Cmd
            onTriggered: menus.app.actualSize()
        }
        Platform.MenuSeparator {}
        // :set wrap, until Koil quits, as :set is. It toggles itself
        // before it's triggered, which unbinds it.
        Platform.MenuItem {
            text: qsTr("Word Wrap")
            shortcut: "Alt+Z" // Option+Z, as in VS Code
            checkable: true
            checked: menus.app.wordWrap
            onTriggered: {
                menus.app.wordWrap = checked;
                checked = Qt.binding(() => menus.app.wordWrap);
            }
        }
        // Space p: the preview pane, in this window (see togglePreview).
        Platform.MenuItem {
            text: qsTr("Preview")
            checkable: true
            checked: menus.app.preview
            onTriggered: {
                menus.app.togglePreview();
                checked = Qt.binding(() => menus.app.preview);
            }
        }
    }
}
