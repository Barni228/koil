#pragma once

#include <QtCore/QByteArray>
#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtCore/QStringList>

#include <cstdint>
#include <functional>

class QImage;
class QQmlApplicationEngine;
class QSize;

// Work on a thread of Rust's (see work.rs).
struct Work;

// On macOS, Qt titles the PreferencesRole menu item "Preferences...".
// Rename it to "Settings…" to match current macOS conventions.
void useSettingsMenuTitle();

// Adds the Nerd Font Koil ships (`data`, the font file), the editor's default
// font, and lets the icons in Koil's listing (Nerd Font icons, in a Private
// Use Area) show in fonts that don't have them, like Menlo: it becomes the
// fallback for them. The fallback needs Qt 6.8.
void useNerdFont(const QByteArray& data);

// The family of the font useNerdFont added, as Qt names it.
QString nerdFontFamily();

// The windows' icon, from a PNG file (`png`). On macOS, also the Dock's.
void useWindowIcon(const QByteArray& png);

// Has Cmd+Backspace in every text field (a TextInput) delete back to its
// start, or the selection, as in macOS's own: Qt reads Cmd as Ctrl there,
// and a TextInput's Ctrl+Backspace deletes a word. Nothing elsewhere.
void useLineDeleteKey();

// Keeps Ctrl+Alt and a letter or digit from every text field (a TextInput)
// on Windows, which gives such a key its own character as its text (a
// letter uppercase): the field typed it, as if it were AltGr's, which
// comes with Ctrl and Alt too, but types another. Vim tells the two apart
// itself (see tokenFor in Vim.qml). Nothing elsewhere.
void dropCtrlAltLetters();

// Keeps a click on a popup window (a Popup.Window: Settings' font and
// shell lists, the Shortcuts window's macros) from the items of the window
// it's in, under it. While one is open, Qt has its window grab the mouse,
// so on Windows that window gets the clicks, and Qt hands each to the
// popup, then to the window if the popup didn't take it. In Qt 6.10
// (Windows'), a popup window never takes a press (QTBUG-141362, fixed in
// 6.11), so an item under a row took the press from it: a click on a
// shell opened the `:h shortcuts` link under the list, and picked nothing.
// Qt 6.11 still passes on a press on a popup's padding.
void keepPopupClicks();

// On Windows, which asks each program before it shuts down or signs out,
// and Qt tells no window: has it wait while a window of Koil's has unsaved
// changes, or an apply runs, and ask about them, as quitting does
// (main.qml's keepsSession and quitKoil). Nothing elsewhere: macOS closes
// the windows, which ask.
void askBeforeSessionEnds();

// Opens another of Koil's windows, main.qml (at `url`), loaded by the
// engine that loaded `window` (one of them), with `startWith` set to
// `start` (what it shows, which mustn't be empty): as big as `window`, and
// a title bar lower and to the right of it, as macOS cascades a document's
// windows, or at the screen's top left if that would leave it.
void openWindow(QObject* window, const QString& url, const QString& start);

// Listens on the local socket `name` (only the user's) for the requests
// of Koil's command line (see instance.rs): each a line of JSON (a
// cli::Start), which opens in a new window (main.qml, at `url`, loaded by
// `engine`), or with `existing`, in the window used last (see
// takeRequests), if there's one (its takeRequest). The command line is
// answered at once, or with `wait`, as the window closes (see
// answerRequest). With `serve` (a Koil started for a request, with no
// window), it quits if none has come in a while. False if it can't
// listen. Not on the web.
bool listenForRequests(QQmlApplicationEngine& engine, const QString& name, const QString& url, bool serve);

// Has `window` (one of Koil's) take the requests for the window used last.
void takeRequests(QObject* window);

// Answers the request `id` (a window's `request`) with `reply`, JSON, and
// lets its command line go.
void answerRequest(int id, const QString& reply);

// Deletes `window` (one of Koil's) once it's closed, with all it has: the
// engine keeps a closed window, its timers running, until it goes itself.
void deleteWhenClosed(QObject* window);

// Marks `window` (one of Koil's) as having unsaved changes or not, which
// macOS shows as a dot in its close button. Nothing elsewhere.
void setUnsaved(QObject* window, bool unsaved);

// Calls `method(argument)` on every other open window with the same
// objectName as `window` (Koil's), now.
void callWindows(QObject* window, const QString& method, const QString& argument);

// Has `document` (a Document), rather than the one before, emit
// fileOpened(path) for each file the system asks the app to open: what
// Finder's Open With does on macOS, rather than giving the path on the
// command line (also to an app already running).
void watchFileOpens(QObject* document);

// Has `document` (a Document), rather than the one before, emit
// folderRequested(path, file) for each request of "Open in Koil", the macOS service Info.plist declares, which
// macOS shows in Finder for what's selected (its right-click menu's
// Services, and the Services menu), and whose shortcut it handles
// (launching Koil first if it isn't running): with the first file, and
// whether it's a file (or an app, which Finder shows as one) rather than a
// folder. Call it before the app runs, so the request that launched it
// comes. Nothing elsewhere. In finder_mac.mm.
void watchFinderService(QObject* document);

// The service's shortcut as macOS shows it (⌃⇧K): Info.plist's, unless it
// was changed in System Settings. Empty if it has none or is off, or
// outside an app bundle (`cargo run`), or not on macOS.
QString finderServiceShortcut();

// How much is available on the volume `path` is on, in bytes, as Finder
// counts it: with what macOS deletes when it needs the room (purgeable:
// caches, local snapshots), which statfs leaves out. -1 if it can't say,
// or not on macOS. In finder_mac.mm.
std::int64_t importantCapacity(const QString& path);

// Waits for `work` in an event loop of its own, so the windows keep
// drawing, and Qt's timers and signals run, but the user's input is
// dropped: keys, clicks, the wheel, drops, closing a window. But Esc, which
// has the work stop (an apply), or stops waiting for it (what only reads),
// as Work::stop says. True if it waited till the work was done: not if it
// stopped waiting, nor if the app quit meanwhile.
bool waitForWork(const Work& work);

// Mounts the SMB share `url` (`smb://host/share`) as Finder's Connect to
// Server does (NetFS), asking for a name and password if it needs them
// (macOS's own dialog, NetAuthAgent's), and puts where it is in `mounted`
// (`/Volumes/share`). Returns 0, or an errno: EEXIST if it's mounted
// already (NetFS doesn't say where), ECANCELED if the user canceled. Takes
// as long as the server takes to answer: call it on a thread of its own.
// macOS only, in finder_mac.mm.
int mountShare(const QString& url, QString& mounted);

// The apps that can open `path`, as the system's Open With lists them
// (Finder's on macOS, in finder_mac.mm; Explorer's recommended ones for
// its extension on Windows, in apps_win.cpp), as a JSON array of
// `{ name, path, default }`: the name it shows, where the app is (what
// openWithApp takes on Windows), and whether it's the default one, which
// comes first. Empty (not "[]") where it can't tell: elsewhere.
QString appsToOpen(const QString& path);

// Opens `path` with the app at `app` (one appsToOpen gave), as Explorer's
// Open With does: the app's own command, not only its executable with the
// path; or with another app, which `app` is the name or path of, as the
// Run dialog finds one (on the PATH, or registered in App Paths: `code`,
// `notepad`). Why it failed ("there's no app of that name" if none is),
// or empty. Windows only (macOS has `open -a`); elsewhere it says it
// can't.
QString openWithApp(const QString& path, const QString& app);

// Gives `engine` the image providers `thumbnail` and `icon`, whose images
// are the preview pane's (see Preview): `image://thumbnail/` and a path,
// encoded as encodeURIComponent does, is a picture of that file as big as
// the Image's sourceSize at most, or an empty one (not an error) if
// there's none, made on a thread (see makeThumbnail), and `image://icon/`
// likewise its icon. Not on the web, which has no threads.
void useThumbnails(QQmlApplicationEngine& engine);

// Makes a picture of the file at `path` that fits in `size` (pixels), and
// calls `done` with it once, on any thread, or with a null image if there
// isn't one: the system's thumbnail, on macOS Quick Look's, as Finder
// shows them (a photo upright, in its colors, a video's frame, a PDF's
// first page, …, in finder_mac.mm), on Windows the shell's, as Explorer
// does (in apps_win.cpp); elsewhere the file read as an image, as Qt's
// image plugins can. Or with `icon`, its icon, as they show a file that
// has no thumbnail; elsewhere none. Gives what cancels it, after which
// `done` may not be called. Not on the web.
std::function<void()> makeThumbnail(const QString& path,
                                    const QSize& size,
                                    bool icon,
                                    std::function<void(const QImage&)> done);

// What the system knows of the file at `path`, for the preview pane's
// details (see Preview), as a JSON object of what it has of
// preview::Properties (preview.rs): `kind`, what it calls the type (as
// Finder does, in finder_mac.mm, or Explorer, in apps_win.cpp, or as its
// MIME type's description), on Windows a program's or a sound's
// properties, as Explorer's Details have them, on macOS a sound's tags and
// length, and an app's version and copyright, and on both whether a sound
// has a cover. A link's are those of what it links to on macOS. Empty on
// the web. Can take a moment (a share): call it on a thread of its own.
QString fileProperties(const QString& path);

// Quick Look's panel, as Finder's Space shows it, for Space P (see
// Preview): shows the file or folder at `path` in it, opening it if it's
// closed, in front of Koil's window, which keeps the keys, so the cursor
// can move on to show another. False where there's no Quick Look: only
// macOS has it, in finder_mac.mm.
bool quickLook(const QString& path);

// Closes Quick Look's panel, if it shows what Koil gave it.
void closeQuickLook();

// Whether Quick Look's panel is open, showing what Koil gave it (it can
// be closed with its own button, or its Esc).
bool quickLookShown();

// Sets the Qt Quick Controls style. Must run before QML is loaded.
void setControlsStyle(const QString& style);

// Whether Shift is down now, as the system has it: a window that wasn't in
// front when it was pressed or let go got no event for it.
bool shiftHeld();

// System clipboard access for the vim "+ and "* registers. Other registers
// never touch the clipboard. Along with the text, Koil can store data of its
// own (the texts hidden behind icons), which only Koil reads. And the paths
// of the files another app copied there, as Finder and Explorer do, "" for
// one that can't be read. On macOS in finder_mac.mm, as now and then Qt
// gives only some of them, and goes on so: 2 of 5, on a busy computer.
// clipboardCut is whether they were cut there, to be moved, which Explorer
// says beside them; Finder has no cut, only a paste that moves (Cmd+Option+V).
QString clipboardText();
QString clipboardData();
QStringList clipboardFiles();
bool clipboardCut();
void clearClipboard();
void setClipboardText(const QString& text, const QString& data);

// Lays out a TextEdit's document as Koil does, in place of Qt's layout
// (see TextLayout in native.cpp), with this grid: every line's rows
// `lineHeight` tall, the text's baseline `baseline` down a row (an emoji,
// from a taller font, doesn't make its line taller), or with a
// `lineHeight` of 0, as tall as the font's lines, and none reaching into
// the `rightMargin`. While lines wrap, a row ends after a space or where a
// word starts or ends (or after a `_`), if one fits, else anywhere; in the
// `listing` (or a list whose lines start with a box and two spaces), not in
// a line's prefix (its icon and two spaces), nor right after it, and the
// rows a line wraps to start under its name. A line longer than
// `longLength` characters is hidden from Qt, a column (a space's width) a
// UTF-16 unit (see the longLine functions). Call it again when any changes:
// the text is laid out again as far as it changes it, at once.
void setLineFormat(QObject* textEdit,
                   double lineHeight,
                   double baseline,
                   double rightMargin,
                   bool listing,
                   int longLength);

// How wide the widest line of a document setLineFormat lays out is,
// unwrapped (not the hidden ones), wrapped or not. Qt gives a TextEdit the
// text's width (QTextDocument::textWidth) as its content's, and the same as
// its implicitWidth, as its idealWidth is QTextDocumentLayout's only: so
// the TextEdit is made this wide while lines don't wrap, and what's sized
// to its text unwrapped is sized to this.
double layoutWidth(QObject* textDocument);

// Sets a TextEdit's text as one edit, and resets what setting its text
// does (the cursor at the start). Setting the text the TextEdit's way
// emptied it first, which changed its width as the scroll bar went, and
// that laid out the new text again.
void setText(QObject* textEdit, const QString& text);

// Call after each change to a TextEdit's text. Over 10,000 characters, a
// TextEdit builds only the lines in view, but Qt decides that only when its
// text is set: a text that grew by edits (a paste of 100,000 lines) had all
// its lines built, which made every key take seconds. This decides it by
// the text's length after an edit too.
void followTextLength(QObject* textEdit);

// Replaces [start, end) of a TextEdit's text with `text`, as its remove and
// insert would, but as one edit: Qt changes the text once, so the text in
// between (all of a long one, less what's removed) isn't made for QML,
// which took seconds for a gigabyte.
void replaceText(QObject* textEdit, int start, int end, const QString& text);

// Call before setting a TextEdit's text. With over 10,000 characters, a
// TextEdit builds only the lines in view, and after a change it builds again
// from where those started, so it skips all of a new text that ends before
// that (a Qt bug: a short listing after the end of a long file showed
// nothing). Then this has it build every line in view from scratch.
void redrawText(QObject* textEdit);

// The length of the longest hidden line (see setLineFormat), or 0 if
// there's none.
int longestLine(QObject* textDocument);

// What the line that starts at `position` starts in, as setTextColors read
// the lines before it: a block comment or not (syntax.rs's State), or -1
// where nothing's colored (:set nosyntax).
int lineState(QObject* textDocument, int position);

// Where the character at `position` is, if it's in a hidden line: its row
// and its column in the row (a UTF-16 index), as "row column", both from 0.
// Empty if it isn't.
QString longLineSpot(QObject* textDocument, int position);

// The position closest to `column` (a UTF-16 index) in row `row`, if the
// row is a hidden line's, else -1.
int longLinePosition(QObject* textDocument, int row, double column);

// What to draw of the hidden lines in rows `firstRow` to `lastRow`, from
// column `firstColumn` up to `lastColumn` of a row, as JSON: runs of text
// of one format, as { row, column, text, color, underline } (no color for
// the text's own), with a tab as a space.
QString longLineRuns(QObject* textDocument,
                     int firstRow,
                     int lastRow,
                     int firstColumn,
                     int lastColumn);

// Where the characters from `start` to `end`, of one row of a line
// setLineFormat lays out, are drawn, as JSON: runs of them side by side, as
// { start, end, left, right } (in the row, in pixels), in the text's order.
// One, but where the text goes to the left (Hebrew, Arabic) and back.
// Empty for a hidden line.
QString visualRuns(QObject* textDocument, int start, int end);

// Keeps what changes in the text of a TextEdit's document (a
// QQuickTextDocument), for takeTextChange.
void watchTextChanges(QObject* textDocument);

// What changed in the text of a document watchTextChanges watches since
// this was last called, as one change, from, removed and text: the text
// from `from`, `removed` long, became `text` (as toPlainText would give
// it, but with its no-break spaces). Empty if nothing changed. So the text needn't be read whole after
// each change (toPlainText took 100 ms for a long one). Without
// `withText`, it's taken but not given, also empty: for a change whose
// text is known (see System::kept_as_is), as making it took seconds for a
// text of a gigabyte.
QStringList takeTextChange(QObject* textDocument, bool withText);

// All the text of a TextEdit, as its `text` gives it, but with its no-break
// spaces, which that makes spaces.
QString wholeText(QObject* textEdit);

// Stops a TextArea in a ScrollView from scrolling to show its cursor
// rectangle, which is at the line's start in a hidden line (see
// setLineFormat): its QML does it instead.
void scrollToCursorInQml(QObject* textArea);

// Gives a TextArea a character of two UTF-16 units (an emoji) as a key,
// which its Keys handler gets with the character as its text, as it does
// one of a single unit. Windows' emoji panel and text expanders type both,
// but Qt has the first as an input method's text, which a read-only
// TextArea ignores (vim's, but while it inserts) and Keys never sees: `r`
// and an emoji waited on, and `:s/a/` and one deleted the a. Not what's
// composed (Japanese, Chinese) nor what replaces text.
void typePairsAsKeys(QObject* textArea);

// Colors Koil's listing in a TextEdit's document (a QQuickTextDocument):
// the icon at a line's start in its color (`iconColors` alternates icons and
// colors), or in `pendingIconColor` on a pending entry's line (see
// setEntryLines), a dir's name (a line ending in "/") in `directoryColor`,
// and the name of a file that can be run in `executableColor`. It follows
// edits. An empty `directoryColor` takes the colors away (a file is open).
void setListingColors(QObject* textDocument,
                      const QStringList& iconColors,
                      const QString& pendingIconColor,
                      const QString& executableColor,
                      const QString& directoryColor);

// Tells setListingColors which lines (numbers, from 0) have an entry that
// applying would change, and which a file that can be run. They move with
// edits, so this follows each one.
void setEntryLines(QObject* textDocument, const QStringList& pendingLines, const QStringList& executableLines);

// Colors the path field's document (a QQuickTextDocument): all of it in
// `directoryColor`, and parts of it (a regex's) over that: `spans` holds a
// start, a length and a color for each part, in that order.
void setPathColors(QObject* textDocument, const QString& directoryColor, const QStringList& spans);

// Colors spans of a TextEdit's document (a QQuickTextDocument), like the
// parts of what K shows: `spans` holds a line (from 0), a start and a
// length in it (in UTF-16) and a color for each span, in that order. It
// colors those lines whatever they are then, not following edits. None
// takes the colors away.
void setSpanColors(QObject* textDocument, const QStringList& spans);

// Colors a shell command's output in a TextEdit's document (a
// QQuickTextDocument), as a terminal would (see shell::Style), following
// edits: first the first `drop` lines' colors go, then those from line
// `from` (from 0; -1 for none) are `spans`'s, which holds, for each part
// of a line with a style of its own, its line, a start and a length in it
// (in UTF-16), its color and background ("" for the text's own, "0" to
// "15" for one of `palette`'s first 16, or "#rrggbb"), and its look
// (shell::Style::look's bits), in that order. `palette` has a terminal's
// 16 colors, then the text's and the background's. It comes before the
// edit that the lines are in, which colors them then; other lines keep
// what they have, but for a new `palette`, which colors all of them again.
// Made for a document with text, it colors that at once, but the edits
// that follow only once the event loop runs: so it should be made with
// none.
void setOutputColors(QObject* textDocument,
                     const QStringList& palette,
                     int drop,
                     int from,
                     const QStringList& spans);

// Colors a file's text in a TextEdit's document (a QQuickTextDocument),
// with what suits any file (see syntax.rs): its strings, numbers, comments,
// paths and URLs, in `colors`, one for each SyntaxKind, in its order (URLs
// are underlined too). With `iconColors` (the scratchpad, where entries
// are pasted), a line of an
// entry pasted with its ID (see setTextEntryLines) is colored as the
// listing's instead (see setListingColors): its icon, its dirs, and its
// name if it can be run. `file` is its path, whose name says whether it can
// have block comments. It follows edits. Neither colors nor icons take them
// away.
void setTextColors(QObject* textDocument,
                   const QStringList& colors,
                   const QStringList& iconColors,
                   const QString& directoryColor,
                   const QString& executableColor,
                   const QString& file);

// Tells setTextColors which lines (numbers, from 0) start with an icon
// hiding an entry's ID, and which of those have a file that can be run, as
// setEntryLines tells setListingColors: a line that only starts with a
// listing's icon (an `eza --icons` written in the scratchpad) is a file's.
void setTextEntryLines(QObject* textDocument, const QStringList& entryLines, const QStringList& executableLines);

// The installed font families whose text characters are all the same width,
// in alphabetical order: the fonts the editor offers. It loads every font,
// which takes a moment (a few hundred ms for a few hundred families).
QStringList monospaceFamilies();

// ---- Regular expressions --------------------------------------------------
// What the search, :s, the find bar and the help's search look for: PCRE2's,
// through QRegularExpression, which has what QML's RegExp lacks (a look
// behind, `(?i)`, `a++`, `(?>a)`, `\p{L}`), compiled to machine code, and
// reads the text as it is, UTF-16, so positions are the editor's. `flags`
// has an `i` to ignore case; `^` and `$` are a line's, and `\w`, `\d` and
// `\b` know every script's letters and digits. The compiled
// regular expressions are kept, so the same one can be asked for at every
// key.

// Why `pattern` isn't a regular expression, or empty if it is one.
QString regexError(const QString& pattern, const QString& flags);

// The matches of `pattern` in `text` that start from `from` up to `to`, at
// most `limit`, in order, none overlapping: how many numbers a match takes
// (two for it and two for each group), then for each match where it and
// each of its groups start and end (-1 for a group that took no part).
// The numbers are 32 bits each, as bytes, which QML reads as an Int32Array:
// from a list, reading 800,000 (a :%s over 200,000 lines, with a group)
// took 65 ms, from the array 23.
// Empty if `pattern` isn't valid, and no matches in a text that isn't
// UTF-16 (half a surrogate pair). After a match of nothing, the next is
// looked for a character on. With an `l` in `flags`, only the first that
// starts on each line (:s without g).
QByteArray regexMatches(const QString& text,
                        const QString& pattern,
                        const QString& flags,
                        int from,
                        int to,
                        int limit);

// Where the last match of `pattern` in `text` that starts before `at`
// starts, and where the last one of all does (only looked for if none
// starts before `at`), -1 for none: what a search backwards from `at`
// finds, and where it goes once it wraps.
QList<int> regexBefore(const QString& text, const QString& pattern, const QString& flags, int at);

// The name of each group of `pattern`, in order, the whole match (empty)
// first; empty for one without a name.
QStringList regexGroupNames(const QString& pattern, const QString& flags);
