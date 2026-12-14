pragma ComponentBehavior: Bound

import QtQuick

// The preview pane (Space p, see Preview in docs/listing.md): beside the
// listing or the scratchpad, a picture of the entry on the cursor's line,
// as the system makes a file's thumbnail (see useThumbnails in native.h),
// or why there's none, and an edge that's dragged to resize it. main.qml
// says what it shows, and how wide it is.
Rectangle {
    id: pane

    required property Theme theme
    // Where the file it shows is on disk, or "" for none, with `message`
    // saying why.
    property string path: ""
    property string message: ""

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

        // As big as the pane, but never bigger than the thumbnail, which is
        // never bigger than the pane: a small picture stays small.
        Image {
            id: picture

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
            source: pane.path ? "image://thumbnail/" + encodeURIComponent(pane.path) : ""
            sourceSize.width: step(parent.width)
            sourceSize.height: step(parent.height)
            visible: pane.path !== "" && status === Image.Ready && !none
        }

        Text {
            anchors.centerIn: parent
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            visible: !pane.path || picture.none
            text: pane.path ? qsTr("No preview") : pane.message
            color: pane.theme.faint
            font.pixelSize: Math.round(13 * pane.theme.zoom)
        }
    }
}
