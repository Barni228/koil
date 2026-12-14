pragma ComponentBehavior: Bound

import QtQuick

import "text.js" as Txt

// A TextInput whose text has `parts` in colors (a pattern's, see
// Txt.patternParts: { start, end, kind }, in theme.commandColor's), as
// the command line's: the find bar's fields, the help's search and a
// list's. A TextInput colors none of its text, so it's drawn again over
// the input's own, which is clear then (`colored`), at the cursor's
// place less the text before it, so it follows the input as it scrolls
// sideways (a font of one width, so the colors don't move the
// characters), as the shortcuts window draws its keys. Its cursor is a
// FieldCaret, as Qt's has the text's color. While an input method
// composes, the input's own text shows, as only it has what's composed.
// Its text's color is `textColor`, not `color`, which is clear while it's
// colored.
TextInput {
    id: coloredInput

    required property Theme theme
    property var parts: []
    property color textColor: theme.text
    readonly property bool colored: parts.length > 0 && preeditText === ""

    color: colored ? "transparent" : textColor
    selectByMouse: true
    selectionColor: theme.highlight
    selectedTextColor: colored ? "transparent" : theme.highlightedText
    cursorDelegate: FieldCaret {
        input: coloredInput
        color: coloredInput.textColor
    }

    // Its text in its parts' colors, over the selection too, where it
    // shows it.
    Text {
        objectName: "coloredText"
        x: coloredInput.cursorRectangle.x - beforeCursor.advanceWidth
        anchors.baseline: parent.baseline
        visible: coloredInput.colored
        text: coloredInput.colored ? Txt.partsHtml(coloredInput.text, coloredInput.parts,
            kind => coloredInput.theme.commandColor(kind), 0, coloredInput.text.length) : ""
        font: coloredInput.font
        color: coloredInput.textColor
        textFormat: Text.StyledText

        TextMetrics {
            id: beforeCursor

            font: coloredInput.font
            text: coloredInput.colored ? coloredInput.text.slice(0, coloredInput.cursorPosition) : ""
        }
    }
}
