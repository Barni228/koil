pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import "text.js" as Txt

// A find and replace bar like VS Code's: at the top right of the editor,
// with Match Case, Match Whole Word, regular expressions and Find in
// Selection. Moving to a match moves vim's cursor to its start; the view
// draws `matches` (see highlightSpans), or while the replace field has the
// keys, the buffer shows what Replace All would make of it (see
// previewShown).
FocusScope {
    id: bar

    // The editor vim edits.
    required property TextArea editor
    required property Vim vim
    required property Theme theme

    property bool active: false
    property bool replaceShown: false
    property alias query: findField.text
    property alias replacement: replaceField.text
    property bool matchCase: false
    property bool wholeWord: false
    property bool useRegex: true
    // Find in Selection: it finds only in what was selected (Vim's
    // findScope, which edits move), until it's turned off or the bar
    // closes.
    readonly property bool inSelection: vim.findScope !== null

    // Every match, as { start, end, match } (see scan), and the index of
    // the one at the cursor (-1 if the cursor isn't at the start of one).
    // In the text without the preview (see previewShown).
    property var matches: []
    property int current: -1
    readonly property int maxMatches: 19999
    // Why the pattern isn't a valid regular expression, or "".
    property string error: ""
    // Where the current match starts: where the bar moved the cursor to,
    // or where it moved some other way (an undo, a motion), which is only a
    // match if one starts there. And where typing a query looks for the
    // first match from.
    property int currentStart: -1
    property int searchStart: 0
    // While the bar moves vim's cursor or changes the preview itself.
    property bool moving: false
    // Whether the buffer shows what Replace All would make of it: while the
    // replace field has the keys, as a :s's preview does (see
    // Vim.previewReplacements). In the find field, the matches are only
    // highlighted. Everything the bar does is done on the text without it
    // (see unpreviewed).
    readonly property bool previewShown: active && replaceShown && replaceField.input.activeFocus
    // How deep in unpreviewed the bar is.
    property int unpreviewing: 0

    // macOS's keys (see main.qml's isMac).
    property bool isMac: Qt.platform.os === "osx"
    readonly property real zoom: theme.zoom
    // Room left beside the chevron, the count and four buttons.
    readonly property real fieldWidth: width - (25 + 4 + 72 + 4 * 22 + 5 * 2) * zoom

    // Opens the bar (with the replace field for Replace) and puts the
    // selected text, or else the word under the cursor, in the find field.
    // A selection that can't be the query (over lines, a block, the marked
    // lines) is what it finds in instead (see inSelection), as VS Code's
    // does with autoFindInSelection set to multiline.
    function open(withReplace) {
        unpreviewed(() => openBar(withReplace));
    }

    function openBar(withReplace) {
        const wasOpen = active;
        if (!active)
            replaceShown = false;
        if (withReplace)
            replaceShown = true;
        const t = vim.bufferText();
        let seed = null;
        if (vim.mode === "visual" || vim.mode === "visualLine") {
            const s = editor.selectionStart, e = editor.selectionEnd;
            if (e > s && t.slice(s, e).indexOf("\n") < 0)
                seed = { start: s, text: t.slice(s, e) };
        } else if (vim.mode !== "visualBlock" && !vim.marked.length && Txt.charClass(t[vim.cursor], false) === 2) {
            seed = Txt.wordAt(t, vim.cursor);
        }
        const scope = !seed && (vim.isVisual || vim.marked.length) ? vim.selectionScope() : null;
        if (scope)
            vim.setFindScope(scope);
        active = true;
        searchStart = scope ? scope[0].start : seed ? seed.start : vim.cursor;
        // The find field has the keys, for Replace too (Tab goes on to the
        // replace field), but Replace while the bar is open goes to it.
        const field = withReplace && wasOpen ? replaceField : findField;
        field.input.forceActiveFocus();
        const seeded = seed ? (useRegex ? Txt.escapeRegExp(seed.text) : seed.text) : query;
        if (seeded !== query) {
            findField.remember();
            query = seeded; // which searches, see onQueryChanged
        } else {
            search();
        }
        field.selectAll();
    }

    function close() {
        findField.remember();
        replaceField.remember();
        unpreviewed(() => {
            vim.setFindScope(null);
            active = false;
        });
        editor.forceActiveFocus();
    }

    // Turns Find in Selection on, keeping to the selection (see
    // Vim.selectionScope), or off.
    function toggleInSelection() {
        unpreviewed(() => {
            if (inSelection) {
                vim.setFindScope(null);
            } else {
                const scope = vim.selectionScope();
                if (!scope) {
                    vim.showError("Nothing selected to find in");
                    return;
                }
                vim.setFindScope(scope);
                searchStart = scope[0].start;
            }
            search();
        });
    }

    // Find Next / Find Previous: from the menu, which also opens the bar.
    function findNext(step) {
        if (query === "") {
            open(false);
            return;
        }
        unpreviewed(() => {
            active = true;
            step > 0 ? next() : previous();
        });
    }

    // The query as a regular expression (see Txt.regExp), or null (with
    // `error` set if the query is an invalid regular expression).
    function regExp() {
        error = "";
        if (query === "")
            return null;
        const re = Txt.regExp(useRegex ? query : Txt.escapeRegExp(query), !matchCase, vim.regexEngine);
        if (!re.error)
            return re;
        error = re.error;
        return null;
    }

    // Separators end a word, as in VS Code; everything else is part of one.
    function isSeparator(ch) {
        return ch === undefined || /[\s`~!@#$%^&*()\-=+[{\]}\\|;:'",.<>/?]/.test(ch);
    }

    function isWholeWord(t, s, e) {
        return (s === 0 || isSeparator(t[s - 1]) || e > s && isSeparator(t[s]))
            && (e === t.length || isSeparator(t[e]) || e > s && isSeparator(t[e - 1]));
    }

    // The matches in t, as { start, end, match }: where each is in t, and
    // the regular expression's result. In the listing it searches the text
    // without the lines' prefixes (see Prefixes in Vim.qml), so `^` is
    // where a name starts. With Find in Selection, only those all in it,
    // as :'<,'>s finds them, so `^` is still only where a line starts.
    function scan(t) {
        const re = regExp();
        const found = [];
        if (!re)
            return found;
        const u = vim.withoutPrefixes(t), s = u.text, scope = vim.findScope;
        const to = scope ? vim.unprefixedAt(u, scope[scope.length - 1].end) : s.length;
        // As many at a time as it shows, then more if some weren't whole
        // words or in the selection.
        for (let at = scope ? vim.unprefixedAt(u, scope[0].start) : 0; found.length < maxMatches;) {
            const some = re.all(s, at, to, maxMatches);
            for (const m of some) {
                if (found.length < maxMatches && (!wholeWord || isWholeWord(s, m.index, m.end))) {
                    const r = vim.prefixedSpan(u, m.index, m.end);
                    if (!scope || vim.inRegion(scope, r))
                        found.push({ start: r.start, end: r.end, match: m });
                }
            }
            if (some.length < maxMatches)
                break;
            at = Txt.afterMatch(s, some[some.length - 1]);
        }
        return found;
    }

    // Runs fn on the text without the preview (see previewShown), then
    // shows the preview again, as one edit of the editor: fn finds the
    // matches again (see find) if it edits or they may be out of date.
    function unpreviewed(fn) {
        vim.batched(() => {
            if (unpreviewing++ === 0)
                endPreview();
            try {
                fn();
            } finally {
                if (--unpreviewing === 0)
                    showPreview();
            }
        });
    }

    function endPreview() {
        moving = true;
        vim.endReplacements();
        moving = false;
    }

    function showPreview() {
        if (!previewShown || !matches.length)
            return;
        moving = true;
        vim.previewReplacements(matches, m => replacementFor(m.match));
        moving = false;
    }

    // Finds the matches again, e.g. after an edit, and shows the preview
    // again (or not, see previewShown).
    function refresh() {
        if (active)
            unpreviewed(find);
    }

    // Finds the matches in the text (without the preview: see unpreviewed).
    function find() {
        matches = active ? scan(vim.bufferText()) : [];
        current = currentStart < 0 ? -1 : matches.findIndex(m => m.start === currentStart);
    }

    // After the query or an option changed: moves to the first match from
    // where the search started.
    function search() {
        unpreviewed(() => {
            find();
            if (!matches.length)
                return;
            const i = matches.findIndex(m => m.start >= searchStart);
            moveTo(i < 0 ? 0 : i);
        });
    }

    function moveTo(i) {
        const start = matches[i].start;
        moving = true;
        vim.jumpTo(start);
        moving = false;
        currentStart = start;
        current = i;
    }

    function next() {
        findField.remember();
        unpreviewed(() => {
            find();
            const n = matches.length;
            if (!n)
                return;
            let i = current >= 0 ? (current + 1) % n : matches.findIndex(m => m.start >= vim.cursor);
            moveTo(i < 0 ? 0 : i);
            searchStart = matches[current].start;
        });
    }

    function previous() {
        findField.remember();
        unpreviewed(() => {
            find();
            const n = matches.length;
            if (!n)
                return;
            let i = current;
            if (i < 0) {
                i = matches.length;
                while (i > 0 && matches[i - 1].start >= vim.cursor)
                    i--;
            }
            moveTo((i - 1 + n) % n);
            searchStart = matches[current].start;
        });
    }

    // Cmd+Z and Cmd+Shift+Z in a field: the document's (a replace, say),
    // not the field's.
    function undo(isRedo) {
        unpreviewed(() => {
            vim.nativeUndo(isRedo);
            find();
        });
    }

    // The replacement for match m: with a regular expression, $1 or $<name>
    // for a group, $& or $0 for the match, $$ for $, \n and \t, and \u, \l,
    // \U and \L to change the case of the group that follows. \0 to \9 are
    // the match and its groups too, as :s's are (one that isn't a group
    // stays as it is, as $ does).
    function replacementFor(m) {
        const r = replacement;
        if (!useRegex)
            return r;
        let out = "", one = "", all = "";
        const group = v => {
            v = v === undefined ? "" : v;
            if (all)
                v = all === "U" ? v.toUpperCase() : v.toLowerCase();
            if (one && v)
                v = (one === "u" ? v[0].toUpperCase() : v[0].toLowerCase()) + v.slice(1);
            one = all = "";
            return v;
        };
        for (let i = 0; i < r.length; i++) {
            const c = r[i], d = r[i + 1];
            if (c === "\\" && d !== undefined) {
                const plain = { "n": "\n", "t": "\t", "\\": "\\" }[d];
                if (plain !== undefined) {
                    out += plain;
                    i++;
                    continue;
                }
                if ("uUlL".includes(d)) {
                    if (d === "u" || d === "l")
                        one = d;
                    else
                        all = d;
                    i++;
                    continue;
                }
                if (d >= "0" && d <= "9" && +d < m.length) {
                    out += group(m[+d]);
                    i++;
                    continue;
                }
            } else if (c === "$" && d !== undefined) {
                if (d === "$") {
                    out += "$";
                    i++;
                    continue;
                }
                if (d === "&") {
                    out += group(m[0]);
                    i++;
                    continue;
                }
                if (d >= "0" && d <= "9") {
                    let k = d, j = i + 2;
                    const d2 = r[j];
                    if (d2 >= "0" && d2 <= "9" && parseInt(d + d2, 10) < m.length) {
                        k += d2;
                        j++;
                    }
                    if (parseInt(k, 10) < m.length) {
                        out += group(m[parseInt(k, 10)]);
                        i = j - 1;
                        continue;
                    }
                }
                if (d === "<" && m.groups) {
                    const e = r.indexOf(">", i);
                    const name = e > 0 ? r.slice(i + 2, e) : "";
                    if (e > 0 && name in m.groups) {
                        out += group(m.groups[name]);
                        i = e;
                        continue;
                    }
                }
            }
            out += c;
        }
        return out;
    }

    // What replaces m, one of scan's: its replacement, with a prefix
    // (see Prefixes in Vim.qml) on each line it starts that has none.
    function newText(m) {
        return vim.prefixLines(m.start, m.end, replacementFor(m.match), []).text;
    }

    // Replaces the match at the cursor and moves to the next one. When the
    // cursor isn't at a match, only moves to the next one, as in VS Code.
    function replaceOne() {
        findField.remember();
        replaceField.remember();
        unpreviewed(() => {
            find();
            if (current < 0) {
                next();
                return;
            }
            const m = matches[current], start = m.start, end = m.end, text = newText(m);
            moving = true;
            vim.jumpTo(start);
            vim.externalEdit(() => vim.replaceRange(start, end, text));
            moving = false;
            currentStart = -1;
            find();
            // The next match after the replacement (after an empty match
            // that stayed empty, after where it was).
            const after = start + text.length + (text === "" && end === start ? 1 : 0);
            if (matches.length) {
                const i = matches.findIndex(m => m.start >= after);
                moveTo(i < 0 ? 0 : i);
            } else {
                vim.jumpTo(start);
            }
            searchStart = vim.cursor;
        });
    }

    // Replaces every match, as one edit and one undo step. Hidden text
    // between the matches stays hidden.
    function replaceAll() {
        findField.remember();
        replaceField.remember();
        unpreviewed(() => {
            find();
            const n = matches.length;
            if (!n)
                return;
            const r = vim.substituted(vim.bufferText(), matches, m => replacementFor(m.match));
            const cursor = Math.min(vim.cursor, r.start);
            moving = true;
            vim.jumpTo(cursor);
            vim.externalEdit(() => vim.replaceRange(r.start, r.end, r.text, r.entries));
            vim.jumpTo(cursor);
            moving = false;
            currentStart = -1;
            searchStart = vim.cursor;
            find();
            vim.showMessage(n === 1 ? "Replaced 1 occurrence" : "Replaced " + n + " occurrences");
        });
    }

    // The matches in the visible lines, for the view to highlight (but
    // vim's, while the preview shows: see Vim.searchHighlights).
    function highlightSpans() {
        return active ? vim.highlightsIn(matches, current) : [];
    }

    // Enter in a field: Shift+Enter finds the previous match, Cmd+Enter
    // (in the replace field) or Cmd+Alt+Enter replaces all, as in VS Code.
    function enterPressed(inReplace, modifiers) {
        const ctrl = modifiers & Qt.ControlModifier, alt = modifiers & Qt.AltModifier;
        if (replaceShown && ctrl && (alt || inReplace && isMac))
            replaceAll();
        else if (inReplace)
            replaceOne();
        else if (modifiers & Qt.ShiftModifier)
            previous();
        else
            next();
    }

    onQueryChanged: search()
    onReplacementChanged: {
        if (previewShown)
            refresh();
    }
    onPreviewShownChanged: refresh()
    // Vim went to the other editor (the path field or the listing): once
    // vim has its buffer (see Vim.enterBuffer), to show no preview in the
    // one it left.
    onEditorChanged: Qt.callLater(refresh)
    onMatchCaseChanged: search()
    onWholeWordChanged: search()
    onUseRegexChanged: search()
    onActiveChanged: {
        if (active) {
            refresh();
        } else {
            matches = [];
            current = -1;
            error = "";
        }
    }

    width: Math.max(300 * zoom, Math.min(440 * zoom, parent ? parent.width - 40 : 440 * zoom))
    height: frame.height
    y: active ? 0 : -height - 12
    visible: y > -height - 12
    Behavior on y {
        NumberAnimation {
            duration: 150
            easing.type: Easing.OutCubic
        }
    }

    Connections {
        target: bar.editor

        // Not the preview's edits (nor a :s's).
        function onTextChanged() {
            if (!bar.vim.previewing)
                Qt.callLater(bar.refresh);
        }
    }
    Connections {
        target: bar.vim

        // The cursor moved some other way (e.g. an undo put it back on a
        // replaced match): the match there, if any, is now the current one,
        // and typing a query looks for matches from there. After an edit,
        // refresh finds the match again in the new text.
        function onCursorChanged() {
            if (bar.moving)
                return;
            const p = bar.vim.cursor;
            bar.currentStart = p;
            bar.current = bar.matches.findIndex(m => m.start === p);
            bar.searchStart = p;
        }
        function onHighlightsCleared() {
            if (bar.active)
                bar.close();
        }
        // Something else put the text back (see Vim.endPreview), which
        // the buffer shows again while the replace field has the keys.
        function onPreviewingChanged() {
            if (!bar.moving && !bar.vim.previewing && bar.previewShown)
                Qt.callLater(bar.refresh);
        }
    }

    Shortcut {
        id: caseShortcut

        enabled: bar.active
        sequence: bar.isMac ? "Ctrl+Alt+C" : "Alt+C"
        onActivated: bar.matchCase = !bar.matchCase
    }
    Shortcut {
        id: wordShortcut

        enabled: bar.active
        sequence: bar.isMac ? "Ctrl+Alt+W" : "Alt+W"
        onActivated: bar.wholeWord = !bar.wholeWord
    }
    Shortcut {
        id: regexShortcut

        enabled: bar.active
        sequence: bar.isMac ? "Ctrl+Alt+R" : "Alt+R"
        onActivated: bar.useRegex = !bar.useRegex
    }
    Shortcut {
        id: selectionShortcut

        enabled: bar.active
        sequence: bar.isMac ? "Ctrl+Alt+L" : "Alt+L"
        onActivated: bar.toggleInSelection()
    }

    component BarButton: IconButton {
        theme: bar.theme
    }

    component Field: Rectangle {
        id: field

        property alias input: textInput
        property alias text: textInput.text
        property string placeholder
        property bool invalid
        default property alias tools: toolRow.data
        // The parts of its text to color ({ start, end, kind }, kinds of
        // theme.patternColors, see Txt.patternParts): none without a
        // regex. It draws its text again over its own, in their colors,
        // as a TextInput colors none, and its own is clear then
        // (`colored`), but while an input method composes, as only it
        // shows what's composed.
        property var parts: []
        readonly property bool colored: parts.length > 0 && textInput.preeditText === ""

        // What the field had when it was used, oldest first (see remember),
        // which Up and Down put back (see browse). Kept until Koil quits.
        property var history: []
        // While browsing: the entry shown (history.length for `typed`), what
        // the field had before, and what it shows now (once it's edited,
        // browsing starts over).
        property var browsing: null

        signal enterPressed(int modifiers)
        signal tabPressed(bool backward)

        function selectAll() {
            textInput.selectAll();
        }

        // Puts the text last in the history, once, keeping the newest 100.
        function remember() {
            const t = textInput.text;
            browsing = null;
            if (t === "")
                return;
            const list = history.filter(h => h !== t);
            list.push(t);
            history = list.slice(-100);
        }

        // Puts in the entry before (-1) or after (1) the one shown, with the
        // cursor at its end. Entries that are what the field had before are
        // skipped, as they'd change nothing, and after the newest it's that
        // again.
        function browse(step) {
            const t = textInput.text;
            const b = browsing && browsing.shown === t ? browsing : { index: history.length, typed: t };
            let i = b.index + step;
            while (i >= 0 && i < history.length && history[i] === b.typed)
                i += step;
            if (i < 0 || i > history.length)
                return;
            const text = i < history.length ? history[i] : b.typed;
            browsing = { index: i, typed: b.typed, shown: text };
            textInput.text = text;
            textInput.cursorPosition = text.length;
        }

        implicitHeight: 26 * bar.zoom
        radius: 2 * bar.zoom
        color: bar.theme.field
        border.color: invalid ? bar.theme.error : textInput.activeFocus ? bar.theme.accent
            : bar.theme.dark ? "transparent" : "#cecece"

        TextInput {
            id: textInput

            anchors.left: parent.left
            anchors.right: toolRow.left
            anchors.leftMargin: 6 * bar.zoom
            anchors.rightMargin: 4 * bar.zoom
            anchors.verticalCenter: parent.verticalCenter
            clip: true
            color: field.colored ? "transparent" : bar.theme.text
            // The editor's, as a pattern is written in it.
            font.family: bar.theme.font.family
            font.pixelSize: Math.round(13 * bar.zoom)
            selectByMouse: true
            selectionColor: bar.theme.highlight
            selectedTextColor: field.colored ? "transparent" : bar.theme.highlightedText
            // Qt's own cursor has the text's color, which can be clear.
            cursorDelegate: FieldCaret {
                input: textInput
                color: bar.theme.text
            }
            Keys.onPressed: event => {
                // Undo and redo the document (a replace, say), not the field.
                if (event.matches(StandardKey.Undo) || event.matches(StandardKey.Redo))
                    bar.undo(event.matches(StandardKey.Redo));
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                    field.enterPressed(event.modifiers);
                else if (event.key === Qt.Key_Escape)
                    bar.close();
                else if (event.key === Qt.Key_Tab || event.key === Qt.Key_Backtab)
                    field.tabPressed(event.key === Qt.Key_Backtab);
                else if ((event.key === Qt.Key_Up || event.key === Qt.Key_Down)
                         && !(event.modifiers & ~Qt.KeypadModifier))
                    field.browse(event.key === Qt.Key_Up ? -1 : 1);
                else
                    return;
                event.accepted = true;
            }

            // Its text in its parts' colors (see `parts`), over the
            // selection too, where it shows it, as it scrolls sideways:
            // the cursor's place, less the text before it (a font of one
            // width, so the colors don't move the characters), as the
            // shortcuts window's keys.
            Text {
                objectName: "coloredText"
                x: textInput.cursorRectangle.x - beforeCursor.advanceWidth
                anchors.baseline: parent.baseline
                visible: field.colored
                text: field.colored ? Txt.partsHtml(textInput.text, field.parts, kind => bar.theme.patternColors[kind],
                    0, textInput.text.length) : ""
                font: textInput.font
                color: bar.theme.text
                textFormat: Text.StyledText

                TextMetrics {
                    id: beforeCursor

                    font: textInput.font
                    text: field.colored ? textInput.text.slice(0, textInput.cursorPosition) : ""
                }
            }
            Text {
                anchors.fill: parent
                visible: textInput.text === ""
                text: field.placeholder
                font: textInput.font
                color: bar.theme.placeholderText
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
            }
        }
        Row {
            id: toolRow

            anchors.right: parent.right
            anchors.rightMargin: 2 * bar.zoom
            anchors.verticalCenter: parent.verticalCenter
            spacing: 1 * bar.zoom
        }
    }

    Panel {
        id: frame

        theme: bar.theme
        width: bar.width
        height: rows.height + 10 * bar.zoom
        // Flat against the top of the editor.
        topLeftRadius: 0
        topRightRadius: 0
        color: bar.theme.dark ? Qt.tint(bar.theme.base, "#12ffffff") : Qt.tint(bar.theme.base, "#0b000000")
        border.color: Qt.tint(bar.theme.base, bar.theme.dark ? "#30ffffff" : "#26000000")

        // Clicks on the frame don't reach the editor under it.
        MouseArea {
            anchors.fill: parent
        }

        BarButton {
            id: chevron

            x: 3 * bar.zoom
            y: 5 * bar.zoom
            width: 18 * bar.zoom
            height: rows.height
            iconPath: "M6 4 L10 8 L6 12"
            iconRotation: bar.replaceShown ? 90 : 0
            tip: qsTr("Toggle Replace")
            onClicked: {
                bar.replaceShown = !bar.replaceShown;
                (bar.replaceShown ? replaceField : findField).input.forceActiveFocus();
            }
        }

        ColumnLayout {
            id: rows

            x: chevron.x + chevron.width + 4 * bar.zoom
            y: 5 * bar.zoom
            width: bar.width - x - 4 * bar.zoom
            spacing: 4 * bar.zoom

            RowLayout {
                spacing: 2 * bar.zoom

                Field {
                    id: findField

                    objectName: "findField"
                    Layout.preferredWidth: bar.fieldWidth
                    placeholder: qsTr("Find")
                    invalid: bar.error !== ""
                    parts: bar.useRegex ? Txt.patternParts(bar.query, true) : []
                    onEnterPressed: modifiers => bar.enterPressed(false, modifiers)
                    // Tab goes on to the replace field, showing it if it's
                    // hidden, as the chevron does.
                    onTabPressed: backward => {
                        if (backward)
                            return;
                        bar.replaceShown = true;
                        replaceField.input.forceActiveFocus();
                    }

                    BarButton {
                        label: "Aa"
                        checkable: true
                        checked: bar.matchCase
                        tip: qsTr("Match Case")
                        shortcuts: [caseShortcut.nativeText]
                        onToggled: bar.matchCase = checked
                    }
                    BarButton {
                        label: "ab"
                        underline: true
                        checkable: true
                        checked: bar.wholeWord
                        tip: qsTr("Match Whole Word")
                        shortcuts: [wordShortcut.nativeText]
                        onToggled: bar.wholeWord = checked
                    }
                    BarButton {
                        label: ".*"
                        checkable: true
                        checked: bar.useRegex
                        tip: qsTr("Use Regular Expression")
                        shortcuts: [regexShortcut.nativeText]
                        onToggled: bar.useRegex = checked
                    }
                }
                Label {
                    Layout.preferredWidth: 72 * bar.zoom
                    leftPadding: 4 * bar.zoom
                    font.pixelSize: Math.round(12 * bar.zoom)
                    elide: Text.ElideRight
                    color: bar.query !== "" && !bar.matches.length ? bar.theme.error : bar.theme.text
                    text: {
                        const n = bar.matches.length;
                        if (!n)
                            return qsTr("No results");
                        const total = n >= bar.maxMatches ? n + "+" : n;
                        return qsTr("%1 of %2").arg(bar.current >= 0 ? bar.current + 1 : "?").arg(total);
                    }
                }
                BarButton {
                    iconPath: "M8 13 V3 M4 7 L8 3 L12 7"
                    enabled: bar.matches.length > 0
                    tip: qsTr("Previous Match")
                    shortcuts: bar.isMac ? ["⇧Enter", "⇧⌘G"] : ["Shift+Enter", "Shift+F3", "Ctrl+Shift+G"]
                    onClicked: bar.previous()
                }
                BarButton {
                    iconPath: "M8 3 V13 M4 9 L8 13 L12 9"
                    enabled: bar.matches.length > 0
                    tip: qsTr("Next Match")
                    shortcuts: bar.isMac ? ["Enter", "⌘G"] : ["Enter", "F3", "Ctrl+G"]
                    onClicked: bar.next()
                }
                BarButton {
                    iconPath: "M2.5 3.5 H13.5 V12.5 H2.5 Z M5 6.5 H11 M5 9.5 H9"
                    checkable: true
                    checked: bar.inSelection
                    tip: qsTr("Find in Selection")
                    shortcuts: [selectionShortcut.nativeText]
                    onToggled: {
                        bar.toggleInSelection();
                        // Off again if there was nothing to find in.
                        checked = Qt.binding(() => bar.inSelection);
                    }
                }
                BarButton {
                    iconPath: "M4.5 4.5 L11.5 11.5 M11.5 4.5 L4.5 11.5"
                    tip: qsTr("Close")
                    shortcuts: ["Escape"]
                    onClicked: bar.close()
                }
            }

            RowLayout {
                visible: bar.replaceShown
                spacing: 2 * bar.zoom

                Field {
                    id: replaceField

                    objectName: "replaceField"
                    Layout.preferredWidth: bar.fieldWidth
                    placeholder: qsTr("Replace")
                    parts: bar.useRegex ? Txt.findReplacementParts(bar.replacement) : []
                    onEnterPressed: modifiers => bar.enterPressed(true, modifiers)
                    onTabPressed: backward => {
                        if (backward)
                            findField.input.forceActiveFocus();
                    }
                }
                BarButton {
                    iconPath: "M2.5 4.5 H9 Q12 4.5 12 7.5 V12.5 M9.5 10 L12 12.5 L14.5 10"
                    enabled: bar.matches.length > 0
                    tip: qsTr("Replace")
                    shortcuts: ["Enter"]
                    onClicked: bar.replaceOne()
                }
                BarButton {
                    iconPath: "M2.5 4.5 H9 Q12 4.5 12 7.5 V12.5 M9.5 10 L12 12.5 L14.5 10 M2.5 8.5 H8 M2.5 12.5 H8"
                    enabled: bar.matches.length > 0
                    tip: qsTr("Replace All")
                    shortcuts: [bar.isMac ? "⌘Enter" : "Ctrl+Alt+Enter"]
                    onClicked: bar.replaceAll()
                }
            }
        }
    }

    // Why the query isn't a valid regular expression, under the find field.
    Rectangle {
        x: rows.x
        y: frame.height - 3 * bar.zoom
        width: Math.min(errorText.implicitWidth + 12 * bar.zoom, bar.width - x - 4 * bar.zoom)
        height: errorText.implicitHeight + 8 * bar.zoom
        visible: bar.error !== ""
        color: frame.color
        border.color: bar.theme.error

        Text {
            id: errorText

            x: 6 * bar.zoom
            y: 4 * bar.zoom
            width: parent.width - 12 * bar.zoom
            text: bar.error
            font.pixelSize: Math.round(12 * bar.zoom)
            color: bar.theme.text
            wrapMode: Text.Wrap
        }
    }
}
