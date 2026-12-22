pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// The Settings window (Cmd+,): font, font size, line numbers, syntax
// colors, word wrap, whitespace in the selection, whether brackets close
// themselves, whether new lines are indented, spell checking, theme, whether folders
// come first, the preview pane's width, whether files save themselves,
// when applying asks first, the dir Koil starts in, and the shell :! runs
// commands in; and on
// macOS, the
// shortcut that opens the folder selected in Finder, which System Settings
// changes, the `koil` command, which it installs, and whether :! gets the
// environment read from the user's shell. It
// shows the saved settings, which Koil starts with; changes here are saved
// and apply at once, in every window (app.changeSetting), but the dir only
// at the next start, as :settings's are. The zoom and :set
// change only the settings in use, so they don't show here. Each setting
// has a button that resets it to its default, and Restore Defaults resets
// them all, once the user confirms it. The
// settings scroll past a height (maxListHeight), and the pointer on one's
// name shows what it does (its label's `about`), so the notes under some
// of them are short.
Window {
    id: win

    // main.qml's window: the defaults, the fonts, the shells,
    // changeSetting, the names to skip (findSkips).
    required property var app
    // The saved settings: fontSize, fontFamily, number, relativeNumber,
    // syntax, wrap, visualWhitespace, colorScheme, dirsFirst, findSkip, previewWidth,
    // autoSave, autoPairs, autoIndent, spell, spellCode, spellNames,
    // confirmChanges, startDir, shell, shellEnvironment, shellTerminal,
    // previewer.
    required property var settings
    required property Theme theme
    // main.qml's Document, for the folder picked (a var, so this file needs
    // no `import Koil`).
    required property var document
    // main.qml's System, for a question's list (its search); none in the
    // tests.
    property var system: null

    readonly property real zoom: theme.zoom
    readonly property color textColor: theme.windowText
    readonly property color accent: theme.accent
    readonly property color borderColor: theme.fieldBorder

    readonly property var colorSchemes: [
        { label: qsTr("System"), value: "system" },
        { label: qsTr("Light"), value: "light" },
        { label: qsTr("Dark"), value: "dark" }
    ]
    // When applying the listing's changes (or creating a file) asks first.
    readonly property var confirmModes: [
        { label: qsTr("Always"), value: "always" },
        { label: qsTr("When deleting"), value: "deleting" },
        { label: qsTr("Never"), value: "never" }
    ]
    // Which app Space P tries first on Windows.
    readonly property var previewers: [
        { label: qsTr("Automatic"), value: "auto" },
        { label: qsTr("Peek"), value: "peek" },
        { label: qsTr("QuickLook"), value: "quicklook" }
    ]

    // The shortcut of "Open in Koil", the macOS service (see
    // Document.finderServiceShortcut), read again whenever this window is
    // active, as System Settings changes it.
    property string finderShortcut: ""
    // What's where the `koil` command goes (Document.commandStatus), read
    // again whenever this window is active, and once it's installed or
    // removed (changingCommand until then); and why that failed, if it did.
    property string commandStatus: ""
    property bool changingCommand: false
    property string commandError: ""

    // The dir that names to skip are looked for in, while they are (see
    // suggestSkips), and why none are listed once they were.
    property string skipsIn: ""
    property string skipsError: ""

    // How tall the settings get before they scroll: about half of them at
    // a time, and never past the screen.
    readonly property real maxListHeight: Math.min(Math.round(440 * zoom), Math.max(200, Screen.desktopAvailableHeight - 200))
    readonly property bool scrolls: grid.implicitHeight > maxListHeight
    // Room for the scroll bar, right of the reset buttons.
    readonly property real barRoom: 14 * zoom
    // Asks before Restore Defaults (see askToRestore).
    readonly property ConfirmDialog confirm: confirmDialog
    // The label of the setting whose tip shows (see SettingLabel).
    property var tipSetting: null

    // The top and bottom of the row `label` is in: GridLayout puts the
    // children that show three to a row.
    function rowOf(label) {
        const shown = [];
        for (const child of grid.children) {
            if (child.visible)
                shown.push(child);
        }
        const first = shown.indexOf(label) - shown.indexOf(label) % 3;
        const row = shown.slice(first, first + 3);
        return { top: Math.min(...row.map(c => c.y)), bottom: Math.max(...row.map(c => c.y + c.height)) };
    }
    // Whether `item` is in the settings (not the buttons under them).
    function inGrid(item) {
        for (let i = item; i; i = i.parent) {
            if (i === grid)
                return true;
        }
        return false;
    }

    // Tab scrolls to what it goes to.
    onActiveFocusItemChanged: {
        const item = activeFocusItem;
        if (!item || !inGrid(item))
            return;
        const top = item.mapToItem(grid, 0, 0).y, margin = 8 * zoom;
        if (top - margin < scroller.contentY)
            scroller.scrollTo(top - margin);
        else if (top + item.height + margin > scroller.contentY + scroller.height)
            scroller.scrollTo(top + item.height + margin - scroller.height);
    }

    // What the Command line row says under its button.
    function commandNote() {
        if (commandError)
            return commandError;
        if (commandStatus === "installed")
            return qsTr("Installed: `koil` in a terminal opens Koil.");
        if (commandStatus === "otherKoil")
            return qsTr("`koil` opens another copy of Koil, or one that moved.");
        if (commandStatus === "other")
            return qsTr("`/usr/local/bin/koil` is another program.");
        return qsTr("Lets `koil` in a terminal open Koil.");
    }
    // What the Find skips row says under its field, if anything.
    function skipsNote() {
        return skipsIn ? qsTr("Looking through “%1”…").arg(skipsIn) : skipsError;
    }
    // Find skips' button: looks for the names that finding could skip, in
    // the dir it looks in now (see skips.rs), which showSkips then lists.
    function suggestSkips() {
        // What's typed there is saved as it loses the keys, and left out.
        skipInput.focus = false;
        skipsError = "";
        skipsIn = app.findDir();
        app.findSkips(skipsIn);
    }
    function stopSkips() {
        skipsIn = "";
        app.stopSkips();
    }
    // Lists the names found (a skips::Skips), to pick those that Find skips
    // gets.
    function showSkips(skips) {
        const dir = skipsIn;
        skipsIn = "";
        // Something else was asked meanwhile.
        if (!dir || confirmDialog.opened)
            return;
        if (skips.message || !skips.names.length) {
            skipsError = skips.message
                || qsTr("No name stands out in “%1”. `gsi` in the listing shows which folders have the most in them.").arg(dir);
            return;
        }
        const count = n => n.toLocaleString(Qt.locale(), "f", 0);
        // In columns, but for a name too long for them, as the window is
        // narrow, and what tells whether to skip it under each: that git
        // ignores it, or else where most of it is.
        const nameWidth = Math.max(...skips.names.map(s => s.name.length).filter(length => length <= 16), 0);
        const itemsWidth = Math.max(...skips.names.map(s => count(s.items).length));
        const lines = skips.names.map(s => ({
            text: s.name.padEnd(nameWidth) + "  " + count(s.items).padStart(itemsWidth) + " " + qsTr("items") + "\n"
                + (s.folders === 1 ? qsTr("1 folder") : qsTr("%1 folders").arg(count(s.folders))) + ", "
                + (s.ignored ? qsTr("ignored by git") : qsTr("most in %1").arg(s.biggest)),
            lead: { length: s.name.length, color: theme.directory },
            searchIn: [[0, s.name.length]],
            picked: false
        }));
        confirmDialog.ask(qsTr("Which names should finding skip? In “%1” it goes through %2 files and folders.")
            .arg(dir).arg(count(skips.items)), lines, picked => skipNames(picked.map(i => skips.names[i].name)), null, null,
            { yes: qsTr("Skip"), cancel: true, showRow: true });
    }
    // Adds `names` to those Find skips has.
    function skipNames(names) {
        const had = settings.findSkip.split(",").map(name => name.trim()).filter(name => name);
        app.changeSetting("findSkip", had.concat(names).join(", "));
    }

    // What the Shell environment row says under it: off, the files that
    // the shell :! runs in reads as a login shell (see shell.rs's
    // `command`), by its name.
    function environmentNote() {
        if (settings.shellEnvironment)
            return qsTr("`:!` gets your shell's `PATH`, as in a terminal.");
        const shell = settings.shell || app.systemShell;
        let files = "";
        switch (shell.split("/").pop()) {
        case "zsh":
            files = "`.zshenv`, `.zprofile` and `.zlogin`";
            break;
        case "bash":
            files = "`.bash_profile` (or `.profile`)";
            break;
        case "sh":
        case "dash":
        case "ksh":
            files = "`.profile`";
            break;
        case "fish":
            files = "`config.fish`";
            break;
        }
        const off = files ? qsTr("Off, `:!` reads only %1.").arg(files) : qsTr("Off, `:!` gets the system's `PATH`.");
        return off + " " + qsTr("Turn it on if it can't find a command on your `PATH`, like Homebrew's.");
    }
    // What the Terminal row says under it: what :! shows, on or off (see
    // shell.rs's `open_terminal`).
    function terminalNote() {
        if (settings.shellTerminal)
            return qsTr("`:!` shows colors and progress bars, as in a terminal.");
        return qsTr("Off, `:!` writes to a pipe, where most commands show no colors and no progress bars.");
    }
    // The saved settings' defaults. A function, as an object of constants
    // bound to a property came out undefined in the compiled app (see
    // Theme.changeColor).
    function defaults() {
        return {
            fontFamily: app.defaultFontFamily,
            fontSize: app.defaultFontSize,
            number: true,
            relativeNumber: false,
            syntax: true,
            wrap: false,
            visualWhitespace: true,
            colorScheme: "system",
            dirsFirst: true,
            findSkip: "",
            previewWidth: app.defaultPreviewWidth,
            autoSave: false,
            autoPairs: true,
            autoIndent: true,
            spell: false,
            spellCode: true,
            spellNames: false,
            confirmChanges: "always",
            startDir: "",
            shell: "",
            shellEnvironment: false,
            shellTerminal: true,
            previewer: "auto"
        };
    }
    // Whether the saved setting `key` isn't its default.
    function custom(key) {
        return settings[key] !== defaults()[key];
    }
    // The setting `key` back to its default.
    function reset(key) {
        app.changeSetting(key, defaults()[key]);
    }
    function restoreDefaults() {
        for (const key in defaults())
            reset(key);
    }
    // Restore Defaults: asks first, as nothing brings the settings back.
    function askToRestore() {
        const count = Object.keys(defaults()).filter(key => custom(key)).length;
        confirmDialog.ask((count === 1 ? qsTr("Restore the default of the setting you changed?")
            : qsTr("Restore the defaults of the %1 settings you changed?").arg(count))
            + " " + qsTr("This can't be undone. Your shortcuts stay."), "", () => restoreDefaults(), null, null,
            { yes: qsTr("Restore"), cancel: true });
    }

    // Shows the window, centered near the top of the main window the first
    // time and whenever it was closed. It opens with no field focused or
    // selected (a closed window keeps its focus item, which would get the
    // keys again, and the field its selection).
    function open() {
        if (!visible) {
            x = app.x + Math.round((app.width - width) / 2);
            y = app.y + Math.round(Math.min(80 * zoom, Math.max(0, (app.height - height) / 2)));
            scroller.contentY = 0;
            fontSearch.focus = false;
            fontSearch.deselect();
            fontSizeSetting.unfocus();
            previewWidthSetting.unfocus();
            skipInput.focus = false;
            skipInput.deselect();
            startInput.focus = false;
            startInput.deselect();
            shellInput.focus = false;
            shellInput.deselect();
        }
        show();
        raise();
        requestActivate();
    }

    // Closed with its question open, which wouldn't be asked anew.
    onVisibleChanged: {
        if (visible)
            return;
        confirmDialog.close();
        stopSkips();
        skipsError = "";
    }

    onActiveChanged: {
        if (active && app.macApp) {
            finderShortcut = document.finderServiceShortcut();
            commandStatus = document.commandStatus();
        }
    }

    Connections {
        target: win.document

        function onCommandChanged(error) {
            win.changingCommand = false;
            win.commandError = error;
            win.commandStatus = win.document.commandStatus();
        }
    }

    title: qsTr("Settings")
    flags: Qt.Dialog
    color: theme.window
    // Its size follows the zoom, so it isn't resizable.
    readonly property int fitWidth: Math.ceil(content.implicitWidth + 2 * content.x)
    readonly property int fitHeight: Math.ceil(content.implicitHeight + 2 * content.y)

    width: fitWidth
    height: fitHeight
    minimumWidth: fitWidth
    maximumWidth: fitWidth
    minimumHeight: fitHeight
    maximumHeight: fitHeight

    // Only while this window has the keys: a Shortcut takes its window as
    // active while any of the main window's has them (see
    // ShortcutsWindow.focused).
    Shortcut {
        sequences: [StandardKey.Close]
        enabled: win.activeFocusItem !== null
        onActivated: win.close()
    }
    // Not while the font or shell list, or a question, is open, which Esc
    // closes.
    Shortcut {
        sequence: "Escape"
        enabled: win.activeFocusItem !== null && !fontList.visible && !shellList.visible && !confirmDialog.opened
        onActivated: win.close()
    }

    ConfirmDialog {
        id: confirmDialog

        isMac: win.app.isMac
        theme: win.theme
        system: win.system
        onHelpRequested: topic => win.app.openHelp(topic)
    }

    // A small button with an icon, which Tab reaches.
    component SettingButton: IconButton {
        theme: win.theme
        color: win.textColor
        focusPolicy: Qt.TabFocus
    }

    // Resets one setting; hidden while it has its default value.
    component ResetButton: SettingButton {
        iconPath: "M6 3 L3 6 L6 9 M3 6 H10 A3 3 0 0 1 10 12 H7"
        tip: qsTr("Reset to Default")
        opacity: enabled ? 1 : 0
    }

    // The setting `key`, picked from `options` ({ label, value }).
    component Choice: Segmented {
        id: choice

        required property string key

        theme: win.theme
        current: choice.options.findIndex(o => o.value === win.settings[choice.key])
        onPicked: index => win.app.changeSetting(choice.key, choice.options[index].value)
    }

    // The setting `key`, on or off: files' colors (:set syntax), long lines
    // wrapped (:set wrap), the selection's whitespace shown (:set
    // visualwhitespace), brackets and quotes closed as they're typed (:set
    // autopairs), new lines indented (:set autoindent), the listing's dirs before its files (:set
    // dirsfirst), files saved after each edit (:set autosave), and whether
    // :! gets the environment read from the user's shell.
    component OnOff: Toggle {
        id: onOff

        required property string key

        theme: win.theme
        checked: win.settings[onOff.key]
        onClicked: win.app.changeSetting(onOff.key, !onOff.checked)
    }

    // The setting `key`, on or off, as one of a few beside it, each its
    // own: line numbers' :set number and relativenumber.
    component SettingCheck: Check {
        id: settingCheck

        required property string key

        theme: win.theme
        checked: win.settings[settingCheck.key]
        onClicked: win.app.changeSetting(settingCheck.key, !settingCheck.checked)
    }

    // The number setting `key`, from `min` to `max`, as − value +, where
    // the value can also be typed (a whole number, as it shows: the
    // preview pane's width, dragged, has a tenth of a percent). The
    // buttons go a `step`, to a multiple of it from between two, and are
    // titled `less` and `more`; `unit` follows the value, and `name` is
    // what a screen reader calls the field.
    component NumberSetting: Rectangle {
        id: number

        required property string key
        required property int min
        required property int max
        property int step: 1
        property string less
        property string more
        property string unit
        property string name
        readonly property real value: win.settings[number.key]

        function change(value) {
            win.app.changeSetting(number.key, Math.max(number.min, Math.min(number.max, value)));
        }
        // Not focused nor selected, as the window opens (see open).
        function unfocus() {
            numberInput.focus = false;
            numberInput.deselect();
        }

        implicitWidth: numberRow.implicitWidth + 4 * win.zoom
        implicitHeight: 26 * win.zoom
        radius: 4 * win.zoom
        color: win.theme.field
        border.color: numberInput.activeFocus ? win.accent : win.borderColor

        Row {
            id: numberRow

            anchors.centerIn: parent

            SettingButton {
                iconPath: "M4 8 H12"
                tip: number.less
                enabled: number.value > number.min
                onClicked: number.change(Math.ceil(number.value / number.step) * number.step - number.step)
            }
            TextInput {
                id: numberInput

                width: (number.unit ? 30 : 36) * win.zoom
                height: 22 * win.zoom
                text: Math.round(number.value)
                font.pixelSize: Math.round(13 * win.zoom)
                color: win.textColor
                horizontalAlignment: number.unit ? TextInput.AlignRight : TextInput.AlignHCenter
                verticalAlignment: TextInput.AlignVCenter
                selectByMouse: true
                selectionColor: win.theme.highlight
                selectedTextColor: win.theme.highlightedText
                // Any number it shows, clamped when it's entered.
                validator: IntValidator {
                    bottom: 0
                    top: 999
                }
                Accessible.name: number.name
                onActiveFocusChanged: if (activeFocus) selectAll()
                onEditingFinished: {
                    const value = parseInt(text);
                    if (!isNaN(value))
                        number.change(value);
                    text = Qt.binding(() => Math.round(number.value));
                }
            }
            Label {
                visible: number.unit !== ""
                height: 22 * win.zoom
                rightPadding: 4 * win.zoom
                verticalAlignment: Text.AlignVCenter
                text: number.unit
                font.pixelSize: Math.round(13 * win.zoom)
                color: win.theme.dim
            }
            SettingButton {
                iconPath: "M4 8 H12 M8 4 V12"
                tip: number.more
                enabled: number.value < number.max
                onClicked: number.change(Math.floor(number.value / number.step) * number.step + number.step)
            }
        }
    }

    // Resets the setting `key`.
    component Reset: ResetButton {
        id: reset

        required property string key

        enabled: win.custom(reset.key)
        onClicked: win.reset(reset.key)
    }

    // A setting's name, and in `about`, what it does, which shows with the
    // pointer on the name. Only there: anywhere on the row, a tip showed
    // wherever the pointer rested.
    component SettingLabel: Label {
        id: label

        property string about

        font.pixelSize: Math.round(13 * win.zoom)
        color: win.textColor

        HoverHandler {
            enabled: label.about !== ""
            onHoveredChanged: {
                if (hovered)
                    win.tipSetting = label;
                else if (win.tipSetting === label)
                    win.tipSetting = null;
            }
        }
    }

    ColumnLayout {
        id: content

        x: 20 * win.zoom
        y: 16 * win.zoom
        spacing: 16 * win.zoom

        // The settings, which scroll past maxListHeight.
        WheelFlickable {
            id: scroller

            Layout.preferredWidth: grid.implicitWidth + (win.scrolls ? win.barRoom : 0)
            Layout.preferredHeight: Math.min(grid.implicitHeight, win.maxListHeight)
            contentWidth: width
            contentHeight: grid.implicitHeight
            wheelStep: 60 * win.zoom
            // The tip would stay where its setting was.
            onContentYChanged: win.tipSetting = null

            // Under the setting's row, or over it if there's no room in
            // view.
            Tip {
                // The setting's label, kept as the tip fades out, which
                // emptied it where the grid starts.
                property var at: null
                Binding on at {
                    when: win.tipSetting !== null
                    value: win.tipSetting
                    restoreMode: Binding.RestoreNone
                }
                readonly property var row: at ? win.rowOf(at) : null
                readonly property real below: row ? row.bottom + 4 * win.zoom : 0

                parent: grid
                theme: win.theme
                wrapWidth: 340 * win.zoom
                closePolicy: Popup.NoAutoClose
                visible: win.tipSetting !== null
                text: at ? at.about : ""
                x: at ? at.x : 0
                y: !row ? 0 : below + height <= scroller.contentY + scroller.height ? below
                    : row.top - height - 4 * win.zoom
            }

            GridLayout {
                id: grid

                columns: 3
                columnSpacing: 12 * win.zoom
                rowSpacing: 10 * win.zoom

                SettingLabel {
                    text: qsTr("Font")
                    about: qsTr("The editor's font. Only monospaced fonts are listed, as Koil lines text up in columns. Type in the field to search them. `:set guifont` changes it until Koil quits.")
                }
                // The installed monospaced fonts, each shown in itself. Typing in
                // the field searches them (for every word, in any case); Up/Down
                // and Return pick one, and Esc goes back to the font in use.
                Rectangle {
                    id: fontPicker

                    // The fonts in the list, and the one Return picks.
                    property var matches: []
                    property int highlighted: -1
                    // Whether the field holds a search rather than the font in use.
                    property bool searching: false

                    function showList() {
                        win.app.loadFontFamilies();
                        matches = win.app.fontFamilies;
                        highlighted = matches.indexOf(win.settings.fontFamily);
                        fontList.open();
                        fontList.view.positionViewAtIndex(Math.max(0, highlighted), ListView.Center);
                    }
                    function search(query) {
                        win.app.loadFontFamilies();
                        const words = query.toLowerCase().split(/\s+/).filter(w => w);
                        matches = win.app.fontFamilies.filter(f => words.every(w => f.toLowerCase().includes(w)));
                        highlighted = matches.length ? 0 : -1;
                        searching = true;
                        fontList.open();
                        fontList.view.positionViewAtBeginning();
                    }
                    function move(step) {
                        if (!fontList.visible) {
                            showList();
                        } else if (matches.length) {
                            highlighted = Math.max(0, Math.min(matches.length - 1, highlighted + step));
                            fontList.view.positionViewAtIndex(highlighted, ListView.Contain);
                        }
                    }
                    // Return: picks the highlighted font, or shows the list.
                    function accept() {
                        if (fontList.visible)
                            finish(matches[highlighted]);
                        else
                            showList();
                    }
                    // Closes the list, after picking `family` if given.
                    function finish(family) {
                        if (family)
                            win.app.changeSetting("fontFamily", family);
                        fontList.close();
                    }

                    Layout.fillWidth: true
                    implicitWidth: 180 * win.zoom
                    implicitHeight: 26 * win.zoom
                    radius: 4 * win.zoom
                    color: win.theme.field
                    border.color: fontSearch.activeFocus ? win.accent : win.borderColor

                    TextInput {
                        id: fontSearch

                        x: 8 * win.zoom
                        width: parent.width - x - fontButton.width - 2 * win.zoom
                        height: parent.height
                        clip: true
                        text: win.settings.fontFamily
                        font.family: fontPicker.searching ? Application.font.family : win.settings.fontFamily
                        font.pixelSize: Math.round(13 * win.zoom)
                        color: win.textColor
                        verticalAlignment: TextInput.AlignVCenter
                        selectByMouse: true
                        selectionColor: win.theme.highlight
                        selectedTextColor: win.theme.highlightedText
                        Accessible.name: qsTr("Font")

                        // Selects the whole name with the cursor at its start, so
                        // the field shows the start of a long one.
                        function selectFromStart() {
                            select(text.length, 0);
                        }

                        onTextEdited: fontPicker.search(text)
                        // Setting the text puts the cursor at its end, which the
                        // field scrolls to; a long name shows its start instead.
                        // (An edit always changes the text, so this skips typing.)
                        onTextChanged: {
                            if (!fontPicker.searching && text === win.settings.fontFamily)
                                cursorPosition = 0;
                        }
                        Component.onCompleted: cursorPosition = 0
                        onActiveFocusChanged: {
                            if (activeFocus)
                                fontSearch.selectFromStart();
                            else
                                fontPicker.finish();
                        }
                        Keys.onUpPressed: fontPicker.move(-1)
                        Keys.onDownPressed: fontPicker.move(1)
                        Keys.onReturnPressed: fontPicker.accept()
                        Keys.onEnterPressed: fontPicker.accept()
                        // Without the list, Esc closes the window.

                        // A click (not one in a search) shows the list and selects
                        // the name, so typing replaces it.
                        TapHandler {
                            onTapped: {
                                if (!fontList.visible) {
                                    fontPicker.showList();
                                    fontSearch.selectFromStart();
                                }
                            }
                        }

                        Text {
                            anchors.fill: parent
                            visible: fontPicker.searching && !fontSearch.text
                            text: qsTr("Search fonts")
                            font: fontSearch.font
                            color: win.textColor
                            opacity: 0.5
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                    SettingButton {
                        id: fontButton

                        anchors.right: parent.right
                        anchors.rightMargin: 2 * win.zoom
                        anchors.verticalCenter: parent.verticalCenter
                        iconPath: "M5 6.5 L8 9.5 L11 6.5"
                        tip: qsTr("Show Fonts")
                        onClicked: {
                            if (fontList.visible) {
                                fontPicker.finish();
                            } else {
                                fontSearch.forceActiveFocus();
                                fontPicker.showList();
                            }
                        }
                    }

                    DropList {
                        id: fontList

                        theme: win.theme
                        field: fontPicker
                        model: fontPicker.matches
                        emptyText: qsTr("No matching fonts")
                        onClosed: {
                            fontPicker.searching = false;
                            fontSearch.text = Qt.binding(() => win.settings.fontFamily);
                        }

                        delegate: DropOption {
                            id: fontOption

                            required property string modelData
                            required property int index

                            theme: win.theme
                            lit: fontPicker.highlighted === index
                            Accessible.name: modelData
                            onHoveredChanged: if (hovered) fontPicker.highlighted = index
                            onClicked: fontPicker.finish(modelData)

                            contentItem: Text {
                                leftPadding: 4 * win.zoom
                                rightPadding: 4 * win.zoom
                                text: fontOption.modelData
                                font.family: fontOption.modelData
                                font.pixelSize: Math.round(13 * win.zoom)
                                color: fontOption.lit ? win.theme.highlightedText : win.textColor
                                verticalAlignment: Text.AlignVCenter
                                elide: Text.ElideRight
                            }
                        }
                    }
                }
                Reset {
                    key: "fontFamily"
                }

                SettingLabel {
                    text: qsTr("Font size")
                    about: qsTr("The size of the editor's text, which everything else in Koil follows. View > Zoom In and Zoom Out, and `:set fontsize`, change it until Koil quits, and Actual Size goes back to this.")
                }
                NumberSetting {
                    id: fontSizeSetting

                    key: "fontSize"
                    min: win.app.minFontSize
                    max: win.app.maxFontSize
                    less: qsTr("Smaller")
                    more: qsTr("Larger")
                    name: qsTr("Font size")
                }
                Reset {
                    key: "fontSize"
                }

                SettingLabel {
                    text: qsTr("Line numbers")
                    about: qsTr("Numbers before the lines. Absolute numbers them from the top, and Relative counts from the cursor's line; with both, the cursor's line has its own number, and the others count from it. `:set number` and `:set relativenumber` change them until Koil quits.")
                }
                Row {
                    spacing: 16 * win.zoom

                    SettingCheck {
                        key: "number"
                        text: qsTr("Absolute")
                        Accessible.name: qsTr("Absolute line numbers")
                    }
                    SettingCheck {
                        key: "relativeNumber"
                        text: qsTr("Relative")
                        Accessible.name: qsTr("Relative line numbers")
                    }
                }
                ResetButton {
                    enabled: win.custom("number") || win.custom("relativeNumber")
                    onClicked: {
                        win.reset("number");
                        win.reset("relativeNumber");
                    }
                }

                SettingLabel {
                    text: qsTr("Syntax colors")
                    about: qsTr("Colors the strings, numbers, comments, URLs and paths of files and the scratchpad, whatever their language. `:syntax off` turns it off until Koil quits.")
                }
                OnOff {
                    key: "syntax"
                }
                Reset {
                    key: "syntax"
                }

                SettingLabel {
                    text: qsTr("Word wrap")
                    about: qsTr("Long lines go on in rows under them, rather than past the window's edge. View > Word Wrap and `:set wrap` change it until Koil quits.")
                }
                OnOff {
                    key: "wrap"
                }
                Reset {
                    key: "wrap"
                }

                SettingLabel {
                    text: qsTr("Whitespace in selection")
                    about: qsTr("In visual mode, the selection shows its spaces as `·`, its tabs as `→` and its line breaks as `¬`. `:set visualwhitespace` changes it until Koil quits.")
                }
                OnOff {
                    key: "visualWhitespace"
                }
                Reset {
                    key: "visualWhitespace"
                }

                SettingLabel {
                    text: qsTr("Close brackets")
                    about: qsTr("Typing `(`, `[`, `{` or a quote puts in what closes it, where it isn't in the way. Typing that steps over it, Backspace between the two deletes both, and Enter in `{}` opens a line between. In the listing, brackets only. `:set autopairs` changes it until Koil quits.")
                }
                OnOff {
                    key: "autoPairs"
                }
                Reset {
                    key: "autoPairs"
                }

                SettingLabel {
                    text: qsTr("Auto-indent")
                    about: qsTr("A line started with Enter, `o` or `O` has the indent of the one above it, or a level more after an open bracket or Python's `:`. Backspace takes a level away, and it goes if you type nothing. `:set autoindent` changes it until Koil quits.")
                }
                OnOff {
                    key: "autoIndent"
                }
                Reset {
                    key: "autoIndent"
                }

                SettingLabel {
                    text: qsTr("Check spelling")
                    about: qsTr("Underlines the misspelled words of text and of code's comments, in English. Code has its names and strings checked too, a name by its parts (`work_with`, `workWith`), and Files the names in the listing. `z=` lists what a word could be, `zg` saves it as right, and `zj` goes to the next one. `:set spell`, `spellcode` and `spellnames` change them until Koil quits.")
                }
                Row {
                    spacing: 16 * win.zoom

                    OnOff {
                        key: "spell"
                        Accessible.name: qsTr("Check spelling")
                    }
                    SettingCheck {
                        key: "spellCode"
                        enabled: win.settings.spell
                        opacity: enabled ? 1 : 0.5
                        text: qsTr("Code")
                        Accessible.name: qsTr("Check the spelling of code")
                    }
                    SettingCheck {
                        key: "spellNames"
                        enabled: win.settings.spell
                        opacity: enabled ? 1 : 0.5
                        text: qsTr("Files")
                        Accessible.name: qsTr("Check the spelling of file names")
                    }
                }
                ResetButton {
                    enabled: ["spell", "spellCode", "spellNames"].some(key => win.custom(key))
                    onClicked: ["spell", "spellCode", "spellNames"].forEach(key => win.reset(key))
                }

                SettingLabel {
                    text: qsTr("Theme")
                    about: qsTr("Light or dark, or as the system is. `:set theme` changes it until Koil quits.")
                }
                Choice {
                    key: "colorScheme"
                    options: win.colorSchemes
                }
                Reset {
                    key: "colorScheme"
                }

                SettingLabel {
                    text: qsTr("Folders first")
                    about: qsTr("Lists folders before files; off, they're sorted together. `:set dirsfirst` changes it until Koil quits.")
                }
                OnOff {
                    key: "dirsFirst"
                }
                Reset {
                    key: "dirsFirst"
                }

                SettingLabel {
                    text: qsTr("Find skips")
                    about: qsTr("The folders and files that finding by words (`Space f`) leaves out, with what's in them: their whole names, between commas, where a `*` is any text. One you look for by its name is found all the same. The button lists names worth skipping, by how much is in their folders, in the folder Koil shows: those git ignores, and those several folders have. `:set findskip` changes it until Koil quits.")
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitWidth: 180 * win.zoom
                    implicitHeight: 26 * win.zoom
                    radius: 4 * win.zoom
                    color: win.theme.field
                    border.color: skipInput.activeFocus ? win.accent : win.borderColor

                    TextInput {
                        id: skipInput

                        x: 8 * win.zoom
                        width: parent.width - x - skipsButton.width - 4 * win.zoom
                        height: parent.height
                        clip: true
                        text: win.settings.findSkip
                        font.pixelSize: Math.round(13 * win.zoom)
                        color: win.textColor
                        verticalAlignment: TextInput.AlignVCenter
                        selectByMouse: true
                        selectionColor: win.theme.highlight
                        selectedTextColor: win.theme.highlightedText
                        Accessible.name: qsTr("Find skips")
                        onEditingFinished: {
                            win.app.changeSetting("findSkip", text.trim());
                            text = Qt.binding(() => win.settings.findSkip);
                        }

                        Text {
                            anchors.fill: parent
                            visible: !skipInput.text
                            text: qsTr("node_modules, backups")
                            font: skipInput.font
                            color: win.textColor
                            opacity: 0.5
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                    SettingButton {
                        id: skipsButton

                        anchors.right: parent.right
                        anchors.rightMargin: 2 * win.zoom
                        anchors.verticalCenter: parent.verticalCenter
                        iconPath: "M2 4 H14 M2 8 H6.5 M2 12 H6 M13 9.75 A2.5 2.5 0 1 0 8 9.75 A2.5 2.5 0 1 0 13 9.75 Z M12.3 11.6 L14.3 13.6"
                        tip: qsTr("Suggest Names to Skip")
                        enabled: !win.skipsIn
                        onClicked: win.suggestSkips()
                    }
                }
                Reset {
                    key: "findSkip"
                }

                Item {
                    visible: win.skipsNote() !== ""
                }
                CodeLabel {
                    visible: win.skipsNote() !== ""
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.topMargin: -4 * win.zoom
                    theme: win.theme
                    markup: win.skipsNote()
                    font.pixelSize: Math.round(12 * win.zoom)
                    color: win.textColor
                    opacity: 0.6
                }
                Item {
                    visible: win.skipsNote() !== ""
                }

                // Not on the web, which has no preview pane.
                SettingLabel {
                    visible: !win.app.web
                    text: qsTr("Preview width")
                    about: qsTr("How much of the window's width the preview pane takes (`Space p`). Dragging its edge changes it here too, and double-clicking the edge puts it back. `:set previewwidth` changes it until Koil quits.")
                }
                NumberSetting {
                    id: previewWidthSetting

                    visible: !win.app.web
                    key: "previewWidth"
                    min: win.app.minPreviewWidth
                    max: win.app.maxPreviewWidth
                    step: 5
                    less: qsTr("Narrower")
                    more: qsTr("Wider")
                    unit: "%"
                    name: qsTr("Preview width")
                }
                Reset {
                    visible: !win.app.web
                    key: "previewWidth"
                }

                // Only on Windows, where it's one of two other apps.
                SettingLabel {
                    visible: win.app.hasPreviewer
                    text: qsTr("Quick Look app")
                    about: qsTr("The app `Space P` shows an entry in, if it's installed, else the other one. Automatic is QuickLook if it's running, else PowerToys' Peek if it's enabled and PowerToys is running, else QuickLook. QuickLook follows the cursor, and Peek takes the keys. `:set previewer` changes it until Koil quits.")
                }
                Choice {
                    visible: win.app.hasPreviewer
                    key: "previewer"
                    options: win.previewers
                }
                Reset {
                    visible: win.app.hasPreviewer
                    key: "previewer"
                }

                SettingLabel {
                    text: qsTr("Autosave")
                    about: qsTr("Saves the file you're editing a second after each change out of insert mode, and when you leave it, quit, switch apps or run a shell command. The listing and the scratchpad aren't saved. `:set autosave` changes it until Koil quits.")
                }
                OnOff {
                    key: "autoSave"
                }
                Reset {
                    key: "autoSave"
                }

                SettingLabel {
                    text: qsTr("Ask before applying")
                    about: qsTr("Whether applying the listing's changes (`Space Space`, or `ZZ`, which then quits) lists them for you to confirm first: always, only when something would be deleted, or never. `Space a` and `:confirm q` always ask. `:set confirm` changes it until Koil quits.")
                }
                Choice {
                    key: "confirmChanges"
                    options: win.confirmModes
                }
                Reset {
                    key: "confirmChanges"
                }

                SettingLabel {
                    text: qsTr("Start in")
                    about: qsTr("The folder Koil lists when it's opened without one, written as in the path field (a pattern works too). Empty for your home folder. Used from the next start. Only `:settings startdir` changes it, as there's no `:set` for what's read only at start.")
                }
                // The dir (or pattern) Koil lists when it's opened with no path,
                // written as in the path field (from the home dir), or picked.
                // Empty for the home dir. Saved for the next start, not opened.
                Rectangle {
                    Layout.fillWidth: true
                    implicitWidth: 180 * win.zoom
                    implicitHeight: 26 * win.zoom
                    radius: 4 * win.zoom
                    color: win.theme.field
                    border.color: startInput.activeFocus ? win.accent : win.borderColor

                    TextInput {
                        id: startInput

                        x: 8 * win.zoom
                        width: parent.width - x - (folderButton.visible ? folderButton.width : 6 * win.zoom) - 2 * win.zoom
                        height: parent.height
                        clip: true
                        text: win.settings.startDir
                        font.pixelSize: Math.round(13 * win.zoom)
                        color: win.textColor
                        verticalAlignment: TextInput.AlignVCenter
                        selectByMouse: true
                        selectionColor: win.theme.highlight
                        selectedTextColor: win.theme.highlightedText
                        Accessible.name: qsTr("Start in")
                        onEditingFinished: {
                            win.app.changeSetting("startDir", text.trim());
                            text = Qt.binding(() => win.settings.startDir);
                        }

                        // The home dir, as Koil shows it.
                        Text {
                            anchors.fill: parent
                            visible: !startInput.text
                            text: "~"
                            font: startInput.font
                            color: win.textColor
                            opacity: 0.5
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                    SettingButton {
                        id: folderButton

                        anchors.right: parent.right
                        anchors.rightMargin: 2 * win.zoom
                        anchors.verticalCenter: parent.verticalCenter
                        iconPath: "M2 4.5 Q2 3.5 3 3.5 H6 L7.5 5 H13 Q14 5 14 6 V12 Q14 13 13 13 H3 Q2 13 2 12 Z"
                        tip: qsTr("Choose Folder")
                        // Not in a browser, whose picker gives no paths
                        // (see main.qml's openFile): the path is typed.
                        visible: !win.app.web
                        onClicked: folderPicker.open()
                    }

                    PathDialog {
                        id: folderPicker

                        mode: "folder"
                        onPicked: chosen => win.app.changeSetting("startDir",
                            win.document.shownPath(win.document.urlToPath(chosen)))
                    }
                }
                Reset {
                    key: "startDir"
                }

                // Not in the web version: a browser runs no shell.
                SettingLabel {
                    visible: !win.app.web
                    text: qsTr("Shell")
                    about: qsTr("The shell `:!` runs commands in: a path, or a name on the `PATH`. Empty for the system's, which shows dimmed. The button lists those installed. `:set shell` changes it until Koil quits.")
                }
                // The shell :! runs commands in: a path, or a name on the PATH,
                // or one of those installed, which the button lists. Empty for
                // the system's, which shows dimmed.
                Rectangle {
                    id: shellPicker

                    visible: !win.app.web
                    // The shells installed: { name, path }.
                    property var shells: []

                    Layout.fillWidth: true
                    implicitWidth: 180 * win.zoom
                    implicitHeight: 26 * win.zoom
                    radius: 4 * win.zoom
                    color: win.theme.field
                    border.color: shellInput.activeFocus ? win.accent : win.borderColor

                    TextInput {
                        id: shellInput

                        x: 8 * win.zoom
                        width: parent.width - x - shellButton.width - 2 * win.zoom
                        height: parent.height
                        clip: true
                        text: win.settings.shell
                        font.pixelSize: Math.round(13 * win.zoom)
                        color: win.textColor
                        verticalAlignment: TextInput.AlignVCenter
                        selectByMouse: true
                        selectionColor: win.theme.highlight
                        selectedTextColor: win.theme.highlightedText
                        Accessible.name: qsTr("Shell")
                        onEditingFinished: {
                            win.app.changeSetting("shell", text.trim());
                            text = Qt.binding(() => win.settings.shell);
                        }

                        Text {
                            anchors.fill: parent
                            visible: !shellInput.text
                            text: win.app.systemShell
                            font: shellInput.font
                            color: win.textColor
                            opacity: 0.5
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideMiddle
                        }
                    }
                    SettingButton {
                        id: shellButton

                        anchors.right: parent.right
                        anchors.rightMargin: 2 * win.zoom
                        anchors.verticalCenter: parent.verticalCenter
                        iconPath: "M5 6.5 L8 9.5 L11 6.5"
                        tip: qsTr("Show Shells")
                        onClicked: shellList.visible ? shellList.close() : shellList.open()
                    }

                    DropList {
                        id: shellList

                        theme: win.theme
                        field: shellPicker
                        model: shellPicker.shells
                        emptyText: qsTr("No shells found")
                        onAboutToShow: shellPicker.shells = win.app.shellChoices()

                        delegate: DropOption {
                            id: shellOption

                            required property var modelData

                            theme: win.theme
                            Accessible.name: modelData.name
                            onClicked: {
                                win.app.changeSetting("shell", modelData.path);
                                shellList.close();
                            }

                            // Its name, then where it is, dimmed.
                            contentItem: Text {
                                leftPadding: 4 * win.zoom
                                rightPadding: 4 * win.zoom
                                text: shellOption.modelData.name + "&nbsp;&nbsp;<font color=\"" + (shellOption.lit
                                    ? win.theme.highlightedText : win.theme.dim) + "\">"
                                    + shellOption.modelData.path.replace(/&/g, "&amp;").replace(/</g, "&lt;")
                                    + "</font>"
                                textFormat: Text.StyledText
                                font.pixelSize: Math.round(13 * win.zoom)
                                color: shellOption.lit ? win.theme.highlightedText : win.textColor
                                verticalAlignment: Text.AlignVCenter
                                elide: Text.ElideRight
                            }
                        }
                    }
                }
                Reset {
                    visible: !win.app.web
                    key: "shell"
                }

                SettingLabel {
                    text: qsTr("Shortcuts")
                    about: qsTr("Keys of yours, like `Space c` or `gc`, which run keys of yours as a macro does, in normal mode, visual mode or both. `Space q` lists them, and Koil's own.")
                }
                // The user's (see ShortcutsWindow), which Restore Defaults
                // leaves alone, and how many there are.
                Row {
                    spacing: 10 * win.zoom

                    TextButton {
                        theme: win.theme
                        text: qsTr("Edit Shortcuts…")
                        onClicked: win.app.openShortcuts()
                    }
                    SettingLabel {
                        anchors.verticalCenter: parent.verticalCenter
                        text: win.app.shortcuts.length === 0 ? qsTr("None yet")
                            : win.app.shortcuts.length === 1 ? qsTr("1 shortcut")
                            : qsTr("%1 shortcuts").arg(win.app.shortcuts.length)
                    }
                }
                Item {}

                Item {}
                CodeLabel {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.topMargin: -4 * win.zoom
                    theme: win.theme
                    markup: qsTr("`Space q` lists them: see `:h shortcuts`.")
                    links: true
                    font.pixelSize: Math.round(12 * win.zoom)
                    color: win.textColor
                    opacity: 0.6
                    onHelpRequested: topic => win.app.openHelp(topic)
                }
                Item {}

                SettingLabel {
                    visible: win.app.macApp
                    text: qsTr("Open from Finder")
                    about: qsTr("Opens the folder selected in Finder here, even if Koil isn't open; it's also in a folder's right-click menu, under Services. In System Settings' Keyboard Shortcuts, it's under Services > Files and Folders.")
                }
                // "Open in Koil", the service on what's selected in Finder (a
                // folder, or a file's), whose shortcut macOS handles, launching
                // Koil if it isn't running. System Settings changes it, as it
                // can't be set from here. No link goes to Keyboard Shortcuts'
                // Services: Spotlight is the row under it (?Shortcuts lands on
                // Modifier Keys, the last row, and ?Services opens nothing).
                Row {
                    visible: win.app.macApp
                    spacing: 8 * win.zoom

                    Rectangle {
                        width: Math.max(70 * win.zoom, finderShortcutText.implicitWidth + 20 * win.zoom)
                        height: 26 * win.zoom
                        radius: 4 * win.zoom
                        color: win.theme.field
                        border.color: win.borderColor

                        Text {
                            id: finderShortcutText

                            anchors.centerIn: parent
                            text: win.finderShortcut || qsTr("None")
                            Accessible.role: Accessible.StaticText
                            Accessible.name: text
                            font.pixelSize: Math.round(13 * win.zoom)
                            color: win.textColor
                            opacity: win.finderShortcut ? 1 : 0.5
                        }
                    }
                    TextButton {
                        theme: win.theme
                        text: qsTr("Change in System Settings…")
                        onClicked: Qt.openUrlExternally("x-apple.systempreferences:com.apple.Keyboard-Settings.extension?Spotlight")
                    }
                }
                Item {
                    visible: win.app.macApp
                }

                Item {
                    visible: win.app.macApp
                }
                CodeLabel {
                    visible: win.app.macApp
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.topMargin: -4 * win.zoom
                    theme: win.theme
                    markup: qsTr("Opens the folder selected in Finder in Koil.")
                    font.pixelSize: Math.round(12 * win.zoom)
                    color: win.textColor
                    opacity: 0.6
                }
                Item {
                    visible: win.app.macApp
                }

                SettingLabel {
                    visible: win.app.macApp
                    text: qsTr("Command line")
                    about: qsTr("Puts `koil` in `/usr/local/bin`, so that typed in a terminal, it opens Koil (`koil --help` says how). macOS asks for your password.")
                }
                // The `koil` command (see install.rs), a script in
                // /usr/local/bin that runs this Koil, which macOS asks an
                // admin's password to put there or take away.
                TextButton {
                    theme: win.theme
                    visible: win.app.macApp
                    enabled: !win.changingCommand
                    text: win.commandStatus === "installed" ? qsTr("Remove “koil” Command")
                        : win.commandStatus === "missing" ? qsTr("Install “koil” Command") : qsTr("Replace “koil” Command")
                    onClicked: {
                        win.changingCommand = true;
                        win.commandError = "";
                        win.document.changeCommand(win.commandStatus === "installed");
                    }
                }
                Item {
                    visible: win.app.macApp
                }

                Item {
                    visible: win.app.macApp
                }
                CodeLabel {
                    visible: win.app.macApp
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.topMargin: -4 * win.zoom
                    theme: win.theme
                    markup: win.commandNote()
                    font.pixelSize: Math.round(12 * win.zoom)
                    color: win.commandError ? win.theme.error : win.textColor
                    opacity: win.commandError ? 1 : 0.6
                }
                Item {
                    visible: win.app.macApp
                }

                SettingLabel {
                    visible: win.app.macApp
                    text: qsTr("Shell environment")
                    about: qsTr("Shell commands (`:!`) get the `PATH` and other variables your shell has in a terminal, `.zshrc`'s too, read once as Koil opens (which runs your shell): an app opened from Finder has only the system's `PATH`. Off, they run in a login shell, which reads only the profile (`.zprofile`, not `.zshrc`): turn it on if a command your terminal finds isn't found, like Homebrew's. `:set shellenv` changes it until Koil quits.")
                }
                // Whether :! gets the environment read from the user's shell
                // (see shell.rs's `environment`), only on macOS, where an app
                // opened from Finder has only the system's PATH.
                OnOff {
                    visible: win.app.macApp
                    key: "shellEnvironment"
                }
                Reset {
                    visible: win.app.macApp
                    key: "shellEnvironment"
                }

                Item {
                    visible: win.app.macApp
                }
                CodeLabel {
                    visible: win.app.macApp
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.topMargin: -4 * win.zoom
                    theme: win.theme
                    markup: win.environmentNote()
                    font.pixelSize: Math.round(12 * win.zoom)
                    color: win.textColor
                    opacity: 0.6
                }
                Item {
                    visible: win.app.macApp
                }

                SettingLabel {
                    visible: win.app.hasShellTerminal
                    text: qsTr("Terminal")
                    about: qsTr("Shell commands (`:!`) run as in a terminal app: in color, with progress bars, and a line at a time. Off, most show no colors or progress, and some write in bursts. Filters and `:_!` always use a pipe. `:set guipty` changes it until Koil quits.")
                }
                // Whether :! commands write to a terminal of Koil's (see
                // shell.rs's `open_terminal`), but on Windows.
                OnOff {
                    visible: win.app.hasShellTerminal
                    key: "shellTerminal"
                }
                Reset {
                    visible: win.app.hasShellTerminal
                    key: "shellTerminal"
                }

                Item {
                    visible: win.app.hasShellTerminal
                }
                CodeLabel {
                    visible: win.app.hasShellTerminal
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Layout.topMargin: -4 * win.zoom
                    theme: win.theme
                    markup: win.terminalNote()
                    font.pixelSize: Math.round(12 * win.zoom)
                    color: win.textColor
                    opacity: 0.6
                }
                Item {
                    visible: win.app.hasShellTerminal
                }
            }
        }

        // Where the help says more, in a window of its own (main.qml's
        // openHelp), as this one has no `:`.
        RowLayout {
            Layout.fillWidth: true
            spacing: 12 * win.zoom

            CodeLabel {
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                theme: win.theme
                markup: qsTr("`:set` changes most of these until Koil quits: see `:h set`.")
                links: true
                font.pixelSize: Math.round(12 * win.zoom)
                color: win.textColor
                opacity: 0.6
                onHelpRequested: topic => win.app.openHelp(topic)
            }
            TextButton {
                theme: win.theme
                text: qsTr("Restore Defaults")
                enabled: Object.keys(win.defaults()).some(key => win.custom(key))
                onClicked: win.askToRestore()
            }
        }
    }
}
