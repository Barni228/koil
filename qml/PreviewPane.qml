pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts

// The preview pane (Space p, see Preview in docs/listing.md): beside the
// listing or the scratchpad, what the entry on the cursor's line is: a
// text file's first lines, in the editor's font and colors, a folder's
// entries, as its listing has them, or a zip's, or else a picture of the
// file, as the system makes its thumbnail (see useThumbnails in native.h),
// or if it has none, or is a sound or an app, its icon (or a sound's
// cover) and what's known of it, or why there's nothing to show; and an edge that's dragged to resize it. It doesn't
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
    // it shows of it (`kind`: "text", "folder", "archive", "picture",
    // "none", or "" for nothing, as while it's read), and as
    // Koil.readPreview gives them, the text's lines or the folder's (or
    // zip's) entries (`text`), whether the text is shown by its picture, if
    // it has one (`picture`: an SVG), the colors of the folder's icons, by
    // icon, as [dark, light], how many entries it has, what all of a zip is
    // (`summary`), a file's name, its icon in the listing and what's known
    // of it ([label, value] each), for one without a picture, or with one
    // too (`detailed`: a sound, an app), which is shown in place of the
    // icon then if it's a sound's cover (`cover`), whether it isn't
    // downloaded (`online`: then nothing is asked of the system that could
    // download it, so it has the listing's icon), and why there's nothing
    // (`message`).
    property string path: ""
    property string kind: ""
    property string text: ""
    property bool picture: false
    property var colors: ({})
    property int count: 0
    property string summary: ""
    property string name: ""
    property string icon: ""
    property var details: []
    property bool detailed: false
    property bool cover: false
    property bool online: false
    property string message: ""

    // What it shows: the picture's, until there's none, or the text.
    readonly property bool wantsPicture: path !== "" && (kind === "picture" && !detailed || kind === "text" && picture)
    readonly property bool showsText: kind === "text" && text !== "" && (!picture || pictureView.none)
    readonly property bool showsFolder: (kind === "folder" || kind === "archive") && count > 0
    readonly property bool showsDetails: kind === "picture" && (detailed || pictureView.none)
    // What it says, if there's nothing to show.
    readonly property string note: kind === "none" ? message || qsTr("No preview")
        : kind === "text" && text === "" && (!picture || pictureView.none) ? qsTr("Empty file")
        : kind === "folder" && count === 0 ? qsTr("Empty folder")
        : kind === "archive" && count === 0 ? qsTr("Empty archive") : ""
    // The text's size: the editor's font, a little smaller, as the pane is
    // narrower than the listing.
    readonly property int textSize: Math.max(1, Math.round(theme.font.pixelSize * 0.85))

    // Shows `preview`: `{ path, kind, text, picture, colors, count,
    // summary, name, icon, details, detailed, cover, online, message }`,
    // what's left out empty. The colors first, so the folder's entries are
    // colored with them as they come. A picture is asked for as soon as these
    // say there's one, so of what isn't downloaded, which that could
    // download, there's nothing while only some of them are its.
    function show(preview) {
        if (online || preview.online)
            kind = "";
        colors = preview.colors || {};
        online = !!preview.online;
        path = preview.path || "";
        picture = !!preview.picture;
        detailed = !!preview.detailed;
        cover = !!preview.cover;
        kind = preview.kind || "";
        count = preview.count || 0;
        summary = preview.summary || "";
        name = preview.name || "";
        icon = preview.icon || "";
        details = preview.details || [];
        message = preview.message || "";
        text = preview.text || "";
    }

    // The text's colors, as a file's in the editor (see setTextColors in
    // native.h), and the folder's, as the listing's (setListingColors).
    function colorText() {
        if (system)
            system.setTextColors(textView.textDocument, syntax ? theme.syntaxColors() : [], [],
                String(theme.directory), String(theme.infoColor("execute")), path);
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
    readonly property var textColorInputs: [system, syntax, theme.dark, theme.directory, path]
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

        // A folder's entries, as its listing has them, or a zip's, from the
        // first, with how many it has under them.
        TextEdit {
            id: folderView

            visible: pane.showsFolder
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
            text: pane.showsFolder ? pane.text : ""
            Component.onCompleted: pane.colorFolder()
        }
        Text {
            id: countLabel

            visible: folderView.visible
            anchors.bottom: parent.bottom
            width: parent.width
            elide: Text.ElideRight
            text: pane.kind === "archive" ? pane.summary : pane.count === 1 ? qsTr("1 item") : qsTr("%1 items").arg(pane.count.toLocaleString(Qt.locale(), "f", 0))
            color: pane.theme.faint
            font.pixelSize: Math.round(12 * pane.theme.zoom)
        }

        // A file without a picture, or a sound or an app, or one that isn't
        // downloaded: its icon, as Finder or Explorer shows it, or where the
        // system has none (or isn't asked) the listing's, or a sound's
        // cover, its name, and what's known of it, in the middle, from the
        // top if it doesn't fit.
        ColumnLayout {
            id: detailsView

            visible: pane.showsDetails
            anchors.horizontalCenter: parent.horizontalCenter
            y: Math.max(0, Math.round((parent.height - height) / 2))
            width: Math.min(parent.width, implicitWidth)
            spacing: 14 * pane.theme.zoom

            Item {
                id: iconBox

                // A cover has more to see than an icon.
                readonly property int size: Math.round((pane.cover ? 192 : 96) * pane.theme.zoom)

                Layout.alignment: Qt.AlignHCenter
                implicitWidth: Math.min(size, area.width)
                implicitHeight: implicitWidth

                // A small one stays small, as Explorer shows it.
                Image {
                    id: iconView

                    readonly property bool none: status === Image.Error || status === Image.Ready && implicitWidth === 0

                    anchors.centerIn: parent
                    width: Math.min(parent.width, implicitWidth)
                    height: Math.min(parent.height, implicitHeight)
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                    cache: false
                    retainWhileLoading: true
                    mipmap: true
                    source: pane.showsDetails && !pane.online ? (pane.cover ? "image://thumbnail/" : "image://icon/") + encodeURIComponent(pane.path) : ""
                    sourceSize.width: iconBox.size
                    sourceSize.height: iconBox.size
                }
                Text {
                    visible: pane.online || iconView.none
                    anchors.centerIn: parent
                    text: pane.icon
                    font.family: pane.theme.font.family
                    font.pixelSize: Math.round(64 * pane.theme.zoom)
                    color: (pane.colors[pane.icon] || [])[pane.theme.dark ? 0 : 1] || pane.theme.faint
                }
            }
            Text {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                text: pane.name
                textFormat: Text.PlainText
                // Between words, else anywhere: a name often has no spaces.
                wrapMode: Text.Wrap
                maximumLineCount: 3
                elide: Text.ElideRight
                color: pane.theme.text
                font.pixelSize: Math.round(15 * pane.theme.zoom)
                font.weight: Font.DemiBold
            }
            GridLayout {
                id: detailRows

                // In a narrow pane, each label is over its value, which
                // would break in the middle of a word beside it.
                readonly property bool stacked: area.width < 260 * pane.theme.zoom

                Layout.alignment: Qt.AlignHCenter
                Layout.maximumWidth: area.width
                columns: stacked ? 1 : 2
                columnSpacing: 14 * pane.theme.zoom
                rowSpacing: (stacked ? 1 : 5) * pane.theme.zoom

                // Each row's label and value, one after the other.
                Repeater {
                    model: pane.details.reduce((cells, row) => cells.concat(row), [])

                    Text {
                        required property string modelData
                        required property int index
                        readonly property bool isLabel: index % 2 === 0

                        Layout.fillWidth: !isLabel
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: detailRows.stacked && isLabel && index > 0 ? 6 * pane.theme.zoom : 0
                        text: modelData
                        textFormat: Text.PlainText
                        wrapMode: isLabel ? Text.NoWrap : Text.Wrap
                        maximumLineCount: 3
                        elide: Text.ElideRight
                        color: isLabel ? pane.theme.faint : pane.theme.text
                        font.pixelSize: Math.round(13 * pane.theme.zoom)
                    }
                }
            }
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
