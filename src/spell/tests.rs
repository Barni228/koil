use super::*;

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// No words of the user's, not even those they start with.
fn none() -> Words {
    let mut words = Words::at(None);
    words.take(String::new());
    words
}

fn how(text: Text) -> How {
    How { text, names: false }
}

/// The misspelled words of `text`.
fn found_in(text: &str, how: How, words: &Words, matches: Matches) -> Vec<String> {
    let text = utf16(text);
    misspelled(&text, 0, text.len(), State::Code, how, words, matches)
        .into_iter()
        .map(|r| String::from_utf16_lossy(&text[r]))
        .collect()
}

fn wrong_in(text: &str, kind: Text) -> Vec<String> {
    found_in(text, how(kind), &none(), &|_, _| Vec::new())
}

fn prose(text: &str) -> Vec<String> {
    wrong_in(text, Text::Prose)
}

fn code(text: &str) -> Vec<String> {
    wrong_in(text, Text::Code)
}

const NOTHING: Vec<&str> = Vec::new();

#[test]
fn test_prose() {
    assert_eq!(
        vec!["recieve", "teh"],
        prose("I didn't recieve teh letters.")
    );
    assert_eq!(
        NOTHING,
        prose("The dog's bowl, the dogs’ bowls, and it’s fine")
    );
    // As it starts a sentence, and what's possessive.
    assert_eq!(vec!["Wrod", "wrod's"], prose("Wrod. The wrod's end"));
    // A letter or two, and letters short for something.
    assert_eq!(NOTHING, prose("ot si QXZV, the QXZVs and a QXZ's end"));
}

#[test]
fn test_places_are_utf16() {
    let text = utf16("👻 teh\nок teh");
    let found = misspelled(
        &text,
        0,
        text.len(),
        State::Code,
        how(Text::Prose),
        &none(),
        &|_, _| Vec::new(),
    );
    assert_eq!(vec![3..6, 10..13], found);
    // Only the lines asked for.
    let found = misspelled(
        &text,
        7,
        7,
        State::Code,
        how(Text::Prose),
        &none(),
        &|_, _| Vec::new(),
    );
    assert_eq!(vec![10..13], found);
}

#[test]
fn test_names_are_split() {
    assert_eq!(
        NOTHING,
        code("work_with_this AndThisCase workWithThis HTTPServer")
    );
    assert_eq!(vec!["wrok"], code("wrok_with_this"));
    assert_eq!(vec!["Thsi"], code("AndThsiCase"));
    assert_eq!(vec!["Sevrer"], code("HTTPSevrer"));
    assert_eq!(vec!["Enocder"], code("base64Enocder"));
    // Short parts, capitals, and what goes on from a number.
    assert_eq!(
        NOTHING,
        code("xyz_abd MAX_LENGHT getURLs utfz8 10pxxx 0xfeedd")
    );
    // A day in small letters is wrong in prose, but not in a name.
    assert_eq!(NOTHING, code("is_monday"));
    assert_eq!(vec!["monday"], prose("on monday"));
    // A name in prose is split too.
    assert_eq!(vec!["Thsi"], prose("see AndThsiCase"));
    assert_eq!(NOTHING, prose("GitHub, JavaScript, iPhone and macOS"));
}

#[test]
fn test_programming_words() {
    assert_eq!(
        NOTHING,
        code("pub async fn stdout(args: &struct, enums: usize) -> bool { println!() }")
    );
    assert_eq!(NOTHING, prose("The struct's params and its enums"));
    // Each line is there for something, with flags the dictionary has.
    let mut seen = HashSet::new();
    let english = Dictionary::new(AFFIXES, ENGLISH).unwrap();
    for line in lines(PROGRAMMING) {
        let (word, flags) = line.split_once('/').unwrap_or((line, ""));
        assert!(seen.insert(word), "twice: {line}");
        assert!(word.chars().all(|c| c.is_ascii_lowercase()), "{line}");
        assert!(flags.chars().all(|c| "SMDGRZJBYNXV".contains(c)), "{line}");
        assert!(
            !flags.is_empty() || !english.check(word),
            "already a word: {line}"
        );
    }
}

#[test]
fn test_what_is_no_word() {
    // Links, paths, addresses, users, colors and commits.
    assert_eq!(
        NOTHING,
        prose("https://exmaple.com/wrod ~/wrod/wrod.txt a@wrod.com @wrod #feedab 963e808")
    );
    // Files, sites and what's short for something, with dots.
    assert_eq!(NOTHING, prose("wrod.txt, exmaple.com, e.g. this"));
    // LaTeX, an entity, a Windows path and another script.
    assert_eq!(NOTHING, prose("\\wrod{one} &wrod; привет こんにちは"));
    // base64.
    let data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ";
    assert_eq!(NOTHING, code(data));
    // What an escape is before, but not a part of.
    assert_eq!(vec!["wrod"], code(r#""\nwrod""#));
    assert_eq!(NOTHING, code(r#"r"C:\Wrod" "\x1bwrod""#));
    // Python's f, which isn't the word's.
    assert_eq!(vec!["wrods"], code("f'wrods here'"));
}

#[test]
fn test_code_in_prose() {
    assert_eq!(vec!["wrod"], prose("`wrod` ``a ` wrod`` wrod"));
    // One that isn't closed is a character.
    assert_eq!(vec!["wrod"], prose("a ` wrod"));
    // In a comment too, but in code a template's text is checked.
    assert_eq!(vec!["wrod"], code("`wrod` // `wrods`"));
}

#[test]
fn test_markdown() {
    let text = "teh\n```rust wrod\nteh wrodd\n```\nteh\n";
    assert_eq!(vec!["teh", "wrodd", "teh"], wrong_in(text, Text::Markdown));
    // From the middle of it.
    let units = utf16(text);
    let from = text.find("teh wrodd").unwrap();
    let found = misspelled(
        &units,
        from,
        from,
        State::Code,
        how(Text::Markdown),
        &none(),
        &|_, _| Vec::new(),
    );
    assert_eq!(vec![from + 4..from + 9], found);
}

/// Which lines are in Markdown's code, by CommonMark's rules.
#[test]
fn test_fences() {
    let markdown = |text: &str| wrong_in(text, Text::Markdown);
    // Code in a line, and one that's not closed by it.
    assert_eq!(vec!["teh"], markdown("```npm wrod``` runs.\nteh"));
    assert_eq!(vec!["teh"], markdown("```sh\n```x```\nwrd\n```\nteh"));
    // As many of the same, or more, close it, alone on the line.
    let text = "````md\n```\nteh\n~~~~\n```js\n`````  \nteh";
    assert_eq!(vec!["teh"], markdown(text));
    assert_eq!(vec!["teh"], markdown("~~~ `x`\nteh\n```\nteh\n~~~\nteh"));
    let mut fence = None;
    let inside = ["  ```", "a", "``", "```", "b"].map(|line| {
        fence = Fence::after(&utf16(line), fence);
        fence.is_some()
    });
    assert_eq!([true, true, true, false, false], inside);
}

/// An accent is no mistake, however it's written: the dictionary has none.
#[test]
fn test_accents() {
    let text = "a café, naïve Résumés and façades; the cafe\u{301}’s NAÏVE ångström";
    assert_eq!(Vec::<String>::new(), prose(text));
    assert_eq!(vec!["téh", "résumme"], prose("téh résumme"));
}

/// Of a line that's cut short, not its last word, which may go on.
#[test]
fn test_cut_line() {
    for length in 2990..=3000 {
        let text = "a ".repeat(length / 2) + &"a".repeat(length % 2) + "phenomenon teh";
        assert_eq!(Vec::<String>::new(), prose(&text), "{length}");
    }
    let all = "a ".repeat(1497) + "xteh teh";
    assert_eq!(vec!["xteh"], prose(&all));
}

#[test]
fn test_comments() {
    let text = "let wrod = 1; // teh end\n/* teh\nteh */ wrod";
    assert_eq!(vec!["teh"; 3], wrong_in(text, Text::Comments));
    // In code, names need four letters, and comments three.
    assert_eq!(vec!["wrod", "teh"], code("wrod, hte // teh"));
    // A line that starts in a comment.
    let line = utf16("teh */ wrod");
    let found = misspelled(
        &line,
        0,
        0,
        State::Slashes,
        how(Text::Comments),
        &none(),
        &|_, _| Vec::new(),
    );
    assert_eq!(vec![0..3], found);
}

#[test]
fn test_names_of_files() {
    let names = |text| wrong_in(text, Text::Names);
    // Not the icon before a name, nor the extension after it.
    assert_eq!(vec!["hoilday"], names("\u{f024b}  hoilday photos.wrodd"));
    assert_eq!(vec!["hoilday"], names("   hoilday/wrd.txt"));
    assert_eq!(vec!["wrodd"], names("\u{f024b}  .wrodd"));
    assert_eq!(NOTHING, names("\u{f024b}  IMG_2041.jpeg"));
}

#[test]
fn test_entries_in_the_scratchpad() {
    let text = "teh\n\u{f024b}  hoilday.txt";
    assert_eq!(vec!["teh"], prose(text));
    let with_names = How {
        text: Text::Prose,
        names: true,
    };
    let found = found_in(text, with_names, &none(), &|_, _| Vec::new());
    assert_eq!(vec!["teh", "hoilday"], found);
}

#[test]
fn test_next() {
    let text = utf16("teh one\nfine\nwrod teh");
    let next = |at, back| {
        next_misspelled(
            &text,
            at,
            back,
            State::Code,
            how(Text::Prose),
            &none(),
            &|_, _| Vec::new(),
        )
        .map(|r| r.start)
    };
    assert_eq!(Some(13), next(0, false));
    assert_eq!(Some(13), next(9, false));
    assert_eq!(Some(18), next(13, false));
    // Around the end, and back around the start.
    assert_eq!(Some(0), next(18, false));
    assert_eq!(Some(0), next(20, false));
    assert_eq!(Some(18), next(0, true));
    assert_eq!(Some(13), next(18, true));
    assert_eq!(Some(0), next(13, true));
    // Alone, it's found from itself; and there may be none.
    let one = utf16("a teh");
    let all = |text: &[u16]| {
        next_misspelled(
            text,
            2,
            false,
            State::Code,
            how(Text::Prose),
            &none(),
            &|_, _| Vec::new(),
        )
    };
    assert_eq!(Some(2..5), all(&one));
    assert_eq!(None, all(&utf16("fine")));
    assert_eq!(None, all(&[]));
}

#[test]
fn test_next_knows_comments() {
    let text = utf16("/* teh\nteh */\nhte = 1\n```\nteh");
    let next = |at, kind| {
        next_misspelled(
            &text,
            at,
            false,
            State::Code,
            how(kind),
            &none(),
            &|_, _| Vec::new(),
        )
        .map(|r| r.start)
    };
    assert_eq!(Some(7), next(3, Text::Comments));
    assert_eq!(Some(3), next(7, Text::Comments));
}

#[test]
fn test_users_words() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Koil/words.txt");
    let mut words = Words::at(Some(path.clone()));
    let wrong = |words: &Words| {
        let text = "koil_thing Koil's KOIL blarg";
        found_in(text, how(Text::Code), words, &|_, _| Vec::new())
    };
    // Koil's name is there before there's a file.
    assert_eq!(vec!["blarg"], wrong(&words));
    assert_eq!(Change::Saved, words.add("blarg").unwrap());
    assert_eq!(NOTHING, wrong(&words));
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(format!("{DEFAULT}blarg\n"), text);
    // Once, whatever its capitals.
    assert_eq!(Change::Nothing, words.add("Blarg").unwrap());
    // And it can be taken out.
    assert_eq!(Change::TakenBack, words.remove("koil").unwrap());
    assert_eq!(vec!["koil", "Koil's"], wrong(&words));

    // Another Koil's, or the user's own edit, with its comments kept.
    fs::write(&path, "# mine\nkoil\n\n  blarg").unwrap();
    words.read();
    assert_eq!(NOTHING, wrong(&words));
    assert_eq!(Change::Saved, words.add("othr").unwrap());
    assert_eq!(Change::TakenBack, words.remove("KOIL").unwrap());
    assert_eq!(Change::Nothing, words.remove("koil").unwrap());
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!("# mine\n\n  blarg\nothr\n", text);

    // An empty one has none, and one deleted is as before there was one.
    fs::write(&path, "").unwrap();
    words.read();
    assert!(!words.has("koil"));
    fs::remove_file(&path).unwrap();
    words.read();
    assert!(words.has("koil") && !words.has("blarg"));
    // Made to be opened.
    assert_eq!(Some(path.clone()), words.file());
    assert_eq!(DEFAULT, fs::read_to_string(&path).unwrap());
    assert!(words.patterns.is_empty() && words.wrong.is_empty());
    // Nothing in it is misspelled.
    assert_eq!(
        NOTHING,
        found_in(DEFAULT, how(Text::Prose), &words, &|_, _| Vec::new())
    );
}

/// One that's right without it isn't saved.
#[test]
fn test_known_words() {
    let mut words = none();
    for word in [
        "hello",
        "Hello",
        "English",
        "don’t",
        "work_with",
        "AndThisCase",
        "async",
        "GitHub",
    ] {
        assert_eq!(Change::Nothing, words.add(word).unwrap(), "{word}");
    }
    assert_eq!("", words.text);
    // Nor once it was wrong: that line only goes.
    words.add("form/!").unwrap();
    assert_eq!(Change::TakenBack, words.add("form").unwrap());
    assert_eq!("", words.text);
    // Those that aren't: in small letters, with a part that isn't a word,
    // and one the user says is wrong.
    for word in ["english", "FooBarbaz", "wrod_with", "blarg", "hello/!"] {
        assert_eq!(Change::Saved, words.add(word).unwrap(), "{word}");
    }
}

/// Words the user says are always wrong, whatever else they are.
#[test]
fn test_wrong_words() {
    let mut words = none();
    let wrong =
        |words: &Words, text: &str, kind| found_in(text, how(kind), words, &|_, _| Vec::new());
    for word in [
        "form/!",
        "stdout/!",
        "foo/!",
        "http/!",
        "Koil/!",
        "привет/!",
    ] {
        assert_eq!(Change::Saved, words.add(word).unwrap());
    }
    // The dictionary's, in any capitals, and possessive, but not `forms`.
    assert_eq!(
        vec!["form", "Form", "FORM", "form's"],
        wrong(&words, "a form, Form, FORM, the form's forms", Text::Prose)
    );
    // Programming's, a part of a name, one too short to be checked, in
    // capitals, before a number, and in another script.
    assert_eq!(
        vec!["stdout", "form", "Form", "foo", "HTTP", "foo", "привет"],
        wrong(
            &words,
            "stdout form_all allForm foo HTTPServer foo2 привет",
            Text::Code
        )
    );
    // Not where nothing's checked: a link, or code in prose.
    assert_eq!(
        NOTHING,
        wrong(&words, "https://form.com/form `form`", Text::Prose)
    );
    assert_eq!(NOTHING, wrong(&words, "form(1)", Text::Comments));
    // Neither is what it could be, alone or as one of two words.
    let found = suggestions("fomr", false, &words);
    assert!(
        !found.contains(&"form".to_string()) && !found.is_empty(),
        "{found:?}"
    );
    assert!(suggestions("form", false, &words).contains(&"from".to_string()));

    // Right or wrong, not both: the last one said.
    assert_eq!(vec!["Koil"], wrong(&words, "Koil", Text::Prose));
    assert_eq!(Change::Saved, words.add("KOIL").unwrap());
    assert!(!words.text.contains("Koil/!"));
    assert_eq!(NOTHING, wrong(&words, "Koil", Text::Prose));
    assert_eq!(Change::Saved, words.add("koil/!").unwrap());
    assert_eq!(Change::Nothing, words.add("Koil/!").unwrap());
    assert!(!words.text.contains("KOIL"));
    assert_eq!(vec!["Koil"], wrong(&words, "Koil", Text::Prose));
    // Taken back, whichever it was.
    assert_eq!(Change::TakenBack, words.remove("form").unwrap());
    assert_eq!(Change::Nothing, words.remove("form").unwrap());
    assert_eq!(NOTHING, wrong(&words, "form", Text::Prose));
}

#[test]
fn test_users_whole_names() {
    // One saved whole isn't split.
    let mut words = none();
    words.add("FooBarbaz").unwrap();
    words.add("wrod_thnig").unwrap();
    let found = found_in(
        "fooBarbaz wrod_thnig barbaz",
        how(Text::Code),
        &words,
        &|_, _| Vec::new(),
    );
    assert_eq!(vec!["barbaz"], found);
    words.add("GitHub/!").unwrap();
    let found = found_in("GitHub", how(Text::Prose), &words, &|_, _| Vec::new());
    assert_eq!(vec!["GitHub"], found);
}

#[test]
fn test_patterns() {
    let mut words = none();
    words.add("/ab+c/").unwrap();
    words.add("/(/").unwrap();
    assert_eq!(vec!["ab+c", "("], words.patterns);
    // One as it is, not in any capitals.
    assert_eq!(Change::Saved, words.add("/AB+C/").unwrap());
    words.check_patterns(|p| (p == "(").then(|| "is bad".to_string()));
    assert_eq!(vec!["ab+c", "AB+C"], words.patterns);
    assert_eq!("Left out of your words: /(/ is bad", words.error());
    // What a match touches isn't checked, however much of it.
    let matches = |pattern: &str, _: &[u16]| match pattern {
        "ab+c" => std::iter::once(0..6).collect(),
        _ => Vec::new(),
    };
    let found = found_in("wrod wrodd wrodx", how(Text::Prose), &words, &matches);
    assert_eq!(vec!["wrodx"], found);
    // In a file name, it's matched without the icon.
    let line = "\u{f024b}  hoilday";
    let seen = std::cell::RefCell::new(Vec::new());
    let matches = |_: &str, line: &[u16]| {
        seen.borrow_mut().push(String::from_utf16_lossy(line));
        std::iter::once(0..1).collect()
    };
    assert_eq!(NOTHING, found_in(line, how(Text::Names), &words, &matches));
    assert_eq!("hoilday", seen.borrow()[0]);
}

#[test]
fn test_suggestions() {
    let first = |word, name| suggestions(word, name, &none()).into_iter().next();
    assert_eq!(Some("receive".to_string()), first("recieve", false));
    assert_eq!(Some("Receive".to_string()), first("Recieve", true));
    assert_eq!(Some("the".to_string()), first("teh", false));
    assert_eq!(Some("word's".to_string()), first("wrod's", false));
    // A programming word.
    assert!(suggestions("asnyc", true, &none()).contains(&"async".to_string()));
    // Two words can't stand for a name's part.
    assert!(suggestions("occured", false, &none()).contains(&"occur ed".to_string()));
    assert!(!suggestions("occured", true, &none()).contains(&"occur ed".to_string()));
    assert_eq!(Some("english".to_string()), first("englsh", true));
    // The user's words, first.
    let mut words = none();
    words.add("Koil").unwrap();
    assert_eq!("koil", suggestions("kiol", true, &words)[0]);
    assert_eq!("Koil", suggestions("Kiol", false, &words)[0]);
}

#[test]
fn test_distance() {
    assert_eq!(0, distance("same", "same"));
    assert_eq!(1, distance("teh", "the"));
    assert_eq!(1, distance("koil", "kil"));
    assert_eq!(2, distance("koil", "oils"));
    assert_eq!(3, distance("", "abc"));
}

#[test]
fn test_word_at() {
    let mut words = none();
    words.add("FooBarbaz").unwrap();
    words.add("a_b/!").unwrap();
    let at = |line: &str, at| {
        word_at(&utf16(line), at, &words).map(|r| String::from_utf16_lossy(&utf16(line)[r]))
    };
    // However short, or in capitals, as one saved can be.
    assert_eq!(Some("KOIL".to_string()), at("a KOIL", 3));
    assert_eq!(Some("ab".to_string()), at("ab_cd", 1));
    assert_eq!(Some("привет".to_string()), at("привет", 1));
    // Names that are words whole.
    assert_eq!(Some("GitHub".to_string()), at("GitHub", 4));
    assert_eq!(Some("fooBarbaz".to_string()), at("fooBarbaz", 4));
    assert_eq!(Some("a_b".to_string()), at("a_b", 0));
    assert_eq!(None, at("ab_cd", 2));
    assert_eq!(Some("koil".to_string()), at("a koil_thing", 2));
    assert_eq!(Some("thing".to_string()), at("a koil_thing", 8));
    assert_eq!(Some("Thing".to_string()), at("koilThing", 5));
    assert_eq!(None, at("a koil_thing", 1));
    assert_eq!(None, at("", 0));
}

/// The user's words as format 1 has them (see docs/formats.md), which users
/// have: if this fails, the format changed, and needs a migration, not
/// another sample.
#[test]
fn test_reads_format_1() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("words.txt");
    fs::write(&path, include_str!("../../tests/formats/words-1.txt")).unwrap();
    let words = Words::at(Some(path));
    let set = |words: &[&str]| words.iter().map(|word| word.to_string()).collect();
    assert_eq!(words.words, set(&["koil", "blarg"]));
    assert_eq!(words.wrong, set(&["form"]));
    assert_eq!(words.patterns, [r"[A-Z]+-\d+"]);
}
