pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls

import "text.js" as Txt

// The status line under the editor: vim's message, mode or command line
// (with its cursor and selection, which the mouse sets too), and the
// cursor's position or what vim or Koil waits for. A command line too long
// for it wraps, its rows before the last over the editor (see Long command
// lines).
Pane {
    id: bar

    required property Vim vim
    required property Theme theme
    // What Koil waits for (an apply, a share's folder: see Koil.waiting),
    // and whether Esc stops waiting.
    property string waiting: ""
    property bool stoppable: false
    // The command line's parts in their colors (see Vim.commandLineParts),
    // and where each of its rows starts (see wrapCommandLine): none
    // without one.
    readonly property var commandParts: bar.vim.commandLine ? bar.vim.commandLineParts(bar.vim.commandLine) : []
    readonly property var commandRows: bar.vim.commandLine
        ? bar.wrapCommandLine(bar.vim.commandLine, status.width, statusFont.font) : []
    // A row's height: the status line's text's.
    readonly property real rowHeight: status.height

    // The command line's [from, to) as the status line shows it: in its
    // parts' colors, as styled text, where its spaces are no-break ones,
    // which it doesn't run together.
    function commandLineHtml(from, to) {
        const line = bar.vim.commandLine;
        const html = s => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/ /g, "&nbsp;");
        let shown = "", at = from;
        for (const p of bar.commandParts) {
            const start = Math.max(p.start, at), end = Math.min(p.end, to);
            if (start >= end)
                continue;
            shown += html(line.slice(at, start)) + "<font color=\"" + bar.theme.commandColor(p.kind) + "\">"
                + html(line.slice(start, end)) + "</font>";
            at = end;
        }
        return shown + html(line.slice(at, to));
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

        anchors.left: parent.left
        anchors.right: position.left
        // A message too long to fit loses its middle, as its end often
        // says why (a path can be long).
        elide: Text.ElideMiddle
        font.family: bar.vim.fontFamily
        font.pixelSize: bar.vim.fontSize
        textFormat: Text.PlainText
        color: (bar.vim.message !== "" ? bar.vim.messageIsError : bar.vim.wordsFailed) ? "#d33" : bar.theme.windowText
        // The command line is commandView's, on a row this keeps.
        text: bar.vim.commandLine ? " " : bar.vim.message || bar.vim.modeLabel || " "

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

    // Behind the command line's rows above the status line: the status
    // line's color, edge to edge, over the editor.
    Rectangle {
        visible: commandView.visible && bar.commandRows.length > 1
        x: -bar.leftPadding
        y: commandView.y - bar.topPadding
        width: bar.width
        height: -commandView.y
        color: bar.theme.window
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

    Label {
        id: position

        anchors.right: parent.right
        font.family: bar.vim.fontFamily
        font.pixelSize: bar.vim.fontSize
        // A macro's progress while it runs: not the position, which
        // would be found again at every key it runs. Or what vim waits
        // for (a shell command), or Koil (an apply, a share's folder).
        text: bar.waiting ? bar.waiting + "…" + (bar.stoppable ? " (Esc to stop)" : "")
            : bar.vim.waiting || bar.vim.progress ? (bar.vim.waiting || bar.vim.progress) + " (Esc to stop)"
            : bar.vim.pendingKeys + "    " + bar.vim.positionLabel()
    }
}
