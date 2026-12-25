pragma ComponentBehavior: Bound

import QtQuick

import "text.js" as Txt

// The line a PickList's search is typed on, as the help's, at the bottom
// of what draws the list (which gives it the list's width, and `inset`,
// how far in its text is): the search being typed, else the one the list
// shows the lines of, how many lines those are, and how many picked ones
// aren't among them. It shows only while there's a search. It has the keys
// while the search is typed (/ starts it: PickList.startFilter), and gives
// them back to `owner`, which has the list's, once it's done: Enter or
// Esc keeps the search, Backspace with nothing typed ends it, as vim's /
// does (a list that starts with its search has its own Enter and Esc:
// see PickList's `searchFirst`), and Up and Down,
// Ctrl-N and Ctrl-P, or Ctrl-J and Ctrl-K move the list's cursor
// meanwhile (PageDown and PageUp a page), and Tab picks the line it's on
// and moves down, as fzf's (Shift-Tab up; see PickList.pickAndMove).
Item {
    id: line

    required property Theme theme
    required property PickList picks
    // What has the list's keys.
    required property Item owner
    property font font: theme.font
    property color color: theme.text
    property real inset: 0
    readonly property real zoom: theme.zoom

    height: visible ? Math.ceil(metrics.height) + 8 * zoom : 0
    visible: picks.filtering || picks.filter !== ""

    FontMetrics {
        id: metrics

        font: line.font
    }

    // Typing starts from the search there is, selected, so it's replaced
    // (or after it, for i). The keys go back by `focus`, not forced: a
    // question closed while its search was typed mustn't take them from
    // the editor.
    Connections {
        target: line.picks

        function onFilteringChanged() {
            if (line.picks.filtering) {
                field.text = line.picks.filter;
                if (line.picks.filterAppend)
                    field.cursorPosition = field.text.length;
                else
                    field.selectAll();
                field.forceActiveFocus();
            } else {
                line.owner.focus = true;
            }
        }
    }

    Rectangle {
        x: 1
        width: line.width - 2
        height: 1
        color: line.theme.panelBorder
    }
    Text {
        id: prefix

        objectName: "searchShown"
        anchors.left: parent.left
        anchors.leftMargin: line.inset
        anchors.verticalCenter: parent.verticalCenter
        width: line.picks.filtering ? implicitWidth : Math.min(implicitWidth, note.x - x - 12 * line.zoom)
        // The search the list shows the lines of, colored as it was typed
        // (see `field`).
        text: "/" + (line.picks.filtering ? "" : Txt.partsHtml(line.picks.filter,
            line.picks.filterParts(line.picks.filter), kind => line.theme.commandColor(kind), 0, line.picks.filter.length))
        font: line.font
        color: line.color
        textFormat: Text.StyledText
        elide: Text.ElideRight
    }
    // Colored after \v or \V (see PickList.filterParts).
    ColoredInput {
        id: field

        anchors.left: prefix.right
        anchors.right: note.left
        anchors.rightMargin: 12 * line.zoom
        anchors.baseline: prefix.baseline
        visible: line.picks.filtering
        theme: line.theme
        parts: line.picks.filtering ? line.picks.filterParts(field.text) : []
        clip: true
        font: line.font
        textColor: line.color
        onTextChanged: {
            if (line.picks.filtering)
                line.picks.setFilter(text);
        }
        // Something else took the keys (a click on a button that keeps
        // them): the search stays as typed.
        onFocusChanged: {
            if (!focus)
                line.picks.finishFilter();
        }
        Keys.onPressed: event => {
            const picks = line.picks, k = event.key;
            const ctrl = (event.modifiers & ~Qt.KeypadModifier) === picks.ctrlKey;
            if (k === Qt.Key_Return || k === Qt.Key_Enter)
                picks.enterFilter();
            else if (k === Qt.Key_Escape)
                picks.escapeFilter();
            else if (k === Qt.Key_Backspace && text === "")
                picks.finishFilter();
            else if (k === Qt.Key_Down || ctrl && (k === Qt.Key_N || k === Qt.Key_J))
                picks.moveRow(1);
            else if (k === Qt.Key_Up || ctrl && (k === Qt.Key_P || k === Qt.Key_K))
                picks.moveRow(-1);
            else if (k === Qt.Key_PageDown)
                picks.movePage(1);
            else if (k === Qt.Key_PageUp)
                picks.movePage(-1);
            else if (k === Qt.Key_Tab || k === Qt.Key_Backtab)
                picks.pickAndMove(k === Qt.Key_Tab ? 1 : -1);
            else
                return;
            event.accepted = true;
        }
    }
    Text {
        id: note

        // Cut off so that the search has ten columns at least: in a small
        // window, or zoomed, it was typed over this, left of the list.
        readonly property real room: line.width - 2 * line.inset - 12 * line.zoom - 11 * metrics.averageCharacterWidth

        anchors.right: parent.right
        anchors.rightMargin: line.inset
        anchors.baseline: prefix.baseline
        width: Math.min(implicitWidth, Math.max(0, room))
        elide: Text.ElideRight
        text: qsTr("%1 of %2").arg(line.picks.shownCount).arg(line.picks.items.length)
            + (line.picks.hiddenPicked ? qsTr(" · %1 picked not shown").arg(line.picks.hiddenPicked) : "")
        font: line.font
        color: line.picks.shownCount ? line.theme.dim : line.theme.error
        textFormat: Text.PlainText
    }
}
