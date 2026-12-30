.pragma library

// Text helpers, shared by Vim.qml and the views. `t` is the whole text and
// positions are UTF-16 indexes into it, as in the editor. None of these
// keep any state, but for the line starts they found (see lineIndex).

// ---- Lines -----------------------------------------------------------------

// Where the lines of long texts start, as far as they were looked for, for
// the last two texts asked about (the listing's and the path field's,
// say): { text, starts, done, from, shift }, where line k + 1 starts at
// starts[k], plus `shift` from k = `from` on (see startAt), and `done`
// says they're all there. Finding a line from the text's start took over
// a millisecond at 40,000 lines, and the status line, line numbers and
// highlights do it at every key. Shorter texts (yanked lines, say) are
// looked through each time instead, and keep the long ones in.
const indexedLength = 10000;
let lineIndexes = [];

// Whether a and b are the same string, not only the same text: Koil's
// System.sameString, given by compareStringsWith, as V4's `===` hashes all
// of two strings unless they're the same one (a second for a gigabyte,
// many times a key). Without Koil (the tests), `===`.
let sameString = (a, b) => a === b;

function compareStringsWith(f) {
    sameString = f;
}

function lineIndex(t) {
    const fresh = { text: t, starts: [0], done: false, from: Infinity, shift: 0 };
    if (t.length < indexedLength)
        return fresh;
    // The same string, not only the same text, which is looked through
    // again (comparing them took longer).
    const x = lineIndexes.find(x => x.text.length === t.length && sameString(x.text, t)) || fresh;
    x.text = t;
    lineIndexes = [x].concat(lineIndexes.filter(y => y !== x)).slice(0, 2);
    return x;
}

// Where line k + 1 of the text of x (see lineIndexes) starts.
function startAt(x, k) {
    return k < x.from ? x.starts[k] : x.starts[k] + x.shift;
}

// `after` is `before` with [start, end) replaced by `text`: the line starts
// found in `before` go to `after`, moved past the edit, so a long text
// isn't looked through again after each edit (a gigabyte took a second).
// `before` loses them: copying them took as long as moving them. Those
// past the edit move by its `shift`, all at once, from where they start
// (`from`), which only the starts between where it was and there are
// moved to: moving all of them at each edit, :%norm and macros on many
// lines took time in proportion to the lines at each edit (15 s of
// :%norm g~iw's 23 s at 20,000 lines), where edits line after line now
// move one each.
function carryLines(before, after, start, end, text) {
    if (after.length < indexedLength)
        return;
    const x = lineIndexes.find(x => x.text.length === before.length && sameString(x.text, before));
    if (!x)
        return;
    x.text = after;
    if (lineIndexes[0] !== x)
        lineIndexes = [x].concat(lineIndexes.filter(y => y !== x)).slice(0, 2);
    const s = x.starts, d = text.length - (end - start);
    // Only as far as they were found, from where findLines goes on, so
    // none of the edit's if they weren't found as far as its start.
    if (!x.done && startAt(x, s.length - 1) <= start)
        return;
    // Those at the edit's start or before it stay, those past its end move,
    // and the line breaks it puts in start lines of their own.
    const lo = partition(0, s.length, i => startAt(x, i) <= start);
    let k = lo;
    while (k < s.length && startAt(x, k) <= end)
        k++;
    if (x.shift) {
        const a = Math.min(x.from, k), b = Math.min(Math.max(x.from, k), s.length);
        for (let i = a; i < b; i++)
            s[i] += x.from < k ? x.shift : -x.shift;
    }
    x.from = k;
    x.shift += d;
    const breaks = [];
    for (let i = text.indexOf("\n"); i >= 0; i = text.indexOf("\n", i + 1))
        breaks.push(start + i + 1);
    if (breaks.length > 1000 || k - lo > 1000)
        x.starts = s.slice(0, lo).concat(breaks, s.slice(k));
    else if (breaks.length || k > lo)
        Array.prototype.splice.apply(s, [lo, k - lo].concat(breaks));
    x.from = lo + breaks.length;
}

// The first index in [from, to) that `before` is false for, where it's true
// for those before it and false for those after (or `to`): a binary search,
// for sorted lists that can be long (line starts, hidden text, highlights).
function partition(from, to, before) {
    let lo = from, hi = to;
    while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (before(mid))
            lo = mid + 1;
        else
            hi = mid;
    }
    return lo;
}

// Finds line starts in x until it has `count` of them and one past p (or
// all of them).
function findLines(x, count, p) {
    const t = x.text, s = x.starts;
    while (!x.done && (s.length < count || startAt(x, s.length - 1) <= p)) {
        const i = t.indexOf("\n", startAt(x, s.length - 1));
        if (i < 0)
            x.done = true;
        else
            s.push(s.length < x.from ? i + 1 : i + 1 - x.shift);
    }
}

function lineStart(t, p) {
    return p <= 0 ? 0 : t.lastIndexOf("\n", p - 1) + 1;
}

function lineEnd(t, p) {
    const i = t.indexOf("\n", p);
    return i < 0 ? t.length : i;
}

// Where the line breaks in [from, to) of t are, in order.
function lineBreaks(t, from, to) {
    const r = [];
    for (let i = t.indexOf("\n", from); i >= 0 && i < to; i = t.indexOf("\n", i + 1))
        r.push(i);
    return r;
}

function isBlank(ch) {
    return ch === " " || ch === "\t";
}

function isEmptyLine(t, ls) {
    return ls >= t.length || t[ls] === "\n";
}

// Normal mode keeps the cursor on a character, never past the line's end.
function clampNormal(t, p) {
    p = Math.max(0, Math.min(p, t.length));
    const ls = lineStart(t, p), le = lineEnd(t, p);
    return charStart(t, le > ls && p >= le ? le - 1 : p);
}

// The name of the file or dir at `path`, with no `/` after it: what's after
// its last `/`, or `\` on Windows alone (elsewhere, a name can have one).
// The path itself, if it's a root.
function nameOf(path) {
    const parts = path.split(Qt.platform.os === "windows" ? /[\\/]/ : "/");
    return parts.filter(part => part).pop() || path;
}

// Where the entry `name` is in `names` (the listing's lines), or -1. One
// written otherwise, on a disk where that's the same file, is found too: in
// other case, or with its accents apart, as the apps of a Mac write them.
function indexOfName(names, name) {
    const i = names.indexOf(name);
    if (i >= 0 || !name)
        return i;
    const plain = n => n.normalize("NFC").toLowerCase(), wanted = plain(name);
    return names.findIndex(n => plain(n) === wanted);
}

function countLines(t) {
    const x = lineIndex(t);
    findLines(x, Infinity, -1);
    return x.starts.length;
}

// Lines covered by a linewise span, which ends after its last newline.
function spannedLines(s) {
    return countLines(s) - (s.endsWith("\n") ? 1 : 0);
}

// Where line `line` (from 1) starts, or the last line, past the end.
function lineToPos(t, line) {
    const x = lineIndex(t);
    findLines(x, line, -1);
    return startAt(x, Math.max(0, Math.min(line, x.starts.length) - 1));
}

// The line number (from 1) of position p.
function lineOf(t, p) {
    const x = lineIndex(t);
    findLines(x, 0, p);
    // How many lines start at p or before it.
    return Math.max(1, partition(0, x.starts.length, i => startAt(x, i) <= p));
}

// ---- Characters ------------------------------------------------------------

// The combining marks (Unicode's Mn, Mc and Me, up to U+FFFF), as a regular
// expression's class: accents, the vowels of Indic scripts and Thai, the
// points of Hebrew and Arabic, Japanese's voiced sound marks, and Korean's
// letters after a syllable's first, which macOS writes names with. V4 has no
// \p{M}.
const marks = "\\u0300-\\u036f\\u0483-\\u0489\\u0591-\\u05bd\\u05bf\\u05c1\\u05c2\\u05c4\\u05c5\\u05c7\\u0610-\\u061a"
    + "\\u064b-\\u065f\\u0670\\u06d6-\\u06dc\\u06df-\\u06e4\\u06e7\\u06e8\\u06ea-\\u06ed\\u0711\\u0730-\\u074a"
    + "\\u07a6-\\u07b0\\u07eb-\\u07f3\\u07fd\\u0816-\\u0819\\u081b-\\u0823\\u0825-\\u0827\\u0829-\\u082d\\u0859-\\u085b"
    + "\\u0897-\\u089f\\u08ca-\\u08e1\\u08e3-\\u0903\\u093a-\\u093c\\u093e-\\u094f\\u0951-\\u0957\\u0962\\u0963"
    + "\\u0981-\\u0983\\u09bc\\u09be-\\u09cd\\u09d7\\u09e2\\u09e3\\u09fe-\\u0a03\\u0a3c-\\u0a51\\u0a70\\u0a71\\u0a75"
    + "\\u0a81-\\u0a83\\u0abc\\u0abe-\\u0acd\\u0ae2\\u0ae3\\u0afa-\\u0b03\\u0b3c\\u0b3e-\\u0b57\\u0b62\\u0b63\\u0b82"
    + "\\u0bbe-\\u0bcd\\u0bd7\\u0c00-\\u0c04\\u0c3c\\u0c3e-\\u0c56\\u0c62\\u0c63\\u0c81-\\u0c83\\u0cbc\\u0cbe-\\u0cd6"
    + "\\u0ce2\\u0ce3\\u0cf3-\\u0d03\\u0d3b\\u0d3c\\u0d3e-\\u0d4d\\u0d57\\u0d62\\u0d63\\u0d81-\\u0d83\\u0dca-\\u0ddf"
    + "\\u0df2\\u0df3\\u0e31\\u0e34-\\u0e3a\\u0e47-\\u0e4e\\u0eb1\\u0eb4-\\u0ebc\\u0ec8-\\u0ece\\u0f18\\u0f19\\u0f35\\u0f37"
    + "\\u0f39\\u0f3e\\u0f3f\\u0f71-\\u0f84\\u0f86\\u0f87\\u0f8d-\\u0fbc\\u0fc6\\u102b-\\u103e\\u1056-\\u1059"
    + "\\u105e-\\u1060\\u1062-\\u1064\\u1067-\\u106d\\u1071-\\u1074\\u1082-\\u108d\\u108f\\u109a-\\u109d\\u1160-\\u11ff"
    + "\\u135d-\\u135f\\u1712-\\u1715\\u1732-\\u1734\\u1752\\u1753\\u1772\\u1773\\u17b4-\\u17d3\\u17dd\\u180b-\\u180d"
    + "\\u180f\\u1885\\u1886\\u18a9\\u1920-\\u193b\\u1a17-\\u1a1b\\u1a55-\\u1a7f\\u1ab0-\\u1b04\\u1b34-\\u1b44"
    + "\\u1b6b-\\u1b73\\u1b80-\\u1b82\\u1ba1-\\u1bad\\u1be6-\\u1bf3\\u1c24-\\u1c37\\u1cd0-\\u1cd2\\u1cd4-\\u1ce8\\u1ced"
    + "\\u1cf4\\u1cf7-\\u1cf9\\u1dc0-\\u1dff\\u200c\\u200d\\u20d0-\\u20f0\\u2cef-\\u2cf1\\u2d7f\\u2de0-\\u2dff"
    + "\\u302a-\\u302f\\u3099\\u309a\\ua66f-\\ua672\\ua674-\\ua67d\\ua69e\\ua69f\\ua6f0\\ua6f1\\ua802\\ua806\\ua80b"
    + "\\ua823-\\ua827\\ua82c\\ua880\\ua881\\ua8b4-\\ua8c5\\ua8e0-\\ua8f1\\ua8ff\\ua926-\\ua92d\\ua947-\\ua953"
    + "\\ua980-\\ua983\\ua9b3-\\ua9c0\\ua9e5\\uaa29-\\uaa36\\uaa43\\uaa4c\\uaa4d\\uaa7b-\\uaa7d\\uaab0\\uaab2-\\uaab4"
    + "\\uaab7\\uaab8\\uaabe\\uaabf\\uaac1\\uaaeb-\\uaaef\\uaaf5\\uaaf6\\uabe3-\\uabea\\uabec\\uabed\\ud7b0-\\ud7ff\\ufb1e"
    + "\\ufe00-\\ufe0f\\ufe20-\\ufe2f";
const mark = new RegExp("[" + marks + "]");

// A character is one code point plus the code points that attach to it:
// combining marks, variation selectors, emoji modifiers and tags, whatever
// follows a zero-width joiner, and the second of a flag's two letters. Like
// Qt, vim moves over one as a whole, so the cursor never lands inside an
// emoji (or an icon hiding text).
function attaches(t, i) {
    const c = t.charCodeAt(i);
    if (t.charCodeAt(i - 1) === 0x200D)
        return true;
    if (c < 0x300 || (c & 0xFC00) === 0xDC00)
        return false;
    if ((c & 0xFC00) !== 0xD800)
        return mark.test(t[i]);
    const p = t.codePointAt(i);
    if (!isFlagLetter(t, i))
        return p >= 0x1F3FB && p <= 0x1F3FF || p >= 0xE0000 && p <= 0xE0FFF;
    let before = 0;
    while (isFlagLetter(t, i - 2 * (before + 1)))
        before++;
    return before % 2 === 1;
}

// Whether one of the letters flags are written with (two each) is at i.
function isFlagLetter(t, i) {
    const c = t.charCodeAt(i + 1);
    return t.charCodeAt(i) === 0xD83C && c >= 0xDDE6 && c <= 0xDDFF;
}

// A code unit that may not be a character of its own, or may have the
// next one attach to it (see attaches): a surrogate, a zero-width joiner or
// a combining mark. Any other is a character of its own, so a line of only
// those has as many columns as code units, which `column` and `atColumn`
// count without going through it a character at a time (a long line took
// seconds).
const mayAttach = new RegExp("[" + marks + "\\ud800-\\udfff]");

function isLowSurrogate(t, i) {
    const c = t.charCodeAt(i), h = t.charCodeAt(i - 1);
    return c >= 0xDC00 && c <= 0xDFFF && h >= 0xD800 && h <= 0xDBFF;
}

// Whether the character at i is in a Private Use Area, where Nerd Fonts
// put their icons.
function isPrivateUse(t, i) {
    const c = t.codePointAt(i);
    return c >= 0xE000 && c <= 0xF8FF || c >= 0xF0000 && c <= 0x10FFFD;
}

// End of the character at p.
function charEnd(t, p) {
    const n = t.length;
    if (p >= n)
        return n;
    if (t[p] === "\n")
        return p + 1;
    let q = p + 1;
    while (q < n && (isLowSurrogate(t, q) || t[q] !== "\n" && attaches(t, q)))
        q++;
    return q;
}

// Start of the character that p is in.
function charStart(t, p) {
    if (p >= t.length)
        return Math.max(p, 0);
    let q = p;
    while (q > 0 && t[q - 1] !== "\n" && (isLowSurrogate(t, q) || attaches(t, q)))
        q--;
    return q;
}

// Steps over up to `count` characters, but not past `limit`.
function advance(t, p, count, limit) {
    for (let i = 0; i < count && p < limit; i++)
        p = Math.min(charEnd(t, p), limit);
    return p;
}

function retreat(t, p, count, limit) {
    for (let i = 0; i < count && p > limit; i++)
        p = Math.max(charStart(t, p - 1), limit);
    return p;
}

// Column of p in its line, counted in characters.
function column(t, p) {
    // p can be past the end: the editor may report its cursor before the
    // text change that moved it.
    p = Math.min(p, t.length);
    const ls = lineStart(t, p), i = t.slice(ls, p).search(mayAttach);
    if (i < 0)
        return p - ls;
    // A character a code unit up to the first that may not be one.
    let q = charStart(t, ls + i), col = q - ls;
    for (; q < p; q = charEnd(t, q))
        col++;
    return col;
}

// How many columns t has from `from` to `to`, roughly: one per code point,
// so a surrogate pair is one, but an emoji made of several is several. For
// lining up what's drawn after lines (see inLine), over all of a long text,
// where `column` would be too slow.
function columns(t, from, to) {
    let n = 0;
    for (let q = from; q < to; q++) {
        if ((t.charCodeAt(q) & 0xfc00) !== 0xdc00)
            n++;
    }
    return n;
}

// Where to line up `cells` ({ own, width }: what's drawn after a line, each
// going at its `own` column, right after the line, unless it's put in line),
// so the most of them are, and still end by column `room` (where the view
// ends): one of their own columns, where each whose own column isn't past
// it goes, if it fits there (one whose own column it is is there anyway). A
// longer line's stays at its own, and so does one that would end past
// `room`. -1 for no cells.
function inLine(cells, room) {
    const sorted = cells.slice().sort((a, b) => a.own - b.own);
    // How many of the cells up to the column there are of each width.
    const widths = [];
    let best = -1, most = 0;
    for (let i = 0; i < sorted.length; ) {
        const column = sorted[i].own;
        // The ones whose own column it is, but don't fit.
        let fit = 0;
        for (; i < sorted.length && sorted[i].own === column; i++) {
            widths[sorted[i].width] = (widths[sorted[i].width] || 0) + 1;
            if (sorted[i].width > room - column)
                fit++;
        }
        for (let w = Math.min(room - column, widths.length - 1); w >= 0; w--)
            fit += widths[w] || 0;
        // The closer one, if as many fit.
        if (fit > most) {
            most = fit;
            best = column;
        }
    }
    return best;
}

// Where a cell `width` wide whose own column is `own` goes, with the cells
// lined up at `column` (see inLine), and the view ending at `room`.
function cellColumn(own, width, column, room) {
    return own <= column && column + width <= room ? column : own;
}

// Position of column `col` in the line starting at ls, or of the line's
// last character when it's shorter.
function atColumn(t, ls, col) {
    const le = lineEnd(t, ls);
    // A character a code unit (see mayAttach) as far as the column.
    if (t.slice(ls, Math.min(le, ls + col + 1)).search(mayAttach) < 0)
        return Math.max(ls, Math.min(ls + col, le - 1));
    let q = ls;
    for (let i = 0; i < col && charEnd(t, q) < le; i++)
        q = charEnd(t, q);
    return q;
}

// ---- Characters Qt's text can't have ---------------------------------------

// What stands in the editor for the characters Qt would make a line break
// of (stored.rs's `HELD`, which saves them as what they are): \r, U+2028,
// U+2029, U+FDD0 and U+FDD1.
const heldChars = "\ufdd2\ufdd3\ufdd4\ufdd5\ufdd6";

// `text` that comes from elsewhere (the clipboard) as the editor will have
// it: Qt makes one line break of a \r\n, and one of each other character
// that ends a line, and with those in vim's copy of the text, all after
// them (the hidden text, what undo takes back) would be elsewhere than in
// the editor's. A no-break space is a space, unless `nbsp` says that the
// editor keeps them (see Editor.keepsNbsp).
function asEdited(text, nbsp) {
    if (/[\r\u2028\u2029\ufdd0\ufdd1]/.test(text))
        text = text.replace(/\r\n?|[\u2028\u2029\ufdd0\ufdd1]/g, "\n");
    return nbsp || !text.includes("\u00a0") ? text : text.replace(/\u00a0/g, " ");
}

// The regular expression `source`, finding what stands in the editor for a
// \r (or \x0d, \cM), U+2028 (\x{2028}) and U+2029 where it's asked for
// them (see heldChars), as `:%s/\r$//` does in a file with some Windows
// line ends.
function findingHeld(source) {
    if (!/\\[rxc]/.test(source))
        return source;
    const held = { "d": 0, "2028": 1, "2029": 2 };
    return source.replace(/\\(?:x\{0*([0-9a-fA-F]+)\}|r|x0[dD]|c[mM]|[^])/g, (escape, hex) => {
        const at = held[hex ? hex.toLowerCase() : /^\\(r|x0|c.)/.test(escape) ? "d" : ""];
        return at === undefined ? escape : heldChars[at];
    });
}

// ---- Words, paragraphs and pairs -------------------------------------------

// Vim's classes of the characters past ASCII that aren't a word's (class 2):
// the ranges of signs (1), such as `“`, `—` and `→`, and of the scripts
// whose words end where another starts, each a class of its own (Japanese's
// two, Chinese characters, Korean). In order: start, end, class.
const classes = [0x80, 0x9F, 1, 0xA0, 0xA0, 0, 0xA1, 0xB4, 1, 0xB6, 0xBF, 1, 0x37E, 0x37E, 1, 0x387, 0x387, 1,
    0x55A, 0x55F, 1, 0x589, 0x589, 1, 0x5BE, 0x5BE, 1, 0x5C0, 0x5C0, 1, 0x5C3, 0x5C3, 1, 0x5F3, 0x5F4, 1,
    0x60C, 0x60C, 1, 0x61B, 0x61B, 1, 0x61F, 0x61F, 1, 0x66A, 0x66D, 1, 0x6D4, 0x6D4, 1, 0x700, 0x70D, 1,
    0x964, 0x965, 1, 0x970, 0x970, 1, 0xE4F, 0xE4F, 1, 0xE5A, 0xE5B, 1, 0x1680, 0x1680, 0, 0x2000, 0x200B, 0,
    0x200C, 0x2027, 1, 0x2028, 0x2029, 0, 0x202A, 0x202E, 1, 0x202F, 0x202F, 0, 0x2030, 0x205E, 1, 0x205F, 0x205F, 0,
    0x2060, 0x27FF, 1, 0x2900, 0x2998, 1, 0x29D8, 0x29DB, 1, 0x29FC, 0x29FD, 1, 0x2E00, 0x2E7F, 1, 0x3000, 0x3000, 0,
    0x3001, 0x3020, 1, 0x3030, 0x3030, 1, 0x303D, 0x303D, 1, 0x3040, 0x309F, 4, 0x30A0, 0x30FF, 5, 0x3300, 0x9FFF, 6,
    0xAC00, 0xD7A3, 7, 0xF900, 0xFAFF, 6, 0xFD3E, 0xFD3F, 1, 0xFDD2, 0xFDD2, 1, 0xFDD3, 0xFDD4, 0, 0xFDD5, 0xFDD6, 1, 0xFE30, 0xFE6B, 1, 0xFF00, 0xFF0F, 1, 0xFF1A, 0xFF20, 1,
    0xFF3B, 0xFF40, 1, 0xFF5B, 0xFF65, 1];

// 0 for blanks, 1 for punctuation, 2 for word characters (or any
// non-blank for WORD motions), and more for those of other scripts (see
// classes). Half of a surrogate pair is a word's (see classAt).
function charClass(ch, big) {
    if (ch === undefined)
        return 0;
    const c = ch.charCodeAt(0);
    if (c === 32 || c === 9 || c === 10 || c === 13)
        return 0;
    if (c < 0x80)
        return big || c >= 48 && c <= 57 || c >= 65 && c <= 90 || c >= 97 && c <= 122 || c === 95 ? 2 : 1;
    const k = 3 * (partition(0, classes.length / 3, i => classes[3 * i] <= c) - 1);
    const own = k >= 0 && c <= classes[k + 1] ? classes[k + 2] : 2;
    return big && own ? 2 : own;
}

// Whether ch is a letter of a word that's spell-checked, a digit or a `_`:
// not charClass's, whose words have curly quotes and icons in them.
function inSpelledWord(ch) {
    const c = ch === undefined ? 0 : ch.charCodeAt(0);
    return charClass(ch) === 2 && (c < 0x370 || c >= 0x1E00 && c < 0x1F00);
}

// The word of t the part [start, end) is in (`recieve_all`, for its
// `recieve`), as { start, end }.
function wordAround(t, start, end) {
    while (start > 0 && inSpelledWord(t[start - 1]))
        start--;
    while (end < t.length && inSpelledWord(t[end]))
        end++;
    return { start: start, end: end };
}

// Where t has that word, whole, as the part [start, end) of each, { start,
// end }, in order: what z='s Replace All changes.
function sameWords(t, start, end) {
    const around = wordAround(t, start, end), word = t.slice(around.start, around.end), found = [];
    for (let i = t.indexOf(word); i >= 0; i = t.indexOf(word, i + word.length)) {
        if (!inSpelledWord(t[i - 1]) && !inSpelledWord(t[i + word.length]))
            found.push({ start: i + start - around.start, end: i + end - around.start });
    }
    return found;
}

// The words of t (runs of charClass's word characters, roughly) that start with
// `part`, ignoring case with `ignoreCase`, in order, as { at, word }:
// what Ctrl-N completes (see Word completion in Vim.qml). Without a
// part, every word. A regular expression finds them, which goes over a
// long text far faster than a loop of charClass.
function wordsStarting(t, part, ignoreCase) {
    const word = "0-9A-Za-z_\\u00C0-\\u1FFF\\u2C00-\\u2DFF\\u3040-\\uFDFF\\uFE70-\\uFEFF\\uFF10-\\uFF19\\uFF21-\\uFF3A"
        + "\\uFF41-\\uFF5A\\uFF66-\\uFFFF";
    const re = new RegExp("(^|[^" + word + "])(" + escapeRegExp(part) + "[" + word + "]" + (part ? "*" : "+") + ")",
        ignoreCase ? "gi" : "g");
    const found = [];
    for (let m; (m = re.exec(t)) !== null;)
        found.push({ at: m.index + m[1].length, word: m[2] });
    return found;
}

// charClass of the character of t that i is in (vim's 3 for an emoji), but 0
// (a blank) where `blank(i)` says, if it's given: an icon that's
// indentation (see Vim.qml's iconBlanks), to the word motions below.
function classAt(t, i, big, blank) {
    const u = t.charCodeAt(i);
    let c;
    if (u >= 0x300) {
        const at = charStart(t, i), lead = t.charCodeAt(at);
        // U+FE0F makes an emoji of a sign (❤️).
        const emoji = lead >= 0xD83C && lead <= 0xD83E || t.charCodeAt(at + 1) === 0xFE0F;
        c = emoji && !big ? 3 : charClass(t[at], big);
    } else {
        c = charClass(t[i], big);
    }
    return c !== 0 && blank && blank(i) ? 0 : c;
}

function nextWordStart(t, p, big, blank) {
    const n = t.length;
    if (p >= n)
        return n;
    const c = classAt(t, p, big, blank);
    if (c !== 0)
        while (p < n && classAt(t, p, big, blank) === c)
            p++;
    while (p < n) {
        if (t[p] === "\n") {
            p++;
            if (p < n && t[p] === "\n")
                return p; // an empty line counts as a word
            continue;
        }
        if (classAt(t, p, big, blank) !== 0)
            return p;
        p++;
    }
    return n;
}

function prevWordStart(t, p, big, blank) {
    let q = p - 1;
    while (q > 0 && classAt(t, q, big, blank) === 0) {
        if (t[q] === "\n" && t[q - 1] === "\n")
            return q;
        q--;
    }
    if (q <= 0)
        return 0;
    const c = classAt(t, q, big, blank);
    while (q > 0 && classAt(t, q - 1, big, blank) === c)
        q--;
    return q;
}

function wordEnd(t, p, big, blank) {
    const n = t.length;
    let q = charEnd(t, p);
    while (q < n && classAt(t, q, big, blank) === 0)
        q++;
    // No word after it: the text's last character (or its last line, if
    // that's empty), as vim's.
    if (q >= n)
        return n > p && t[n - 1] !== "\n" ? charStart(t, n - 1) : n;
    const c = classAt(t, q, big, blank);
    for (let e = charEnd(t, q); e < n && classAt(t, e, big, blank) === c; e = charEnd(t, q))
        q = e;
    return q;
}

function prevWordEnd(t, p, big, blank) {
    let q = p;
    const c = classAt(t, q, big, blank);
    if (c !== 0)
        while (q > 0 && classAt(t, q - 1, big, blank) === c)
            q--;
    q--;
    while (q > 0 && classAt(t, q, big, blank) === 0) {
        if (t[q] === "\n" && t[q - 1] === "\n")
            return q;
        q--;
    }
    return charStart(t, Math.max(q, 0));
}

// The word at p, or the first after it on its line, as { start, text }, or
// null.
function wordAt(t, p) {
    const le = lineEnd(t, p);
    let s = p;
    while (s < le && classAt(t, s) < 2)
        s++;
    const word = s < le ? clickedWord(t, s) : null;
    return word && { start: word.start, text: t.slice(word.start, word.end) };
}

// Whether t has letters that are written from the right to the left: Hebrew,
// Arabic, Syriac, Thaana, N'Ko and older ones.
function goesLeft(t) {
    return /[\u0590-\u08ff\u200f\ufb1d-\ufdff\ufe70-\ufefc\ud802\ud803\ud83a\ud83b]/.test(t);
}

// t for a Text of its own, which goes from the left whatever letter it starts
// with, as the editor's lines do: with Hebrew there, Qt has all of it from the
// right (`a -> b` read `b <- a`), but not after a left-to-right mark.
function fromLeft(t) {
    return goesLeft(t) ? "\u200e" + t : t;
}

// What a double click on the character at p of t takes, as { start, end }:
// the word it's in, or the run of signs, on its line, or null on a blank.
function clickedWord(t, p) {
    const c = p < t.length ? classAt(t, p) : 0;
    if (!c)
        return null;
    let start = p, end = p + 1;
    while (start > 0 && classAt(t, start - 1) === c)
        start--;
    while (end < t.length && classAt(t, end) === c)
        end++;
    return { start: start, end: end };
}

// Where a text field's keys for the word before and after p go, as Qt's: over
// blanks to the word's start, or over the word and the blanks after it, on
// p's line, or from its start or end over the line break.
function fieldWordBefore(t, p) {
    const ls = lineStart(t, p);
    if (p <= ls)
        return Math.max(0, p - 1);
    let q = p;
    while (q > ls && !classAt(t, q - 1))
        q--;
    return q > ls ? clickedWord(t, q - 1).start : q;
}
function fieldWordAfter(t, p) {
    const le = lineEnd(t, p);
    if (p >= le)
        return Math.min(t.length, p + 1);
    const word = clickedWord(t, p);
    let q = word ? word.end : p;
    while (q < le && !classAt(t, q))
        q++;
    return q;
}

// What * and # search for from p: the word there or after it on the line,
// else, as vim's, the signs there or after it, up to a blank. As { start,
// text }, or null.
function starAt(t, p) {
    const word = wordAt(t, p), le = lineEnd(t, p);
    if (word)
        return word;
    let s = p;
    while (s < le && isBlank(t[s]))
        s++;
    if (s >= le)
        return null;
    while (s > 0 && classAt(t, s - 1) === 1)
        s--;
    let e = s;
    while (e < le && classAt(t, e) !== 0)
        e++;
    return { start: s, text: t.slice(s, e) };
}

function findChar(t, p, kind, ch, count, repeat) {
    const ls = lineStart(t, p), le = lineEnd(t, p);
    // Repeating "t" skips a match right next to the cursor, where it would
    // stay, but with a count that's the first one, as vim's.
    const skips = repeat && count === 1;
    let q = p;
    if (kind === "f" || kind === "t") {
        for (let i = 0; i < count; i++) {
            const from = kind === "t" && skips && t[q + 1] === ch ? q + 2 : q + 1;
            const idx = t.indexOf(ch, from);
            if (idx < 0 || idx >= le)
                return null;
            q = idx;
        }
        return { pos: kind === "t" ? charStart(t, q - 1) : q, type: "inclusive" };
    }
    for (let i = 0; i < count; i++) {
        const from = kind === "T" && skips && t[q - 1] === ch ? q - 2 : q - 1;
        if (from < ls)
            return null;
        const idx = t.lastIndexOf(ch, from);
        if (idx < ls)
            return null;
        q = idx;
    }
    return { pos: kind === "T" ? charEnd(t, q) : q, type: "exclusive" };
}

function matchPair(t, p) {
    const pairs = "()[]{}";
    const le = lineEnd(t, p);
    let q = p;
    while (q < le && pairs.indexOf(t[q]) < 0)
        q++;
    if (q >= le)
        return null;
    const k = bracketMatch(t, q, 0, t.length - 1);
    return k < 0 ? null : { pos: k, type: "inclusive" };
}

// Where the bracket at p (one of `()[]{}`) is matched in [from, to], or
// -1.
function bracketMatch(t, p, from, to) {
    const pairs = "()[]{}", i = pairs.indexOf(t[p]);
    const open = pairs[i & ~1], close = pairs[i | 1], step = i % 2 === 0 ? 1 : -1;
    let depth = 0;
    for (let k = p; k >= from && k <= to; k += step) {
        if (t[k] === open)
            depth += step;
        else if (t[k] === close)
            depth -= step;
        if (depth === 0)
            return k;
    }
    return -1;
}

// The bracket at p and the one it matches, as [at, match], when both are
// in [from, to]; with `before` (insert mode), the one before p if there's
// none at it, as vim's matchparen does. Null if there's none. Unlike
// matchPair, it looks no further than [from, to] (what's in view).
function bracketPair(t, p, before, from, to) {
    const pairs = "()[]{}";
    let i = p < t.length ? pairs.indexOf(t[p]) : -1;
    if (i < 0 && before && p > 0) {
        p--;
        i = pairs.indexOf(t[p]);
    }
    if (i < 0 || p < from || p > to)
        return null;
    const k = bracketMatch(t, p, from, to);
    return k < 0 ? null : [p, k];
}

// Where } (or {, not `forward`) goes from p, `count` times: to the blank
// line after the paragraph (before it), or for the last of them, to the
// text's end (its start) if there's none. -1 if it's there before that, as
// vim's fail. `startOf` as textObject's.
function paragraphs(t, p, count, forward, startOf) {
    const empty = ls => isEmptyLine(t, startOf ? startOf(ls) : ls);
    for (let i = 1; ; i++) {
        const q = forward ? nextParagraph(t, p, empty) : prevParagraph(t, p, empty);
        if (q < 0)
            return i < count ? -1 : forward ? t.length : 0;
        if (i === count)
            return q;
        p = q;
    }
}

// The next blank line after p's paragraph, or -1, where `empty(ls)` says
// whether the line that starts at ls is.
function nextParagraph(t, p, empty) {
    const n = t.length;
    let q = lineStart(t, p);
    while (q < n && empty(q))
        q = lineEnd(t, q) + 1;
    while (q < n) {
        const le = lineEnd(t, q);
        if (le >= n)
            return -1;
        q = le + 1;
        if (empty(q))
            return q;
    }
    return -1;
}

// The one before it, or -1.
function prevParagraph(t, p, empty) {
    let q = lineStart(t, p);
    while (q > 0 && empty(q))
        q = lineStart(t, q - 1);
    while (q > 0) {
        q = lineStart(t, q - 1);
        if (empty(q))
            return q;
    }
    return -1;
}

// ---- Text objects ----------------------------------------------------------
// Vim's, `count` of them, from p (after an operator, or in visual mode with
// one character selected), or with `from` (visual mode's other end), those
// that go on from what's selected (`vawaw`, `vi(i(`), `lines` saying whether
// that's whole lines. Each returns { start, end, linewise } with `end`
// exclusive, or null. `startOf(ls)` says where the line that starts at ls
// starts for them (after its prefix in Koil's listing, see Vim.qml's
// prefixEnd), ls if not given.

function textObject(t, p, obj, count, startOf, from, lines) {
    const selecting = from !== undefined;
    if (from === p)
        from = undefined;
    const more = from !== undefined;
    // What's selected, both ends included.
    const lo = more ? Math.min(from, p) : p, hi = more ? charEnd(t, Math.max(from, p)) : p;
    switch (obj.ch) {
    case "w":
    case "W":
        return wordObject(t, p, obj.around, obj.ch === "W", count, from, startOf || (ls => ls));
    case "p":
        return paragraphObject(t, p, obj.around, count, more ? from : undefined, lines, startOf);
    case "\"":
    case "'":
    case "`": {
        const r = quoteObject(t, p, obj.around, obj.ch, count);
        // Another string after those selected.
        return r && more && obj.around && from < r.start ? { start: from, end: r.end, linewise: false } : r;
    }
    case "(":
    case ")":
    case "b":
        return blockObject(t, lo, hi, obj, "(", ")", count);
    case "[":
    case "]":
        return blockObject(t, lo, hi, obj, "[", "]", count);
    case "{":
    case "}":
    case "B":
        return blockObject(t, lo, hi, obj, "{", "}", count);
    case "t":
        return tagObject(t, lo, selecting ? charEnd(t, Math.max(lo, hi - 1)) : lo, obj.around, count, more);
    default:
        return blockObject(t, lo, hi, obj, "<", ">", count);
    }
}

// iw, aw, iW and aW, as vim's current_word goes through the text: `aw` is a
// word and the blanks after it (or, with none there, those before it, but
// not a line's indent), or from a blank, the blanks and the word after
// them; `iw` a word or the blanks between two. More of them go on to the
// next lines. A line break counts as a blank there, and an empty line as a
// word. `to` is where visual mode's cursor goes (and `anchor` its other
// end, going back from `from`).
function wordObject(t, p, around, big, count, from, startOf) {
    const n = t.length;
    let q = p;
    const cls = i => classAt(t, i, big);
    const lineBegin = i => Math.max(startOf(lineStart(t, i)), 0);
    const atBegin = () => q <= lineBegin(q);
    const emptyLine = () => atBegin() && (q >= n || t[q] === "\n");
    // One character on: 0, 2 at the line's end, 1 on the next line, or -1
    // at the text's.
    const inc = () => {
        if (q >= n)
            return -1;
        if (t[q] === "\n") {
            q = startOf(q + 1);
            return 1;
        }
        q = charEnd(t, q);
        return q >= n || t[q] === "\n" ? 2 : 0;
    };
    const dec = () => {
        const b = lineBegin(q);
        if (q > b) {
            q = charStart(t, q - 1);
            return 0;
        }
        const ls = lineStart(t, q);
        if (ls === 0)
            return -1;
        q = ls - 1;
        return 1;
    };
    // The same, over a line's end (but an empty line's).
    const incl = () => {
        const r = inc();
        return r >= 1 && !atBegin() ? inc() : r;
    };
    const decl = () => {
        const r = dec();
        return r === 1 && !atBegin() ? dec() : r;
    };
    // To the end of the class c the cursor is in, one past it.
    const skip = (c, step) => {
        while (cls(q) === c) {
            if (step() === -1)
                return false;
        }
        return true;
    };
    // To the start of the run of the cursor's class, on its line.
    const back = () => {
        const c = cls(q);
        while (!atBegin()) {
            dec();
            if (cls(q) !== c) {
                inc();
                break;
            }
        }
    };
    // w, but not past the line's end (vim's fwd_word with `eol`).
    const wordForward = () => {
        const c = cls(q), last = lineEnd(t, q) >= n;
        let r = inc();
        if (r === -1 || r >= 1 && last)
            return false;
        if (r >= 1)
            return true;
        if (c !== 0) {
            while (cls(q) === c) {
                r = inc();
                if (r !== 0)
                    return true;
            }
        }
        while (cls(q) === 0) {
            if (emptyLine())
                break;
            r = inc();
            if (r !== 0)
                return true;
        }
        return true;
    };
    // e, which stays at a word's end (`stop`) and stops at an empty line.
    const wordEndForward = () => {
        const c = cls(q);
        if (inc() === -1)
            return false;
        if (cls(q) === c && c !== 0) {
            if (!skip(c, inc))
                return false;
        } else if (c === 0) {
            while (cls(q) === 0) {
                if (emptyLine())
                    return true;
                if (inc() === -1)
                    return false;
            }
            if (!skip(cls(q), inc))
                return false;
        }
        dec();
        return true;
    };
    // b, and ge past the blanks, each stopping as vim's do for this.
    const wordBack = () => {
        const c = cls(q);
        if (dec() === -1)
            return false;
        if (c === cls(q) || c === 0) {
            while (cls(q) === 0) {
                if (emptyLine())
                    return true;
                if (dec() === -1)
                    return true;
            }
            if (!skip(cls(q), dec))
                return true;
        }
        inc();
        return true;
    };
    const wordEndBack = () => {
        const c = cls(q);
        let r = dec();
        if (r === -1)
            return false;
        if (r === 1)
            return true;
        if (c !== 0) {
            while (cls(q) === c) {
                r = dec();
                if (r !== 0)
                    return true;
            }
        }
        while (cls(q) === 0) {
            if (emptyLine())
                break;
            r = dec();
            if (r !== 0)
                return true;
        }
        return true;
    };
    const left = () => {
        if (atBegin())
            return false;
        q = charStart(t, q - 1);
        return true;
    };

    let start = from, inclusive = true, blanksAfter = false;
    if (from === undefined) {
        back();
        start = q;
        if ((cls(q) === 0) === around) {
            if (!wordEndForward())
                return null;
        } else {
            wordForward();
            if (atBegin())
                decl();
            else
                left();
            blanksAfter = around;
        }
        count--;
    }
    for (; count > 0; count--) {
        inclusive = true;
        if (from !== undefined && q < from) {
            if (decl() === -1)
                return null;
            if (around !== (cls(q) !== 0)) {
                if (!wordBack())
                    return null;
            } else {
                if (!wordEndBack())
                    return null;
                incl();
            }
        } else {
            if (incl() === -1)
                return null;
            if (around !== (cls(q) === 0)) {
                if (!wordForward() && count > 1)
                    return null;
                // Just past a line break, which isn't taken then.
                if (!left())
                    inclusive = false;
            } else if (!wordEndForward()) {
                return null;
            }
        }
    }
    if (blanksAfter && (cls(q) !== 0 || atBegin() && !inclusive)) {
        const end = q;
        q = start;
        if (left()) {
            back();
            if (cls(q) === 0 && !atBegin())
                start = q;
        }
        q = end;
    }
    if (from !== undefined && q < from)
        return { start: q, end: charEnd(t, from), linewise: false, anchor: from, to: q };
    return { start: start, end: !inclusive || q >= n || t[q] === "\n" ? q : charEnd(t, q), linewise: false,
        to: q };
}

// i" and a" (and ' and `): the string on p's line that p is in, or the next
// one. Two (`2i"`) are the string with its quotes, but no blanks.
function quoteObject(t, p, around, q, count) {
    const ls = lineStart(t, p), le = lineEnd(t, p);
    const quotes = [];
    for (let i = ls; i < le; i++)
        if (t[i] === q && (i === ls || t[i - 1] !== "\\"))
            quotes.push(i);
    let open = -1, close = -1;
    for (let k = 0; k + 1 < quotes.length; k += 2)
        if (p >= quotes[k] && p <= quotes[k + 1]) {
            open = quotes[k];
            close = quotes[k + 1];
            break;
        }
    if (open < 0)
        for (let k = 0; k + 1 < quotes.length; k += 2)
            if (quotes[k] > p) {
                open = quotes[k];
                close = quotes[k + 1];
                break;
            }
    if (open < 0)
        return null;
    if (!around)
        return count > 1 ? { start: open, end: close + 1, linewise: false }
            : { start: open + 1, end: close, linewise: false };
    let s = open, e = close + 1;
    let e2 = e;
    while (e2 < le && isBlank(t[e2]))
        e2++;
    if (e2 > e)
        e = e2;
    else
        while (s > ls && isBlank(t[s - 1]))
            s--;
    return { start: s, end: e, linewise: false };
}

// The nearest `open` at from or before it that isn't closed by there, or -1.
function unclosed(t, from, open, close) {
    let depth = 0;
    for (let k = from; k >= 0; k--) {
        if (t[k] === close) {
            depth++;
        } else if (t[k] === open) {
            if (depth === 0)
                return k;
            depth--;
        }
    }
    return -1;
}

// i( and a( and the other brackets: the pair `count` out from the one
// around [lo, hi) (one character's, or what's selected: if that's all of
// it, the next one out), or as Neovim's, the next pair after lo if it's in
// none (but not for `obj.near`).
function blockObject(t, lo, hi, obj, open, close, count) {
    const pair = o => {
        let c = o, depth = 0;
        for (; c < t.length; c++) {
            if (t[c] === open)
                depth++;
            else if (t[c] === close && --depth === 0)
                break;
        }
        if (c >= t.length)
            return null;
        if (obj.around)
            return { start: o, end: c + 1, linewise: false };
        // A closing bracket alone on its line keeps it, indent and all: up to
        // the line before, whole lines if the opening one ends its line. A
        // selection takes the last line break too.
        const cls = lineStart(t, c), alone = cls > o && /^[ \t]*$/.test(t.slice(cls, c));
        if (t[o + 1] === "\n")
            return alone && cls > o + 2 ? { start: o + 2, end: cls, linewise: true }
                : { start: o + 2, end: alone ? cls : c, linewise: false };
        return alone ? { start: o + 1, end: cls - 1, linewise: false, to: cls - 1 }
            : { start: o + 1, end: c, linewise: false };
    };
    const more = hi > lo;
    let o = !more && t[lo] === open ? lo : unclosed(t, lo - 1, open, close);
    if (o < 0) {
        if (obj.near)
            return null;
        for (let i = 0; i < count; i++) {
            let depth = 0;
            for (o = (i === 0 ? lo : o) + 1; o < t.length && (t[o] !== open || depth > 0); o++) {
                if (t[o] === close)
                    depth++;
                else if (t[o] === open)
                    depth--;
            }
            if (o >= t.length)
                return null;
        }
        return pair(o);
    }
    for (let i = 1; i < count; i++) {
        o = unclosed(t, o - 1, open, close);
        if (o < 0)
            return null;
    }
    const r = pair(o);
    if (!r || !more || r.start < lo || (r.to === undefined ? r.end : r.to + 1) > hi)
        return r;
    o = unclosed(t, o - 1, open, close);
    return o < 0 ? null : pair(o);
}

// it and at: the `count`th pair of tags out from lo (see tagPair), or with
// `more` than a character selected, from [lo, hi), or if what's in it is
// all that's selected, the pair itself.
function tagObject(t, lo, hi, around, count, more) {
    const pair = tagPair(t, lo, count, more ? hi : undefined);
    if (!pair)
        return null;
    const all = { start: pair.o1, end: pair.c2, linewise: false }, inner = { start: pair.o2, end: pair.c1, linewise: false };
    return around || hi > lo && inner.start === lo && inner.end === hi ? all : inner;
}

// The `count`th pair of tags out from p (an HTML or XML element p is in,
// its tags too), as { o1, o2, c1, c2 }: [o1, o2) the opening tag, [c1, c2)
// the closing one. A closing tag pairs with the nearest open one of its
// name, leaving those between unpaired (`<br>`, an `<li>` with no
// `</li>`); a tag ending with `/>` has no pair. With `end`, those out from
// [p, end), which it's inside of. Null if there's none.
function tagPair(t, p, count, end) {
    const around = [];
    eachTagPair(t, (o, c, depth) => {
        // Pairs are nested or apart, so those p is in close innermost first.
        if (end === undefined ? o.start <= p && p < c.end : o.start < p && end <= c.end)
            around.push({ o1: o.start, o2: o.end, c1: c.start, c2: c.end });
        return around.length >= count || depth === 0 && c.start > p;
    });
    return around[count - 1] || null;
}

// A tag, as tagPair takes them: `<name …>`, `</name>`, or `<name …/>`.
const tagSource = "<(\\/?)([A-Za-z][^\\s\\/>]*)[^<>]*>";

// Calls fn(o, c, depth) for each pair of t's tags (see tagPair), in the
// order they close: o and c the opening and closing tags' { start, end },
// and depth how many are open around them. fn returning true stops it.
function eachTagPair(t, fn) {
    const re = new RegExp(tagSource, "g"), open = [];
    let m;
    while ((m = re.exec(t))) {
        const end = m.index + m[0].length;
        if (!m[1]) {
            if (m[0][m[0].length - 2] !== "/")
                open.push({ name: m[2], start: m.index, end: end });
            continue;
        }
        let k = open.length - 1;
        while (k >= 0 && open[k].name !== m[2])
            k--;
        if (k < 0)
            continue;
        const o = open[k];
        open.length = k;
        if (fn(o, { start: m.index, end: end }, k))
            return;
    }
}

// ip and ap, as vim's current_par: the lines of a paragraph, or the blank
// ones between two (with only blanks too, unlike } and {), each of `count`
// one of them for ip, and for ap a paragraph with the blank lines after it
// (or, from a blank line, those before it; or with none after the last
// one, those before the first). `from`, on another line, goes on with more
// of them, as many characters as were selected.
function paragraphObject(t, p, around, count, from, lines, startOf) {
    const n = t.length;
    // By the lines' starts: the next one (-1 for none), and the one before.
    const next = ls => {
        const le = lineEnd(t, ls);
        return le < n ? le + 1 : -1;
    };
    const prev = ls => ls > 0 ? lineStart(t, ls - 1) : -1;
    const blank = ls => {
        if (startOf)
            ls = startOf(ls);
        while (ls < n && isBlank(t[ls]))
            ls++;
        return isEmptyLine(t, ls);
    };
    let s = lineStart(t, p);
    const extended = () => {
        const back = from !== undefined && p < from, step = back ? prev : next;
        for (let i = 0; i < count; i++) {
            if (step(s) < 0)
                return null;
            let was = null;
            for (let k = 0; k < (around ? 2 : 1); k++) {
                const q = step(s);
                if (q < 0 || was === blank(q))
                    break;
                was = blank(q);
                s = q;
                for (let r = step(s); r >= 0 && blank(r) === was; r = step(s))
                    s = r;
            }
        }
        const a = from === undefined ? p : from;
        return { start: Math.min(a, s), end: Math.max(a, s), linewise: false, anchor: a, to: s };
    };
    if (from !== undefined && lineStart(t, from) !== s)
        return extended();
    const white = blank(s), here = s;
    for (let q = prev(s); q >= 0 && blank(q) === white; q = prev(q))
        s = q;
    // The last line taken, -1 for the one before s.
    let e = -1;
    const after = () => e < 0 ? s : next(e);
    const take = wanted => {
        for (let q = after(); q >= 0 && blank(q) === wanted; q = after())
            e = q;
    };
    take(true);
    let i = count - (!around && white ? 1 : 0);
    while (i-- > 0) {
        const q = after();
        if (q < 0)
            return null;
        const blanks = !around && blank(q);
        if (!blanks)
            take(false);
        if (i === 0 && white && around)
            break;
        if (around || blanks)
            take(true);
    }
    if (around && !white && !blank(e)) {
        for (let q = prev(s); q >= 0 && blank(q); q = prev(q))
            s = q;
    }
    // Lines selected already, and only that one: more of them.
    if (lines && s === e) {
        s = here;
        return extended();
    }
    return { start: s, end: Math.min(lineEnd(t, e) + 1, n), linewise: true, to: e };
}

// ---- Strings and pairs -----------------------------------------------------

function isWordAt(t, i) {
    return i >= 0 && classAt(t, i) >= 2;
}

// Whether the quote at i comes after a string's prefix, as in Python's
// f'…' or rb'…', rather than in a word, as in it's (as syntax.rs's
// after_prefix).
function afterPrefix(t, i) {
    let start = i;
    while (start > 0 && /[A-Za-z]/.test(t[start - 1]) && i - start < 3)
        start--;
    return !isWordAt(t, start - 1) && /^(?:[rbfu]|rb|br|fr|rf)$/i.test(t.slice(start, i));
}

// Whether a \ escapes the character at i (an odd number of them before it).
function escaped(t, i) {
    let n = 0;
    while (i - n - 1 >= 0 && t.charCodeAt(i - n - 1) === 92)
        n++;
    return n % 2 === 1;
}

// Whether the file `name` is text rather than code, whose brackets and
// quotes are the prose's: by its extension, or the scratchpad, which has
// no name.
function isProse(name) {
    return !name || /\.(?:txt|text|md|markdown|rst|org|adoc|log)$/i.test(name);
}

// The quotes typing one closes in the file `name` (see Auto pairs in
// docs/vim.md): not those that mostly come alone there, as ' in Rust's
// lifetimes, Lisp's quoting and prose, or a comment's " in vim's scripts.
function pairedQuotes(name) {
    if (/\.(?:clj[cs]?|edn|el|lisp|scm|rkt|mli?|tex)$/i.test(name))
        return "\"";
    if (isProse(name) || /\.(?:rs|hs)$/i.test(name))
        return "\"`";
    return /(?:\.vim|vimrc)$/i.test(name) ? "'`" : "\"'`";
}

// Whether the quote or bracket ch typed at i would be escaped, rather than
// close what's open: not a backquote, whose \ is most often code's in
// prose (`C:\`), as codeScanner has it.
function closingEscaped(t, i, ch) {
    return ch !== "`" && escaped(t, i);
}

// How many of the quote q are in the line's part `s`, but escaped ones
// and apostrophes (don't).
function countQuotes(s, q) {
    let n = 0;
    for (let i = s.indexOf(q); i >= 0; i = s.indexOf(q, i + 1)) {
        if (!closingEscaped(s, i, q)
                && !(q === "'" && isWordAt(s, i - 1) && isWordAt(s, i + 1) && !afterPrefix(s, i)))
            n++;
    }
    return n;
}

// What closes `ch` if typed at p in t, for Koil to put after the cursor
// (see Auto pairs in docs/vim.md), or "" for nothing: ch is neither a
// bracket nor one of the quotes that pair in the file `name` (none do for
// null), or closing it there is more likely in the way. `opensAbove(i,
// ls)` is whether the closing bracket at i is one Koil put in whose opening
// one is before ls, the line's start.
function closerOf(t, p, ch, name, opensAbove) {
    const quotes = name === null ? "" : pairedQuotes(name);
    const close = { "(": ")", "[": "]", "{": "}" }[ch] || (quotes.includes(ch) ? ch : "");
    // After a \, also an escaped one ("\\(" is a regex's \().
    if (!close || t[p - 1] === "\\")
        return "";
    const ls = lineStart(t, p), le = lineEnd(t, p), before = t.slice(ls, p), after = t.slice(p, le);
    // Only before a blank, a sign that can follow what it closes, or the
    // end of the string it's typed in: before anything else, it's put
    // around that.
    if (after && !/^[\s)\]}>,;:.=]/.test(after)
            && !("\"'`".includes(after[0]) && countQuotes(before, after[0]) % 2 === 1))
        return "";
    if (close === ch) {
        // Not an apostrophe, nor what ends a string (maybe one from a line
        // above), goes on to three quotes, or is the character '"'; nor
        // one whose other is after it on the line, or in another's string.
        // A ' after a prefix is a string's only in Python: u's is of u.
        const last = before[before.length - 1], prefix = (ch !== "'" || /\.pyw?$/i.test(name)) && afterPrefix(t, p);
        return last && (")]}.!?\"'`".includes(last) || isWordAt(t, p - 1) && !prefix)
            || quotes.split("").some(q => countQuotes(before, q) % 2 === 1) || countQuotes(after, ch) % 2 === 1
            ? "" : close;
    }
    if (!after.includes(close))
        return close;
    // Not if it's the one a bracket after it on the line lacks.
    let lacking = 0, open = 0;
    for (let i = p, depth = 0; i < le; i++) {
        if (t[i] === ch)
            depth++;
        else if (t[i] === close && depth > 0)
            depth--;
        else if (t[i] === close && !opensAbove(i, ls))
            lacking++;
    }
    for (let i = p - 1, depth = 0; i >= ls; i--) {
        if (t[i] === close)
            depth++;
        else if (t[i] === ch && depth > 0)
            depth--;
        else if (t[i] === ch)
            open++;
    }
    return lacking > open ? "" : close;
}

// ---- Indent ----------------------------------------------------------------

// A level of indent in t: a tab if more of its lines (of the first 2000)
// start with one than with a space, else 2, 4 or 8 spaces, as a line most
// often goes in by from the one before it (not by others: a line lined up
// with something), if lines do twice or more (one may be a mistake, as
// in text to reindent), else 4, or in a YAML file (`name`, if given), 2,
// as nearly all have it.
function indentUnit(t, name) {
    let tabs = 0, spaces = 0, last = 0;
    const steps = {};
    for (let ls = 0, n = 0; ls < t.length && n < 2000; n++) {
        let le = t.indexOf("\n", ls);
        if (le < 0)
            le = t.length;
        let e = ls;
        while (e < le && isBlank(t[e]))
            e++;
        if (e < le) {
            if (t[ls] === "\t") {
                tabs++;
            } else if (e > ls) {
                spaces++;
                const step = e - ls - last;
                if (step === 2 || step === 4 || step === 8)
                    steps[step] = (steps[step] || 0) + 1;
            }
            last = t[ls] === "\t" ? 0 : e - ls;
        }
        ls = le + 1;
    }
    if (tabs > spaces)
        return "\t";
    let best = name && yamlFiles.test(name) && !(steps[4] >= 2) ? 2 : 4;
    for (const s in steps)
        if (steps[s] >= 2 && steps[s] > (steps[best] || 0))
            best = Number(s);
    return " ".repeat(best);
}

// The starts of t's tags that pair with another (see tagPair), in order:
// an opening one with a closing one of its name, so `List<String>` isn't
// taken for a tag. An array, not a Set: V4's takes time in proportion to
// its size for each add and lookup (40,000 adds took 2 s).
function pairedTags(t) {
    const paired = [];
    eachTagPair(t, (o, c) => {
        paired.push(o.start, c.start);
    });
    return paired.sort((a, b) => a - b);
}

// Reads t's lines for their brackets (( [ {) and tags, as `=` and `g=`
// go by them: not those in strings and comments (those syntax.rs
// colors), nor a tag with no closing tag of its name (see pairedTags). A
// /* */ or <!-- --> comment, and a """ or ''' string (which syntax.rs
// doesn't know), can go on to the lines after, so every line is read, in
// order from t's start. With `hashes`, a # first on a line or after a
// blank always starts a comment, as in Python, YAML and shell, not only
// before a blank or a sign. Gives a function of a line (from `first`,
// after its indent, to `le`, its end) that gives
//   tokens: its brackets and tags, as { kind, close, at, end }
//   inComment: the comment (or """ string) it starts in, or null
//   comment: the one it ends in, going on to the next line, or null, as
//     { close, indent }: the same on each of its lines, with the indent
//     the caller gives it (null at first)
//   codeStart: where its code starts: after the comment it starts in, if
//     that ends on it (else le), or `first`
//   codeEnd: where the comment or string it ends in starts, else le
function codeScanner(t, hashes) {
    // Whether a tag that pairs starts at i, which only goes on.
    const paired = t.indexOf("</") >= 0 ? pairedTags(t) : [];
    let next = 0;
    const pairedAt = i => {
        while (next < paired.length && paired[next] < i)
            next++;
        return paired[next] === i;
    };
    const tagAt = new RegExp(tagSource, "y");
    const blankOr = (i, signs) => i < 0 || isBlank(t[i]) || t[i] === "\n" || signs.includes(t[i]);
    const signs = /[\/<#"'`()[\]{}]/g;
    // Whether a // at i is a division (`range(n // 2)`), as syntax.rs
    // has it: its line goes on to close a bracket opened before it (on
    // the line, in `tokens`), counting brackets as they come.
    const divides = (i, le, tokens) => {
        let open = 0;
        for (const k of tokens)
            if ("([{".includes(k.kind))
                open = k.close ? Math.max(open - 1, 0) : open + 1;
        for (let j = i + 2, rest = 0; open > 0 && j < le; j++) {
            const b = "([{)]}".indexOf(t[j]);
            if (b >= 3 && rest-- === 0)
                return true;
            if (b >= 0 && b < 3)
                rest++;
        }
        return false;
    };
    let comment = null;
    return (first, le) => {
        const tokens = [], inComment = comment;
        let i = first, codeEnd = le;
        if (comment) {
            const end = t.indexOf(comment.close, first);
            if (end < 0 || end >= le) {
                i = le;
                codeEnd = first;
            } else {
                i = end + comment.close.length;
                comment = null;
            }
        }
        const codeStart = Math.min(i, le);
        while (i < le) {
            // To the next character that can start something.
            signs.lastIndex = i;
            const found = signs.exec(t);
            if (!found || found.index >= le)
                break;
            i = found.index;
            const c = found[0];
            if (c === "/" && t[i + 1] === "/" && blankOr(i - 1, ";{}") && !divides(i, le, tokens)) {
                codeEnd = i;
                break;
            }
            const close = c === "/" && t[i + 1] === "*" && blankOr(i - 1, "({[,;=") ? "*/"
                : t.startsWith("<!--", i) ? "-->"
                : (c === "\"" || c === "'") && t.startsWith(c + c + c, i) ? c + c + c : null;
            if (close) {
                const end = t.indexOf(close, i + (close === "*/" || close === "-->" ? 2 : 3));
                if (end < 0 || end >= le) {
                    comment = { close: close, indent: null };
                    codeEnd = i;
                    break;
                }
                i = end + close.length;
                continue;
            }
            if (c === "#" && blankOr(i - 1, "") && (hashes || i + 1 >= le || isBlank(t[i + 1])
                    || t[i + 1] === "!" && t[i + 2] !== "[" || "#-=*/~:+|".includes(t[i + 1]))) {
                codeEnd = i;
                break;
            }
            if ((c === "\"" || c === "`" || c === "'" && (!isWordAt(t, i - 1) || afterPrefix(t, i))) && t[i - 1] !== "\\") {
                // A string, if it ends on the line (a ' one at a ' no word
                // goes on from: not it's, nor &'a).
                let j = t.indexOf(c, i + 1);
                while (j >= 0 && j < le && c !== "`" && escaped(t, j))
                    j = t.indexOf(c, j + 1);
                if (j >= 0 && j < le && !(c === "'" && isWordAt(t, j + 1))) {
                    i = j + 1;
                    continue;
                }
            }
            const b = "([{)]}".indexOf(c);
            if (b >= 0) {
                tokens.push({ kind: "([{"[b % 3], close: b >= 3, at: i, end: i + 1 });
            } else if (c === "<" && pairedAt(i)) {
                tagAt.lastIndex = i;
                const m = tagAt.exec(t);
                tokens.push({ kind: "<" + m[2], close: m[1] === "/", at: i, end: i + m[0].length });
                i += m[0].length;
                continue;
            }
            i++;
        }
        return { tokens: tokens, inComment: inComment, comment: comment, codeStart: codeStart, codeEnd: codeEnd };
    };
}

// The blanks the line at ls starts with, up to p.
function indentOf(t, ls, p) {
    let e = ls;
    while (e < p && isBlank(t[e]))
        e++;
    return t.slice(ls, e);
}

// Files whose `if (…)` can be of the one line under it, with no brackets;
// Python's; and YAML's (see readIndents).
const soloFiles = /\.(?:c|cc|cpp|cxx|h|hh|hpp|hxx|m|mm|ino|[cm]?[jt]sx?|qml|java|cs|php|dart|kts?|glsl|vert|frag|hlsl|metal)$/i;
const pythonFiles = /\.(?:pyw?|pyi)$/i, yamlFiles = /\.ya?ml$/i;

// What the lines up to p in t say of the indent of one after p's, in the
// file `name`, which isn't prose (see Auto-indent in docs/vim.md), read for
// their brackets as `=` reads them, from `lines` lines above p's, as a file
// can be long and this is at every Enter; Python's from a def or class
// above those, so that the first isn't in a docstring, whose end would then
// be read as another's start. `unit()` gives a level of indent. Gives
//   open: the brackets open at p, the innermost last, as { kind, indent }:
//     "(", "[" or "{", and the indent of the line it opens on
//   next: the indent of a line after p's
//   head: if p's line is an `if (…)`, an `else` or the like, that only the
//     next line is under, its indent, else null
//   missed: whether p's line closes a bracket opened above what was read
function readIndents(t, p, name, lines, unit) {
    const solos = soloFiles.test(name), python = pythonFiles.test(name), yaml = yamlFiles.test(name);
    const line = lineStart(t, p);
    let from = line;
    for (let n = 1; n < lines && from > 0 && p - from < 100000; n++)
        from = lineStart(t, from - 1);
    if (python && lines > 1)
        from = Math.max(0, ...["def ", "class ", "async def "].map(s => t.lastIndexOf("\n" + s, from) + 1));
    const u = t.slice(from, p), open = [];
    const scan = codeScanner(u, python || yaml || /\.(?:sh|bash|zsh)$/i.test(name));
    // After lines of `if (…)` and the like with no brackets: the indent of
    // the first, where the one after theirs goes.
    let waiting = null;
    for (let ls = 0; ; ) {
        const le = lineEnd(u, ls), indent = indentOf(u, ls, le), first = ls + indent.length;
        const read = scan(first, le);
        const code = u.slice(first, Math.max(first, read.codeEnd)).replace(/[ \t]+$/, "");
        let next = indent, head = null, missed = false;
        // Not a comment (nor one `=` doesn't know, which starts its line).
        if (read.inComment === null && code && !/^(?:;|--|%)/.test(code)) {
            // Where the line after it goes, once what it starts is done: a
            // line after Python's `return` is out of its block.
            const back = waiting !== null ? waiting
                : python && /^(?:return|raise|pass|break|continue)\b/.test(code)
                ? indent.slice(0, Math.max(0, indent.length - unit().length)) : indent;
            let kept = open.length, closed = null;
            waiting = null;
            if (solos && /^(?:(?:\}\s*)?else|do)$/.test(code)) {
                head = indent;
                waiting = back;
            }
            // Where the ( of an `if (…)` the line starts with is.
            const solo = solos ? /^(?:(?:\}\s*)?else\s+)?(?:if|for|while)\b[^(]*/.exec(code) : null;
            for (const k of read.tokens) {
                if (!"([{".includes(k.kind))
                    continue;
                if (!k.close) {
                    open.push({ kind: k.kind, indent: indent, back: back, end: k.end,
                        solo: solo !== null && k.at === first + solo[0].length });
                    continue;
                }
                let i = open.length - 1;
                while (i >= 0 && open[i].kind !== k.kind)
                    i--;
                if (i < 0) {
                    missed = true;
                    continue;
                }
                if (i < kept) {
                    kept = i;
                    closed = open[i];
                }
                if (open[i].solo && k.end === first + code.length) {
                    head = open[i].indent;
                    waiting = open[i].back;
                }
                open.length = i;
            }
            // A line that starts by closing is as deep as what it closes,
            // or as the user has it.
            const starts = ")]}".includes(code[0]);
            const after = !closed ? back : starts && closed.back === closed.indent ? indent : closed.back;
            const at = closed && !starts ? closed.indent : indent;
            const last = open[open.length - 1];
            if (open.length > kept) {
                // As PEP 8 has it, under what follows the bracket, if
                // anything does.
                const rest = python ? /^[ \t]*(?=\S)/.exec(u.slice(last.end, first + code.length)) : null;
                next = rest ? indent + " ".repeat(last.end + rest[0].length - first) : at + unit();
            } else if (head !== null) {
                next = head + unit();
            } else if (yaml) {
                // A list item's keys are under its first.
                const item = /^(?:- +)*/.exec(code)[0], key = /^["'\w][^#]*?:(?: |$)/.test(code.slice(item.length));
                next = at + (key ? " ".repeat(item.length) : "") + (/:(?: *[|>][-+\d]*)?$/.test(code) ? unit() : "");
            } else {
                next = python && /:$/.test(code) ? at + unit() : after;
            }
        }
        if (ls + from >= line)
            return { open: open, next: read.comment ? indent : next, head: head,
                missed: missed && !")]}".includes(code[0]) };
        ls = le + 1;
    }
}

// The indent of a line Enter starts at p in t (see Auto-indent in
// docs/vim.md): in prose, the one of p's line, else as readIndents says, or
// if it starts with `closing`, a closing bracket, as deep as the line the
// one it closes is on. It reads `lines` lines, or more if the bracket a line
// closes is further up, but not a very long line (a minified file's).
function indentAfter(t, p, name, lines, unit, closing) {
    const ls = lineStart(t, p), indent = indentOf(t, ls, p);
    if (isProse(name) || p - ls > 10000)
        return indent;
    if (closing)
        return closingIndent(t, p, name, lines, unit, closing) ?? indent;
    const read = readIndents(t, p, name, lines, unit);
    return read.missed && lines > 1 ? readIndents(t, p, name, 40 * lines, unit).next : read.next;
}

// The indent of the line that the bracket `closing` at p would close one
// on, as indentAfter reads them, or null if it's not that far up.
function closingIndent(t, p, name, lines, unit, closing) {
    const opener = openerOf(readIndents(t, p, name, lines, unit).open, closing)
        || lines > 1 && openerOf(readIndents(t, p, name, 40 * lines, unit).open, closing);
    return opener ? opener.indent : null;
}

// The one of `open` (see readIndents) that the bracket `close` closes, or
// undefined.
function openerOf(open, close) {
    const kind = "([{"[")]}".indexOf(close)];
    return open.slice().reverse().find(b => b.kind === kind);
}

// The indents `=` gives the lines in `spans` ({ from, to }: the starts of
// a span's first and last lines, in order), by the brackets (( [ {) and
// the tags around them, as vim's C-indenting does without knowing the
// language: a line in brackets goes `unit` deeper than the line they
// open on, one that starts by closing them as deep as that line, a blank
// line has none, and a line in no brackets keeps its own (a block of
// Python or YAML stays as it is). Brackets in strings and comments don't
// count (see codeScanner). In a /* */ comment, a line starting with *
// goes a space deeper than the comment's first line, and others stay. A
// line's indent starts where textStart(its start) says (after the
// listing's prefix). Gives the edits, as { start, end, text }, for the
// lines whose indent changes.
function reindent(t, spans, unit, textStart) {
    const scan = codeScanner(t, false);
    // The brackets and tags open, as { kind, indent, line, level }: the
    // indent of the line each opens on, and whether it's the first still
    // open of its line, which a level of indent is for.
    const stack = [], edits = [];
    const pop = kind => {
        for (let k = stack.length - 1; k >= 0; k--) {
            if (stack[k].kind === kind) {
                const e = stack[k];
                stack.length = k;
                return e;
            }
        }
        return null;
    };
    const last = spans[spans.length - 1].to;
    let s = 0;
    for (let ls = 0, line = 0; ls <= last; line++) {
        let le = t.indexOf("\n", ls);
        if (le < 0)
            le = t.length;
        while (s < spans.length && spans[s].to < ls)
            s++;
        const inRange = s < spans.length && spans[s].from <= ls;
        const ts = textStart(ls);
        let first = ts;
        while (first < le && isBlank(t[first]))
            first++;
        const old = t.slice(ts, first);
        const read = scan(first, le), tokens = read.tokens, inComment = read.inComment;
        // Its indent: as its opener's line, if it starts by closing (the
        // outermost it closes), else a level deeper than the line the
        // innermost level opened on.
        let indent = null, k = 0, popped = null;
        if (inComment) {
            indent = inComment.close === "*/" && inComment.indent !== null && t[first] === "*"
                ? inComment.indent + " " : null;
        } else {
            for (let at = first; k < tokens.length && tokens[k].close && tokens[k].at === at; k++) {
                popped = pop(tokens[k].kind) || popped;
                at = tokens[k].end;
                while (at < le && isBlank(t[at]))
                    at++;
            }
            if (popped) {
                indent = popped.indent;
            } else {
                for (let e = stack.length - 1; e >= 0 && indent === null; e--)
                    if (stack[e].level)
                        indent = stack[e].indent + unit;
            }
        }
        if (first >= le)
            indent = "";
        if (inRange && indent !== null && indent !== old)
            edits.push({ start: ts, end: first, text: indent });
        const now = inRange && indent !== null ? indent : old;
        if (read.comment && read.comment.indent === null)
            read.comment.indent = now;
        for (; k < tokens.length; k++) {
            if (tokens[k].close)
                pop(tokens[k].kind);
            else
                stack.push({ kind: tokens[k].kind, indent: now, line: line, level: false });
        }
        let lowest = -1;
        for (let e = stack.length - 1; e >= 0 && stack[e].line === line; e--)
            lowest = e;
        if (lowest >= 0)
            stack[lowest].level = true;
        ls = le + 1;
    }
    return edits;
}

// The indents `g=` gives the lines in `spans` (as reindent's), guessed
// from the lines around them, for Python and YAML, whose blocks only
// indents show (see Guessed indent). A line opens a level if it leaves a
// bracket or tag open (as = reads them, see codeScanner, with # always a
// comment) or ends with : or \ (but a : in brackets, a dict's key's). A
// span's first line (one alone, or a block put where it doesn't fit)
// goes where the line above it lets it: a level deeper if that opens one
// (under what follows a bracket on its line, if anything does), else at
// its level or at that of a line it's in, whichever it was nearest, or,
// after a list's item (`- a: 1`), at the item's text if it was that deep;
// alone, it also goes deep enough for the line below. The span's other
// lines keep their places among themselves, moved with the first, but
// for what can't be meant: a line not deeper than a bracket or \ above
// it goes deeper, as the first would; one a column deeper than a line
// that opens none goes back to it; and one shallower than the line
// above, out of brackets, goes at the nearest level. A line starting by closing a
// bracket goes as deep as the line that opened it (or as much deeper as
// it was, in the span), and the lines after it go by that line, as after
// one going on after a \. A line in a /* */ comment or a """ docstring
// moves with its first line, one in another """ string stays, a line of
// only a comment moves with the line above, and a blank one has no
// indent. A tab is 4 columns, as > has it. Gives the edits, as reindent
// does.
function guessIndents(t, spans, unit, textStart) {
    const step = unit === "\t" ? 4 : unit.length;
    const widthOf = (from, to) => {
        let w = 0;
        for (let i = from; i < to; i++)
            w += t[i] === "\t" ? 4 : 1;
        return w;
    };
    const indentOf = w => unit === "\t" ? "\t".repeat(Math.floor(w / 4)) + " ".repeat(w % 4) : " ".repeat(w);
    const firstOf = (ls, le) => {
        let i = textStart(ls);
        while (i < le && isBlank(t[i]))
            i++;
        return i;
    };
    // The width of the indent of the first line after le that isn't
    // blank, if it's after `span` (else -1).
    const below = (le, span) => {
        for (let q = le + 1; q < t.length; ) {
            let qe = t.indexOf("\n", q);
            if (qe < 0)
                qe = t.length;
            const f = firstOf(q, qe);
            if (f < qe)
                return q > span.to ? widthOf(textStart(q), f) : -1;
            q = qe + 1;
        }
        return -1;
    };
    const quoted = c => c.close === "\"\"\"" || c.close === "'''";
    const opens = l => l.kinds.length > 0 || l.ends === ":" || l.ends === "\\";
    const forces = l => l.kinds.length > 0 || l.ends === "\\";
    const item = /(?:[-*+]|\d{1,9}[.)])[ \t]+(?=[^ \t\n])/y;
    const scan = codeScanner(t, true);
    // The lines with code the next line can be in, the one nearest above
    // it last, after a root at column 0, as { old, now, kinds, align,
    // ends, item, span }: the width of its indent before and after (the
    // same outside the spans), the brackets (and tags) it leaves open, as
    // codeScanner's kinds, the column of what follows the last of them (-1
    // for nothing), its code's last character, how much deeper its text
    // after a list's mark is, and the span it's in (-1 for none).
    const levels = [{ old: 0, now: 0, kinds: [], align: -1, ends: "", item: 0, span: -1 }], edits = [];
    // The level (an index in levels) of a line `o` deep, by old(level):
    // the deepest not deeper, or the next if that's nearer.
    const levelAt = (o, old) => {
        let k = levels.length - 1;
        while (k > 0 && old(levels[k]) > o)
            k--;
        if (k + 1 < levels.length && old(levels[k + 1]) - o < o - old(levels[k]))
            k++;
        return k;
    };
    // What closing the brackets `kinds` (in order) of the lines above
    // closes, as = has it: each the last still open of its kind, and those
    // after it. Gives { at, left }: the level whose line opened the
    // outermost, and what it leaves open of that line's; null if none.
    const openerOf = kinds => {
        const rest = [];
        let j = levels.length - 1, at = -1;
        for (const k of kinds) {
            for (; j > 0; j--) {
                const open = rest[j] || (rest[j] = levels[j].kinds.slice());
                const x = open.lastIndexOf(k);
                if (x >= 0) {
                    open.length = x;
                    at = j;
                    break;
                }
            }
            if (j === 0)
                break;
        }
        return at > 0 ? { at: at, left: rest[at] } : null;
    };
    const last = spans[spans.length - 1].to;
    // The span whose first line is placed, and how far that moved.
    let s = 0, placed = -1, moved = 0;
    // A level's width before, as span s's lines had it.
    const oldOf = l => l.span === s ? l.old : l.now - moved;
    // Whether l opens a level for the next line, in brackets left open
    // above it (`inside`) or not: there, a : ends a dict's key.
    const opensFor = (l, inside) => forces(l) || !inside && opens(l);
    for (let ls = 0; ls <= last; ) {
        let le = t.indexOf("\n", ls);
        if (le < 0)
            le = t.length;
        while (s < spans.length && spans[s].to < ls)
            s++;
        const inRange = s < spans.length && spans[s].from <= ls;
        const ts = textStart(ls), first = firstOf(ls, le);
        const read = scan(first, le), tokens = read.tokens;
        if (first >= le) {
            if (inRange && first > ts && !(read.inComment && read.inComment.keep))
                edits.push({ start: ts, end: first, text: "" });
            ls = le + 1;
            continue;
        }
        const o = widthOf(ts, first), p = levels[levels.length - 1];
        let end = read.codeEnd;
        while (end > read.codeStart && isBlank(t[end - 1]))
            end--;
        // A line that starts a """ string has code, which ends with it.
        const string = read.comment !== null && read.comment !== read.inComment && quoted(read.comment);
        const code = end > read.codeStart || string;
        // The brackets it leaves open, closes of lines above (the kinds),
        // and starts by closing (as many).
        const still = [], kinds = [], closes = [];
        let lead = 0;
        for (let at = first; lead < tokens.length && tokens[lead].close && tokens[lead].at === at; lead++) {
            at = tokens[lead].end;
            while (at < le && isBlank(t[at]))
                at++;
        }
        for (const k of tokens) {
            let x = still.length - 1;
            if (k.close) {
                while (x >= 0 && still[x].kind !== k.kind)
                    x--;
                if (x >= 0)
                    still.length = kinds.length = x;
                else
                    closes.push(k.kind);
            } else {
                still.push(k);
                kinds.push(k.kind);
            }
        }
        const line = { old: o, now: o, kinds: kinds, align: -1,
            ends: string ? "\"" : code ? t[end - 1] : "", item: 0, span: inRange ? s : -1 };
        let inside = false;
        for (let k = levels.length - 1; k > 0 && !inside; k--)
            inside = levels[k].kinds.length > 0;
        let n = o;
        if (inRange) {
            const closing = code && lead && !read.inComment ? openerOf(closes.slice(0, lead)) : null;
            if (read.inComment) {
                n = read.inComment.keep ? o : Math.max(0, o + read.inComment.indent);
            } else if (closing) {
                // Or as much deeper than it as it was, in the span (under
                // the last line in them, as Python's style lets it be).
                const l = levels[closing.at];
                n = placed === s && l.span === s && o > l.old ? l.now + o - l.old : l.now;
            } else if (placed !== s) {
                if (opensFor(p, inside)) {
                    n = p.align >= 0 ? p.align : p.now + step;
                } else {
                    n = levels[levelAt(o, l => l.now)].now;
                    if (n === p.now && p.item && o >= p.now + p.item)
                        n = p.now + p.item;
                    // Deep enough for the line below, if the line is alone:
                    // a level above it if it opens one, else as deep.
                    const b = below(le, spans[s]), at = code && opens(line) ? b - step : b;
                    if (at > n && levels.some(l => l.now === at))
                        n = at;
                }
            } else {
                // As deep as it was from the line above (always, for a
                // line of only a comment), but a line not deeper than a
                // bracket or \ above it, one a column deeper than a line
                // that opens none, and one shallower out of brackets, which
                // goes at a level.
                const d = o - oldOf(p);
                if (!code)
                    n = Math.max(0, p.now + d);
                else if (d <= 0 && forces(p))
                    n = p.align >= 0 ? p.align : p.now + step;
                else if (d > 0)
                    n = p.now + (opens(p) || inside || d > 1 ? d : p.item && d >= p.item ? p.item : 0);
                else
                    n = inside ? Math.max(0, p.now + d) : levels[levelAt(o, oldOf)].now;
            }
            if (placed !== s) {
                placed = s;
                moved = n - o;
            }
            const text = indentOf(n);
            if (text !== t.slice(ts, first))
                edits.push({ start: ts, end: first, text: text });
        }
        if (read.comment && read.comment.indent === null) {
            read.comment.indent = n - o;
            // A string's lines are its text: they move with it only if it
            // starts its line, as a docstring, whose indent goes.
            read.comment.keep = quoted(read.comment) && !/^[rbfu]{0,2}$/i.test(t.slice(first, read.codeEnd));
        }
        if (code) {
            line.now = n;
            item.lastIndex = first;
            const m = "-*+0123456789".includes(t[first]) ? item.exec(t) : null;
            line.item = m ? m[0].length : 0;
            const k = still.length ? still[still.length - 1] : null;
            let after = k ? k.end : end;
            while (after < end && isBlank(t[after]))
                after++;
            if (k && "([{".includes(k.kind) && after < end)
                line.align = n + widthOf(first, after);
            // A line that closes what one above opened, goes on after a \,
            // or after a string or comment from the line above, is at that
            // one's level, for the lines after it.
            const opened = closes.length ? openerOf(closes)
                : (p.ends === "\\" || read.inComment) && levels.length > 1
                ? { at: levels.length - 1, left: p.kinds.slice() } : null;
            if (opened && (read.inComment || levels[opened.at].now <= n)) {
                const l = levels[opened.at];
                line.old = l.old;
                line.now = l.now;
                line.span = l.span;
                line.kinds = opened.left.concat(line.kinds);
                line.item = 0;
                levels.length = opened.at;
            } else if (read.inComment) {
                ls = le + 1;
                continue;
            }
            // In place of those it's as shallow as: one at its level that
            // was shallower before keeps that, as a line a column off
            // joins it.
            while (levels.length > 1 && levels[levels.length - 1].now >= line.now) {
                const l = levels.pop();
                if (l.now === line.now && l.span === line.span && l.span >= 0)
                    line.old = Math.min(line.old, l.old);
            }
            levels.push(line);
        }
        ls = le + 1;
    }
    return edits;
}

// ---- Case ------------------------------------------------------------------

// `digits` (a number of any length, in `base`) and `delta` added, as {
// negative, digits }, without zeros first. Digit by digit, as past 2^53 a
// JavaScript number isn't exact (Ctrl-A on an ID of 20 digits changed its
// last ones).
function addToDigits(digits, base, delta) {
    const minus = delta < 0;
    let carry = Math.abs(delta), r = "";
    for (let i = digits.length - 1; i >= 0 || carry > 0 && !(minus && i < 0); i--) {
        const d = i >= 0 ? parseInt(digits[i], base) : 0, by = carry % base;
        carry = Math.floor(carry / base);
        let sum = minus ? d - by : d + by;
        if (sum < 0) {
            sum += base;
            carry++;
        } else if (sum >= base) {
            sum -= base;
            carry++;
        }
        r = sum.toString(base) + r;
    }
    // Below 0, which `delta` is then more than: the other way round.
    if (minus && carry > 0)
        return { negative: true, digits: addToDigits((-delta).toString(base), base, -parseInt(digits, base)).digits };
    return { negative: false, digits: r.replace(/^0+(?=.)/, "") };
}

// Moves each ASCII letter 13 places along the alphabet.
function rot13(s) {
    return s.replace(/[a-zA-Z]/g, c => {
        const base = c <= "Z" ? 65 : 97;
        return String.fromCharCode((c.charCodeAt(0) - base + 13) % 26 + base);
    });
}

function toggleCase(s) {
    let r = "";
    for (let i = 0; i < s.length; i++) {
        const c = s[i], u = c.toUpperCase();
        r += c === u ? c.toLowerCase() : u;
    }
    return r;
}

// ---- Search ----------------------------------------------------------------

// s with the characters that mean something in a regular expression escaped.
function escapeRegExp(s) {
    return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

// Whether a search for pattern ignores case, as vim's 'smartcase' does: it
// does unless the pattern has an uppercase letter. In a regular expression
// (regex), the letters of an escape don't count (`\S`, `\x4A`, `\p{Lu}`,
// `\k<Name>`), nor a group's name (`(?<Name>`) or a verb (`(*UCP)`).
function ignoresCase(pattern, regex) {
    const s = regex ? pattern.replace(/\\(?:x\{[0-9a-fA-F]*\}?|x[0-9a-fA-F]{0,2}|u\{?[0-9a-fA-F]*\}?|[pP]\{[^}]*\}?|[pPc][^]?|[kgNo]\{[^}]*\}?|[kg]<[^>]*>?|[kg]'[^']*'?|[^])|\(\?P?[<'][A-Za-z_]\w*[>']|\(\?P[=>]\w*|\(\*[A-Z_]+/g, "") : pattern;
    return s === s.toLowerCase();
}

// A regular expression to look for in texts: `source`, ignoring case with
// `ignoreCase`, where ^ and $ are a line's. With `engine` (System), it's
// PCRE2's (see native.h), which has a look behind (`(?<!a)b`), `(?i)`,
// `a++`, `(?>a)` and `\p{L}`; without one (the tests have no System), QML's
// RegExp, which has none of those. Either way, it has
//   error: why `source` isn't a regular expression (then nothing else), or ""
//   first(t, from): the first match that starts at `from` or after, or null
//   all(t, from, to, limit, perLine): the matches that start from `from` up
//     to `to` (the whole of t without them), at most `limit`, in order, none
//     overlapping; after a match of nothing, the next is looked for a
//     character on. With `perLine`, only the first that starts on each line.
//   before(t, at): where the last match that starts before `at` starts
//     (`before`), and where the last of all does (`last`, only looked for
//     without a `before`), -1 for none
// A match is as RegExp's: the text it took, then each group's (undefined
// for one that took no part), with `index`, `end` and, if a group has a
// name, `groups`, by name.
function regExp(source, ignoreCase, engine) {
    source = findingHeld(source);
    return engine ? nativeRegExp(source, ignoreCase ? "i" : "", engine) : scriptRegExp(source, ignoreCase ? "gmi" : "gm");
}

const noLimit = 0x7fffffff;

// Where the match after m (see regExp) is looked for in t: after it, or a
// whole character on if it's of nothing.
function afterMatch(t, m) {
    return m.end > m.index ? m.end : m.end + (isLowSurrogate(t, m.end + 1) ? 2 : 1);
}

function nativeRegExp(source, flags, engine) {
    const error = engine.regexError(source, flags);
    if (error)
        return { error: error };
    // Only asked for if a group can have a name: (?<a>, (?P<a> or (?'a'.
    const names = /\(\?(?:P?<[^=!]|')/.test(source) ? engine.regexGroupNames(source, flags) : null;
    // bytes is System's regexMatches: a match's size, then each match's
    // numbers.
    const read = (t, bytes) => {
        const found = new Int32Array(bytes);
        const matches = [], size = found.length > 0 ? found[0] : 0;
        for (let i = 1; i + size <= found.length; i += size) {
            const m = [];
            for (let g = 0; g < size; g += 2)
                m.push(found[i + g] < 0 ? undefined : t.slice(found[i + g], found[i + g + 1]));
            m.index = found[i];
            m.end = found[i + 1];
            if (names) {
                m.groups = {};
                for (let g = 1; g < names.length; g++) {
                    if (names[g])
                        m.groups[names[g]] = m[g];
                }
            }
            matches.push(m);
        }
        return matches;
    };
    // An l in the flags asks for the first on each line.
    const all = (t, from, to, limit, perLine) => read(t, engine.regexMatches(t, source, perLine ? flags + "l" : flags,
        from || 0, to === undefined ? t.length : to, limit === undefined ? noLimit : limit));
    return {
        error: "",
        first: (t, from) => all(t, from, t.length, 1, false)[0] || null,
        all: all,
        before: (t, at) => {
            const found = engine.regexBefore(t, source, flags, at);
            return { before: found[0], last: found[1] };
        }
    };
}

// new RegExp(source, flags + "u") (or an error), but one that QML never
// compiles to machine code, with one more group, the last, empty: drop it
// from a match. Compiled, Qt 6.10's (on x86-64, as on Windows; macOS's
// compiles none) didn't step back from the end of a greedy loop with the
// u flag where it stopped at a character it doesn't take: from about the
// fourth time it was asked, \w+_\w+ found only e_f in "a_b x c_d\ne_f".
// 6.11's and dev's compile the same way (their Yarr is 6.10's).
// One with a backreference is never compiled, so this ends in one, to
// that group. All the source's are to its own groups, with the u flag.
function interpretedRegExp(source, flags) {
    new RegExp(source, flags + "u");
    const groups = new RegExp("(?:" + source + ")|", flags + "u").exec("").length;
    return new RegExp("(?:" + source + ")()\\" + groups, flags + "u");
}

function scriptRegExp(source, flags) {
    let re, extraGroup = false;
    try {
        // with the u flag if it can be, so . is an emoji, not half of one
        re = interpretedRegExp(source, flags);
        extraGroup = true;
    } catch (e) {
        try {
            // e.g. "\-" or vim's "\<", which are fine without the u flag
            re = new RegExp(source, flags);
        } catch (e2) {
            return { error: e2.message };
        }
    }
    const next = (t, from) => {
        if (from > t.length)
            return null;
        re.lastIndex = from;
        const m = re.exec(t);
        if (m) {
            if (extraGroup)
                m.pop();
            m.end = m.index + m[0].length;
        }
        return m;
    };
    return {
        error: "",
        first: next,
        all: (t, from, to, limit, perLine) => {
            const found = [];
            if (to === undefined)
                to = t.length;
            if (limit === undefined)
                limit = noLimit;
            for (let at = from || 0, m; found.length < limit && (m = next(t, at)) !== null && m.index <= to;) {
                found.push(m);
                at = afterMatch(t, m);
                if (perLine) {
                    const nl = t.indexOf("\n", m.index);
                    if (nl < 0)
                        break;
                    at = Math.max(at, nl + 1);
                }
            }
            return found;
        },
        before: (t, at) => {
            let before = -1, last = -1;
            for (let from = 0, m; (m = next(t, from)) !== null; from = afterMatch(t, m)) {
                if (m.index >= at && before >= 0)
                    break;
                last = m.index;
                if (m.index < at)
                    before = m.index;
            }
            return { before: before, last: last };
        }
    };
}

// What a search for pattern (vim's, the help's, a list's) looks for (see
// regExp). One that starts with \V is the rest of it as it is, not a
// regular expression, and one that starts with \v the rest of it as one,
// which it is without: only there, and only that of vim's \v and \V
// (anywhere else they're PCRE2's, a line break and any other character).
// A pattern that isn't a valid regular expression (e.g. while it's still
// being typed) is searched for literally too. Either way, one without an
// uppercase letter ignores case (smart case), unless `ignoreCase` says
// (:s's i and I). It has the `source` and `ignoreCase` it was made with
// too, for a regExp of its own where a var property can't keep it (see
// PickList's withMarks).
function searchRegExp(pattern, ignoreCase, engine) {
    const literal = pattern.startsWith("\\V");
    if (literal || pattern.startsWith("\\v"))
        pattern = pattern.slice(2);
    const ignores = regex => ignoreCase === undefined ? ignoresCase(pattern, regex) : ignoreCase;
    let source = pattern, ignore = ignores(true), re = literal ? null : regExp(source, ignore, engine);
    if (!re || re.error) {
        source = escapeRegExp(pattern);
        ignore = ignores(false);
        re = regExp(source, ignore, engine);
    }
    re.source = source;
    re.ignoreCase = ignore;
    return re;
}

// Vim's \%V in a search's pattern (anywhere, and more than once), which
// keeps it to the selection: the pattern without it, and whether it had
// it (`inSelection`). A \%V after a backslash (`\\%V`) is text, as in
// vim. Not a regular expression's: PCRE2 reads \% as a %.
function selectionAtom(pattern) {
    let rest = "", found = false;
    for (let i = 0; i < pattern.length; i++) {
        if (pattern[i] !== "\\") {
            rest += pattern[i];
        } else if (pattern.startsWith("%V", i + 1)) {
            found = true;
            i += 2;
        } else {
            rest += pattern.slice(i, i + 2);
            i += 1;
        }
    }
    return { pattern: rest, inSelection: found };
}

// The parts of vim's search pattern `pattern` to color, in order, as
// { start, end, kind }: vim's own ("vim"), as selectionAtom and
// searchRegExp read them (\%V anywhere, and \v or \V at the start once
// the \%V are out), and PCRE2's, as the path field colors a regex (see
// listing.rs's regex_parts): an "escape", a "class", a "quantifier", a
// "group" (and |) or an "anchor" (., ^ and $). After \V, which makes
// the rest text, only \%V. Only the syntax is read, so a pattern that
// isn't valid (yet), which is searched for as text, is colored too.
// `reader` says what reads it, if not vim's search: "search" for
// searchRegExp alone (the help's search, a list's after \v), which reads
// \v and \V but no \%V, and "regex" for regExp (the find bar's), which
// reads none of vim's own.
function patternParts(pattern, reader) {
    const parts = [], n = pattern.length;
    let literal = false, first = reader !== "regex";
    for (let i = 0; i < n;) {
        // Enough for a part's start (not all the rest at each character,
        // which a long pattern would make slow).
        const rest = pattern.slice(i, i + 256);
        let end = i + 1, kind = "";
        if (!reader && rest.startsWith("\\%V")) {
            end = i + 3;
            kind = "vim";
        } else if (first && /^\\[vV]/.test(rest)) {
            literal = rest[1] === "V";
            end = i + 2;
            kind = "vim";
        } else if (literal) {
            // As selectionAtom reads it: \\%V is a \ and text.
            end = rest[0] === "\\" ? charEnd(pattern, i + 1) : i + 1;
        } else if (rest[0] === "\\") {
            // With a name or a number: \k<name>, \p{L}, \pL, \x41.
            const m = /^\\(?:[xupPkgNo]\{[^}]*\}|[kg]<[^>]*>|[kg]'[^']*'|x[0-9a-fA-F]{1,2}|[pPc][^{]|[^])?/.exec(rest);
            end = m[0].length > 1 ? charEnd(pattern, i + m[0].length - 1) : i + 1;
            kind = "escape";
        } else if (rest[0] === "[") {
            end = classEnd(pattern, i);
            kind = "class";
        } else if (rest[0] === "(") {
            // What starts it at once: a look around, an atomic group, a
            // name, flags, a group again or a verb (`(?<=`, `(?>`,
            // `(?<name>`, `(?i)`, `(?1)`, `(*UCP)`).
            const m = /^\((?:\?(?:<[=!]|[=!>|:#]|P?<\w*>|'\w*'|P[=>]\w*\)?|[-+\w&^]*[:)])|\*\w*(?::[^)]*)?\))?/.exec(rest);
            end = i + m[0].length;
            kind = "group";
        } else if (rest[0] === ")" || rest[0] === "|") {
            kind = "group";
        } else if (/^(?:[*+?]|\{\d+(?:,\d*)?\})/.test(rest)) {
            // With a ? after it, it takes as little as it can; with a +,
            // it gives nothing back.
            end = i + /^(?:[*+?]|\{\d+(?:,\d*)?\})[?+]?/.exec(rest)[0].length;
            kind = "quantifier";
        } else if (/^[.^$]/.test(rest)) {
            kind = "anchor";
        }
        if (kind)
            parts.push({ start: i, end: end, kind: kind });
        if (kind !== "vim" || rest[1] !== "%")
            first = false;
        i = end;
    }
    return parts;
}

// Where the class that starts at pattern[i] (a [) ends: after its ].
// Classes nest, as in [a[:digit:]], and a ] first in one is in it.
function classEnd(pattern, i) {
    let depth = 0;
    for (; i < pattern.length; i++) {
        const c = pattern[i];
        if (c === "\\") {
            i++;
        } else if (c === "[") {
            depth++;
            if (pattern[i + 1] === "^")
                i++;
            if (pattern[i + 1] === "]")
                i++;
        } else if (c === "]" && --depth === 0) {
            return i + 1;
        }
    }
    return pattern.length;
}

// The parts of :s's replacement to color, as substitution reads it: &
// and \0 to \9 (the match and its groups) as a "group", and a backslash
// with the character after it (\n, \u, \&) as an "escape".
function replacementParts(replacement) {
    const parts = [];
    for (let i = 0; i < replacement.length; i++) {
        if (replacement[i] === "&") {
            parts.push({ start: i, end: i + 1, kind: "group" });
        } else if (replacement[i] === "\\" && i + 1 < replacement.length) {
            const end = charEnd(replacement, i + 1);
            parts.push({ start: i, end: end, kind: /\d/.test(replacement[i + 1]) ? "group" : "escape" });
            i = end - 1;
        }
    }
    return parts;
}

// The parts of the find bar's replacement (with a regex) to color, as
// its replacementFor reads it, but by the syntax alone (without a match,
// whose groups say whether $9 is one): $& and $0 (the match), $1 to $99,
// \0 to \9 and $<name> (its groups) as a "group", and $$, \n, \t, \\ and
// \u, \l, \U and \L as an "escape". The rest stays as it is.
function findReplacementParts(replacement) {
    const parts = [], re = /\$(?:[&$]|\d\d?|<[^>]*>)|\\[0-9ntuUlL\\]/g;
    for (let m; (m = re.exec(replacement));) {
        const escape = m[0] === "$$" || m[0][0] === "\\" && !/\d/.test(m[0][1]);
        parts.push({ start: m.index, end: m.index + m[0].length, kind: escape ? "escape" : "group" });
    }
    return parts;
}

// `text`'s [from, to) as styled text (a Text's Text.StyledText), its
// `parts` ({ start, end, kind }, in order, see patternParts) in their
// colors, `color(kind)`, and its spaces no-break ones, which styled text
// doesn't run together.
function partsHtml(text, parts, color, from, to) {
    const html = s => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/ /g, "&nbsp;");
    let shown = "", at = from;
    for (const p of parts) {
        const start = Math.max(p.start, at), end = Math.min(p.end, to);
        if (start >= end)
            continue;
        shown += html(text.slice(at, start)) + "<font color=\"" + color(p.kind) + "\">"
            + html(text.slice(start, end)) + "</font>";
        at = end;
    }
    return shown + html(text.slice(at, to));
}

// `re` (see regExp, searchRegExp) finding only its matches that are all
// in one of `spans` (`{ start, end }` of the text it's given, in order
// and apart), as vim's \%V keeps a search to the selection (where vim's
// keeps only the character at it there: \%Vfoo\%V is all of foo). None
// without spans. After a match that isn't, the next is looked for a
// character after its start, as one in it can start in that one.
function scopedRegExp(re, spans) {
    // The first span that ends at `at` or after.
    const spanFrom = at => partition(0, spans.length, i => spans[i].end < at);
    const inside = m => {
        const k = spanFrom(m.index);
        return k < spans.length && spans[k].start <= m.index && m.end <= spans[k].end;
    };
    const nextStart = (t, m) => m.index + (isLowSurrogate(t, m.index + 1) ? 2 : 1);
    const all = (t, from, to, limit, perLine) => {
        from = from || 0;
        to = to === undefined ? t.length : to;
        limit = limit === undefined ? Infinity : limit;
        const found = [];
        let line = -1; // where the line of the last one found starts
        for (let k = spanFrom(from); k < spans.length && spans[k].start <= to && found.length < limit; k++) {
            const start = Math.max(from, spans[k].start), end = Math.min(to, spans[k].end);
            for (let at = start, m; at <= end && found.length < limit && (m = re.first(t, at)) !== null
                    && m.index <= end;) {
                if (!inside(m)) {
                    at = nextStart(t, m);
                    continue;
                }
                at = afterMatch(t, m);
                if (perLine) {
                    // The first on its line (a span of another selection
                    // on it can have one too), then on from the next.
                    const ls = t.lastIndexOf("\n", m.index - 1) + 1, nl = t.indexOf("\n", m.index);
                    at = nl < 0 ? end + 1 : Math.max(at, nl + 1);
                    if (ls === line)
                        continue;
                    line = ls;
                }
                found.push(m);
            }
        }
        return found;
    };
    return {
        error: re.error,
        source: re.source,
        ignoreCase: re.ignoreCase,
        first: (t, from) => all(t, from, t.length, 1)[0] || null,
        all: all,
        before: (t, at) => {
            let before = -1, last = -1;
            for (const m of all(t, 0, t.length)) {
                if (m.index < at)
                    before = m.index;
                last = m.index;
            }
            return { before: before, last: last };
        }
    };
}

// ---- Code ------------------------------------------------------------------
// `code` in the help's texts and tips, in the editor's font on a shade of
// its own (see HelpPanel's CodeText and CodeLabel).

// Text with `code` as the text it shows: each code without its
// backticks, and the spaces between collapsed, as rich text shows
// them; and where each code is in it, with the help topic it's a link to
// (`link`, see helpTopic) or the URL it is (`url`, see codeUrl), each null
// for most. `plain` text is as it is.
function parseCode(text, plain) {
    if (plain)
        return { text: text, codes: [] };
    const codes = [];
    let shown = "";
    text.split("`").forEach((part, i) => {
        if (i % 2 === 1)
            codes.push({ start: shown.length, text: part, link: helpTopic(part), url: codeUrl(part) });
        else
            part = part.replace(/ +/g, " ");
        shown += part;
    });
    return { text: shown, codes: codes };
}

// Which of the parts, `widths` wide, fit side by side in `room`, `gap` apart:
// their indexes, in order. While they don't all fit, the one least needed
// goes (the lowest of `needs`).
function fittingParts(widths, needs, gap, room) {
    let parts = widths.map((w, i) => i);
    const width = () => parts.reduce((sum, i) => sum + widths[i], (parts.length - 1) * gap);
    while (parts.length && width() > room) {
        const least = Math.min(...parts.map(i => needs[i]));
        parts = parts.filter(i => needs[i] !== least);
    }
    return parts;
}

// The help topic a code is a link to, if it's what's typed to show one
// (`:h pick`, `:help set`; "" for `:h` alone, the help as it opens), or
// null: what shows the code as a link opens it on a click (see HelpLink).
function helpTopic(code) {
    const m = /^:h(?:elp)?(?: (\S+))?$/.exec(code);
    return m ? m[1] || "" : null;
}

// The code, if it's a web address (`https://github.com/Barni228/koil`),
// or null: what shows the code as a link opens it in the browser on a
// click (see HelpLink).
function codeUrl(code) {
    return /^https?:\/\/\S+$/.test(code) ? code : null;
}

// The rich text that shows parsed text (see parseCode): its codes in
// `family` (the editor's font), with letter spacing (`padding`) on the
// characters before and at the end of each, which makes room for its
// shade and copies as nothing, and the search matches in `marks` ([start,
// end, current]) in black, as they're on a highlight. Spaces in a code (or
// in plain text) don't break or collapse, and copy as spaces. With a
// `linkColor`, the codes that are links (to the help, or a URL) are in it
// (their underline is HelpLink's, as rich text's would go on under a
// code's letter spacing).
function codeHtml(parsed, marks, plain, family, padding, linkColor) {
    const t = parsed.text;
    const inCode = 1, spaced = 2, marked = 4, linked = 8;
    const flags = new Uint8Array(t.length);
    // Letter spacing goes after a character, so on both of a pair of
    // surrogates.
    const space = i => {
        flags[i] |= spaced;
        if (i > 0 && /[\udc00-\udfff]/.test(t[i]))
            flags[i - 1] |= spaced;
    };
    for (const code of parsed.codes) {
        const end = code.start + code.text.length;
        const kind = inCode | (linkColor && (code.link !== null || code.url !== null) ? linked : 0);
        for (let i = code.start; i < end; i++)
            flags[i] |= kind;
        if (code.start > 0)
            space(code.start - 1);
        space(end - 1);
    }
    for (const mark of marks) {
        for (let i = mark[0]; i < mark[1]; i++)
            flags[i] |= marked;
    }
    let html = "";
    for (let i = 0, j; i < t.length; i = j) {
        const f = flags[i];
        for (j = i + 1; j < t.length && flags[j] === f;)
            j++;
        let run = t.slice(i, j).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
        if (plain || f & inCode)
            run = run.replace(/ /g, " ");
        // One character in the document, as the line break is.
        if (plain)
            run = run.replace(/\n/g, "<br>");
        const style = (f & inCode ? "font-family:'" + family + "';" : "")
            + (f & spaced ? "letter-spacing:" + padding + "px;" : "")
            + (f & marked ? "color:black;" : f & linked ? "color:" + linkColor + ";" : "");
        html += style ? "<span style=\"" + style + "\">" + run + "</span>" : run;
    }
    return html;
}

// ---- Keys in messages ------------------------------------------------------

// `keys` (a key, keys, or a `:` command) as a message for the status line
// names them, marked, so it shows them in a color of their own, and `u`
// doesn't read as a letter: `"forgotten (" + key("u") + " brings it back)"`.
// Not in backquotes, which a message has around paths. The marks are
// control characters, which nothing else in a message has (listing.rs's
// `key` makes the same ones), and takeKeys takes them out.
function key(keys) {
    return "\x0e" + keys + "\x0f";
}

// A message's `text` without the marks of the keys it names (see key), and
// where they are in it: { text, spans }, a span [start, length, "key"].
function takeKeys(text) {
    const spans = [];
    let shown = "", at = 0;
    for (;;) {
        const start = text.indexOf("\x0e", at), end = start < 0 ? -1 : text.indexOf("\x0f", start);
        if (end < 0)
            return { text: shown + text.slice(at), spans: spans };
        shown += text.slice(at, start);
        spans.push([shown.length, end - start - 1, "key"]);
        shown += text.slice(start + 1, end);
        at = end + 1;
    }
}

// ---- Substitute ------------------------------------------------------------

// :s's arguments, from the delimiter on (/pattern/replacement/flags, any
// character but a letter, a digit, a blank, \, " or | in place of /, as in
// vim), as { pattern, replacement, flags }. A backslash keeps the delimiter
// in either (\/ is still a / to a regular expression). The replacement is
// null if its delimiter isn't there (yet), and the flags "" if theirs isn't.
// Null if s doesn't start with a delimiter.
function substituteArgs(s) {
    const d = s[0];
    if (d === undefined || /[\sa-zA-Z0-9\\"|]/.test(d))
        return null;
    let i = 1;
    const part = () => {
        const from = i;
        while (i < s.length && s[i] !== d)
            i += s[i] === "\\" ? 2 : 1;
        return s.slice(from, Math.min(i, s.length));
    };
    const pattern = part();
    if (i++ >= s.length)
        return { pattern: pattern, replacement: null, flags: "" };
    const replacement = part();
    return { pattern: pattern, replacement: replacement, flags: i < s.length ? s.slice(i + 1) : "" };
}

// What replaces the match m (a RegExp result) of :s, from its replacement
// as vim reads it: & and \0 are the match, \1 to \9 its groups, \n and \r
// a line break, \t a tab, \u and \l make the next character upper or lower
// case, \U and \L everything up to \E or \e, and a backslash makes any
// other character itself (\&, \\, the delimiter). ~ is only a ~ (vim's is
// the last replacement, which a path like ~/x would take).
function substitution(replacement, m) {
    let out = "", one = "", all = "";
    const add = s => {
        if (all)
            s = all === "U" ? s.toUpperCase() : s.toLowerCase();
        if (one && s) {
            s = (one === "u" ? s[0].toUpperCase() : s[0].toLowerCase()) + s.slice(1);
            one = "";
        }
        out += s;
    };
    for (let i = 0; i < replacement.length; i++) {
        const c = replacement[i];
        if (c === "&") {
            add(m[0]);
            continue;
        }
        if (c !== "\\" || i + 1 >= replacement.length) {
            add(c);
            continue;
        }
        const d = replacement[++i];
        if (d >= "0" && d <= "9")
            add(m[+d] || "");
        else if (d === "n" || d === "r")
            add("\n");
        else if (d === "t")
            add("\t");
        else if (d === "u" || d === "l")
            one = d;
        else if (d === "U" || d === "L")
            all = d;
        else if (d === "E" || d === "e")
            all = "";
        else
            add(d);
    }
    return out;
}

// Adds the highlight of a match [start, end) to spans, split into one
// { start, end, current } span per line, where current means it's the
// match to show as the current one.
function addHighlight(t, spans, start, end, current) {
    for (let s = start; s < end;) {
        const nl = t.indexOf("\n", s);
        const e = nl < 0 || nl > end ? end : nl;
        if (e > s)
            spans.push({ start: s, end: e, current: current });
        s = e + 1;
    }
}

// The shortcuts in `json`, as the settings and an export have them (see
// main.qml's shortcuts), leaving out what isn't one, as both can be edited
// by hand.
function readShortcuts(json) {
    let list;
    try {
        list = JSON.parse(json);
    } catch (e) {
        return [];
    }
    return Array.isArray(list) ? list.filter(s => s && typeof s.macro === "string").map(s => ({
        name: typeof s.name === "string" ? s.name : "",
        keys: typeof s.keys === "string" ? s.keys : "",
        macro: s.macro,
        normal: s.normal !== false,
        visual: s.visual === true,
        enabled: s.enabled !== false
    })) : [];
}

// The names in `names`, a list between commas (:set findskip).
function namesIn(names) {
    return names.split(",").map(name => name.trim()).filter(name => name);
}

// The list `names` with those of the list `more` it hasn't after its own, or
// without those of `less`: as :set findskip+= and -= do. With a space after
// each comma, unless it's written without.
function addNames(names, more) {
    const had = namesIn(names);
    const added = namesIn(more).filter((name, i, all) => !had.includes(name) && all.indexOf(name) === i);
    return had.concat(added).join(/,\S/.test(names) ? "," : ", ");
}
function dropNames(names, less) {
    const dropped = namesIn(less);
    return namesIn(names).filter(name => !dropped.includes(name)).join(/,\S/.test(names) ? "," : ", ");
}

// The lines of a list to pick from of `names` that finding could skip (each a
// skips::Name), each name in `color`, with how much is in its folders, as
// `count` writes a number. In columns, but for a name too long for them, as
// the Settings window is narrow, and what tells whether to skip it under each:
// that git ignores it, or else where most of it is.
function skipLines(names, count, color) {
    const nameWidth = Math.max(...names.map(s => s.name.length).filter(length => length <= 16), 0);
    const itemsWidth = Math.max(...names.map(s => count(s.items).length));
    return names.map(s => ({
        text: s.name.padEnd(nameWidth) + "  " + count(s.items).padStart(itemsWidth) + " items\n"
            + (s.folders === 1 ? "1 folder" : count(s.folders) + " folders") + ", "
            + (s.ignored ? "ignored by git" : "most in " + s.biggest),
        lead: { length: s.name.length, color: color },
        searchIn: [[0, s.name.length]],
        picked: false
    }));
}
