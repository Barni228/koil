pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Shapes

import "text.js" as Txt

// An editor: a TextArea in a ScrollView, which vim drives while it's the
// one vim edits (`active`: there's also the path field over the listing).
// Vim's cursors, the selection, search highlights, Koil's warnings and
// errors, and line numbers are drawn over (or under) its text here, and the
// hover box shows what's under the pointer.
Item {
    id: view

    required property Vim vim
    required property FindBar findBar
    required property Theme theme
    // System (main.qml), for the line format and the listing's colors.
    required property var system
    // Whether the text is Koil's listing (rather than a file), which gets
    // colors: its icons' (`iconColors`, as { icon: [dark, light] }, or
    // `pendingIconColor` on `pendingLines`, the lines whose entries applying
    // would change: see listing::pending_lines), its dirs', and the names
    // on `executableLines` (files that can be run) in green.
    property bool listing: false
    // Whether the text has the listing's colors, else a file's: `listing`
    // once the text is replaced (see setText), as the old text would be
    // colored first (the listing's colors went through every character of
    // a long file, for seconds).
    property bool listingColors: false
    property var iconColors: ({})
    property var pendingIconColor: ["", ""]
    property var pendingLines: []
    property var executableLines: []
    // In the scratchpad (no `listing`, no `filePath`), the lines of the
    // entries pasted with their IDs, which get the listing's colors, and
    // of those, `executableLines` too.
    property var entryLines: []
    // Whether this is the path field over the listing: one line, in the
    // dirs' color, with no line numbers. `pathSyntax` holds the parts of it
    // to color (a pattern's), as { start, length, kind } (see listing::Span).
    property bool pathField: false
    property var pathSyntax: []
    // Whether this is the command-line window (see Command-line window):
    // each line a command line of `commandKind` (":", "/" or "?"),
    // colored as the command line colors it, with the kind in place of
    // its number.
    property bool commandWindow: false
    property string commandKind: ":"
    // The file the text is, if any (not in the scratchpad), whose name says
    // which comments it can have. Text that isn't the listing or the path
    // field gets colors that suit any file (see syntax.rs).
    property string filePath: ""
    // Koil's warnings and errors about the text's lines, as { line,
    // column, severity, message } (see listing::Problem): drawn from the
    // column to the line's end.
    property var problems: []
    // What the hover box shows for the text an icon hides: the text itself,
    // unless this gives something else (main.qml: the path an ID stands for).
    property var describeHidden: text => text
    // Copies what's selected in what never takes the keys (K's box, the
    // status line's error), if anything is, which Copy then does rather
    // than vim's.
    property var copyElsewhere: () => false
    // What to show after a line that starts with an icon, by the text it
    // hides: in the listing, an entry's size or a date, when it's sorted
    // by one (see listing::notes). Keyed by the ID, it goes with its line
    // wherever the line is moved or copied. Those in `busyInfos` (dirs'
    // sizes still being counted) end with three dots, and show only
    // `infoDots` of them, which come and go.
    property var infos: ({})
    property var busyInfos: ({})
    property int infoDots: 3
    // In a listing of what words found (Koil's find), what's highlighted of
    // the names in view, as a search's matches are: a function of their
    // names (each line's, without its prefix) that gives a list of [start,
    // end] in each, or null for none.
    property var markFound: null
    // Where the entries that are symlinks point, by the text their icons
    // hide, as { target, broken } (see listing::LinkTarget): shown after
    // the line's note, if it has one, in the links' color (an error's if
    // nothing's there), as `ls -l` shows it after the name.
    property var links: ({})
    // How the text is spell-checked (:set spell, see spell::Text): as
    // "prose", "markdown" or "code", only its "comments", or as the
    // "names" of the listing's entries; "" for not at all, as in the path
    // field, or a folder in a zip, whose names can't be fixed.
    readonly property string spelling: !vim.spell || pathField || commandWindow ? ""
        : listing ? vim.spellNames && !vim.locked ? "names" : ""
        : /\.(?:md|markdown)$/i.test(filePath) ? "markdown" : Txt.isProse(filePath) ? "prose"
        : vim.spellCode ? "code" : "comments"
    // Counted up as the words the user saved as right may have changed.
    property int wordsRevision: 0
    // Why a regular expression of theirs is left out, or "".
    property string wordsError: ""
    // Vim's state for this editor while it edits another one (see
    // Vim.leaveBuffer), kept here for main.qml to give back.
    property var saved: null
    // While Cmd (Ctrl elsewhere) is held with the pointer on a link, the
    // link, as { start, end }, drawn underlined, with a pointing hand: a
    // URL or a path (see link.rs), or in the listing, the name on the line,
    // as elsewhere on a line with an entry pasted with its ID.
    // A click on it opens it (see linkClicked). `linkKey` is whether Cmd is
    // held, and `pointer` where the pointer is in the editor (null if it's
    // off it), which `link` follows.
    property var link: null
    property bool linkKey: false
    property var pointer: null
    // The link a press with Cmd was on, which its release opens if it's
    // still on it.
    property var pressedLink: null
    // While the mouse is pressed on the text, what a drag selects from (see
    // press), as { start, end, by }: a character's place, or with `by`
    // "words" or "lines", the word or line that was clicked twice or three
    // times. Null else.
    property var dragFrom: null
    // The double click that a third press in time and at its place makes a
    // triple one, as { time, x, y }, or null.
    property var clickedTwice: null

    // Whether vim edits this editor. The other one keeps its cursor where
    // vim left it (`cursorPos`), its hidden text and its marked lines.
    readonly property bool active: vim.editor === editor
    readonly property int cursorPos: active ? vim.cursor : saved && saved.cursor || 0
    readonly property var hidden: active ? vim.hidden : saved && saved.hidden || []
    readonly property var marked: active ? vim.marked : saved && saved.marked || []

    readonly property alias textArea: editor
    readonly property Flickable flickable: scrollView.contentItem as Flickable
    readonly property alias metrics: metrics
    // Every row is this tall, even one with an emoji (see fixLineFormat).
    // The extra space keeps an emoji clear of the rows around it.
    readonly property int lineHeight: Math.ceil(metrics.lineSpacing * 1.25)
    // How wide a column is: every character advances one (see Icon font).
    readonly property real charWidth: spaceMetrics.advanceWidth
    // Where the baseline is in a row: the font's characters sit in the
    // middle of it (see fixLineFormat).
    readonly property real textBaseline: (lineHeight + metrics.ascent - metrics.descent) / 2
    // Whether lines wrap (vim's :set wrap, never in the path field): one
    // too long for the view goes on in rows under it, each lineHeight tall
    // (see lineFormat), and the view doesn't scroll sideways.
    readonly property bool wrapping: vim.wrap && !pathField
    // Where the first row starts in the editor, and how much room is under
    // the last: the style's padding (none in the path field).
    property real paddingTop: 0
    property real paddingBottom: 0
    readonly property real textTop: paddingTop
    readonly property real textBottom: paddingBottom
    // While lines wrap, the columns kept free right of the rows for the
    // notes after the lines (`infos`): the longest's, and the spaces before
    // it (see aside), so that each fits after its line, as in a table.
    readonly property int noteRoom: wrapping && infoWidth ? infoWidth + aside.gap : 0
    // How long the longest note (`infos`) is, which the links after the
    // notes go after (see noteOf), so they're lined up too.
    readonly property int infoWidth: {
        let n = 0;
        for (const key in infos)
            n = Math.max(n, infos[key].length);
        return n;
    }
    // Changes when the text or its layout does, and when the view scrolls
    // or resizes: what the overlays are computed from (see Layer).
    readonly property var layout: [editor.revision, editor.font, editor.contentWidth, editor.contentHeight, editor.leftPadding, textTop, editor.width]
    readonly property var viewport: [flickable.contentY, flickable.height]
    // Set while the text changes in a way that isn't an edit.
    property bool quiet: false
    // Whether a no-break space in the text is read as one, as a file's and
    // the scratchpad's is, to be saved so. Qt's own `text` has a space for
    // it, and so has the listing's and the path field's here: a name's shows
    // as `␣` (see Names a line can't have in docs/listing.md), and one typed
    // by mistake (Option+Space) mustn't get in a name.
    readonly property bool keepsNbsp: !listing && !pathField
    // Set while only the text's format changes (its colors, which Qt
    // reports as a change to the text, or its line format), which leaves
    // the text as it was, so it isn't read again (a long one took 100 ms).
    property bool formatting: false
    // The line format the text was given last (see lineFormat), so it
    // isn't given the same again.
    property string formatted: ""
    // Lines longer than this Qt doesn't lay out or draw, as it would all
    // of one in view (a line of a megabyte took seconds to open, and as
    // long for each edit), but `longText` draws what's in view of them,
    // on the line grid (see setLineFormat in native.h). `longest` is the
    // longest one's length, or 0 if there's none.
    readonly property int longLength: 10000
    property int longest: 0

    // The text changed, by vim or by typing (not by setText).
    signal edited
    // The editor was clicked (or given the keyboard) while vim edits the
    // other one, which should switch.
    signal activated
    // A key was let go (not one repeating), which main.qml waits for to
    // open a window (see openShortcuts).
    signal keyReleased
    // A click with Cmd on a link (see `link`), on the character `at`.
    signal linkClicked(int at)

    // Replaces the text (a file or a listing was opened); not an edit. All
    // of a text is laid out again when its line format changes, and while
    // lines wrap, when the editor's padding does (100,000 lines took most of
    // a second each), so the text comes after its line format (see
    // fixLineFormat), and the line numbers get their width for it first.
    function setText(text) {
        system.redrawText(editor); // or it may show none of a shorter text
        if (gutter.shown)
            gutter.fit(Txt.countLines(text));
        quiet = true;
        settled.shown = false; // the text before's
        // New colors and a new line format (a file after the listing) go
        // in with no text, which they would color or lay out again.
        if (listingColors !== listing) {
            system.setText(editor, "");
            listingColors = listing;
        }
        applyLineFormat();
        // The editor's text will be this string (see `latest`), unless Qt
        // changes it as it goes in: then it isn't made again from Qt's,
        // nor compared with this one (each took seconds for a gigabyte).
        if (editor.latest && system.keptAsIs(text, keepsNbsp))
            editor.latest.expected = text;
        system.setText(editor, text);
        if (editor.latest)
            editor.latest.expected = null;
        quiet = false;
    }

    // Colors the listing (see `listing`), the path field or a file, in the
    // light or dark theme's colors.
    function applyColors() {
        formatOnly(colorText);
    }

    // Runs fn, which changes only the text's format (see `formatting`).
    function formatOnly(fn) {
        const was = formatting;
        formatting = true;
        fn();
        formatting = was;
    }

    function colorText() {
        // Only these colors, which follow each edit (see onTextChanged).
        if (commandWindow) {
            system.setSpanColors(editor.textDocument, commandSpans());
            return;
        }
        if (pathField) {
            const spans = [];
            for (const s of pathSyntax)
                spans.push(String(s.start), String(s.length), theme.patternColors[s.kind]);
            system.setPathColors(editor.textDocument, String(theme.directory), spans);
            return;
        }
        // The file's colors go before the listing's come, as two
        // highlighters would each take the other's away.
        if (listingColors)
            system.setTextColors(editor.textDocument, [], [], "", "", "");
        const colors = [];
        for (const icon in iconColors)
            colors.push(icon, iconColors[icon][theme.dark ? 0 : 1]);
        system.setListingColors(editor.textDocument, colors, pendingIconColor[theme.dark ? 0 : 1],
            String(theme.infoColor("execute")), listingColors ? String(theme.directory) : "");
        // In the scratchpad, the lines of the entries pasted there are
        // colored as the listing's.
        if (!listingColors)
            system.setTextColors(editor.textDocument, vim.syntax ? theme.syntaxColors() : [],
                filePath ? [] : colors, String(theme.directory), String(theme.infoColor("execute")), filePath);
        applyPendingLines();
    }

    // The command-line window's colors: each line's parts (see
    // Vim.commandLineParts) as setSpanColors takes them.
    function commandSpans() {
        const spans = [], lines = (editor.latest?.text ?? "").split("\n");
        for (let i = 0; i < lines.length; i++) {
            for (const p of vim.commandLineParts(commandKind + lines[i]))
                spans.push(String(i), String(p.start - 1), String(p.end - p.start), String(theme.commandColor(p.kind)));
        }
        return spans;
    }

    // Colors the text as the listing or as a file, as it is (see
    // listingColors).
    function colorAsShown() {
        listingColors = listing;
    }

    function applyPendingLines() {
        if (pathField || commandWindow)
            return;
        if (listingColors)
            formatOnly(() => system.setEntryLines(editor.textDocument, pendingLines.map(String), executableLines.map(String)));
        else
            formatOnly(() => system.setTextEntryLines(editor.textDocument, filePath ? [] : entryLines.map(String),
                filePath ? [] : executableLines.map(String)));
    }

    // A press at x, y in the editor's coordinates, in the room the view
    // scrolls into past the text (`scrollRoom`, `sideScrollRoom`), which
    // isn't the editor's: to the closest position, as in the editor.
    function pressBeside(x, y, modifiers) {
        vim.endReplacements();
        if (!active)
            activated();
        editor.forceActiveFocus();
        const p = editor.posAt(x, y);
        if (modifiers & Qt.AltModifier) {
            vim.toggleCursor(p);
        } else {
            vim.clearCursors();
            editor.cursorPosition = p;
        }
    }

    // A press on the text at x, y (in the editor), which puts the cursor
    // there, or with Shift (`extend`), selects as far as there; a drag then
    // goes on (dragTo). A third one takes the line, with its line break.
    // Not left to the TextArea, which keeps a press to itself for a long
    // press's sake (see docs/editor.md, Mouse), and doesn't know where a
    // long line is (see longLength).
    function press(x, y, extend) {
        editor.forceActiveFocus(Qt.MouseFocusReason);
        // What an input method is typing goes in, as with Qt's.
        if (editor.inputMethodComposing)
            InputMethod.commit();
        const t = editor.latest.text, p = editor.posAt(x, y), twice = clickedTwice, hints = Application.styleHints;
        clickedTwice = null;
        if (extend) {
            const from = editor.cursorPosition === editor.selectionStart ? editor.selectionEnd : editor.selectionStart;
            dragFrom = { start: from, end: from, by: "" };
            editor.select(from, p);
        } else if (twice && Date.now() - twice.time < hints.mouseDoubleClickInterval
                && Math.abs(x - twice.x) + Math.abs(y - twice.y) < hints.startDragDistance) {
            dragFrom = { start: Txt.lineStart(t, p), end: Math.min(t.length, Txt.lineEnd(t, p) + 1), by: "lines" };
            editor.select(dragFrom.start, dragFrom.end);
        } else {
            dragFrom = { start: p, end: p, by: "" };
            editor.cursorPosition = p;
        }
    }

    // A second press at once, at x, y: the word there.
    function pressWord(x, y) {
        const word = wordUnder(x, y);
        clickedTwice = { time: Date.now(), x: x, y: y };
        if (!word)
            return;
        dragFrom = { start: word.start, end: word.end, by: "words" };
        editor.select(word.start, word.end);
    }

    // The word at x, y (see Txt.clickedWord): the one the point is on, or on a
    // blank, the one it's closest to if that's right beside it.
    function wordUnder(x, y) {
        const t = editor.latest.text, c = charUnder(Qt.point(x, y)), p = editor.posAt(x, y);
        return c >= 0 && Txt.clickedWord(t, c) || Txt.clickedWord(t, p) || (p > 0 ? Txt.clickedWord(t, p - 1) : null);
    }

    // The pointer moved to x, y with the press on (see dragFrom): selects
    // from there as far as here, by whole words or lines if it does.
    function dragTo(x, y) {
        const t = editor.latest.text, from = dragFrom, p = editor.posAt(x, y);
        let start = p, end = p;
        if (from.by === "words") {
            const word = wordUnder(x, y);
            if (word && word.start < p)
                start = word.start;
            if (word && word.end > p)
                end = word.end;
        } else if (from.by === "lines") {
            start = Txt.lineStart(t, p);
            end = Math.min(t.length, Txt.lineEnd(t, p) + 1);
        }
        if (p < from.start)
            editor.select(from.end, start);
        else
            editor.select(from.start, Math.max(from.end, end));
    }

    // The character under point p in the editor (rather than the gap
    // nearest it, which positionAt gives), or -1 if there's none: past
    // its line's end, or under the text.
    function charUnder(p) {
        const t = editor.latest.text, pos = editor.posAt(p.x, p.y);
        const c = pos > 0 && editor.rectAt(pos).x > p.x ? Txt.charStart(t, pos - 1) : pos;
        const cell = cellAt(c);
        return c < t.length && t[c] !== "\n" && p.y >= cell.y && p.y < cell.y + cell.height ? c : -1;
    }

    // The link under point p in the editor (see `link`), or null.
    function linkUnder(p) {
        if (!p || pathField)
            return null;
        const t = editor.latest.text, c = charUnder(p);
        if (c < 0)
            return null;
        const ls = Txt.lineStart(t, c), le = Txt.lineEnd(t, c);
        // Where a pasted entry's icon is, after the line's indent (see
        // listing::pasted_entry).
        const icon = ls + t.slice(ls, le).search(/\S|$/);
        if (listing || hiddenAt(icon)) {
            const at = listing ? ls : icon, start = at + vim.prefixLength(t, at, hiddenAt);
            return t.slice(start, le).trim() ? { start: start, end: le } : null;
        }
        const span = JSON.parse(system.linkAt(t.slice(ls, le), c - ls, false));
        return span && { start: ls + span.start, end: ls + span.end };
    }

    // `link` again, for where the pointer is and whether Cmd is held.
    function updateLink() {
        const l = linkKey ? linkUnder(pointer) : null;
        if (!l !== !link || l && (l.start !== link.start || l.end !== link.end))
            link = l;
    }

    // The pointer moved to p in the editor (null: off it), with the
    // modifier keys held.
    function pointerAt(p, modifiers) {
        hover.pointerAt(p);
        pointer = p;
        linkKey = (modifiers & Qt.ControlModifier) !== 0;
        updateLink();
    }

    // The listing's names are indented where they wrap (see lineFormat)
    // and get its colors, once the text is replaced, which takes the
    // format and the colors with it (see setText).
    onListingChanged: {
        Qt.callLater(fixLineFormat);
        Qt.callLater(colorAsShown);
    }
    // What the colors are made of: when any changes, they're given again.
    // The theme's colors too, not only `dark`: this can run on a new theme
    // before they follow it, which left the dirs in the other theme's blue.
    readonly property var colorInputs: [listingColors, iconColors, pendingIconColor, pathSyntax, filePath, theme.dark, theme.directory, theme.patternColors, vim.syntax, commandKind]
    onColorInputsChanged: applyColors()
    onPendingLinesChanged: applyPendingLines()
    onExecutableLinesChanged: applyPendingLines()
    onEntryLinesChanged: applyPendingLines()

    // Lays the text out on the grid lineFormat gives (see setLineFormat in
    // native.h), which Koil's layout does in place of Qt's: every row the
    // same height, even one with an emoji (from a taller font), with the
    // text in its middle. Not a change to the text. The cursor stays in
    // view if it was: the lines move with their new height, and while
    // lines wrap, with the rows they wrap to (a zoom, the notes' room), and
    // Qt scrolls to the cursor only when it moves.
    function fixLineFormat() {
        const shown = cursorShown();
        if (applyLineFormat() && shown)
            ensureCursorVisible();
    }

    // Whether the cursor's row is in view, even partly.
    function cursorShown() {
        const c = cellAt(editor.cursorPosition), f = flickable;
        return c.y + c.height > f.contentY && c.y < f.contentY + f.height;
    }

    // The view's size as of the last time it settled, and whether the
    // cursor was in view then, for it to stay so as the size changes: the
    // window made lower went over it, and while lines wrap, those over it
    // took more rows (the window maximized and back). One that wasn't (the
    // wheel took it out) stays out.
    property var settled: ({ width: 0, height: 0, shown: false })
    readonly property var cursorInputs: [layout, viewport, cursorPos]
    onCursorInputsChanged: Qt.callLater(noteCursor)
    function resizing() {
        return flickable.width !== settled.width || flickable.height !== settled.height;
    }
    function noteCursor() {
        if (!resizing())
            settled.shown = cursorShown();
    }
    // After a change of the size, once the text is laid out for it.
    function keepCursor() {
        if (!resizing())
            return;
        if (settled.shown && !pathField)
            ensureCursorVisible();
        settled = { width: flickable.width, height: flickable.height, shown: cursorShown() };
    }

    // fixLineFormat's line format, without the view: whether it was new.
    function applyLineFormat() {
        const f = lineFormat(), key = JSON.stringify(f);
        if (key === formatted)
            return false;
        formatted = key;
        const wasQuiet = quiet, wasFormatting = formatting;
        quiet = true;
        formatting = true;
        system.setLineFormat(editor, f.lineHeight, f.baseline, f.rightMargin, f.listing, longLength);
        quiet = wasQuiet;
        formatting = wasFormatting;
        editor.revision++; // the overlays' places
        longest = system.longestLine(editor.textDocument);
        fitWidth();
        return true;
    }

    // While lines don't wrap, the TextArea is as wide as its widest line,
    // or as the view: Qt gives a TextArea its text's width as its content's,
    // which Koil's layout leaves to this (see layoutWidth in native.h).
    // While they wrap, Qt makes it as wide as the view.
    function fitWidth() {
        if (!wrapping)
            editor.width = Math.max(flickable.width, system.layoutWidth(editor.textDocument) + editor.leftPadding + editor.rightPadding);
    }

    // The position closest to point x, y in the editor, in a long line too
    // (see longLength).
    function positionAt(x, y) {
        return editor.posAt(x, y);
    }

    // The row and column of the character at pos, if it's in a long line
    // (see longLength), as { row, column }, else null.
    function longSpot(pos) {
        const spot = longest ? system.longLineSpot(editor.textDocument, pos) : "";
        if (!spot)
            return null;
        const parts = spot.split(" ");
        return { row: Number(parts[0]), column: Number(parts[1]) };
    }

    // The position in a long line closest to point x, y (in the editor),
    // or -1 if there's none there.
    function longPositionAt(x, y) {
        if (!longest)
            return -1;
        return system.longLinePosition(editor.textDocument, Math.floor((y - textTop) / lineHeight), (x - editor.leftPadding) / charWidth);
    }

    // Scrolls as little as shows the editor's cursor, as Qt's TextArea does
    // (QQuickTextAreaPrivate::ensureCursorVisible), which Qt leaves to this
    // (see scrollToCursorInQml), as its cursor rectangle in a long line is
    // at the text's start.
    function ensureCursorVisible() {
        const f = flickable, cx = f.contentX, cy = f.contentY, w = f.width, h = f.height;
        const tp = editor.topPadding, lp = editor.leftPadding, p = editor.cursorPosition;
        const cr = longSpot(p) ? editor.rectAt(p) : editor.cursorRectangle;
        if (cr.x <= cx + lp) {
            f.contentX = cr.x - lp;
        } else {
            // The next character, if it's on the cursor's row.
            const rp = editor.rightPadding;
            const nr = p < editor.length ? editor.rectAt(p + 1) : null;
            if (nr && Math.abs(nr.y - cr.y) * 1e12 <= Math.min(Math.abs(nr.y), Math.abs(cr.y)) && nr.x + nr.width >= cx + lp + w - rp)
                f.contentX = nr.x + nr.width - w + rp;
            else if (cr.x + cr.width >= cx + lp + w - rp)
                f.contentX = cr.x + cr.width - w + rp;
        }
        if (cr.y <= cy + tp) {
            // On the first row, all the way up, as vim's showCursor does:
            // Qt's rectangle is lower in its row than the row's top, which
            // left the padding above it out of view.
            f.contentY = cellAt(p).y <= textTop ? 0 : cr.y - tp;
        } else {
            const bp = editor.bottomPadding;
            if (cr.y + cr.height >= cy + tp + h - bp && cr.y + cr.height <= f.contentHeight)
                f.contentY = cr.y + cr.height - h + bp;
        }
    }

    // The grid fixLineFormat lays the text out on: { lineHeight, baseline,
    // rightMargin, listing }. In the listing, a name's rows after its first
    // start under it, not under its icon, and a row never ends in a line's
    // prefix. While lines wrap, none reaches into the notes' room
    // (`rightMargin`, see noteRoom). Not textBaseline, which may not have
    // caught up with the font yet. The font itself (its columns' width) the
    // layout takes from the editor.
    function lineFormat() {
        return {
            lineHeight: lineHeight,
            baseline: (lineHeight + metrics.ascent - metrics.descent) / 2,
            rightMargin: noteRoom * charWidth,
            listing: listing
        };
    }

    // The rectangle of the character at pos, as tall as its row. The
    // cursors and highlights use it rather than positionToRectangle, which
    // gives a line with an emoji its natural height, while every row is
    // lineHeight tall (see fixLineFormat).
    function cellAt(pos) {
        const r = editor.rectAt(pos);
        const h = lineHeight;
        const line = Math.round((r.y + r.height / 2 - textTop - h / 2) / h);
        return Qt.rect(r.x, textTop + line * h, r.width, h);
    }

    // The part [start, end) of a line in view, as { start, end, rect } for
    // each row it's on (one, unless the line wraps there), where `rect` is
    // as tall as the row, from the part's first character in it to the
    // row's end (or the part's), and more than one a row where text in it
    // goes to the left (see visualParts). Of a line that wraps, only the
    // rows in view.
    function rowSpans(start, end) {
        const a = cellAt(start), b = cellAt(end);
        if (!wrapping || b.y === a.y)
            return visualParts({ start: start, end: end, rect: Qt.rect(a.x, a.y, b.x - a.x, a.height) });
        // As far as the rows in view (a long line can have thousands).
        // Below the text's last row, posAt gives that row's start, not the
        // text's end, so it's asked only when the part goes on below.
        const f = flickable, t = editor.latest.text;
        const below = f.contentY + f.height + lineHeight;
        const from = Math.max(start, editor.posAt(0, f.contentY));
        const to = b.y < below ? end : Math.min(end, editor.posAt(0, below));
        if (from > to)
            return [];
        const spans = [], z = cellAt(to);
        let s = from, c = cellAt(s);
        while (s < to && c.y < z.y) {
            // Where the next row starts: positions go down the rows.
            const lo = Txt.partition(s + 1, to, i => cellAt(i).y <= c.y);
            // The row ends past its last character.
            const right = cellAt(Txt.charStart(t, lo - 1)).x + charWidth;
            spans.push(...visualParts({ start: s, end: lo, rect: Qt.rect(c.x, c.y, right - c.x, c.height) }));
            s = lo;
            c = cellAt(s);
        }
        // The part in the last row, if there's any (or it ends the line).
        if (s < to || s === end)
            spans.push(...visualParts({ start: s, end: to, rect: Qt.rect(c.x, c.y, z.x - c.x, c.height) }));
        return spans;
    }

    // `span`, a part of a row ({ start, end, rect }), in parts whose
    // characters are side by side, in the text's order: more than one where
    // Hebrew or Arabic in it goes to the left, whose characters' places go
    // back (its end left of its start, or in the middle of it).
    function visualParts(span) {
        if (!Txt.goesLeft(editor.latest.text.slice(span.start, span.end)))
            return [span];
        const runs = JSON.parse(system.visualRuns(editor.textDocument, span.start, span.end)), x = editor.leftPadding;
        return !runs.length ? [span] : runs.map(r => ({
            start: r.start,
            end: r.end,
            rect: Qt.rect(x + r.left, span.rect.y, r.right - r.left, span.rect.height)
        }));
    }

    // `span`, a part of a row (see rowSpans), as { start, end, rect, text },
    // to draw its text again over the text: in parts, each run of tabs (with
    // no text) apart from what's between them, as a Text has tab stops of
    // its own, counted from where it starts.
    function textParts(span) {
        const text = editor.latest.text.slice(span.start, span.end);
        if (!text.includes("\t"))
            return [{ start: span.start, end: span.end, rect: span.rect, text: text }];
        const parts = [], right = span.rect.x + span.rect.width;
        let start = span.start, x = span.rect.x;
        for (const part of text.match(/\t+|[^\t]+/g)) {
            const end = start + part.length, next = end === span.end ? right : cellAt(end).x;
            parts.push({
                start: start,
                end: end,
                rect: Qt.rect(x, span.rect.y, next - x, span.rect.height),
                text: part[0] === "\t" ? "" : part
            });
            start = end;
            x = next;
        }
        return parts;
    }

    // Where to draw a cursor at pos: { cell, character, main, line, wide },
    // where character is the whole character there (an emoji, say), or ""
    // for none (at a line's end or on a tab), and `line` its line's rows.
    // On an icon (a Nerd Font's, drawn over the column after its own: see
    // Icon font) with nothing drawn after it (a space, as after an
    // entry's, or the line's end), it's `wide`: as wide as the icon is
    // drawn (see Caret), so the block covers all of it rather than its
    // left half. In
    // the listing, in normal mode, one on an empty line is where its name
    // would start, as typing there puts a prefix first (see
    // Vim.prefixEmptyLine): at the line's start, it was under the icons (an
    // empty dir's listing).
    function spotAt(pos, main) {
        const t = editor.latest.text, p = Math.min(pos, editor.length);
        const ch = t.slice(p, Txt.charEnd(t, p));
        let cell = cellAt(p);
        let line = cell;
        if (wrapping) {
            const top = cellAt(Txt.lineStart(t, p)).y;
            line = Qt.rect(cell.x, top, cell.width, cellAt(Txt.lineEnd(t, p)).y + lineHeight - top);
        }
        if (vim.linePrefixes && vim.mode === "normal" && Txt.lineStart(t, p) === p && Txt.lineEnd(t, p) === p)
            cell = Qt.rect(cell.x + vim.blankPrefix.length * charWidth, cell.y, cell.width, cell.height);
        // One that goes to the left is left of its place.
        if (Txt.goesLeft(ch))
            cell = visualParts({ start: p, end: p + ch.length, rect: cell })[0].rect;
        const after = t[p + ch.length];
        return {
            cell: cell,
            character: ch === "\t" || ch === "\n" || ch === "\u2029" ? "" : ch,
            main: main,
            line: line,
            long: !!longSpot(p),
            wide: ch !== "" && Txt.isPrivateUse(ch, 0) && (after === undefined || after === " " || after === "\n")
        };
    }

    // Vim's extra cursors in the visible lines. They're sorted, so they're
    // found by binary search: a block insert can make 100,000 of them, and
    // drawing them all took minutes a key.
    function visibleCursors() {
        const list = vim.cursors, v = visibleRange();
        const r = [];
        for (let i = Txt.partition(0, list.length, k => list[k].pos < v.from); i < list.length && list[i].pos <= v.to; i++)
            r.push(list[i]);
        return r;
    }

    // The selection in the visible lines, as one { start, end, eol } span
    // per line, where eol means it includes the line break. A visual block
    // isn't the editor's selection, so vim gives it, and so it does the one
    // : left visual mode with, while the command line is open.
    function selectionSpans() {
        const shown = vim.visualShown;
        if (!active || shown && shown.mode === "marked")
            return [];
        const t = editor.latest.text, v = visibleRange();
        if (shown ? shown.mode === "visualBlock" : vim.mode === "visualBlock")
            return vim.blockSpans(v.from, v.to, shown || undefined);
        const r = shown ? vim.selectedRange(t, shown.mode, shown.anchor, shown.cursor)
            : { start: editor.selectionStart, end: editor.selectionEnd };
        const spans = [];
        lineSpans(t, r.start, r.end, v, spans);
        return spans;
    }

    // The extra cursors' selections in visual mode (see Vim's `cursors`)
    // in the visible lines, as selectionSpans gives the main one's. They're
    // sorted by their ends, so the first that ends in view is found by
    // binary search (ga, then gA, can make thousands), then those before
    // it that reach into it from below, then those after it that start in
    // view.
    function extraSelectionSpans() {
        const list = vim.cursors;
        if (!active || !vim.isVisual || !list.length || list[0].anchor === undefined)
            return [];
        const t = editor.latest.text, v = visibleRange(), spans = [];
        let i = Txt.partition(0, list.length, k => list[k].pos < v.from);
        while (i > 0 && list[i - 1].anchor >= v.from)
            i--;
        for (; i < list.length; i++) {
            const c = list[i], r = vim.selectedRange(t, "visual", c.anchor, c.pos);
            if (r.start > v.to)
                break;
            lineSpans(t, r.start, r.end, v, spans);
        }
        return spans;
    }

    // The spaces, tabs and other space characters in `spans` (as
    // selectionSpans gives them), as far as they're in view, as { x, y,
    // text } for `whitespace`: a run of spaces as `·`s, from its first
    // (they're a column each), a tab as `→` at its start (it ends at its
    // tab stop), another space character (an em space, a no-break one) as
    // `␣` (it can be wider). A line break is a `¬` (as vim's `listchars` often has it)
    // where the selection's shade shows it, a column after the line's end.
    // In the listing, not in a line's prefix, where the icon is
    // drawn over the space after it. Only what's in view sideways too, as a
    // line can be long.
    function whitespaceIn(spans) {
        const t = editor.latest.text, f = flickable, list = [];
        const left = f.contentX, right = f.contentX + f.width;
        for (const s of spans) {
            for (const r of rowSpans(s.start, s.end)) {
                if (r.rect.x > right || r.rect.x + r.rect.width < left)
                    continue;
                const y = r.rect.y + lineHeight / 2;
                const from = vim.outOfPrefix(t, Math.max(r.start, editor.posAt(left, y) - 1));
                const to = Math.min(r.end, editor.posAt(right, y) + 1);
                for (let p = from; p < to; ) {
                    const c = t[p];
                    let e = p + 1;
                    if (c === " ") {
                        while (e < to && t[e] === " ")
                            e++;
                        list.push({ x: cellAt(p).x, y: r.rect.y, text: "·".repeat(e - p) });
                    } else if (c === "\t" || /[\u00a0  -   　]/.test(c)) {
                        list.push({ x: cellAt(p).x, y: r.rect.y, text: c === "\t" ? "→" : "␣" });
                    }
                    p = e;
                }
                // The line break, after the line's last row.
                if (s.eol && r.end === s.end) {
                    const x = cellAt(s.end).x;
                    if (x >= left - charWidth && x <= right)
                        list.push({ x: x, y: r.rect.y, text: "¬" });
                }
            }
        }
        return list;
    }

    // What the find bar finds in (Find in Selection, see Vim's findScope)
    // in the visible lines, as selectionSpans gives the selection.
    function scopeSpans() {
        const scope = active && findBar.active ? vim.findScope : null;
        return scope ? spansInView(scope) : [];
    }

    // What was just yanked (see Vim's `yanked`) in the visible lines, as
    // selectionSpans gives the selection.
    function yankedSpans() {
        const yanked = active ? vim.yanked : null;
        return yanked ? spansInView(yanked) : [];
    }

    // `list`, spans of the text in order and apart ({ start, end }), as
    // far as they're in the visible lines, a span a line (see lineSpans).
    // The first in view is found by binary search, as there can be
    // thousands.
    function spansInView(list) {
        const t = editor.latest.text, v = visibleRange();
        const spans = [];
        for (let i = Txt.partition(0, list.length, k => list[k].end < v.from); i < list.length && list[i].start <= v.to; i++)
            lineSpans(t, list[i].start, list[i].end, v, spans);
        return spans;
    }

    // Adds [s, e) of t to `spans`, as far as it's in v (see visibleRange),
    // as one { start, end, eol } span per line, where eol means it includes
    // the line break.
    function lineSpans(t, s, e, v, spans) {
        for (let p = Math.max(s, v.from); p < e && p <= v.to; ) {
            const le = Txt.lineEnd(t, p);
            spans.push({
                start: p,
                end: Math.min(le, e),
                eol: le < e
            });
            p = le + 1;
        }
    }

    // The marked lines in the visible lines (see Vim's `marked`), or those
    // : left with while the command line is open, as { start, end } spans
    // (a line, without its line break). They're sorted, so they're found
    // by binary search, as there can be thousands. None while I or A types
    // on them (Vim's `markedInsert`, which keeps them marked till it
    // ends), as a block's selection goes while its insert types.
    function markedSpans() {
        const shown = active && vim.visualShown && vim.visualShown.mode === "marked" ? vim.visualShown.marked : marked;
        if (!shown.length || active && vim.markedInsert)
            return [];
        const t = editor.latest.text, v = visibleRange(), to = Math.min(v.to, t.length);
        const spans = [];
        for (let i = Txt.partition(0, shown.length, k => shown[k] < v.from); i < shown.length && shown[i] <= to; i++)
            spans.push({ start: shown[i], end: Txt.lineEnd(t, shown[i]), eol: true });
        return spans;
    }

    // The misspelled words of the lines from the one that starts at `from`
    // to the one `to` is in, as { start, end }, in order (see spell.rs). Of
    // a name, only the part that is (`wrok` in `wrok_with`).
    function misspelledIn(from, to) {
        const words = [];
        if (!spelling)
            return words;
        const found = system.misspelled(editor.latest.text, from, to, system.lineState(editor.textDocument, from),
            spelling, vim.spellNames);
        for (let i = 0; i + 1 < found.length; i += 2)
            words.push({ start: found[i], end: found[i + 1] });
        return words;
    }

    // The warning or error with the character at pos, or null.
    function diagnosticAt(pos) {
        return diagnostics.at(pos);
    }

    // The entry of the icon at p that hides text, or null (see Hidden text
    // in Vim.qml). By binary search, as the hover asks at every move of the
    // pointer, and a listing has one a line.
    function hiddenAt(p) {
        const list = hidden, i = vim.firstAt(list, p);
        return i < list.length && list[i].at === p ? list[i] : null;
    }

    // The lines in view, even partly, as { top, bottom } counted from 0
    // (bottom can be past the last line), as vim's visibleLines would give
    // them if it edited this editor.
    function visibleLines() {
        if (wrapping) {
            const t = editor.latest.text, f = flickable;
            return {
                top: Txt.lineOf(t, editor.posAt(0, f.contentY)) - 1,
                bottom: Txt.lineOf(t, editor.posAt(0, f.contentY + f.height)) - 1
            };
        }
        const y = flickable.contentY - textTop;
        return {
            top: Math.max(0, Math.floor(y / lineHeight)),
            bottom: Math.max(0, Math.ceil((y + flickable.height) / lineHeight))
        };
    }

    // The part of the text [from, to] in the visible lines.
    function visibleRange() {
        const t = editor.latest.text, v = visibleLines();
        return {
            from: Txt.lineToPos(t, v.top + 1),
            to: Txt.lineEnd(t, Txt.lineToPos(t, v.bottom + 1))
        };
    }

    // The message shown after a line's end at point p (in the editor), as
    // { start, rect } (its diagnostic's start), or null.
    function messageUnder(p) {
        return diagnostics.messageUnder(p);
    }

    // How wide a note or a message after a line is drawn, at x, `width`
    // wide: cut off at the view's edge while lines wrap, as the view
    // doesn't scroll sideways then (the hover box shows a message whole).
    // What's shown after the line whose icon hides `key`: its note
    // (`infos`), and where it links to (`links`), two spaces after the
    // longest note, as in a table.
    function noteOf(key) {
        const info = infos[key] || "", link = links[key];
        return link ? (infoWidth ? info + " ".repeat(infoWidth - info.length + 2) : "") + linkNote(link) : info;
    }
    function linkNote(link) {
        return "→ " + link.target;
    }

    function asideWidth(x, width) {
        return wrapping ? Math.max(0, Math.min(width, editor.width - editor.rightPadding - x)) : width;
    }

    onLineHeightChanged: fixLineFormat()
    onTextBaselineChanged: fixLineFormat()
    onCharWidthChanged: Qt.callLater(fixLineFormat)
    onNoteRoomChanged: Qt.callLater(fixLineFormat) // after the listing it's for
    // The wrap mode and, while lines wrap, the notes' room each have all
    // the text laid out again: the one that ends wrapping goes first, after
    // which the other doesn't.
    onWrappingChanged: {
        if (wrapping) {
            fixLineFormat();
            applyWrapMode();
        } else {
            applyWrapMode();
            fixLineFormat();
        }
        flickable.contentX = 0;
    }

    // Qt doesn't tell the room a scroll bar takes (effectiveScrollBarWidth
    // or Height) if it changes while it tells the other's
    // (QQuickScrollViewPrivate's isUpdatingScrollBar), as when both show up
    // or go at once (a text opened, wrapping turned on): the macOS style's
    // padding kept none, and the text went under the bar, the last line
    // under the horizontal one after G. So both are told again once either
    // shows up or goes.
    function tellScrollBars() {
        scrollView.effectiveScrollBarWidthChanged();
        scrollView.effectiveScrollBarHeightChanged();
    }

    // Gives the TextArea the wrap mode, which lays out all its text again
    // (see setLineFormat in native.h). Not a binding: to wrap, the TextArea
    // is as wide as the view first. Qt fits it to the view only as the
    // text's size changes, and then, inside its own resize, it doesn't tell
    // the wrapped text's height, so the view kept the unwrapped one (and
    // didn't follow the cursor past it). Not wrapping, it's as wide as the
    // text after (see fitWidth).
    function applyWrapMode() {
        const mode = wrapping ? TextEdit.Wrap : TextEdit.NoWrap;
        if (editor.wrapMode === mode)
            return;
        if (wrapping)
            editor.width = flickable.width;
        editor.wrapMode = mode;
        fitWidth();
    }
    Component.onCompleted: {
        fixLineFormat();
        applyWrapMode();
        applyColors();
    }

    FontMetrics {
        id: metrics

        font: editor.font
    }

    TextMetrics {
        id: spaceMetrics

        font: editor.font
        text: " "
    }

    Connections {
        target: view.vim
        enabled: view.active

        function onCursorChanged() {
            hover.hide();
        }
        // In the listing, the cursor is never on an icon (see Prefixes in
        // Vim.qml): with nothing under it, gh shows its line's icon's text.
        function onHoverRequested(at) {
            // With nothing there, the icon of the cursor's line, which the
            // cursor is never on in the listing, and needn't be elsewhere
            // (an entry pasted in the scratchpad).
            hover.show(hover.targetAt(at) ? at : Txt.lineStart(editor.latest.text, at), false);
        }
    }

    Connections {
        target: scrollView.ScrollBar.vertical

        function onVisibleChanged() {
            Qt.callLater(view.tellScrollBars);
        }
    }

    Connections {
        target: scrollView.ScrollBar.horizontal

        function onVisibleChanged() {
            Qt.callLater(view.tellScrollBars);
        }
    }

    Connections {
        target: view.flickable

        function onContentXChanged() {
            hover.hide();
            view.link = null; // until the pointer moves
        }
        function onContentYChanged() {
            hover.hide();
            view.link = null;
        }
        // Qt's TextArea clips its text to the view as it was when it last
        // drew, which a resize doesn't make it do when the text overflows
        // the view either way: the window made bigger showed none of the
        // text past the old edges until something drew it.
        function onWidthChanged() {
            view.fitWidth();
            editor.update();
            Qt.callLater(view.keepCursor);
        }
        function onHeightChanged() {
            editor.update();
            Qt.callLater(view.keepCursor);
        }
    }

    HoverBox {
        id: hover

        editor: view
        theme: view.theme
    }

    // What Tab can complete, once it shows the options (the path field).
    CompletionList {
        editor: view
        theme: view.theme
    }

    // An overlay drawn from a model (spans, cursors), which it recomputes
    // with `compute` once anything in `inputs` changed and the current edit
    // is done: while editor.remove() runs, the document is already shorter
    // but editor.length isn't updated yet, and asking for a position then
    // warns.
    component Layer: Item {
        id: layer

        property var inputs: []
        property var compute: () => []
        property var model: []

        function refresh() {
            // A Repeater keeps its delegates when the new model equals the
            // old one, but after a relayout their rectangles must be
            // recomputed, so always start from an empty model.
            model = [];
            model = compute();
        }

        onInputsChanged: Qt.callLater(refresh)
    }

    // A shade behind the text, a rectangle a row of each of `spans()` ({
    // start, end, eol }), the last with the line break if it has it (`eol`),
    // which shows as a space, as in Qt.
    component SpanShade: Layer {
        id: shade

        required property color color
        property var spans: () => []

        compute: () => {
            const list = [];
            for (const s of shade.spans()) {
                for (const r of view.rowSpans(s.start, s.end))
                    list.push({ rect: r.rect, eol: s.eol && r.end === s.end });
            }
            return list;
        }

        Repeater {
            model: shade.model

            Rectangle {
                required property var modelData

                x: modelData.rect.x
                y: modelData.rect.y
                width: modelData.rect.width + (modelData.eol ? view.charWidth : 0)
                height: modelData.rect.height
                color: shade.color
            }
        }
    }

    // A cursor over the character in `cell`: a bar, a block that shows
    // the character, or an underline.
    component Caret: Rectangle {
        id: caret

        required property rect cell
        required property string character
        required property string shape // "bar", "block" or "underline"
        property bool shown: true
        // Whether it's as wide as the character is drawn, into the column
        // after its own (an icon: see spotAt).
        property bool wide: false
        // Where the character's ink ends, from the cell's left, with as
        // much room after it as before it (a pixel at least).
        readonly property real inkEnd: {
            const ink = charMetrics.tightBoundingRect;
            return Math.ceil(ink.x + ink.width + Math.max(1, ink.x));
        }

        x: cell.x
        y: shape === "underline" ? cell.y + cell.height - height : cell.y
        width: shape === "bar" ? 2
            : wide ? Math.min(Math.max(charMetrics.advanceWidth, inkEnd), charMetrics.advanceWidth + view.charWidth)
            : charMetrics.advanceWidth
        height: shape === "underline" ? Math.max(2, Math.round(cell.height / 8)) : cell.height
        color: editor.color
        visible: shown && (shape !== "bar" || editor.activeFocus)
        opacity: editor.activeFocus ? 1 : 0.4

        TextMetrics {
            id: charMetrics

            font: editor.font
            text: caret.character || " "
        }

        Text {
            y: view.textBaseline - baselineOffset
            visible: caret.shape === "block"
            text: caret.character
            font: editor.font
            color: view.theme.base
            textFormat: Text.PlainText
        }
    }

    // Room below the text for the view to scroll into, as far as the last
    // line at its top, so zz and zt work on the last lines, as do Ctrl-E
    // and the wheel (vim's jumps still stop at the text's end: see
    // Vim.endScroll). A margin, not padding: the TextArea scrolls to show
    // its cursor above its bottom padding.
    Binding {
        id: scrollRoom

        target: view.flickable
        property: "bottomMargin"
        value: Math.max(0, view.flickable.height - view.lineHeight - view.textBottom)
        when: !view.pathField
    }

    // Room right of the text for the view to scroll into, as far as the
    // notes and messages after the lines reach (see `aside`), so one that
    // ends past the view can be read, and the long lines, which the layout
    // doesn't count in the text's width (see longLength), with the cursor
    // after their end. A margin, as `scrollRoom` is. None while lines wrap,
    // when one that would end past the view is cut off.
    Binding {
        id: sideScrollRoom

        target: view.flickable
        property: "rightMargin"
        value: view.wrapping ? 0 : Math.max(0, editor.leftPadding + Math.max(aside.widest, view.longest + 1) * view.charWidth + editor.rightPadding - view.flickable.contentWidth)
    }

    // While lines wrap, the view doesn't scroll sideways, though its
    // content is as wide as the text unwrapped (the TextArea makes it its
    // implicit width).
    Binding {
        target: view.flickable
        property: "flickableDirection"
        value: Flickable.VerticalFlick
        when: view.wrapping
    }

    // A line with a cursor (all its rows, while lines wrap), a shade off
    // the background as in other editors.
    component Band: Rectangle {
        required property rect row

        x: view.flickable.contentX
        y: row.y
        width: view.flickable.width
        height: row.height
        color: Qt.tint(view.theme.base, view.theme.dark ? "#19ffffff" : "#0f000000")
    }

    ScrollView {
        id: scrollView

        anchors.fill: parent
        // The path field scrolls with vim's cursor, or the wheel. The room
        // below the text (see `scrollRoom`) doesn't make a scroll bar. On
        // macOS, AlwaysOn where the text overflows, which shows it as
        // AsNeeded would: with AsNeeded, the style's `visible` reads the
        // bar's size too, which follows the room, and as the bars there
        // take room from each other's view, that made a binding loop.
        // Fusion draws them over the text, where AlwaysOn wouldn't fade.
        ScrollBar.horizontal.policy: view.pathField || view.wrapping ? ScrollBar.AlwaysOff : ScrollBar.AsNeeded
        ScrollBar.vertical.policy: view.pathField ? ScrollBar.AlwaysOff
            : view.wrapping && Qt.platform.os === "osx" ? ScrollBar.AlwaysOn
            : view.flickable.contentHeight <= view.flickable.height ? ScrollBar.AlwaysOff
            : Qt.platform.os === "osx" ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded

        TextArea {
            id: editor

            // Bumped on every change to the text, for things that must
            // refresh after one.
            property int revision: 0
            // The text as of its last change, as { text }, one string: each
            // read of `text` makes a new one, and V4 compares two strings
            // by hashing all of both (a long text's took milliseconds, many
            // times a key), unless they're the same one. In an object, as
            // writing a long string to a property took as long. Also tells
            // edits from changes to the text's format (fixLineFormat,
            // colors), which Qt reports as text changes too. Vim's edit (and
            // setText) gives the text it makes as `expected`, which is the
            // text once it's as long.
            property var latest: null

            font.family: view.vim.fontFamily
            font.pixelSize: view.vim.fontSize
            textFormat: TextEdit.PlainText
            // Not by the text's first letter, as Qt has it: with Hebrew
            // there, all of it was at the view's right edge (see Text layout
            // in docs/editor.md).
            horizontalAlignment: TextEdit.AlignLeft
            // The text's alone, not the style's, which takes a placeholder's
            // too: that one had a new font before the text was laid out in
            // it, which was a binding loop.
            implicitHeight: contentHeight + topPadding + bottomPadding
            wrapMode: TextEdit.NoWrap // see applyWrapMode
            selectByMouse: true
            // The selection is drawn below (see `selection`), not by Qt.
            selectionColor: "transparent"
            selectedTextColor: color
            readOnly: true // vim starts in normal mode
            focus: true
            // Not the style's menu (Qt 6.11's), whose Undo is Qt's, not
            // vim's (see Mouse in docs/editor.md).
            ContextMenu.menu: null
            onTextChanged: {
                let expected = latest && latest.expected;
                const known = !!expected && expected.length === length;
                // Not the change's text when it's known: made of Qt's, a
                // text of a gigabyte took seconds.
                const change = view.system.takeTextChange(textDocument, !view.formatting && !known);
                if (view.formatting) {
                    view.fitWidth();
                    revision++;
                    return;
                }
                // The text before with what changed in it, rather than all
                // of it from Qt (a long one took 100 ms), or the same string
                // as before if nothing did (only its colors). As Qt has it
                // only if that doesn't add up.
                const old = latest ? latest.text : "";
                let t = null, changed = false;
                if (known) {
                    t = expected;
                    changed = true;
                    expected = null;
                } else if (change.length === 3) {
                    const from = Number(change[0]), removed = Number(change[1]), added = Txt.asEdited(change[2], view.keepsNbsp);
                    if (from >= 0 && removed >= 0 && old.length - removed + added.length === length) {
                        changed = removed !== added.length || added !== old.slice(from, from + removed);
                        t = changed ? old.slice(0, from) + added + old.slice(from + removed) : old;
                        if (changed)
                            Txt.carryLines(old, t, from, from + removed, added);
                    }
                } else if (old.length === length) {
                    t = old;
                }
                if (t === null) {
                    t = Txt.asEdited(view.system.wholeText(editor), view.keepsNbsp);
                    changed = t.length !== old.length || t !== old;
                    if (!changed)
                        t = old;
                }
                // Until the edit that makes it (the insert after a remove).
                latest = { text: t, expected: expected };
                // Only the lines in view built, if the text grew long.
                view.system.followTextLength(editor);
                view.longest = view.system.longestLine(textDocument);
                view.fitWidth();
                if (!view.quiet && changed)
                    view.edited();
                // Once the edit is done: the highlighter colors the lines
                // it changes as they were.
                if (view.commandWindow && changed)
                    Qt.callLater(view.applyColors);
                revision++;
            }
            // Not while the text is replaced (setText), whose cursor Qt
            // moves before `text` has the new text, which vim would read:
            // vim starts over after.
            onCursorPositionChanged: {
                if (view.active && !view.quiet)
                    view.vim.syncFromEditor();
            }
            onSelectedTextChanged: {
                if (view.active && !view.quiet)
                    view.vim.syncFromEditor();
            }
            // The line numbers' room (see fitWidth).
            onLeftPaddingChanged: view.fitWidth()
            // Not Qt's, which doesn't know where a long line is (see
            // scrollToCursorInQml). Not as the line format or the view's
            // size changes, which keeps the cursor in view only if it was
            // (see fixLineFormat and keepCursor).
            onCursorRectangleChanged: {
                if (!view.pathField && !view.formatting && !view.resizing())
                    view.ensureCursorVisible();
            }
            onRevisionChanged: {
                hover.hide();
                if (view.link)
                    Qt.callLater(view.updateLink); // once the edit is done
            }
            // Given the keyboard some other way than a click (see the
            // MouseArea), it switches too. Cmd let go elsewhere (after
            // Cmd+Tab) never comes, so it's taken as let go.
            onActiveFocusChanged: {
                if (!activeFocus) {
                    hover.hide();
                    view.linkKey = false;
                    view.updateLink();
                } else if (!view.active) {
                    view.activated();
                }
            }
            Component.onCompleted: {
                latest = { text: text };
                // Make room for the line numbers beside the style's padding.
                const base = leftPadding;
                leftPadding = Qt.binding(() => base + gutter.columnWidth);
                // The path field is a line in a field (which main.qml
                // draws), with no room around it. The macOS style doesn't
                // let the background be replaced, only hidden.
                if (view.pathField) {
                    topPadding = 0;
                    bottomPadding = 0;
                    background.visible = false;
                } else if (Qt.platform.os !== "osx") {
                    // Fusion (Windows and Linux) frames a TextArea like a
                    // text field, which doesn't suit a full-window editor.
                    background = plainBackground.createObject(editor);
                }
                view.paddingTop = topPadding;
                view.paddingBottom = bottomPadding;
                // Before any text: see onTextChanged.
                view.system.watchTextChanges(textDocument);
                // Qt never lays out a long line (see longLength), nor
                // scrolls to it.
                if (!view.pathField)
                    view.system.scrollToCursorInQml(editor);
                view.system.typePairsAsKeys(editor);
            }

            // positionToRectangle and positionAt, in a long line too, which
            // Qt doesn't lay out (see longLength): its rows are on the line
            // grid, a column a character.
            function rectAt(pos) {
                const spot = view.longSpot(pos);
                // One past the text's end, as one of the text before can be
                // until what asks has the new one's, is at its end.
                if (!spot)
                    return positionToRectangle(Math.min(pos, length));
                return Qt.rect(leftPadding + spot.column * view.charWidth, view.textTop + spot.row * view.lineHeight, 1, view.lineHeight);
            }
            function posAt(x, y) {
                const p = view.longPositionAt(x, y);
                return p < 0 ? positionAt(x, y) : p;
            }
            // remove and insert as one edit (see Vim.replaceInEditor).
            function replace(start, end, text) {
                view.system.replaceText(editor, start, end, text);
            }
            Keys.onPressed: event => {
                // Cmd (Ctrl elsewhere) shows the link under the pointer
                // (see `link`), which the pointer resting there doesn't.
                if (event.key === Qt.Key_Control) {
                    view.linkKey = true;
                    view.updateLink();
                }
                if (event.matches(StandardKey.Copy) && (hover.copySelection() || view.copyElsewhere())) {
                    event.accepted = true;
                    return;
                }
                // Not on a lone modifier, which may start Cmd+C.
                if (![Qt.Key_Shift, Qt.Key_Control, Qt.Key_Meta, Qt.Key_Alt, Qt.Key_AltGr].includes(event.key))
                    hover.hide(); // gh shows it again
                // Keys for an editor vim doesn't edit (which it should, see
                // onActiveFocusChanged) go nowhere.
                event.accepted = !view.active || view.vim.handleKey(event);
            }
            // The few keys vim takes before the menus' shortcuts (see
            // Vim.takesShortcut): then they come to onPressed.
            Keys.onShortcutOverride: event => {
                event.accepted = view.active && view.vim.takesShortcut(event);
            }
            Keys.onReleased: event => {
                if (event.key === Qt.Key_Control) {
                    view.linkKey = false;
                    view.updateLink();
                }
                if (!event.isAutoRepeat)
                    view.keyReleased();
            }

            Component {
                id: plainBackground

                Rectangle {
                    color: view.theme.base
                }
            }

            // The pointer resting on an icon that hides text shows the
            // text, and on a warning or error (or its message after the
            // line) the message. With Cmd held, it's on a link or not.
            HoverHandler {
                onPointChanged: view.pointerAt(hovered ? point.position : null, point.modifiers)
                onHoveredChanged: view.pointerAt(hovered ? point.position : null, point.modifiers)
            }

            // Not Qt's own cursor, which blinks (see insertBar), nor one of
            // its delegate, which Qt hides as the view scrolls while it has
            // the cursor out of it, as it does for a moment by a long line.
            cursorDelegate: Item {}

            // Alt+click adds a cursor (or removes one). Cmd+click on a link
            // (see `link`) opens it, once it's let go on it. A plain click
            // goes back to one cursor, and puts it there (see press). Any
            // one on the editor vim doesn't edit switches to it first, so
            // the click moves its cursor, and one while the find bar's
            // replace field has the keys first puts back the text its
            // preview replaced (see Vim.previewReplacements).
            MouseArea {
                id: clicks

                // Whether the mouse presses, rather than a finger, which
                // scrolls the view as it moves, and doesn't select; and
                // whether that's a tap so far: the view takes one that
                // moves (then it's canceled here).
                property bool byMouse: false
                property bool tapped: false

                function ended() {
                    view.pressedLink = null;
                    view.dragFrom = null;
                    tapped = false;
                    byMouse = false;
                }

                anchors.fill: parent
                cursorShape: view.link ? Qt.PointingHandCursor : Qt.IBeamCursor
                // Else the view takes a drag to scroll by it. Only once the
                // mouse pressed: a finger's press that began with it kept
                // the view from its drag.
                preventStealing: byMouse
                onPressed: mouse => {
                    view.vim.endReplacements();
                    if (!view.active)
                        view.activated();
                    byMouse = mouse.source === Qt.MouseEventNotSynthesized;
                    view.pressedLink = mouse.modifiers & Qt.ControlModifier ? view.linkUnder(Qt.point(mouse.x, mouse.y)) : null;
                    if (view.pressedLink) {
                        editor.forceActiveFocus();
                    } else if (mouse.modifiers & Qt.AltModifier) {
                        editor.forceActiveFocus();
                        view.vim.toggleCursor(editor.posAt(mouse.x, mouse.y));
                    } else if (!byMouse) {
                        // Once it's let go.
                        tapped = true;
                    } else {
                        view.vim.clearCursors();
                        view.press(mouse.x, mouse.y, (mouse.modifiers & Qt.ShiftModifier) !== 0);
                    }
                }
                onDoubleClicked: mouse => {
                    if (tapped)
                        editor.forceActiveFocus();
                    if (view.dragFrom || tapped)
                        view.pressWord(mouse.x, mouse.y);
                    tapped = false;
                }
                onPositionChanged: mouse => {
                    if (view.dragFrom)
                        view.dragTo(mouse.x, mouse.y);
                }
                onReleased: mouse => {
                    const pressed = view.pressedLink, p = Qt.point(mouse.x, mouse.y);
                    if (tapped) {
                        view.vim.clearCursors();
                        view.press(mouse.x, mouse.y, false);
                    }
                    ended();
                    const l = pressed && view.linkUnder(p);
                    if (l && l.start === pressed.start && l.end === pressed.end)
                        view.linkClicked(view.charUnder(p));
                }
                onCanceled: ended()
            }

            // The room below the text (see `scrollRoom`) isn't the
            // editor's: a click there goes to the last line, as one under
            // a short text does.
            MouseArea {
                y: editor.height
                width: editor.width
                height: view.flickable.bottomMargin
                cursorShape: Qt.IBeamCursor
                onPressed: mouse => view.pressBeside(mouse.x, editor.height + mouse.y, mouse.modifiers)
            }

            // Nor is the room right of it (see `sideScrollRoom`): a click
            // there goes to its line's end, as one past a short line does,
            // and the pointer on a message there shows it, as on one in
            // the editor.
            MouseArea {
                x: editor.width
                width: view.flickable.rightMargin
                height: editor.height
                cursorShape: Qt.IBeamCursor
                onPressed: mouse => view.pressBeside(editor.width + mouse.x, mouse.y, mouse.modifiers)

                HoverHandler {
                    onPointChanged: hover.pointerAt(hovered ? Qt.point(editor.width + point.position.x, point.position.y) : null)
                    onHoveredChanged: hover.pointerAt(hovered ? Qt.point(editor.width + point.position.x, point.position.y) : null)
                }
            }

            // The link under the pointer while Cmd is held, underlined.
            Layer {
                id: linkLine

                inputs: [view.link, view.layout, view.viewport]
                compute: () => {
                    const l = view.link;
                    return l ? view.rowSpans(l.start, l.end).map(s => s.rect) : [];
                }

                Repeater {
                    model: linkLine.model

                    Rectangle {
                        required property rect modelData

                        x: modelData.x
                        y: modelData.y + view.textBaseline + Math.max(1, Math.round(view.metrics.underlinePosition))
                        width: modelData.width
                        height: Math.max(1, Math.round(view.metrics.lineWidth))
                        color: view.theme.directory
                    }
                }
            }

            // The lines with a cursor, under the selection. Not while
            // there's a selection, nor in the path field. By its opacity,
            // as nothing under the text may be hidden (see Overlays).
            Item {
                z: -0.6
                opacity: view.pathField || view.active && (view.vim.isVisual || view.vim.visualShown) ? 0 : 1

                Repeater {
                    model: carets.model

                    Band {
                        required property var modelData

                        row: modelData.line
                    }
                }
            }

            // The bracket at the cursor and the one it matches, as vim's
            // matchparen shows them: in insert mode, the one before the
            // cursor if there's none at it. Both must be in view, which is
            // as far as it looks (an unmatched one in a long text would
            // have it go through all of it at every key), and no more than
            // `reach` characters away, as long lines in view (see
            // longLength) can have megabytes.
            Layer {
                id: brackets

                readonly property int reach: 100000

                z: -0.55
                inputs: [view.active, view.vim.cursor, view.vim.mode, view.layout, view.viewport]
                compute: () => {
                    if (!view.active)
                        return [];
                    const v = view.visibleRange(), p = view.vim.cursor;
                    return Txt.bracketPair(editor.latest.text, p, view.vim.mode === "insert", Math.max(v.from, p - reach), Math.min(v.to, p + reach)) || [];
                }

                Repeater {
                    model: brackets.model

                    Rectangle {
                        required property int modelData
                        readonly property rect cell: view.cellAt(modelData)

                        x: cell.x
                        y: cell.y
                        width: view.charWidth
                        height: cell.height
                        color: view.theme.bracketMatch
                        border.color: view.theme.bracketBorder
                        border.width: 1
                    }
                }
            }

            // What the find bar finds in (Find in Selection), a shade behind
            // it, as VS Code draws it: under the marked lines and the
            // selection.
            SpanShade {
                z: -0.55
                inputs: [view.active, view.findBar.active, view.vim.findScope, view.layout, view.viewport]
                spans: () => view.scopeSpans()
                color: view.theme.findScope
            }

            // The marked lines, as a selection of lines is drawn, a shade
            // paler: not what the cursor selects, which goes over them. Also
            // while vim edits the other editor, as they stay marked.
            SpanShade {
                z: -0.52
                inputs: [view.marked, view.active, view.vim.visualShown, view.vim.markedInsert, view.layout,
                    view.viewport]
                spans: () => view.markedSpans()
                color: view.theme.marked
            }

            // The selection, drawn under the text (a negative z puts a child
            // below its parent's content) with the same height on every line.
            SpanShade {
                z: -0.5
                inputs: [view.active, editor.selectionStart, editor.selectionEnd, view.vim.mode, view.vim.anchor, view.vim.cursor, view.vim.wantCol, view.vim.visualShown, view.layout, view.viewport]
                spans: () => view.selectionSpans()
                color: view.theme.highlight
            }

            // The extra selections (see Vim's Multiple selections), as the
            // main one is drawn.
            SpanShade {
                z: -0.5
                inputs: [view.active, view.vim.mode, view.vim.cursors, view.layout, view.viewport]
                spans: () => view.extraSelectionSpans()
                color: view.theme.highlight
            }

            // What was just yanked, for a moment (see Vim's `yanked`), as
            // Neovim's vim.hl.on_yank shows it, but under the text, which
            // keeps its colors. Over the selection, which Cmd+C in insert
            // mode leaves.
            SpanShade {
                z: -0.5
                inputs: [view.active, view.vim.yanked, view.layout, view.viewport]
                spans: () => view.yankedSpans()
                color: view.theme.yanked
            }

            // The selection's whitespace (see whitespaceIn), dimmed, as VS
            // Code's renderWhitespace "selection" shows it, in visual mode
            // while :set visualwhitespace is on (the Settings window's
            // Whitespace in selection). Over the selection, under the text,
            // which it doesn't meet.
            Layer {
                id: whitespace

                z: -0.45
                inputs: [view.vim.visualWhitespace, view.active, editor.selectionStart, editor.selectionEnd, view.vim.mode, view.vim.anchor, view.vim.cursor, view.vim.cursors, view.vim.wantCol, view.vim.visualShown, view.layout, view.viewport, view.flickable.contentX, view.flickable.width]
                compute: () => view.vim.visualWhitespace && (view.vim.isVisual || view.vim.visualShown)
                    ? view.whitespaceIn(view.selectionSpans().concat(view.extraSelectionSpans())) : []

                Repeater {
                    model: whitespace.model

                    Text {
                        required property var modelData

                        x: modelData.x
                        y: modelData.y + view.textBaseline - baselineOffset
                        text: modelData.text
                        font: editor.font
                        color: view.theme.faint
                        textFormat: Text.PlainText
                    }
                }
            }

            // The long lines Qt doesn't draw (see longLength), as far as
            // they're in view, a column a character, in the colors the
            // highlighter gave them. Before the search highlights, which
            // draw their text over this.
            Layer {
                id: longText

                readonly property font underlined: Qt.font({
                    family: editor.font.family,
                    pixelSize: editor.font.pixelSize,
                    underline: true
                })

                inputs: [view.longest, view.layout, view.viewport, view.flickable.contentX, view.flickable.width]
                compute: () => {
                    if (!view.longest)
                        return [];
                    const f = view.flickable, h = view.lineHeight, w = view.charWidth;
                    const x = f.contentX - editor.leftPadding;
                    // While lines wrap, all of a row.
                    return JSON.parse(view.system.longLineRuns(editor.textDocument,
                        Math.floor((f.contentY - view.textTop) / h), Math.floor((f.contentY + f.height - view.textTop) / h),
                        view.wrapping ? 0 : Math.max(0, Math.floor(x / w) - 1),
                        view.wrapping ? 1 << 30 : Math.ceil((x + f.width) / w) + 1));
                }

                Repeater {
                    model: longText.model

                    Text {
                        required property var modelData

                        x: editor.leftPadding + modelData.column * view.charWidth
                        y: view.textTop + modelData.row * view.lineHeight + view.textBaseline - baselineOffset
                        text: modelData.text
                        font: modelData.underline ? longText.underlined : editor.font
                        color: modelData.color || editor.color
                        textFormat: Text.PlainText
                    }
                }
            }

            // What words found (see markFound) are in each name in view,
            // underlined in a color of their own, as a list's search shows
            // what it matched (see ConfirmDialog), under the search's
            // matches.
            Layer {
                id: foundMarks

                readonly property font underlined: Qt.font({
                    family: editor.font.family,
                    pixelSize: editor.font.pixelSize,
                    underline: true
                })

                inputs: [view.markFound, view.layout, view.viewport]
                compute: () => {
                    if (!view.markFound)
                        return [];
                    const t = editor.latest.text, v = view.visibleLines(), starts = [], names = [];
                    for (let ls = Txt.lineToPos(t, v.top + 1), n = v.top; ls < t.length && n <= v.bottom; n++) {
                        const le = Txt.lineEnd(t, ls), name = ls + view.vim.prefixLength(t, ls, () => false);
                        starts.push(name);
                        names.push(t.slice(name, le));
                        ls = le + 1;
                    }
                    const marks = names.length ? view.markFound(names) : [];
                    const list = [];
                    marks.forEach((spans, i) => {
                        for (const [start, end] of spans) {
                            for (const r of view.rowSpans(starts[i] + start, starts[i] + end))
                                list.push(...view.textParts(r));
                        }
                    });
                    return list;
                }

                // The text again, over the text's own, in the mark's color.
                Repeater {
                    model: foundMarks.model

                    Text {
                        required property var modelData

                        x: modelData.rect.x
                        y: modelData.rect.y + view.textBaseline - baselineOffset
                        text: modelData.text
                        font: foundMarks.underlined
                        color: view.theme.matchMark
                        textFormat: Text.PlainText
                    }
                }
            }

            // Search matches: the search (or :s) being typed, else the find
            // bar's while it's open, else the last search until Esc. An
            // empty one (what a preview replaced with nothing) is a thin
            // line, as wide as the insert bar, where it is.
            Layer {
                id: highlights

                objectName: "highlights"

                // Sideways too, only with a long line (see Vim.visibleParts).
                inputs: [view.active, view.vim.commandLine, view.vim.substitution, view.vim.confirming, view.vim.highlightPattern, view.vim.highlightScope, view.vim.highlightTarget, view.findBar.active, view.findBar.matches, view.findBar.current, view.layout, view.viewport, view.longest ? view.flickable.contentX : 0, view.longest ? view.flickable.width : 0]
                compute: () => {
                    if (!view.active)
                        return [];
                    const spans = view.vim.typedSearch() === null && !view.vim.substitution && view.findBar.active
                        ? view.findBar.highlightSpans() : view.vim.searchHighlights();
                    // A match that goes on to the next row, in a part a row,
                    // and one with tabs, apart at those (see textParts). One
                    // of a part of a character (/. in an emoji of several),
                    // as all of it, and those of its other parts as that
                    // one: its text is drawn over it, which showed the part
                    // alone.
                    const whole = [], t = editor.latest.text;
                    let last = null;
                    for (const s of spans) {
                        const thin = s.end === s.start;
                        const start = thin ? s.start : Txt.charStart(t, s.start), end = thin ? s.end : Txt.charEnd(t, s.end - 1);
                        if (last && last.start === start && last.end === end) {
                            last.current = last.current || s.current;
                            continue;
                        }
                        last = { start: start, end: end, current: s.current };
                        whole.push(last);
                    }
                    const list = [];
                    for (const s of whole) {
                        for (const r of view.rowSpans(s.start, s.end)) {
                            for (const part of view.textParts(r))
                                list.push(Object.assign(part, { current: s.current }));
                        }
                    }
                    return list;
                }

                Repeater {
                    model: highlights.model

                    Rectangle {
                        id: match

                        required property var modelData
                        readonly property bool thin: modelData.end === modelData.start
                        // Apart from one on the line above or below.
                        readonly property real inset: thin ? Math.round(modelData.rect.height / 8) : 0

                        x: modelData.rect.x - (thin ? 1 : 0)
                        y: modelData.rect.y + inset
                        width: thin ? 2 : modelData.rect.width
                        height: modelData.rect.height - 2 * inset
                        color: modelData.current ? view.theme.currentMatch : view.theme.searchMatch

                        // Redraw the matched text on top, dark on the highlight.
                        Text {
                            y: view.textBaseline - baselineOffset
                            text: match.modelData.text
                            font: editor.font
                            color: "black"
                            textFormat: Text.PlainText
                        }
                    }
                }
            }

            // Every cursor: the main one, then the extra ones in view
            // (Alt+click, or a block insert's lines), as spotAt gives them.
            // After the search highlights, so they're drawn over them. None
            // while vim edits the other editor.
            Layer {
                id: carets

                inputs: [view.active, view.vim.cursor, view.vim.cursors, view.vim.mode, editor.cursorRectangle, view.layout, view.viewport]
                compute: () => !view.active ? [] : [view.spotAt(view.vim.cursor, true)].concat(view.visibleCursors().map(c => view.spotAt(c.pos, false)))

                // Shaped like the main one. In insert mode the main one is
                // insertBar, but in a long line, where Qt doesn't know its
                // place. None while the command line is open, which has the
                // cursor, as in vim.
                Repeater {
                    model: carets.model

                    Caret {
                        required property var modelData

                        cell: modelData.cell
                        character: modelData.character
                        wide: modelData.wide
                        shape: view.vim.cursorShape
                        shown: view.vim.commandLine === "" && (!modelData.main || view.vim.mode !== "insert" || modelData.long)
                    }
                }
            }

            // Insert mode: a bar, which doesn't blink, at the editor's own
            // cursor (which goes along what an input method is typing), as
            // tall as the row. Not in a long line (see longLength), where
            // Qt has it at the text's start: `carets` draws it there. Which
            // lines are long, and the row, are looked up again after each
            // edit: as one moves the cursor, they're still as before it.
            Rectangle {
                id: insertBar

                readonly property bool inserting: view.vim.mode === "insert" && editor.activeFocus

                objectName: "insertBar"
                visible: inserting && editor.revision >= 0 && !view.longSpot(editor.cursorPosition)
                x: editor.cursorRectangle.x
                y: inserting && editor.revision >= 0 ? view.cellAt(editor.cursorPosition).y : 0
                width: 2
                height: view.lineHeight
                color: editor.color
            }

            // Where the notes (`infos`) and the warnings' and errors'
            // messages go after the lines: four spaces after it, or each
            // kind lined up in a column, like a table, where the most of
            // them are and still end in view (see Txt.inLine). A line too
            // long for that has its own right after it, and so does one
            // that would end past the view. The columns are worked out for
            // all the text, so they stay put as it scrolls, but only when
            // it changes, or what's drawn after it, or the view's width.
            // While lines wrap, they go after a line's last row, counting
            // columns from the rows' left edge, and one that would end past
            // the view is cut off there.
            QtObject {
                id: aside

                // The spaces before a note, and before a message.
                readonly property int gap: 4
                // How many columns of text the view shows.
                readonly property int room: Math.floor((view.flickable.width - editor.leftPadding - editor.rightPadding) / view.charWidth)
                // Where the notes and the messages are lined up (-1: not).
                property int noteColumn: -1
                property int messageColumn: -1
                // The column the last of them ends at (see sideScrollRoom).
                property int widest: 0
                readonly property var inputs: [view.infos, view.links, view.hidden, view.problems, view.layout, room, view.wrapping]

                function refresh() {
                    // By where they start, in an object: a Map goes through
                    // all it has for each (sorted by date, 40,000 files froze
                    // the window for six seconds).
                    const t = editor.latest.text, lines = {}, all = [];
                    // The line starting at ls, as { end, note, message, error }.
                    const line = ls => {
                        if (!lines[ls]) {
                            lines[ls] = { end: endColumn(t, ls, Txt.lineEnd(t, ls)), note: "", message: "", error: false };
                            all.push(lines[ls]);
                        }
                        return lines[ls];
                    };
                    const any = map => {
                        for (const key in map)
                            return true;
                        return false;
                    };
                    for (const h of any(view.infos) || any(view.links) ? view.hidden : []) {
                        const note = view.noteOf(h.text), ls = note ? Txt.lineStart(t, h.at) : 0;
                        if (note && startsLine(t, ls, h.at))
                            line(ls).note = note;
                    }
                    // An error's message, if a line has both, as diagnostics
                    // shows it.
                    for (const p of view.problems) {
                        const l = line(Txt.lineToPos(t, p.line + 1)), error = p.severity === "error";
                        if (!l.message || error && !l.error)
                            Object.assign(l, { message: p.message, error: error });
                    }
                    noteColumn = Txt.inLine(all.filter(l => l.note).map(l => ({ own: l.end + gap, width: l.note.length })), room);
                    messageColumn = Txt.inLine(all.filter(l => l.message).map(l => ({ own: messageFrom(l.end, l.note), width: l.message.length })), room);
                    let end = 0;
                    for (const l of all) {
                        if (l.note)
                            end = Math.max(end, Txt.cellColumn(l.end + gap, l.note.length, noteColumn, room) + l.note.length);
                        if (l.message)
                            end = Math.max(end, Txt.cellColumn(messageFrom(l.end, l.note), l.message.length, messageColumn, room) + l.message.length);
                    }
                    widest = end;
                }

                // The column the line of t from ls to le ends at: in its
                // last row, while lines wrap. Only a line longer than a
                // row can, which saves asking Qt where all of them end.
                function endColumn(t, ls, le) {
                    const n = Txt.columns(t, ls, le);
                    return !view.wrapping || n <= room - view.noteRoom ? n
                        : Math.round((view.cellAt(le).x - editor.leftPadding) / view.charWidth);
                }

                // The column a message goes at on a line ending at column
                // `end`, after its `note`, if it isn't lined up.
                function messageFrom(end, note) {
                    return note ? Txt.cellColumn(end + gap, note.length, noteColumn, room) + note.length + gap : end + gap;
                }

                // Whether the icon at `at` starts the line of t from ls,
                // after any spaces.
                function startsLine(t, ls, at) {
                    for (let q = ls; q < at; q++) {
                        if (t.charCodeAt(q) !== 32)
                            return false;
                    }
                    return true;
                }

                // What `infos` has for the line of t from ls to le: for the
                // text its icon hides.
                function noteOn(t, ls, le) {
                    const hidden = view.hidden, h = hidden[view.vim.firstAt(hidden, ls)];
                    return h && h.at < le && startsLine(t, ls, h.at) ? view.noteOf(h.text) : "";
                }

                // Where the note and the message after the line of t from ls
                // to le start, in pixels: { note, message }, in their
                // columns if they go there, but never over what's before
                // them (a character wider than a column, like an emoji).
                function spots(t, ls, le, note, message) {
                    const cw = view.charWidth, x0 = view.wrapping ? editor.leftPadding : view.cellAt(ls).x;
                    let own = endColumn(t, ls, le) + gap, x = view.cellAt(le).x + gap * cw;
                    const spots = { note: x, message: x };
                    if (note) {
                        const column = Txt.cellColumn(own, note.length, noteColumn, room);
                        spots.note = Math.max(x0 + column * cw, x);
                        own = column + note.length + gap;
                        x = spots.note + (note.length + gap) * cw;
                    }
                    spots.message = Math.max(x0 + Txt.cellColumn(own, message.length, messageColumn, room) * cw, x);
                    return spots;
                }

                onInputsChanged: Qt.callLater(refresh)
            }

            // What `infos` has for each line in view, dimmed, and where
            // `links` says it points, in the links' color (see aside).
            Layer {
                id: notes

                inputs: [view.infos, view.busyInfos, view.links, view.hidden, view.layout, view.viewport, aside.noteColumn, aside.room, view.wrapping, view.theme.dark]
                compute: () => {
                    const list = [], hidden = view.hidden, t = editor.latest.text, v = view.visibleRange();
                    for (let i = view.vim.firstAt(hidden, v.from); i < hidden.length && hidden[i].at <= v.to; i++) {
                        const h = hidden[i], note = view.noteOf(h.text);
                        const ls = note ? Txt.lineStart(t, h.at) : 0, le = note ? Txt.lineEnd(t, h.at) : 0;
                        if (!note || !aside.startsLine(t, ls, h.at))
                            continue;
                        const x = aside.spots(t, ls, le, note, "").note, y = view.cellAt(le).y;
                        const info = view.infos[h.text], link = view.links[h.text];
                        if (info)
                            list.push({ x: x, y: y, text: info, busy: !!view.busyInfos[h.text], color: view.theme.faint });
                        if (link) {
                            const color = link.broken ? view.theme.error : view.theme.infoColor("link");
                            const at = x + (view.infoWidth ? view.infoWidth + 2 : 0) * view.charWidth;
                            list.push({ x: at, y: y, text: view.linkNote(link), busy: false, color: color });
                        }
                    }
                    return list;
                }

                Repeater {
                    model: notes.model

                    Text {
                        required property var modelData

                        x: modelData.x
                        y: modelData.y + view.textBaseline - baselineOffset
                        width: view.asideWidth(x, implicitWidth)
                        // Its place is worked out with all three dots.
                        text: modelData.busy ? modelData.text.slice(0, modelData.text.length - 3 + view.infoDots) : Txt.fromLeft(modelData.text)
                        font: editor.font
                        color: modelData.color
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                    }
                }
            }

            // The misspelled words in view (see misspelledIn), each over a
            // wave, as the warnings and errors below, which are drawn over
            // them. A page of code can have a hundred, and they're found
            // again at every edit and as it scrolls, so they're one path of
            // one Shape (one each took half as long again), from the top of
            // the view, as a path's numbers are too coarse for a wave far
            // down a long text. Not the word being typed, which is wrong
            // until it's whole.
            Layer {
                id: misspelled

                objectName: "misspelled"

                readonly property int typedAt: view.active && view.vim.inserting ? view.cursorPos : -1

                inputs: [view.spelling, view.vim.spellNames, view.wordsRevision, view.layout, view.viewport, view.wrapping, typedAt]
                compute: () => {
                    if (!view.spelling)
                        return [];
                    const v = view.visibleRange(), step = waves.step, below = view.textBaseline + metrics.descent - step / 2;
                    waves.y = view.cellAt(v.from).y;
                    const list = [];
                    for (const w of view.misspelledIn(v.from, v.to)) {
                        if (w.start < typedAt && typedAt <= w.end)
                            continue;
                        for (const r of view.rowSpans(w.start, w.end))
                            list.push(diagnostics.wave(r.rect.width, step, r.rect.x, r.rect.y + below - waves.y));
                    }
                    view.wordsError = view.system.wordsError();
                    return list;
                }

                Shape {
                    id: waves

                    readonly property real step: 3 * view.theme.zoom

                    visible: misspelled.model.length > 0
                    preferredRendererType: Shape.CurveRenderer

                    ShapePath {
                        strokeColor: view.theme.spelling
                        strokeWidth: view.theme.zoom
                        fillColor: "transparent"
                        joinStyle: ShapePath.RoundJoin

                        PathSvg {
                            path: misspelled.model.join(" ") + view.theme.pathEnd
                        }
                    }
                }
            }

            // Koil's warnings and errors, as in VS Code: a wavy underline,
            // orange or red, and a message after the end of the line (an
            // error's, if the line has both). The pointer resting on either
            // (or gh) shows the message in the hover box.
            Item {
                id: diagnostics

                // The one whose message shows after its line's end, for each
                // line in view.
                readonly property var messages: {
                    const shown = [];
                    for (const d of squiggles.found) {
                        const prev = shown[shown.length - 1];
                        if (!prev || prev.lineEnd !== d.lineEnd)
                            shown.push(d);
                        else if (prev.severity !== "error" && d.severity === "error")
                            shown[shown.length - 1] = d;
                    }
                    return shown;
                }

                // The warnings and errors on the lines of t from `from` to
                // `to`, as { start, end, severity, message, lineEnd, x }
                // (where its message would start, see aside), in order.
                function find(t, from, to) {
                    const first = Txt.lineOf(t, from) - 1, last = Txt.lineOf(t, to) - 1, list = [];
                    for (const p of view.problems) {
                        if (p.line < first || p.line > last)
                            continue;
                        const ls = Txt.lineToPos(t, p.line + 1), le = Txt.lineEnd(t, ls);
                        list.push({
                            start: Math.min(ls + p.column, le),
                            end: le,
                            severity: p.severity,
                            message: p.message,
                            lineEnd: le,
                            x: aside.spots(t, ls, le, aside.noteOn(t, ls, le), p.message).message
                        });
                    }
                    return list.sort((a, b) => a.start - b.start);
                }

                // The warning or error with the character at pos, or null.
                function at(pos) {
                    return find(editor.latest.text, pos, pos).find(d => d.start <= pos && pos < d.end) || null;
                }

                // The message shown after a line's end at point p, as
                // { start, rect } (its diagnostic's start), or null.
                function messageUnder(p) {
                    for (let i = 0; i < messageRepeater.count; i++) {
                        const m = messageRepeater.itemAt(i), cell = view.cellAt(messages[i].lineEnd);
                        if (m && p.x >= m.x && p.x < m.x + m.width && p.y >= cell.y && p.y < cell.y + cell.height)
                            return {
                                start: messages[i].start,
                                rect: Qt.rect(m.x, cell.y, m.width, cell.height)
                            };
                    }
                    return null;
                }

                // A zigzag `width` long, `step` high, with a peak every
                // other step, its top left corner at x0, y0. The last step
                // ends partway at `width`.
                function wave(width, step, x0 = 0, y0 = 0) {
                    let path = "M" + x0 + " " + (y0 + step);
                    for (let x = step, up = true; x - step < width; x += step, up = !up) {
                        const end = Math.min(x, width), part = (end - x + step) / step;
                        path += " L" + (x0 + end) + " " + (y0 + (up ? step * (1 - part) : step * part));
                    }
                    return path;
                }

                // The ones in the visible lines (`found`, see find), whose
                // underlines are the model, one for each row they're on.
                Layer {
                    id: squiggles

                    property var found: []

                    inputs: [view.problems, view.layout, view.viewport, view.infos, view.hidden, aside.noteColumn, aside.messageColumn, aside.room, view.wrapping]
                    compute: () => {
                        const v = view.visibleRange();
                        found = []; // as Layer empties its model
                        found = diagnostics.find(editor.latest.text, v.from, v.to);
                        const waves = [];
                        for (const d of found) {
                            for (const r of view.rowSpans(d.start, d.end))
                                waves.push({ rect: r.rect, severity: d.severity });
                        }
                        return waves;
                    }

                    // Centered on the bottom of the font's descent.
                    Repeater {
                        model: squiggles.model

                        Shape {
                            id: squiggle

                            required property var modelData

                            x: modelData.rect.x
                            y: modelData.rect.y + view.textBaseline + metrics.descent - height / 2
                            width: modelData.rect.width
                            height: 3 * view.theme.zoom
                            preferredRendererType: Shape.CurveRenderer

                            ShapePath {
                                strokeColor: view.theme.severityColor(squiggle.modelData.severity)
                                strokeWidth: view.theme.zoom
                                fillColor: "transparent"
                                joinStyle: ShapePath.RoundJoin

                                PathSvg {
                                    path: diagnostics.wave(squiggle.width, squiggle.height) + view.theme.pathEnd
                                }
                            }
                        }
                    }
                }

                Repeater {
                    id: messageRepeater

                    model: diagnostics.messages

                    // After the line's end, and its note (see aside).
                    Text {
                        required property var modelData
                        readonly property rect cell: view.cellAt(modelData.lineEnd)

                        x: modelData.x
                        y: cell.y + view.textBaseline - baselineOffset
                        width: view.asideWidth(x, implicitWidth)
                        text: Txt.fromLeft(modelData.message)
                        font: editor.font
                        color: view.theme.severityColor(modelData.severity)
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                    }
                }
            }

            // Line numbers (:set number / relativenumber) for the visible
            // lines, in the left padding, two spaces before the text (its
            // first row's, as in vim, while lines wrap). It stays put when
            // the text scrolls sideways, and covers the text that scrolls
            // under it. As in vim, with both options the cursor's line
            // shows its own number, on the left.
            Rectangle {
                id: gutter

                readonly property bool shown: !view.pathField && (view.commandWindow || view.vim.number || view.vim.relativeNumber)
                property int digits: 3
                // How many columns a label has: a number's digits, or the
                // command-line window's kind.
                readonly property int labelWidth: view.commandWindow ? 1 : digits
                // Room for the labels and two spaces after them, or one
                // after the kind.
                readonly property real columnWidth: shown ? (labelWidth + (view.commandWindow ? 1 : 2)) * digitMetrics.advanceWidth : 0
                property var rows: []
                readonly property var inputs: [shown, view.vim.number, view.vim.relativeNumber, view.cursorPos, view.lineHeight, view.layout, view.viewport, view.commandKind]

                function refresh() {
                    if (!shown) {
                        rows = [];
                        return;
                    }
                    const t = editor.latest.text, v = view.visibleLines();
                    const count = Txt.countLines(t);
                    gutter.fit(count);
                    const current = Txt.lineOf(t, view.cursorPos) - 1;
                    const list = [];
                    for (let i = v.top; i <= Math.min(count - 1, v.bottom); i++) {
                        const own = i === current && view.vim.number;
                        list.push({
                            y: view.wrapping ? view.cellAt(Txt.lineToPos(t, i + 1)).y : view.textTop + i * view.lineHeight,
                            current: i === current,
                            left: own && view.vim.relativeNumber && !view.commandWindow,
                            label: view.commandWindow ? view.commandKind
                                : String(view.vim.relativeNumber && !own ? Math.abs(i - current) : i + 1)
                        });
                    }
                    rows = list;
                }

                // Room for `count` lines' numbers.
                function fit(count) {
                    digits = Math.max(3, String(count).length);
                }

                onInputsChanged: Qt.callLater(refresh)

                visible: shown
                x: view.flickable.contentX
                width: editor.leftPadding
                height: editor.height
                color: (editor.background as Rectangle).color

                TextMetrics {
                    id: digitMetrics

                    font: editor.font
                    text: "0"
                }

                Repeater {
                    model: gutter.rows

                    Text {
                        required property var modelData

                        x: editor.leftPadding - gutter.columnWidth
                        y: modelData.y + view.textBaseline - baselineOffset
                        width: gutter.labelWidth * digitMetrics.advanceWidth
                        horizontalAlignment: modelData.left ? Text.AlignLeft : Text.AlignRight
                        text: modelData.label
                        font: editor.font
                        color: modelData.current ? editor.color : view.theme.faint
                        textFormat: Text.PlainText
                    }
                }
            }
        }
    }
}
