pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls

import "text.js" as Txt

// The status line under the editor: vim's message, mode or command line
// (with its cursor and selection, which the mouse sets too), the changes
// there are to apply, and the cursor's position or what vim or Koil waits
// for. A command line too long
// for it wraps, its rows before the last over the editor (see Long command
// lines), and so does a message (see Long messages).
Pane {
    id: bar

    required property Vim vim
    required property Theme theme
    // What Koil waits for (an apply, with how far it is, a share's folder:
    // see Koil.waiting), and whether Esc stops it.
    property string waiting: ""
    property bool stoppable: false
    // How many changes of each kind there are to apply (`2 DELETE · 1
    // MOVE`, or "" for none), the parts of it in a color (as Vim's
    // messageLook has them), and whether that's from before, so dimmed.
    property string pending: ""
    property var pendingSpans: []
    property bool pendingOld: false
    // The command line's parts in their colors (see Vim.commandLineParts),
    // and where each of its rows starts (see wrapCommandLine): none
    // without one.
    readonly property var commandParts: bar.vim.commandLine ? bar.vim.commandLineParts(bar.vim.commandLine) : []
    readonly property var commandRows: bar.vim.commandLine
        ? bar.wrapCommandLine(bar.vim.commandLine, status.width, statusFont.font) : []
    // A row's height: the status line's text's.
    readonly property real rowHeight: status.height
    // Whether a message is shown in messageView (not one that changes as
    // it comes: see Vim.liveMessage), whether it's whole (a long one is
    // until the user types on), and how many rows it takes then (else 0).
    readonly property bool messageShown: !bar.vim.commandLine && bar.vim.message !== ""
        && bar.vim.message !== bar.vim.liveMessage
    readonly property bool messageWhole: bar.messageShown && (!bar.vim.messageRead || messageView.lineCount === 1)
    readonly property int messageRows: bar.messageWhole ? messageView.lineCount : 0
    // The message with its parts in their colors (see Vim.messageLook), as
    // rich text, its spaces kept (pre-wrap, so it still wraps at them), or
    // "" if it has none.
    readonly property string messageHtml: {
        const look = bar.vim.messageLook, text = bar.vim.message;
        return look && look.text === text ? "<span style=\"white-space: pre-wrap\">" + bar.coloredHtml(text, look.spans)
            + "</span>" : "";
    }
    // The mode, with where the keys it names are (^N^P, see Txt.takeKeys).
    readonly property var mode: Txt.takeKeys(bar.vim.modeLabel)

    // `text` as styled (or rich) text, its `spans` (see Vim.messageLook) in
    // their colors. Styled text runs spaces together.
    function coloredHtml(text, spans) {
        const html = s => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
        let shown = "", at = 0;
        for (const [start, length, kind] of spans) {
            shown += html(text.slice(at, start)) + "<font color=\""
                + (kind === "key" ? bar.theme.specialKey : bar.theme.changeColor(kind)) + "\">"
                + html(text.slice(start, start + length)) + "</font>";
            at = start + length;
        }
        return shown + html(text.slice(at));
    }

    // The command line's [from, to) as the status line shows it: in its
    // parts' colors, as styled text (see Txt.partsHtml).
    function commandLineHtml(from, to) {
        return Txt.partsHtml(bar.vim.commandLine, bar.commandParts, kind => bar.theme.commandColor(kind), from, to);
    }

    // Where each row of the command line `line` starts, wrapped to `width`
    // in `font` (statusFont's, whose changes the rows follow): as many
    // characters as fit (at least one), never half of one, with room for
    // the cursor past the line's end, so it never needs a row to itself
    // and the rows don't change as it moves.
    function wrapCommandLine(line, width, font) {
        const text = line + " ", n = text.length, rows = [];
        const fits = end => statusFont.advanceWidth(text.slice(rows[rows.length - 1], end)) <= width;
        // A guess at a row's characters, which grows while they fit.
        const guess = font.pixelSize > 0 ? Math.max(1, Math.floor(width / statusFont.averageCharacterWidth)) : n;
        let start = 0;
        while (start < n) {
            rows.push(start);
            // An end that fits (or the one character a row has anyway),
            // and one past what fits (n + 1 until found).
            let good = Txt.charEnd(text, start), bad = n + 1, step = guess;
            while (bad - good > 1 && good < n) {
                const end = bad > n ? Math.min(n, good + step) : Math.floor((good + bad) / 2);
                if (fits(end)) {
                    good = end;
                    step *= 2;
                } else {
                    bad = end;
                }
            }
            const whole = good >= n ? n : Txt.charStart(text, good);
            start = whole > start ? whole : Txt.charEnd(text, start);
        }
        return rows;
    }

    // The row of the command line that its place `index` is on, and
    // where row `r` ends: where the next starts, or past the place after
    // the line's end (the cursor's there).
    function commandRowOf(index) {
        const rows = bar.commandRows;
        let r = rows.length - 1;
        while (r > 0 && rows[r] > index)
            r--;
        return r;
    }

    function commandRowEnd(r) {
        const rows = bar.commandRows;
        return r + 1 < rows.length ? rows[r + 1] : bar.vim.commandLine.length + 1;
    }

    // How wide `text` is in `font` (statusFont's, whose changes it follows).
    function textWidth(text, font) {
        return text && font.pixelSize > 0 ? statusFont.advanceWidth(text) : 0;
    }

    // How wide the command line's [from, to) is.
    function commandWidth(from, to) {
        return to > from ? statusFont.advanceWidth(bar.vim.commandLine.slice(from, to)) : 0;
    }

    // The cell of the command line's place `index`, in commandView's
    // coordinates: as wide as the character there (a blank's past the
    // end), as high as a row.
    function commandCellAt(index) {
        const r = bar.commandRowOf(index);
        return Qt.rect(bar.commandWidth(bar.commandRows[r] ?? 0, index), r * bar.rowHeight,
            statusFont.advanceWidth(bar.vim.commandLine.charAt(index) || " "), bar.rowHeight);
    }

    // The place in the command line the pointer at `x`, `y` (in
    // commandView's coordinates) is nearest to: an index as Vim's
    // commandCursor, on the row nearest, after the character it's past the
    // middle of. On a row's last character at most, as the place after it
    // is the next row's first; the last row's goes on to the line's end.
    function commandPositionAt(x, y) {
        const line = bar.vim.commandLine, rows = bar.commandRows;
        const r = Math.max(0, Math.min(rows.length - 1, Math.floor(y / bar.rowHeight)));
        const start = rows[r] ?? 0, end = bar.commandRowEnd(r);
        const last = end > line.length ? line.length : Txt.charStart(line, end - 1);
        let p = Math.max(1, start), left = bar.commandWidth(start, p);
        while (p < last) {
            const next = Txt.charEnd(line, p), right = bar.commandWidth(start, next);
            if (x < (left + right) / 2)
                return p;
            p = next;
            left = right;
        }
        return p;
    }

    // Where the command line's character at `index` starts, as a rect in
    // `item`'s coordinates, from the command line's top to its row's
    // bottom: for the options Tab shows (see CompletionList), which go
    // above all of it, so they hide none of it.
    function commandCell(index, item) {
        const cell = bar.commandCellAt(index);
        return commandView.mapToItem(item, cell.x, 0, statusFont.averageCharacterWidth, cell.y + cell.height);
    }

    // Copies what's selected in the message, if anything is.
    function copySelection() {
        if (!bar.messageWhole || messageView.selectedText === "")
            return false;
        messageView.copy();
        return true;
    }

    // Whether `text` fits in the status line.
    function fits(text) {
        statusMetrics.text = text;
        return statusMetrics.advanceWidth <= status.width;
    }

    contentHeight: position.implicitHeight
    padding: 4
    leftPadding: 8
    rightPadding: 8

    Label {
        id: status

        // The mode, which names keys, shown in their color.
        readonly property bool colored: bar.vim.commandLine === "" && bar.vim.message === "" && bar.mode.spans.length > 0

        objectName: "status"
        anchors.left: parent.left
        anchors.right: keysView.left
        // A message too long to fit loses its middle, as its end often
        // says why (a path can be long): one that changes as it comes, or
        // one folded (see messageView). Styled text loses only its end.
        elide: colored ? Text.ElideRight : Text.ElideMiddle
        font.family: bar.vim.fontFamily
        font.pixelSize: bar.vim.fontSize
        textFormat: colored ? Text.StyledText : Text.PlainText
        color: (bar.vim.message !== "" ? bar.vim.messageIsError : bar.vim.wordsFailed) ? "#d33" : bar.theme.windowText
        // The command line is commandView's, and a message shown whole
        // messageView's, on a row this keeps.
        text: bar.vim.commandLine || bar.messageWhole ? " " : bar.vim.message
            || (colored ? bar.coloredHtml(bar.mode.text, bar.mode.spans) : bar.mode.text) || " "

        // For what's shown here or not (see fits).
        TextMetrics {
            id: statusMetrics

            font: status.font
        }

        // For the command line's widths, through calls that bindings make
        // again as its rows change, which they do as the font does (see
        // wrapCommandLine).
        FontMetrics {
            id: statusFont

            font: status.font
        }
    }

    // Always out of the bar, if unseen, so that Qt 6.11 looks for what a
    // press is on over it too: else, once all that takes one was in the
    // bar, it never does again, and rows that came later took none (see
    // Long messages).
    Item {
        parent: bar
        y: -1
        width: 1
        height: 1

        TapHandler {
            enabled: false
        }
    }

    // Behind the command line's rows above the status line, or a message's:
    // the status line's color, edge to edge, over the editor.
    Rectangle {
        readonly property real rowsTop: bar.messageWhole ? messageView.y : commandView.y

        visible: bar.messageRows > 1 || bar.commandRows.length > 1
        x: -bar.leftPadding
        y: rowsTop - bar.topPadding
        width: bar.width
        height: -rowsTop
        color: bar.theme.window

        // A press beside a message's text doesn't go to the text its rows
        // hide.
        MouseArea {
            anchors.fill: parent
            enabled: bar.messageRows > 1
            acceptedButtons: Qt.AllButtons
        }
    }

    // A message (an error or not), whole: its last row on the status line,
    // level with the position, the others above. The mouse selects in it,
    // from the bar's edge on, and the editor forwards Copy (see
    // copySelection).
    SelectableText {
        id: messageView

        objectName: "message"
        visible: bar.messageWhole
        anchors.left: status.left
        anchors.leftMargin: -bar.leftPadding
        anchors.right: status.right
        anchors.bottom: position.bottom
        leftPadding: bar.leftPadding
        theme: bar.theme
        text: !bar.messageShown ? "" : bar.messageHtml || bar.vim.message
        font: status.font
        color: status.color
        textFormat: bar.messageHtml ? TextEdit.RichText : TextEdit.PlainText
        wrapMode: TextEdit.Wrap
    }

    // What's selected in the editor since is what Copy takes.
    Connections {
        target: bar.vim

        function onCursorChanged() {
            messageView.deselect();
        }
    }

    // The command line, a row at a time (see wrapCommandLine): its last
    // on the status line, the others above it.
    Item {
        id: commandView

        visible: bar.vim.commandLine !== ""
        anchors.left: status.left
        anchors.right: status.right
        anchors.bottom: status.bottom
        height: bar.commandRows.length * bar.rowHeight

        Repeater {
            model: bar.commandRows.length

            delegate: Item {
                id: row

                required property int index
                // The command line's [start, end) is on it (the place past
                // its end has nothing to show), and of that, [selStart,
                // selEnd) is selected.
                readonly property int start: bar.commandRows[row.index] ?? 0
                readonly property int end: Math.min(bar.commandRowEnd(row.index), bar.vim.commandLine.length)
                readonly property int selStart: bar.vim.commandSelecting ? Math.max(row.start, bar.vim.commandSelectionStart) : 0
                readonly property int selEnd: bar.vim.commandSelecting ? Math.min(row.end, bar.vim.commandSelectionEnd) : 0

                y: row.index * bar.rowHeight
                width: commandView.width
                height: bar.rowHeight

                Text {
                    text: bar.commandLineHtml(row.start, row.end)
                    font: status.font
                    color: bar.theme.windowText
                    textFormat: Text.StyledText
                }

                // The selection (see Vim's commandLineEdit) on this row,
                // in the editor's selection colors, with its text over it.
                // The cursor isn't drawn then, as in a text field.
                Rectangle {
                    visible: row.selEnd > row.selStart
                    x: bar.commandWidth(row.start, row.selStart)
                    width: Math.min(bar.commandWidth(row.selStart, row.selEnd), row.width - x)
                    height: row.height
                    clip: true
                    color: bar.theme.highlight

                    Text {
                        text: bar.vim.commandLine.slice(row.selStart, row.selEnd)
                        font: status.font
                        color: bar.theme.highlightedText
                        textFormat: Text.PlainText
                    }
                }
            }
        }

        // The pointer in the command line, as in a text field: a press
        // puts the cursor there, with Shift or dragged it selects, and a
        // double click selects a word. It never takes the keys.
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.IBeamCursor
            onPressed: mouse => bar.vim.commandLineClick(bar.commandPositionAt(mouse.x, mouse.y),
                (mouse.modifiers & Qt.ShiftModifier) !== 0)
            onPositionChanged: mouse => {
                if (pressed)
                    bar.vim.commandLineClick(bar.commandPositionAt(mouse.x, mouse.y), true);
            }
            onDoubleClicked: mouse => bar.vim.commandLineWord(bar.commandPositionAt(mouse.x, mouse.y))
        }

        // Command-line cursor: a block over the character it's on.
        Rectangle {
            id: commandCursor

            readonly property string character: bar.vim.commandLine.charAt(bar.vim.commandCursor)
            readonly property rect cell: bar.commandCellAt(bar.vim.commandCursor)

            visible: !bar.vim.commandSelecting
            x: cell.x
            y: cell.y
            width: cell.width
            height: cell.height
            color: bar.theme.windowText

            Text {
                text: commandCursor.character
                font: status.font
                color: bar.theme.window
                textFormat: Text.PlainText
            }
        }
    }

    // The keys typed of a command so far. Before what's pending, so that
    // stays where it is as they're typed.
    Label {
        id: keysView

        objectName: "keys"
        anchors.right: pendingView.left
        font: position.font
        textFormat: Text.PlainText
        text: position.waitingFor ? "" : bar.vim.pendingKeys
    }

    // The changes to apply. Not while a command line needs the room, nor a
    // message (until the user types on) or the mode that doesn't fit beside
    // them. With room for any position in most files, so they don't come
    // and go as the cursor moves.
    Label {
        id: pendingView

        readonly property string beside: bar.vim.message !== "" && !bar.vim.messageRead ? bar.vim.message : bar.mode.text
        readonly property real room: bar.availableWidth - bar.textWidth(beside, statusFont.font)
            - Math.max(position.width, bar.textWidth("    99999:999", statusFont.font))

        objectName: "pending"
        visible: bar.pending !== "" && !position.waitingFor && bar.vim.commandLine === "" && implicitWidth <= room
        width: visible ? implicitWidth : 0
        anchors.right: position.left
        leftPadding: 2 * bar.vim.fontSize
        opacity: bar.pendingOld ? 0.5 : 1
        font: position.font
        textFormat: Text.StyledText
        text: bar.coloredHtml(bar.pending, bar.pendingSpans)
    }

    Label {
        id: position

        // What's waited for, or a macro's progress, and the key that stops
        // it, if any does.
        readonly property string waitingFor: bar.waiting ? bar.waiting + "…" : bar.vim.waiting || bar.vim.progress
        readonly property var stop: Txt.takeKeys(waitingFor && (!bar.waiting || bar.stoppable)
            ? waitingFor + " (" + Txt.key("Esc") + " to stop)" : waitingFor)

        objectName: "position"
        anchors.right: parent.right
        font.family: bar.vim.fontFamily
        font.pixelSize: bar.vim.fontSize
        // A macro's progress while it runs: not the position, which
        // would be found again at every key it runs. Or what vim waits
        // for (a shell command), or Koil (an apply, a share's folder).
        textFormat: waitingFor ? Text.StyledText : Text.PlainText
        text: waitingFor ? bar.coloredHtml(stop.text, stop.spans) : "    " + bar.vim.positionLabel()
    }
}
