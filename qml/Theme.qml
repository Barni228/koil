import QtQuick

// The colors and sizes the app's own controls share (the hover box, the
// find bar, :help, :confirm, Settings). They come from the editor's palette,
// so they follow the light or dark theme.
QtObject {
    id: theme

    // The editor's palette and font.
    required property Palette palette
    required property font font
    // What Settings and the shortcuts' window are. On Windows, one whose
    // flags don't say it has a window menu gets Windows' own icon in its
    // title bar rather than Koil's, though it has the menu.
    readonly property int dialogFlags: Qt.platform.os === "windows"
        ? Qt.Dialog | Qt.WindowTitleHint | Qt.WindowSystemMenuHint | Qt.WindowCloseButtonHint : Qt.Dialog

    // Gives `window`, which the user can't resize, its size: with bindings,
    // a zoom set its width, its height and the least and most of each one
    // after the other, a resize each, some past the limits as they were,
    // which Windows refused.
    function fitWindow(window, width, height) {
        window.minimumWidth = Math.min(window.minimumWidth, width);
        window.minimumHeight = Math.min(window.minimumHeight, height);
        window.maximumWidth = Math.max(window.maximumWidth, width);
        window.maximumHeight = Math.max(window.maximumHeight, height);
        window.width = width;
        window.height = height;
        window.minimumWidth = window.maximumWidth = width;
        window.minimumHeight = window.maximumHeight = height;
    }

    // How much bigger than by default the text is. Every text in the app
    // follows the zoom (Cmd+ and Cmd-), not just the editor's, so new UI
    // must scale its sizes by it too.
    property real zoom: 1

    // The palette's colors. When the light or dark theme changes, the
    // palette emits only `changed`, not a signal per color, so bindings on
    // its colors (palette.base) would keep the old ones. Use these instead.
    property color base
    property color window
    property color text
    property color windowText
    property color accent
    property color highlight
    property color highlightedText
    property color placeholderText

    function readPalette() {
        base = palette.base;
        window = palette.window;
        text = palette.text;
        windowText = palette.windowText;
        accent = palette.accent;
        highlight = palette.highlight;
        highlightedText = palette.highlightedText;
        placeholderText = palette.placeholderText;
    }

    onPaletteChanged: readPalette()
    Component.onCompleted: readPalette()

    readonly property Connections paletteChanges: Connections {
        target: theme.palette

        function onChanged() {
            theme.readPalette();
        }
    }

    // Goes after each path that a Shape's CurveRenderer draws (Icon, the
    // editor's waves). Once a window's graphics were lost (the graphics
    // driver started anew), Qt draws all of it again but those, until their
    // path is another: with a space after it, it is (see redrawShapes, which
    // each window calls then).
    property string pathEnd: ""

    function redrawShapes() {
        pathEnd = pathEnd === "" ? " " : "";
    }

    readonly property bool dark: base.hslLightness < 0.5
    // Behind the marked lines (see Vim's `marked`): the selection's color,
    // paler, as they're like a selection, but not what the cursor selects.
    readonly property color marked: Qt.rgba(highlight.r, highlight.g, highlight.b, 0.6)
    // Behind what the find bar finds in (Find in Selection): paler still.
    readonly property color findScope: Qt.rgba(highlight.r, highlight.g, highlight.b, 0.3)
    // Behind a hovered button, and a checked one.
    readonly property color hover: dark ? "#26ffffff" : "#1a000000"
    readonly property color checked: Qt.rgba(accent.r, accent.g, accent.b, 0.25)
    readonly property color error: dark ? "#f48771" : "#c42b1c"
    // Text that matters less, like a hint, and less still, like the line
    // numbers.
    readonly property color dim: Qt.tint(base, dark ? "#a0ffffff" : "#a0000000")
    readonly property color faint: Qt.tint(base, dark ? "#80ffffff" : "#80000000")
    // A box over the editor (see Panel), and its border.
    readonly property color panel: Qt.tint(base, dark ? "#12ffffff" : "#08000000")
    readonly property color panelBorder: Qt.tint(base, dark ? "#40ffffff" : "#30000000")
    // A text field, and its border (and a button's) in a window (Settings,
    // Shortcuts).
    readonly property color field: dark ? Qt.tint(base, "#1effffff") : base
    readonly property color fieldBorder: dark ? Qt.tint(window, "#30ffffff") : "#cecece"
    // Behind code in a box, like a tooltip's shortcut (over what's behind
    // the box, which shows through).
    readonly property color code: dark ? "#26ffffff" : "#14000000"
    // A search match, and the current one, under dark text.
    readonly property color searchMatch: "#f5d547"
    readonly property color currentMatch: "#ff9f1a"
    // What a list's search matched, underlined in it (see ConfirmDialog),
    // and what words found are in the names they found (see Editor's
    // markFound).
    readonly property color matchMark: dark ? searchMatch : accent
    // Behind what was just yanked, for a moment (see Editor's yankFlash),
    // under the text's own colors: VS Code's blue, and in a light theme a
    // tint of it, under dark text.
    readonly property color yanked: dark ? "#007ad4" : "#4d007ad4"
    // The name of a key in keys written out, like <CR> (a shortcut's), and
    // the keys a message in the status line names (see Txt.key).
    readonly property color specialKey: dark ? "#c586c0" : "#af00db"
    // A register's name in :reg's list: a bright amber, which nothing
    // else there has, so the names are what the eye finds first.
    readonly property color registerName: dark ? "#ffcc33" : "#b45309"
    // A dir's name in Koil's listing, and the path it lists.
    readonly property color directory: dark ? "#6cb6ff" : "#0b62c4"
    // A link to the help (`:h topic` in a text, see HelpLink): the color
    // of a link in the editor.
    readonly property color link: directory
    // The parts of a pattern on the listing's path line (see listing::Span),
    // as VS Code colors a regex's: all of it in the text's color, apart
    // from the dirs before it, and its special characters over that.
    readonly property var patternColors: dark ? {
        pattern: String(text),
        escape: "#d7ba7d",
        class: "#ce9178",
        quantifier: "#dcdcaa",
        group: "#c586c0",
        anchor: "#4ec9b0"
    } : {
        pattern: String(text),
        escape: "#ee0000",
        class: "#a31515",
        quantifier: "#795e26",
        group: "#af00db",
        anchor: "#267f99"
    }

    // A file's colors (see syntax.rs), for each kind of part in the order
    // of SyntaxKind: strings, their escapes, numbers, comments, paths and
    // URLs (which are underlined too). Paths are in the dirs' color, as in
    // the listing. A function, as changeColor is.
    function syntaxColors() {
        return dark ? ["#98c379", "#56b6c2", "#d19a66", "#8b949e", String(directory), String(directory)]
            : ["#3d8b37", "#0184bc", "#986801", "#6e7781", String(directory), String(directory)];
    }
    // Behind a bracket and the one it matches (see Editor's brackets), and
    // around them.
    readonly property color bracketMatch: dark ? "#2effffff" : "#1f000000"
    readonly property color bracketBorder: dark ? "#80ffffff" : "#66000000"

    // A color of `pair`, [dark, light], as the theme is.
    function pick(pair) {
        return pair[dark ? 0 : 1];
    }

    // The color of a kind of change in the confirmations (see
    // ConfirmDialog's keywords): "create", "delete", "rename" (or move) or
    // "copy". A function, as an object of constant colors in a binding
    // (`dark ? { create: "#73c991", … } : { … }`) came out undefined in the
    // compiled app, though qmltestrunner had it.
    function changeColor(kind) {
        return pick({ create: ["#73c991", "#388a34"], delete: ["#f14c4c", "#e51400"],
            rename: ["#e2c08d", "#895503"] }[kind] || ["#4fc1ff", "#0070c1"]);
    }

    // The color of a time in the undo history by how old it is (see
    // listing::age): "today" cyan, "days" blue, "weeks" purple, and paler
    // from there, "months" dim and "years" faint, so the newest stand out.
    // Not the changes' colors, which the lines under each are in.
    function ageColor(age) {
        if (age === "months")
            return String(dim);
        return pick({ today: ["#56b6c2", "#0184bc"], days: ["#6cb6ff", "#0b62c4"],
            weeks: ["#c678dd", "#a626a4"] }[age] || [String(faint), String(faint)]);
    }

    // The color of a kind of part of the command line (see Vim's
    // commandLineParts): "range", "command", "file" (a path, in the dirs'
    // color), "option", a pattern's parts in the path field's colors
    // (patternColors' "escape", "class", "quantifier", "group" and
    // "anchor": a shell command's \% is an "escape" too), and "vim", vim's
    // own in a pattern (\v, \V, \%V), which aren't PCRE2's.
    function commandColor(kind) {
        if (kind === "file")
            return String(directory);
        if (kind !== "pattern" && patternColors[kind])
            return patternColors[kind];
        return pick({ range: ["#d19a66", "#986801"], command: ["#c586c0", "#af00db"],
            vim: ["#569cd6", "#0000ff"] }[kind] || ["#9cdcfe", "#001080"]);
    }

    // The color of a kind of part of what K shows (see info::Kind), like
    // a file manager's and a syntax's: a label, a dir, a link, a size and
    // its unit, a date, each permission (`r` yellow, `w` red, `x` green,
    // as eza has them), and so on. Muted parts are dim, and "plain" ones
    // aren't colored.
    function infoColor(kind) {
        if (kind === "muted")
            return String(dim);
        if (kind === "dir")
            return String(directory);
        if (kind === "error" || kind === "locked")
            return changeColor("delete");
        if (kind === "busy")
            return severityColor("warning");
        return pick({
            label: ["#9cdcfe", "#0451a5"],
            link: ["#56b6c2", "#0184bc"],
            special: ["#e5c07b", "#c18401"],
            size: ["#98c379", "#3d8b37"],
            unit: ["#4ec9b0", "#267f99"],
            number: ["#d19a66", "#986801"],
            date: ["#c678dd", "#a626a4"],
            time: ["#b392f0", "#6f42c1"],
            read: ["#e5c07b", "#c18401"],
            write: ["#e06c75", "#e45649"],
            execute: ["#98c379", "#3d8b37"],
            setId: ["#c678dd", "#a626a4"],
            you: ["#e5c07b", "#c18401"],
            root: ["#e06c75", "#e45649"],
            flag: ["#dcdcaa", "#795e26"]
        }[kind] || [String(text), String(text)]);
    }

    // A terminal's 16 colors, for what a shell command writes (see
    // shell::Style): black, red, green, yellow, blue, magenta, cyan and
    // white, then their bright ones, as One Dark's and One Light's
    // terminals have them, but readable on the editor's background (as
    // gray, for what's dim). A function, as changeColor is.
    function terminalColors() {
        return dark ? ["#3f4451", "#e06c75", "#98c379", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#d7dae0",
            "#7f848e", "#ff7b86", "#b5e890", "#f0d197", "#7ec7ff", "#de8ef0", "#6fd3df", "#ffffff"]
            : ["#383a42", "#e45649", "#50a14f", "#c18401", "#0184bc", "#a626a4", "#0997b3", "#6e7781",
            "#8b949e", "#ca1243", "#3d8b37", "#986801", "#4078f2", "#c74ded", "#0e9aa7", "#a5a5a5"];
    }

    // The color of a misspelled word's squiggle, quieter than those of the
    // warnings and errors, which matter more.
    readonly property color spelling: dark ? "#5f9ea8" : "#4a9aa8"

    // The color of a warning's or an error's squiggle, message and icon.
    function severityColor(severity) {
        return severity === "error" ? changeColor("delete") : pick(["#ff9d3b", "#e07000"]);
    }
}
