import QtQuick

// Qt's dialog that asks for a path: a file to open (`mode` "open"), one to
// save to ("save"), or a folder ("folder"). It's declared where it's used,
// as FileDialog is, but makes the dialog (QtDialogs.qml) only as it first
// opens, from that file by its URL: no file the web loads imports
// QtQuick.Dialogs, which the web's build leaves out, with the QtWidgets it
// needs (docs/platform.md, Web). The web opens none (see main.qml's
// openFile). An Item, so the dialog finds the window it belongs to.
Item {
    id: box

    property string mode: "open"
    property string title
    property list<string> nameFilters
    property string defaultSuffix
    // The file a "save" starts with, until one is picked.
    property url selectedFile

    // The file or folder picked.
    signal picked(url chosen)
    signal rejected

    // QtDialogs.qml's, once made.
    property var dialogs: null

    function open() {
        if (!dialogs)
            dialogs = Qt.createComponent("QtDialogs.qml").createObject(box, {
                box: box
            });
        dialogs.open();
    }
}
