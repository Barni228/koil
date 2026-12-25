//! Spell checking (see Spelling in docs/files.md), without Qt: which words
//! of a line are misspelled, what they could be, and the user's own words,
//! kept in a file. A line is UTF-16, as Qt has it, and positions are
//! indexes into it.

use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::SystemTime;
use std::{fs, io};

use spellbook::Dictionary;

use crate::history::data_dir;
use crate::save;
use crate::syntax::{self, Kind, State};
use crate::web;

#[cfg(test)]
mod tests;

/// English (US), Hunspell's, from SCOWL (see en_US.license.txt).
const AFFIXES: &str = include_str!("../dictionaries/en_US.aff");
const ENGLISH: &str = include_str!("../dictionaries/en_US.dic");
/// The words programs are full of that English hasn't (`const`, `async`),
/// in the same format: `enum/MS` is `enum`, `enum's` and `enums`.
const PROGRAMMING: &str = include_str!("../dictionaries/programming.dic");

/// The letters a part of a name (`work` in `work_with`) must have to be
/// checked, and a word in code: what's shorter is mostly cut short (`ptr`,
/// `cfg`). In prose and comments a word of its own needs fewer, so `teh`
/// is found.
const SHORTEST_IN_CODE: usize = 4;
const SHORTEST: usize = 3;

/// A run of this many of base64's characters, of every kind, is data.
const DATA: usize = 40;

/// The user's words until they save any, and so what their file starts
/// with: how it's written, and one, for an example, which needs to be there
/// (the dictionary hasn't Koil's name).
const DEFAULT: &str = "\
# Words that Koil's spell checking takes as right, one on each line, in any
# capitals. What a regular expression between two slashes matches isn't
# checked at all: /[A-Z]+-\\d+/
# A word with /! after it is always wrong: word/!
koil
";

/// What a text is, which says what of it is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// All of it, but for code in backquotes.
    Prose,
    /// As `Prose`, but what's between two lines of ``` is code.
    Markdown,
    /// All of it: names, strings and comments.
    Code,
    /// Only code's comments.
    Comments,
    /// Koil's listing: the names of its entries, without their extensions.
    Names,
}

impl Text {
    /// The one QML calls `name`, if any: none is checked.
    pub fn named(name: &str) -> Option<Text> {
        Some(match name {
            "prose" => Text::Prose,
            "markdown" => Text::Markdown,
            "code" => Text::Code,
            "comments" => Text::Comments,
            "names" => Text::Names,
            _ => return None,
        })
    }
}

/// How a text is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct How {
    pub text: Text,
    /// Whether the names of files are checked: the entries pasted in the
    /// scratchpad, as the listing's (else those lines are left alone).
    pub names: bool,
}

/// What of `line` the user's `pattern` matches (PCRE2's, which only Qt
/// has here).
pub type Matches<'a> = &'a dyn Fn(&str, &[u16]) -> Vec<Range<usize>>;

/// A word to check: a whole one, or a part of a name (`With` in
/// `workWith`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    range: Range<usize>,
    text: String,
    /// Whether it's a name's, whose capitals say nothing (`monday` in
    /// `is_monday`).
    name: bool,
}

/// The dictionary, read as it's first asked for (20 ms).
static DICTIONARY: LazyLock<Dictionary> = LazyLock::new(|| {
    let mut dictionary = Dictionary::new(AFFIXES, ENGLISH).expect("Koil's dictionary is valid");
    for line in lines(PROGRAMMING) {
        let added = dictionary.add(line);
        debug_assert!(added.is_ok(), "programming.dic: {line}");
    }
    dictionary
});

/// The user's words, which every window shares.
static WORDS: LazyLock<Mutex<Words>> =
    LazyLock::new(|| Mutex::new(Words::at(data_dir().map(|dir| dir.join("words.txt")))));

/// The user's words, as their file has them now.
pub fn words() -> MutexGuard<'static, Words> {
    let mut words = WORDS.lock().unwrap_or_else(|e| e.into_inner());
    words.read();
    words
}

/// The lines of a list of words, but for the empty ones and the comments
/// (`#`).
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// The regular expression a line of the user's words is, if it's one:
/// between two `/`.
pub fn pattern(line: &str) -> Option<&str> {
    line.strip_prefix('/')?
        .strip_suffix('/')
        .filter(|p| !p.is_empty())
}

/// What a line of the user's words says. A word is `folded`.
#[derive(Debug, PartialEq, Eq)]
enum Entry {
    Right(String),
    /// `word/!`, as in vim's spellfile.
    Wrong(String),
    Pattern(String),
}

impl Entry {
    fn read(line: &str) -> Entry {
        match (pattern(line), line.strip_suffix(WRONG)) {
            (Some(pattern), _) => Entry::Pattern(pattern.to_string()),
            (None, Some(word)) => Entry::Wrong(folded(word)),
            (None, None) => Entry::Right(folded(line)),
        }
    }

    /// Whether both are about the same word, right or wrong, or are the
    /// same regular expression.
    fn is_about(&self, other: &Entry) -> bool {
        match (self, other) {
            (Entry::Pattern(a), Entry::Pattern(b)) => a == b,
            (Entry::Pattern(_), _) | (_, Entry::Pattern(_)) => false,
            (Entry::Right(a) | Entry::Wrong(a), Entry::Right(b) | Entry::Wrong(b)) => a == b,
        }
    }
}

/// What saving or taking back a word did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It has a line now.
    Saved,
    /// It has none any more.
    TakenBack,
    /// Nothing: it was so already.
    Nothing,
}

/// What's after a word of the user's that's always wrong.
pub const WRONG: &str = "/!";

/// The user's words, one a line of a file, in any capitals: those that are
/// right, or wrong (`word/!`), whatever the dictionary says, and regular
/// expressions (`/[A-Z]+-\d+/`), where what they match isn't checked.
pub struct Words {
    /// None if there's nowhere to keep them (no home dir): then they last
    /// until Koil quits.
    path: Option<PathBuf>,
    text: String,
    /// When the file was written, and its length, as of `text`.
    read: Option<(SystemTime, u64)>,
    words: HashSet<String>,
    wrong: HashSet<String>,
    patterns: Vec<String>,
    /// Whether `patterns` are the file's still, before `check_patterns`.
    unchecked: bool,
    error: String,
}

impl Words {
    /// The words kept at `path`.
    pub fn at(path: Option<PathBuf>) -> Words {
        let mut words = Words {
            path,
            text: String::new(),
            read: None,
            words: HashSet::new(),
            wrong: HashSet::new(),
            patterns: Vec::new(),
            unchecked: false,
            error: String::new(),
        };
        words.take(DEFAULT.to_string());
        words.read();
        words
    }

    /// Their file, made (see `DEFAULT`) if there was none.
    pub fn file(&mut self) -> Option<PathBuf> {
        self.read();
        let path = self.path.clone()?;
        if !path.exists() {
            self.write(self.text.clone()).ok()?;
        }
        Some(path)
    }

    /// Reads the file again if it changed: another Koil's words, or the
    /// user's edits. One that can't be read leaves them as they were.
    fn read(&mut self) {
        let Some(path) = &self.path else { return };
        let stamp = fs::metadata(path).ok().and_then(|m| stamp(&m));
        if stamp == self.read {
            return;
        }
        match fs::read_to_string(path) {
            Ok(text) => self.take(text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => self.take(DEFAULT.to_string()),
            Err(_) => {}
        }
        self.read = stamp;
    }

    fn take(&mut self, text: String) {
        self.words.clear();
        self.wrong.clear();
        self.patterns.clear();
        for line in lines(&text) {
            match Entry::read(line) {
                Entry::Right(word) => drop(self.words.insert(word)),
                Entry::Wrong(word) => drop(self.wrong.insert(word)),
                Entry::Pattern(pattern) => self.patterns.push(pattern),
            }
        }
        self.unchecked = true;
        self.error.clear();
        self.text = text;
    }

    /// Leaves out the regular expressions `why_not` has something against,
    /// which `error` then says, once each time the file is read.
    pub fn check_patterns(&mut self, why_not: impl Fn(&str) -> Option<String>) {
        if !std::mem::take(&mut self.unchecked) {
            return;
        }
        let mut errors = Vec::new();
        self.patterns.retain(|pattern| {
            let why = why_not(pattern);
            errors.extend(why.iter().map(|why| format!("/{pattern}/ {why}")));
            why.is_none()
        });
        if !errors.is_empty() {
            self.error = format!("Left out of your words: {}", errors.join("; "));
        }
    }

    /// Why a regular expression of the file was left out, or empty.
    pub fn error(&self) -> &str {
        &self.error
    }

    /// Whether `word` is one that's right.
    fn has(&self, word: &str) -> bool {
        self.words.contains(&folded(word))
    }

    /// Whether `word` is one that's always wrong, with an `'s` or not.
    fn is_wrong(&self, word: &str) -> bool {
        if self.wrong.is_empty() {
            return false;
        }
        let word = folded(word);
        self.wrong.contains(&word)
            || (word.strip_suffix("'s")).is_some_and(|stem| self.wrong.contains(stem))
    }

    /// Adds `line`, a word, one that's wrong (`word/!`) or a regular
    /// expression between two `/`, as the file's last line, in place of
    /// those that said the other of the word. One that's right without it
    /// (see `is_known`) gets none, and only loses the line that said it's
    /// wrong.
    pub fn add(&mut self, line: &str) -> io::Result<Change> {
        self.read();
        let entry = Entry::read(line);
        if lines(&self.text).any(|l| Entry::read(l) == entry) {
            return Ok(Change::Nothing);
        }
        if matches!(entry, Entry::Right(_)) && is_known(line) {
            return self.remove(line);
        }
        let mut text = self.without(&entry);
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(line);
        text.push('\n');
        self.write(text)?;
        Ok(Change::Saved)
    }

    /// Takes the lines about `line` away (a word, right or wrong, or a
    /// regular expression), the others as they are.
    pub fn remove(&mut self, line: &str) -> io::Result<Change> {
        self.read();
        let text = self.without(&Entry::read(line));
        if text == self.text {
            return Ok(Change::Nothing);
        }
        self.write(text)?;
        Ok(Change::TakenBack)
    }

    /// The file without the lines about `entry`.
    fn without(&self, entry: &Entry) -> String {
        (self.text.split_inclusive('\n'))
            .filter(|l| lines(l).all(|l| !Entry::read(l).is_about(entry)))
            .collect()
    }

    fn write(&mut self, text: String) -> io::Result<()> {
        if let Some(path) = &self.path {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            save::write(path, text.as_bytes())?;
            web::disk_changed();
            self.read = fs::metadata(path).ok().and_then(|m| stamp(&m));
        }
        self.take(text);
        Ok(())
    }
}

/// What tells a file that was written since apart.
fn stamp(file: &fs::Metadata) -> Option<(SystemTime, u64)> {
    Some((file.modified().ok()?, file.len()))
}

/// `word` as the user's are kept to compare: without its capitals, and
/// with the apostrophe the dictionary has.
fn folded(word: &str) -> String {
    word.to_lowercase().replace('’', "'")
}

/// Where the lines of `text` from the one `from` starts to the one `to` is
/// in have misspelled words. `state` is what the first of them starts in
/// (see `syntax::State`).
pub fn misspelled(
    text: &[u16],
    from: usize,
    to: usize,
    state: State,
    how: How,
    words: &Words,
    matches: Matches,
) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut walk = Walk::new(text, from, state, how);
    if how.text == Text::Markdown {
        walk.fence = fence_after(&text[..from]);
    }
    while let Some((at, line)) = walk.next().filter(|(at, _)| *at <= to) {
        let parts = walk.parts(line, words).into_iter();
        found.extend(wrong(line, parts, how, words, matches).map(|r| at + r.start..at + r.end));
    }
    found
}

/// The first misspelled word of `text` that starts after `at`, or with
/// `back` the last that starts before it: going on from the text's start
/// (or its end), as a search does. `state` is what the text starts in.
pub fn next_misspelled(
    text: &[u16],
    at: usize,
    back: bool,
    state: State,
    how: How,
    words: &Words,
    matches: Matches,
) -> Option<Range<usize>> {
    // Each line with the state it starts in, which the lines before it
    // say.
    let mut lines = Vec::new();
    let mut walk = Walk::new(text, 0, state, how);
    loop {
        let (state, fence) = (walk.state, walk.fence);
        let Some((start, line)) = walk.next() else {
            break;
        };
        lines.push((start, state, fence));
        walk.pass(line);
    }
    let here = lines.partition_point(|l| l.0 <= at).saturating_sub(1);
    let count = lines.len();
    // The line it's on comes twice: what's after (or before) `at`, then, all
    // the others gone through, the rest of it.
    (0..=count).find_map(|step| {
        let i = match back {
            false => (here + step) % count,
            true => (here + count - step % count) % count,
        };
        let (start, state, fence) = lines[i];
        let mut walk = Walk::new(text, start, state, how);
        walk.fence = fence;
        let (_, line) = walk.next()?;
        let parts = walk.parts(line, words).into_iter();
        let mut found =
            wrong(line, parts, how, words, matches).map(|r| start + r.start..start + r.end);
        match (step, back) {
            (0, false) => found.find(|r| r.start > at),
            (0, true) => found.take_while(|r| r.start < at).last(),
            (_, false) => found.next(),
            (_, true) => found.last(),
        }
    })
}

/// The lines of a text, from one on, with what says how each is read.
struct Walk<'a> {
    text: &'a [u16],
    next: Option<usize>,
    state: State,
    /// What opened Markdown's code, if the line is in it.
    fence: Option<Fence>,
    how: How,
}

impl<'a> Walk<'a> {
    fn new(text: &'a [u16], from: usize, state: State, how: How) -> Walk<'a> {
        Walk {
            text,
            next: Some(from),
            state,
            fence: None,
            how,
        }
    }

    /// The next line, as where it starts, and itself. `parts` or `pass`
    /// goes over it.
    fn next(&mut self) -> Option<(usize, &'a [u16])> {
        let at = self.next?;
        let rest = &self.text[at..];
        let end = rest.iter().position(|&u| u == NEWLINE);
        self.next = end.map(|end| at + end + 1);
        Some((at, &rest[..end.unwrap_or(rest.len())]))
    }

    /// The words of `line`, the one `next` gave, to check.
    fn parts(&mut self, line: &[u16], words: &Words) -> Vec<Part> {
        let was = self.fence;
        if self.how.text == Text::Markdown {
            self.fence = Fence::after(line, was);
        }
        let text = match self.how.text {
            Text::Markdown if was.is_some() => Text::Code,
            Text::Markdown => Text::Prose,
            text => text,
        };
        let (spans, state) = syntax::spans(line, self.state);
        self.state = state;
        match self.fence == was {
            false => Vec::new(), // ```rust
            true => parts(line, &spans, text, self.how.names, words),
        }
    }

    /// Goes over `line`, the one `next` gave, without its words.
    fn pass(&mut self, line: &[u16]) {
        if self.how.text == Text::Markdown {
            self.fence = Fence::after(line, self.fence);
        }
        // What's all checked the same way needs no state.
        if matches!(self.how.text, Text::Code | Text::Comments) {
            self.state = syntax::spans(line, self.state).1;
        }
    }
}

const NEWLINE: u16 = b'\n' as u16;

/// What opened Markdown's code that what comes after `text`, lines of it, is
/// in, if it is.
fn fence_after(text: &[u16]) -> Option<Fence> {
    let lines = text.split(|&u| u == NEWLINE);
    lines.fold(None, |fence, line| Fence::after(line, fence))
}

/// The line of Markdown that opens a block of code: how many of which mark
/// it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fence {
    mark: u16,
    count: usize,
}

impl Fence {
    /// What the line after `line` is in, which is in `open`. By CommonMark's
    /// rules: three backquotes or more (with none after them on the line,
    /// where they're code in it), or `~`s, open one, and as many of the same
    /// alone, or more, close it.
    fn after(line: &[u16], open: Option<Fence>) -> Option<Fence> {
        const BACKQUOTE: u16 = b'`' as u16;
        let blank = |u: &u16| *u == b' ' as u16 || *u == b'\t' as u16;
        let rest = &line[line.iter().take_while(|u| blank(u)).count()..];
        let marks = |mark: &u16| *mark == BACKQUOTE || *mark == b'~' as u16;
        let Some(&mark) = rest.first().filter(|mark| marks(mark)) else {
            return open;
        };
        let count = rest.iter().take_while(|&&u| u == mark).count();
        let after = &rest[count..];
        match open {
            _ if count < 3 => open,
            None if mark == BACKQUOTE && after.contains(&BACKQUOTE) => None,
            None => Some(Fence { mark, count }),
            Some(open) if open.mark == mark && count >= open.count && after.iter().all(blank) => {
                None
            }
            open => open,
        }
    }
}

/// Of `parts`, the words of `line`, where the misspelled ones are.
fn wrong<'a>(
    line: &'a [u16],
    parts: impl Iterator<Item = Part> + 'a,
    how: How,
    words: &'a Words,
    matches: Matches<'a>,
) -> impl Iterator<Item = Range<usize>> + 'a {
    // What the user's patterns match, looked for once a word is wrong: a
    // line mostly has none.
    let mut ignored: Option<Vec<Range<usize>>> = None;
    let start = match how.text {
        Text::Names => prefix(line),
        _ => 0,
    };
    parts
        .filter(move |part| !is_right(part, words))
        .map(|part| part.range)
        .filter(move |range| {
            let ignored = ignored.get_or_insert_with(|| {
                (words.patterns.iter())
                    .flat_map(|pattern| matches(pattern, &line[start..]))
                    .map(|r| r.start + start..r.end + start)
                    .collect()
            });
            !(ignored.iter()).any(|r| r.start < range.end && range.start < r.end)
        })
}

/// Whether `part` is a word, by the user or else the dictionary.
fn is_right(part: &Part, words: &Words) -> bool {
    if words.is_wrong(&part.text) {
        return false;
    }
    let word = part.text.replace('’', "'");
    let plain = || without_accents(&word).filter(|plain| !words.is_wrong(plain));
    words.has(&word)
        || (word.strip_suffix("'s")).is_some_and(|stem| words.has(stem))
        || in_dictionary(&word, part.name)
        || plain().is_some_and(|plain| in_dictionary(&plain, part.name))
}

/// `word` without its accents, if it has any: the dictionary has `cafe`, and
/// `café` is no mistake. Also written as a letter and a mark after it.
fn without_accents(word: &str) -> Option<String> {
    const LETTERS: [(&str, char); 9] = [
        ("àáâãäå", 'a'),
        ("ç", 'c'),
        ("èéêë", 'e'),
        ("ìíîï", 'i'),
        ("ñ", 'n'),
        ("òóôõö", 'o'),
        ("š", 's'),
        ("ùúûü", 'u'),
        ("ýÿ", 'y'),
    ];
    if word.is_ascii() {
        return None;
    }
    let plain = |c: char| {
        let lower = c.to_lowercase().next().unwrap_or(c);
        let found = LETTERS
            .iter()
            .find(|(accented, _)| accented.contains(lower));
        found.map_or(c, |&(_, letter)| match c.is_uppercase() {
            true => letter.to_ascii_uppercase(),
            false => letter,
        })
    };
    let without: String = (word.chars()).filter(|&c| !is_mark(c)).map(plain).collect();
    (without != word).then_some(without)
}

/// Whether the dictionary has `word`, with an `'s` or not, or if it's a
/// name's part, with a capital.
fn in_dictionary(word: &str, name: bool) -> bool {
    DICTIONARY.check(word)
        || (word.strip_suffix("'s")).is_some_and(|stem| DICTIONARY.check(stem))
        || name && DICTIONARY.check(&capitalized(word))
}

/// Whether `word` is right without the user saying so: it's in the
/// dictionary, as it's written, or if it's a name, all its parts are.
fn is_known(word: &str) -> bool {
    let word = word.replace('’', "'");
    if in_dictionary(&word, false) {
        return true;
    }
    let units: Vec<u16> = word.encode_utf16().collect();
    let line = Line::new(&units, &[]);
    let all = 0..line.len();
    let runs = line.runs(&all);
    line.word_end(0) == line.len()
        && runs.len() > 1
        && (runs.iter()).all(|run| in_dictionary(&line.part(run, true).text, true))
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// How long what a line of the listing starts with is, before its name:
/// its icon, and the blanks around it.
fn prefix(line: &[u16]) -> usize {
    let blank = |from: usize| {
        from + line[from..]
            .iter()
            .take_while(|&&u| u == b' ' as u16)
            .count()
    };
    let icon = blank(0);
    match char::decode_utf16(line[icon..].iter().copied()).next() {
        Some(Ok(c)) if is_icon(c) => blank(icon + c.len_utf16()),
        _ => icon,
    }
}

/// Whether `c` is one of the Nerd Font's icons, in the Private Use Areas.
fn is_icon(c: char) -> bool {
    matches!(c as u32, 0xe000..=0xf8ff | 0xf0000..=0x10ffff)
}

/// The words of `line` to check, as `text` says, with its colors `spans`.
fn parts(
    line: &[u16],
    spans: &[syntax::Span],
    text: Text,
    names: bool,
    words: &Words,
) -> Vec<Part> {
    let cut = line.len() > syntax::MAX_LENGTH;
    let line = &line[..line.len().min(syntax::MAX_LENGTH)];
    let name_at = prefix(line);
    // An entry pasted in the scratchpad.
    let entry = char::decode_utf16(line[..name_at].iter().copied()).any(|c| c.is_ok_and(is_icon));
    let text = match text {
        Text::Prose if entry && !names => return Vec::new(),
        Text::Prose if entry => Text::Names,
        text => text,
    };
    // A name is one, whatever it looks like (`a/b.txt`, `# a`).
    let chars = Line::new(line, if text == Text::Names { &[] } else { spans });
    let mut parts = Vec::new();
    let mut i = 0;
    let mut data = None;
    while i < chars.len() {
        let at = chars.at(i);
        if text == Text::Names && at.start < name_at {
            i += 1;
            continue;
        }
        let comment = at.kind == Some(Kind::Comment);
        let prose = text == Text::Prose || comment && text != Text::Names;
        // Code in prose, between backquotes: as many on both sides.
        if prose && at.c == '`' {
            let ticks = chars.run(i, |c| c == '`');
            i = chars.close(ticks.end, ticks.len()).unwrap_or(ticks.end);
            continue;
        }
        if !at.in_word {
            i += 1;
            continue;
        }
        let token = i..chars.word_end(i);
        i = token.end;
        // The line's cut there, maybe in the word.
        if cut && i == chars.len() {
            continue;
        }
        if text == Text::Comments && !comment || chars.is_data(&token, &mut data) {
            continue;
        }
        if text == Text::Names && chars.is_extension(&token) {
            continue;
        }
        chars.split(&token, prose, words, &mut parts);
    }
    parts
}

/// A character of a line, where it starts in it, and what it's colored as.
struct At {
    c: char,
    start: usize,
    kind: Option<Kind>,
    /// Whether it's a word's: a letter, a digit, a `_`, or an apostrophe
    /// between two letters.
    in_word: bool,
}

/// A line, a character at a time.
struct Line {
    chars: Vec<At>,
    end: usize,
}

const END: At = At {
    c: '\0',
    start: 0,
    kind: None,
    in_word: false,
};

impl Line {
    fn new(line: &[u16], spans: &[syntax::Span]) -> Line {
        let mut kinds = vec![None; line.len()];
        for s in spans {
            kinds[s.start..s.end].fill(Some(s.kind));
        }
        let mut start = 0;
        let mut chars: Vec<At> = char::decode_utf16(line.iter().copied())
            .map(|c| {
                let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
                let at = At {
                    c,
                    start,
                    kind: kinds[start],
                    in_word: false,
                };
                start += c.len_utf16();
                at
            })
            .collect();
        let letter = |at: Option<&At>| at.is_some_and(|at| at.c.is_alphabetic());
        for i in 0..chars.len() {
            let at = &chars[i];
            let inside = match at.c {
                // Not where a string starts (Python's f'word').
                '\'' if at.kind == Some(Kind::String) && i > 0 && chars[i - 1].kind != at.kind => {
                    false
                }
                '\'' | '’' => i > 0 && letter(chars.get(i - 1)) && letter(chars.get(i + 1)),
                c => c.is_alphanumeric() || c == '_' || is_mark(c),
            };
            // Not an escape's (the n of \n), which ends a word before it,
            // nor a link's.
            chars[i].in_word =
                inside && !matches!(at.kind, Some(Kind::Escape | Kind::Path | Kind::Url));
        }
        Line {
            chars,
            end: line.len(),
        }
    }

    fn len(&self) -> usize {
        self.chars.len()
    }

    fn at(&self, i: usize) -> &At {
        self.chars.get(i).unwrap_or(&END)
    }

    /// The character before the one at `i`.
    fn before(&self, i: usize) -> &At {
        i.checked_sub(1).map_or(&END, |i| self.at(i))
    }

    /// The characters from `i` on that are `what`.
    fn run(&self, i: usize, what: impl Fn(char) -> bool) -> Range<usize> {
        let end = (i..self.len()).find(|&i| !what(self.at(i).c));
        i..end.unwrap_or(self.len())
    }

    /// Where the code `ticks` backquotes start, before `i`, ends: after as
    /// many.
    fn close(&self, mut i: usize, ticks: usize) -> Option<usize> {
        while i < self.len() {
            let run = self.run(i, |c| c == '`');
            if run.len() == ticks {
                return Some(run.end);
            }
            i = run.end.max(i + 1);
        }
        None
    }

    /// Where the word that starts at `i` ends.
    fn word_end(&self, i: usize) -> usize {
        (i..self.len())
            .find(|&i| !self.at(i).in_word)
            .unwrap_or(self.len())
    }

    fn word(&self, token: &Range<usize>) -> impl Iterator<Item = char> {
        self.chars[token.clone()].iter().map(|at| at.c)
    }

    /// Whether `token` is in a run of base64 or the like. `last` is the
    /// run looked at last, and whether it was one.
    fn is_data(&self, token: &Range<usize>, last: &mut Option<(usize, bool)>) -> bool {
        if let Some((end, data)) = *last
            && token.start < end
        {
            return data;
        }
        let run = self.run(token.start, |c| {
            c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=')
        });
        let has = |what: fn(&char) -> bool| self.word(&run).any(|c| what(&c));
        let data = run.len() >= DATA
            && has(char::is_ascii_digit)
            && has(char::is_ascii_uppercase)
            && has(char::is_ascii_lowercase);
        *last = Some((run.end, data));
        data
    }

    /// Whether `token` is a file's extension, what's after the last dot of
    /// its name (but not all of one that starts with it: `.gitignore`).
    fn is_extension(&self, token: &Range<usize>) -> bool {
        let start = token.start;
        start > 1
            && self.before(start).c == '.'
            && self.before(start - 1).in_word
            && matches!(self.at(token.end).c, '\0' | '/')
    }

    /// Whether `token` isn't a word, by what it has and what's around it.
    fn leaves_out(&self, token: &Range<usize>, prose: bool) -> bool {
        let (before, after) = (self.before(token.start), self.at(token.end));
        let hex = || self.word(token).all(|c| c.is_ascii_hexdigit());
        // In a script the dictionary hasn't.
        self.word(token).any(|c| c.is_alphabetic() && !is_latin(c))
            // LaTeX's \section, a regex's \bword, or a path's on Windows
            // (r"\Settings"), but not what a line break or a tab is before
            // (\nword).
            || before.c == '\\'
            || before.kind == Some(Kind::Escape) && before.c.is_alphanumeric() && !"nrt".contains(before.c)
            // A user's name, or an address.
            || before.c == '@' || after.c == '@'
            // &nbsp;
            || before.c == '&' && after.c == ';'
            // A color, or a commit.
            || before.c == '#' && matches!(token.len(), 3 | 4 | 6 | 8) && hex()
            || token.len() > 6 && self.word(token).any(|c| c.is_ascii_digit()) && hex()
            // main.rs, example.com or e.g. in prose: words with a dot
            // between them.
            || prose && (before.c == '.' && self.before(token.start - 1).in_word
                || after.c == '.' && self.at(token.end + 1).in_word)
    }

    /// A name's parts (`work_with`, `workWith`, `HTTPServer`, `utf8`), or
    /// `token` itself, if it's a word alone.
    fn runs(&self, token: &Range<usize>) -> Vec<Range<usize>> {
        let is_upper = |i: usize| token.contains(&i) && self.at(i).c.is_uppercase();
        let is_lower = |i: usize| token.contains(&i) && self.at(i).c.is_lowercase();
        let mut runs: Vec<Range<usize>> = Vec::new();
        let mut start = None;
        for i in token.clone() {
            let c = self.at(i).c;
            if c == '_' || c.is_numeric() {
                runs.extend(start.take().map(|start| start..i));
                continue;
            }
            // A capital starts a word after a small letter (workWith), and
            // before one after capitals (HTTPServer), but not the s that
            // makes them many (URLs).
            let many = is_lower(i + 1) && self.at(i + 1).c == 's' && !is_lower(i + 2);
            let hump = is_upper(i)
                && (is_lower(i.wrapping_sub(1))
                    || is_upper(i.wrapping_sub(1)) && is_lower(i + 1) && !many);
            if hump {
                runs.extend(start.take().map(|start| start..i));
            }
            start.get_or_insert(i);
        }
        runs.extend(start.map(|start| start..token.end));
        runs
    }

    /// Whether `token` is right whole, though it's split: the user's, or
    /// one with capitals of its own that the dictionary has (`macOS`,
    /// `GitHub`).
    fn is_whole(&self, token: &Range<usize>, words: &Words) -> bool {
        let word: String = self.word(token).collect();
        words.has(&word) || !word.contains('_') && DICTIONARY.check(&word)
    }

    /// Adds the words of `token` to check to `parts`: itself, or a name's
    /// (see `runs`). Those the user says are wrong always are, however
    /// short, or left out otherwise.
    fn split(&self, token: &Range<usize>, prose: bool, words: &Words, parts: &mut Vec<Part>) {
        let whole = self.part(token, false);
        if words.is_wrong(&whole.text) {
            parts.push(whole);
            return;
        }
        let runs = self.runs(token);
        let is_lower = |i: usize| token.contains(&i) && self.at(i).c.is_lowercase();
        // A function's name (`foo()`) or a path's part (`std::fs`) is one
        // too.
        let after = self.at(token.end).c;
        let colons = |i: usize| self.at(i).c == ':' && self.at(i + 1).c == ':';
        let name = runs.len() != 1
            || runs[0] != *token
            || after == '('
            || colons(token.end)
            || token.start > 1 && colons(token.start - 2);
        let left_out = self.leaves_out(token, prose) || name && self.is_whole(token, words);
        let shortest = if prose && !name {
            SHORTEST
        } else {
            SHORTEST_IN_CODE
        };
        for run in runs {
            let letters = self.word(&run).filter(|c| c.is_alphabetic()).count();
            // `utf8`, and what goes on from a number (`10px`, `0xff`).
            let by_number = self.at(run.end).c.is_numeric() && run.end < token.end
                || run.start > token.start
                    && self.before(run.start).c.is_numeric()
                    && is_lower(run.start);
            let part = self.part(&run, name);
            let checked =
                !left_out && letters >= shortest && !by_number && !is_initials(&part.text);
            if checked || words.is_wrong(&part.text) {
                parts.push(part);
            }
        }
    }

    fn part(&self, run: &Range<usize>, name: bool) -> Part {
        let start = self.at(run.start).start;
        let end = self.chars.get(run.end).map_or(self.end, |at| at.start);
        Part {
            range: start..end,
            text: self.word(run).collect(),
            name,
        }
    }
}

/// Whether `word` is letters short for something, in capitals: one of them
/// (`HTTP`), many (`URLs`) or theirs (`URL's`).
fn is_initials(word: &str) -> bool {
    let word = word.strip_suffix('s').unwrap_or(word);
    let word = word.strip_suffix(['\'', '’']).unwrap_or(word);
    !word.chars().any(char::is_lowercase)
}

/// A combining mark, which goes with the letter before it.
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36f)
}

fn is_latin(c: char) -> bool {
    matches!(c as u32, 0x41..=0x24f | 0x1e00..=0x1eff)
}

/// The word of `line` at `at`, for the user to say it's right or wrong: a
/// name's part, but for a name that's a word whole (`GitHub`, or the
/// user's).
pub fn word_at(line: &[u16], at: usize, words: &Words) -> Option<Range<usize>> {
    let chars = Line::new(line, &[]);
    let i = chars
        .chars
        .iter()
        .position(|c| c.start <= at && at < c.start + c.c.len_utf16())?;
    if !chars.at(i).in_word {
        return None;
    }
    let start = (0..i)
        .rev()
        .find(|&i| !chars.at(i).in_word)
        .map_or(0, |i| i + 1);
    let token = start..chars.word_end(i);
    let whole = chars.part(&token, false);
    if words.is_wrong(&whole.text) || chars.is_whole(&token, words) {
        return Some(whole.range);
    }
    (chars.runs(&token).iter())
        .map(|run| chars.part(run, true).range)
        .find(|range| range.contains(&at))
}

/// What the misspelled `word` could be, the likeliest first: the user's
/// words too. A name's part (`name`) keeps its capitals, and only a word
/// alone can stand for it.
pub fn suggestions(word: &str, name: bool, words: &Words) -> Vec<String> {
    let word = word.replace('’', "'");
    let (stem, possessive) = match word.strip_suffix("'s") {
        Some(stem) => (stem, "'s"),
        None => (word.as_str(), ""),
    };
    // The user's are a letter or two away.
    let lower = folded(stem);
    let most = if lower.chars().count() > 4 { 2 } else { 1 };
    let mut own: Vec<(usize, &String)> = (words.words.iter())
        .map(|w| (distance(&lower, w), w))
        .filter(|(d, _)| *d <= most)
        .collect();
    own.sort();
    let mut found: Vec<String> = own.into_iter().map(|(_, w)| as_written(w, stem)).collect();
    let mut listed = Vec::new();
    DICTIONARY.suggest(stem, &mut listed);
    found.extend(
        listed
            .into_iter()
            .filter(|s| !name || s.chars().all(char::is_alphabetic))
            .map(|s| match name {
                true => as_written(&s.to_lowercase(), stem),
                false => s,
            }),
    );
    let mut seen = HashSet::new();
    // Nor one the user says is wrong, also as one of two words.
    let is_wrong = |s: &str| s.split([' ', '-']).any(|s| words.is_wrong(s));
    found.retain(|s| s != stem && !is_wrong(s) && seen.insert(s.clone()));
    found.into_iter().map(|s| s + possessive).collect()
}

/// `word` (in small letters) with the capitals `like` has: none, its first,
/// or all.
fn as_written(word: &str, like: &str) -> String {
    let upper = like.chars().filter(|c| c.is_uppercase()).count();
    match like.chars().next().is_some_and(char::is_uppercase) {
        true if upper > 1 && !like.chars().any(char::is_lowercase) => word.to_uppercase(),
        true => capitalized(word),
        false => word.to_string(),
    }
}

/// How many letters to put in, take out, change or swap with the next to
/// make `a` `b` (the optimal string alignment distance).
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let changed = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut least = changed.min(rows[i - 1][j] + 1).min(row[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(rows[i - 2][j - 2] + 1);
            }
            row.push(least);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}
