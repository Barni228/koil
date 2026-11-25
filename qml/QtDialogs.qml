import QtQuick
import QtQuick.Dialogs

// PathDialog's dialog, Qt's: the one file that imports QtQuick.Dialogs,
// which only the desktop loads (see PathDialog).
Item {
    id: dialogs

    required property PathDialog box

    function open() {
        if (box.mode === "folder")
            folderDialog.open();
        else
            fileDialog.open();
    }

    FileDialog {
        id: fileDialog

        fileMode: dialogs.box.mode === "save" ? FileDialog.SaveFile : FileDialog.OpenFile
        title: dialogs.box.title
        nameFilters: dialogs.box.nameFilters
        defaultSuffix: dialogs.box.defaultSuffix
        onAccepted: dialogs.box.picked(selectedFile)
        onRejected: dialogs.box.rejected()
        // Not bound: the dialog keeps the file picked last.
        Component.onCompleted: {
            if (dialogs.box.selectedFile.toString())
                selectedFile = dialogs.box.selectedFile;
        }
    }

    FolderDialog {
        id: folderDialog

        title: dialogs.box.title
        onAccepted: dialogs.box.picked(selectedFolder)
        onRejected: dialogs.box.rejected()
    }
}
