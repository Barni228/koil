pragma ComponentBehavior: Bound

import QtQuick

// The preview pane (Space p, see Preview in docs/listing.md): beside the
// listing or the scratchpad, what the entry on the cursor's line is: a
// text file's first lines, in the editor's font and colors, a folder's
// entries, as its listing has them, or else a picture of the file, as the
// system makes its thumbnail (see useThumbnails in native.h), or why
// there's none; and an edge that's dragged to resize it. It doesn't
// scroll, nor take the keys. main.qml says what it shows (see show), and
// how wide it is.
Rectangle {
    id: pane

    required property Theme theme
    // main.qml's System, which colors the text and the folder's entries (a
    // var, so this file needs no `import Koil`; none in the tests, which
    // leaves them uncolored).
    property var system: null
    // :set wrap, whether a text's long lines wrap, and :set syntax, whether
    // it's colored, as in the editor.
    property bool wrap: false
    property bool syntax: true

    // What it shows (see show): where the file or folder is on disk, what
    // it shows of it (`kind`: "text", "folder", "picture", "none", or ""
    // for nothing, as while it's read), and as Koil.readPreview gives
    // them, the text's lines or the folder's entries (`text`), whether the
    // text is shown by its picture, if it has one (`picture`: an SVG), the
    // colors of the folder's icons, by icon, as [dark, light], how many
    // entries it has, and why there's nothing (`message`).
    property string path: ""
    property string kind: ""
    property string text: ""
    property bool picture: false
    property var colors: ({})
    property int count: 0
    property string message: ""

    // What it shows: the picture's, until there's none, or the text.
    readonly property bool wantsPicture: path !== "" && (kind === "picture" || kind === "text" && picture)
    readonly property bool showsText: kind === "text" && text !== "" && (!picture || pictureView.none)
    // What it says, if there's nothing to show.
    readonly property string note: kind === "none" ? message || qsTr("No preview")
        : kind === "picture" && pictureView.none ? qsTr("No preview")
        : kind === "text" && text === "" && (!picture || pictureView.none) ? qsTr("Empty file")
        : kind === "folder" && count === 0 ? qsTr("Empty folder") : ""
    // The text's size: the editor's font, a little smaller, as the pane is
    // narrower than the listing.
    readonly property int textSize: Math.max(1, Math.round(theme.font.pixelSize * 0.85))

    // Shows `preview`: `{ path, kind, text, picture, colors, count,
    // message }`, what's left out empty. The colors first, so the folder's
    // entries are colored with them as they come.
    function show(preview) {
        colors = preview.colors || {};
        path = preview.path || "";
        kind = preview.kind || "";
        picture = !!preview.picture;
        count = preview.count || 0;
        message = preview.message || "";
        text = preview.text || "";
    }

    // The text's colors, as a file's in the editor (see setTextColors in
    // native.h), and the folder's, as the listing's (setListingColors).
    function colorText() {
        if (system)
            system.setTextColors(textView.textDocument, syntax ? theme.syntaxColors() : [], [],
                String(theme.directory), String(theme.infoColor("execute")));
    }
    function colorFolder() {
        if (!system)
            return;
        const list = [];
        for (const icon in colors)
            list.push(icon, colors[icon][theme.dark ? 0 : 1]);
        system.setListingColors(folderView.textDocument, list, "", String(theme.infoColor("execute")),
            String(theme.directory));
    }
    // What the colors are made of: when any changes, they're given again.
    readonly property var textColorInputs: [system, syntax, theme.dark, theme.directory]
    readonly property var folderColorInputs: [system, colors, theme.dark, theme.directory]
    onTextColorInputsChanged: colorText()
    onFolderColorInputsChanged: colorFolder()

    // Its edge is dragged: it should be `width` wide now.
    signal widthRequested(real width)
    // Its edge was let go of after a drag (not a click, which would save a
    // width :set changed for a while).
    signal widthChosen
    // Its edge was double-clicked: it should be as wide as at first.
    signal widthReset

    // Its edge, beside the listing, in the accent's color while the
    // pointer is on it, to drag.
    Rectangle {
        width: Math.max(1, Math.round(pane.theme.zoom)) * (edge.containsMouse || edge.pressed ? 2 : 1)
        height: parent.height
        color: edge.containsMouse || edge.pressed ? pane.theme.accent : pane.theme.panelBorder
    }

    // What drags the edge: in the pane, so it's clear of the listing's
    // scroll bar beside it.
    MouseArea {
        id: edge

        // Where in it the drag started, so the edge stays under the
        // pointer rather than jumping to it, and whether it moved since.
        property real grabbedAt: 0
        property bool dragged: false

        width: 6 * pane.theme.zoom
        height: parent.height
        hoverEnabled: true
        cursorShape: Qt.SplitHCursor
        preventStealing: true
        onPressed: mouse => {
            grabbedAt = mouse.x;
            dragged = false;
        }
        onPositionChanged: mouse => {
            if (!pressed || mouse.x === grabbedAt)
                return;
            dragged = true;
            pane.widthRequested(pane.width - (mouse.x - grabbedAt));
        }
        onReleased: {
            if (dragged)
                pane.widthChosen();
        }
        onDoubleClicked: pane.widthReset()
    }

    Item {
        id: area

        anchors.fill: parent
        anchors.margins: 12 * pane.theme.zoom
        clip: true

        // As big as the pane, but never bigger than the thumbnail, which is
        // never bigger than the pane: a small picture stays small.
        Image {
            id: pictureView

            // Whether the file has no thumbnail: an empty one (see
            // useThumbnails), or one that couldn't be made.
            readonly property bool none: status === Image.Error || status === Image.Ready && implicitWidth === 0

            // A size the thumbnail is made for, a step bigger than `size`,
            // so a window resized by dragging makes it again only now and
            // then, as a new size makes a new one.
            function step(size) {
                return Math.max(128, Math.ceil(size / 128) * 128);
            }

            anchors.centerIn: parent
            width: Math.min(parent.width, implicitWidth)
            height: Math.min(parent.height, implicitHeight)
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            // The file can change on disk; the system keeps its thumbnails,
            // as long as it's the same.
            cache: false
            // The last picture stays until the next is made, rather than
            // nothing between them.
            retainWhileLoading: true
            mipmap: true
            source: pane.wantsPicture ? "image://thumbnail/" + encodeURIComponent(pane.path) : ""
            sourceSize.width: step(parent.width)
            sourceSize.height: step(parent.height)
            visible: pane.wantsPicture && status === Image.Ready && !none
        }

        // A text's first lines, from the top, as many as fit: it doesn't
        // scroll, as opening the file is a key away.
        TextEdit {
            id: textView

            visible: pane.showsText
            width: parent.width
            readOnly: true
            activeFocusOnPress: false
            selectByMouse: false
            textFormat: TextEdit.PlainText
            wrapMode: pane.wrap ? TextEdit.Wrap : TextEdit.NoWrap
            font.family: pane.theme.font.family
            font.pixelSize: pane.textSize
            color: pane.theme.text
            // Every 4 columns, as the editor's (see tabColumns in
            // native.cpp).
            tabStopDistance: 4 * metrics.advanceWidth(" ")
            text: pane.kind === "text" ? pane.text : ""
            Component.onCompleted: pane.colorText()
        }

        // A folder's entries, as its listing has them, from the first, with
        // how many it has under them.
        TextEdit {
            id: folderView

            visible: pane.kind === "folder" && pane.count > 0
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.bottomMargin: countLabel.implicitHeight + 6 * pane.theme.zoom
            width: parent.width
            clip: true
            readOnly: true
            activeFocusOnPress: false
            selectByMouse: false
            textFormat: TextEdit.PlainText
            font.family: pane.theme.font.family
            font.pixelSize: pane.textSize
            color: pane.theme.text
            text: pane.kind === "folder" ? pane.text : ""
            Component.onCompleted: pane.colorFolder()
        }
        Text {
            id: countLabel

            visible: folderView.visible
            anchors.bottom: parent.bottom
            text: pane.count === 1 ? qsTr("1 item") : qsTr("%1 items").arg(pane.count.toLocaleString(Qt.locale(), "f", 0))
            color: pane.theme.faint
            font.pixelSize: Math.round(12 * pane.theme.zoom)
        }

        FontMetrics {
            id: metrics

            font: textView.font
        }

        Text {
            anchors.centerIn: parent
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            visible: pane.note !== ""
            text: pane.note
            color: pane.theme.faint
            font.pixelSize: Math.round(13 * pane.theme.zoom)
        }
    }
}
