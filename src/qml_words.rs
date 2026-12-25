//! Only a test: the names in the QML and its JavaScript. Windows' Qt (6.10)
//! takes the words ES3 reserved as keywords, and doesn't load a file that
//! has one as a variable's name, where 6.11, which macOS and the web have,
//! does (see QML's JavaScript in CLAUDE.md): a `const short` in Vim.qml
//! kept Koil from starting on Windows.

use std::fs;
use std::path::Path;

/// The words 6.10 refuses and 6.11 takes, each tried with its qmllint.
const RESERVED: [&str; 22] = [
    "abstract",
    "boolean",
    "byte",
    "char",
    "double",
    "final",
    "float",
    "goto",
    "implements",
    "int",
    "interface",
    "long",
    "native",
    "package",
    "private",
    "protected",
    "public",
    "short",
    "synchronized",
    "throws",
    "transient",
    "volatile",
];

/// The names and signs of `source`, each with its line (from 1), without
/// comments, strings and regular expressions (as `"`, which none is).
fn tokens(source: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = source.chars().collect();
    let mut found: Vec<(usize, String)> = Vec::new();
    let (mut at, mut line) = (0, 1);
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    while at < chars.len() {
        let (c, next) = (chars[at], chars.get(at + 1).copied());
        let start = at;
        // A `/` divides after a name, a number or a closing bracket.
        let divides = found.last().is_some_and(|(_, token)| {
            token.ends_with(|c| is_word(c) || c == ')' || c == ']') && token != "return"
        });
        match (c, next) {
            ('/', Some('/')) => {
                at += chars[at..].iter().take_while(|&&c| c != '\n').count();
            }
            ('/', Some('*')) => {
                let end = chars[at + 2..].windows(2).position(|two| two == ['*', '/']);
                at = end.map_or(chars.len(), |end| at + 2 + end + 2);
            }
            ('"' | '\'' | '`' | '/', _) if c != '/' || !divides => {
                let mut class = false;
                at += 1;
                // Code in a `${}` isn't looked at.
                while at < chars.len() && (chars[at] != c || class) {
                    match chars[at] {
                        '\\' => at += 1,
                        '[' if c == '/' => class = true,
                        ']' => class = false,
                        _ => {}
                    }
                    at += 1;
                }
                at = (at + 1).min(chars.len());
                found.push((line, "\"".into()));
            }
            _ if is_word(c) => {
                at += chars[at..].iter().take_while(|&&c| is_word(c)).count();
                found.push((line, chars[start..at].iter().collect()));
            }
            _ => {
                at += 1;
                if !c.is_whitespace() {
                    found.push((line, c.to_string()));
                }
            }
        }
        line += chars[start..at].iter().filter(|&&c| c == '\n').count();
    }
    found
}

/// The reserved words `source` has as a variable's name, with their lines:
/// not a property's (`a.short`, `{ short: 1 }`), which 6.10 takes too, nor
/// a QML type's (`property int count`, `(count: int)`).
fn reserved_names(source: &str) -> Vec<(usize, String)> {
    let tokens = tokens(source);
    let token = |at: usize| tokens.get(at).map_or("", |(_, token)| token.as_str());
    let is_name = |token: &str| token.starts_with(|c: char| c.is_alphabetic() || c == '_');
    (0..tokens.len())
        .filter(|&at| RESERVED.contains(&token(at)))
        .filter(|&at| {
            let (before, after) = (token(at.wrapping_sub(1)), token(at + 1));
            let declared = ["const", "let", "var", "function"].contains(&before);
            let is_type = matches!(before, "property" | ":" | "<") || is_name(after);
            declared || before != "." && after != ":" && !is_type
        })
        .map(|at| tokens[at].clone())
        .collect()
}

#[test]
fn test_reserved_names() {
    let names = |source: &str| -> Vec<(usize, String)> { reserved_names(source) };
    let found = |line: usize, name: &str| vec![(line, name.to_string())];
    assert_eq!(names("const a = 1,\n    long = 2;"), found(2, "long"));
    assert_eq!(names("const short = x ? a : b;"), found(1, "short"));
    assert_eq!(names("for (const char of t) x();"), found(1, "char"));
    assert_eq!(names("const [a, byte] = b;"), found(1, "byte"));
    assert_eq!(names("list.map(float => 1)"), found(1, "float"));
    assert_eq!(
        names("/* a\nb */ let r = /[/'\"]/g, int = 1;"),
        found(2, "int")
    );
    for fine in [
        "a.short = b?.long; // const long = 1",
        "x({ short: 1, \"a\": 2 })",
        "property int count: 1\nrequired property double y",
        "function f(a: int, b: list<int>): double { return a / b / 2; }",
        "signal went(int line, string name)",
        "const a = 'const short = 1' + `long = 1`",
    ] {
        assert_eq!(names(fine), [], "{fine}");
    }
}

/// None in Koil's QML, nor in its tests.
#[test]
fn test_no_reserved_names() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut read = 0;
    for dir in ["qml", "tests"] {
        for entry in fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if !path.extension().is_some_and(|e| e == "qml" || e == "js") {
                continue;
            }
            read += 1;
            let names = reserved_names(&fs::read_to_string(&path).unwrap());
            assert_eq!(names, [], "{}: Windows' Qt can't read it", path.display());
        }
    }
    assert!(read > 30, "{read} files");
}
