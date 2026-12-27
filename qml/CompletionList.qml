pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls

// The options Tab shows once it can't fill in more (see Completion in
// Vim.qml), under the part being written, like VS Code's suggestions: a dir
// per row, as its line in the listing shows it (its icon, two spaces and
// its name), with the picked one highlighted and the names lined up with
// what's written. Or the words Ctrl-N and Ctrl-P go through (see Word
// completion), a word a row, once there's more than one or one is picked
// without being put in. Or with `statusLine`, the command line's (see
// Command-line completion), a name a row in its part's color, or a dir
// or file of :e's path as the path field's are, over the status line. Above
// the part if there's no room under it, and as many rows as fit. A click
// takes one. It lives in the window's overlay so the editor doesn't clip it.
Item {
    id: list

    // The Editor it shows them in: its textArea, flickable, cellAt,
    // lineHeight, charWidth and textBaseline, and vim. Untyped, as in
    // HoverBox.
    required property var editor
    required property Theme theme
    // The StatusLine, for the command line's options, or null for the
    // editor's.
    property var statusLine: null
    readonly property var completion: statusLine ? editor.vim.commandCompletion
        : editor.active ? editor.vim.completion : null
    readonly property var options: completion ? completion.options : []
    readonly property bool words: completion !== null && completion.words === true
    // Names alone, without icons: but a path's.
    readonly property bool plain: words || statusLine !== null && !(options.length && options[0].icon)
    readonly property bool shown: completion !== null && (statusLine !== null || editor.vim.completionListed)
    // How many rows show at once, if they fit; more scroll.
    readonly property int maxRows: 10
    readonly property real inset: 4 * theme.zoom
    readonly property real gap: 2 * theme.zoom
    // The room under the part being written and over it, and whether the
    // list is under it: if it fits there, or fits over it no better.
    readonly property real roomUnder: (parent ? parent.height : 0) - anchorRect.y - anchorRect.height - gap
    readonly property real roomOver: anchorRect.y - gap
    readonly property real wanted: Math.min(options.length, maxRows) * editor.lineHeight + 2 * inset
    readonly property bool under: roomUnder >= wanted || roomOver < wanted && roomUnder >= roomOver
    // The rows that fit there. All of them, wherever it was, went past the
    // window's edge: the command line's in a small window were all out of
    // it, while Tab went through them.
    readonly property int shownRows: Math.max(1, Math.min(options.length, maxRows,
        Math.floor(((under ? roomUnder : roomOver) - 2 * inset) / editor.lineHeight)))
    // Where a row's name starts, after its icon and two spaces (words have
    // none).
    readonly property real nameX: 2 * inset + (plain ? 0 : 3 * editor.charWidth)
    // Where the part being written starts, in the overlay's coordinates.
    property rect anchorRect

    // Once the editor has the edit that showed them, which may also have
    // scrolled it.
    function place() {
        if (!completion)
            return;
        if (statusLine) {
            anchorRect = statusLine.commandCell(completion.start, parent);
        } else {
            const r = editor.cellAt(completion.start);
            anchorRect = editor.textArea.mapToItem(parent, r.x, r.y, r.width, r.height);
        }
        if (completion.index >= 0)
            rows.positionViewAtIndex(completion.index, ListView.Contain);
    }

    parent: Overlay.overlay
    visible: shown && (statusLine !== null || editor.textArea.activeFocus)
    width: frame.width
    height: frame.height
    x: Math.max(8, Math.min(anchorRect.x - nameX, (parent ? parent.width : 0) - width - 8))
    y: under ? anchorRect.y + anchorRect.height + gap : anchorRect.y - gap - height
    onCompletionChanged: Qt.callLater(place)

    Connections {
        target: list.editor.flickable

        function onContentXChanged() {
            list.place();
        }
        function onContentYChanged() {
            list.place();
        }
    }

    // The longest name, to make room for.
    TextMetrics {
        id: longest

        font: list.theme.font
        text: list.options.reduce((a, o) => (o.label || o.name).length > a.length ? o.label || o.name : a, "")
    }

    Panel {
        id: frame

        theme: list.theme
        width: Math.min(list.nameX + longest.advanceWidth + 3 * list.inset, (list.parent ? list.parent.width : 600) - 16)
        height: rows.height + 2 * list.inset

        ListView {
            id: rows

            x: list.inset
            y: list.inset
            width: parent.width - 2 * list.inset
            height: list.shownRows * list.editor.lineHeight
            model: list.options
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollIndicator.vertical: ScrollIndicator {}

            delegate: Rectangle {
                id: row

                required property var modelData
                required property int index

                width: ListView.view.width
                height: list.editor.lineHeight
                radius: 3 * list.theme.zoom
                color: list.completion && index === list.completion.index ? list.theme.highlight
                    : pointer.containsMouse ? list.theme.hover : "transparent"

                Text {
                    visible: !list.plain
                    x: list.inset
                    y: list.editor.textBaseline - baselineOffset
                    text: row.modelData.icon || ""
                    font: list.theme.font
                    color: row.modelData.colors ? row.modelData.colors[list.theme.dark ? 0 : 1] : list.theme.text
                    textFormat: Text.PlainText
                }

                Text {
                    x: list.nameX - list.inset
                    y: list.editor.textBaseline - baselineOffset
                    width: row.width - x - list.inset
                    // A shell's path as it is, not as it's written.
                    text: row.modelData.label || row.modelData.name
                    font: list.theme.font
                    color: list.statusLine && row.modelData.kind ? list.theme.commandColor(row.modelData.kind)
                        : list.plain || !row.modelData.name.endsWith("/") ? list.theme.text : list.theme.directory
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                }

                MouseArea {
                    id: pointer

                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        if (list.statusLine)
                            list.editor.vim.takeCommandCompletion(row.index);
                        else
                            list.editor.vim.takeCompletion(row.index);
                    }
                }
            }
        }
    }
}
