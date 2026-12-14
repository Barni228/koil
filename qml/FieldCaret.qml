import QtQuick

// The cursor (a cursorDelegate) of a TextInput whose own text is clear,
// as a Text over it draws it in colors (the shortcuts window's keys, the
// find bar's regex): Qt's own has the text's color. Like it, this one
// blinks (but stays while it moves), and like macOS's, it hides while
// text is selected.
Rectangle {
    id: caret

    required property TextInput input

    width: input.cursorRectangle.width
    visible: input.activeFocus && input.selectionStart === input.selectionEnd

    Timer {
        id: blink

        interval: Application.styleHints.cursorFlashTime / 2
        running: caret.visible && interval > 0
        repeat: true
        onTriggered: caret.opacity = caret.opacity ? 0 : 1
        onRunningChanged: caret.opacity = 1
    }
    Connections {
        target: caret.input

        function onCursorPositionChanged() {
            caret.opacity = 1;
            blink.restart();
        }
    }
}
