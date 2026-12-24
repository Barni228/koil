use super::*;

const ENCODINGS: [Encoding; 4] = [
    Encoding::Utf8,
    Encoding::Utf8Bom,
    Encoding::Utf16Le,
    Encoding::Utf16Be,
];

/// `text` stored as `encoding`, with its line ends as they are.
fn stored(text: &str, encoding: Encoding) -> Vec<u8> {
    let mut bytes = encoding.bom().to_vec();
    match encoding {
        Encoding::Utf8 | Encoding::Utf8Bom => bytes.extend(text.bytes()),
        Encoding::Utf16Le => bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes)),
        Encoding::Utf16Be => bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes)),
    }
    bytes
}

#[test]
fn encodings() {
    for encoding in ENCODINGS {
        let bytes = stored("héllo 🍄\n", encoding);
        let (text, how) = decode(bytes.clone()).unwrap();
        assert_eq!((text.as_str(), how.encoding), ("héllo 🍄\n", encoding));
        assert_eq!(encode(&text, how), bytes);
    }
    let wide = |encoding| Stored {
        encoding,
        ends: Ends::Lf,
    };
    assert_eq!(
        &encode("a", wide(Encoding::Utf16Le)),
        &[0xff, 0xfe, b'a', 0]
    );
    assert_eq!(
        &encode("a", wide(Encoding::Utf16Be)),
        &[0xfe, 0xff, 0, b'a']
    );
    // A BOM with nothing after it.
    assert_eq!(
        decode(vec![0xff, 0xfe]),
        Ok((String::new(), wide(Encoding::Utf16Le)))
    );
    // UTF-16 without a BOM isn't read as UTF-16.
    assert_eq!(
        decode(vec![b'a', 0]),
        Ok(("a\0".to_string(), Stored::default()))
    );
    assert!(decode(vec![0, 0xd8]).is_err());
    // An odd byte, and a lone surrogate.
    assert!(decode(vec![0xff, 0xfe, b'a', 0, b'b']).is_err());
    assert!(decode(vec![0xff, 0xfe, 0, 0xd8]).is_err());
}

/// What the editor has of `text`, and what ended its lines.
fn read(text: &str) -> (String, Ends) {
    let (text, stored) = decode(text.into()).unwrap();
    (text, stored.ends)
}

/// Lines that all end alike have `\n` in the editor, and those written there
/// end as the others; what else Qt would make a line break of has a
/// character of its own.
#[test]
fn line_ends() {
    let lines = |text: &str, ends| (text.to_string(), ends);
    assert_eq!(read("a\r\nb\r\n"), lines("a\nb\n", Ends::CrLf));
    assert_eq!(read("a\r\nb"), lines("a\nb", Ends::CrLf));
    assert_eq!(read("\r\n"), lines("\n", Ends::CrLf));
    assert_eq!(read("a\nb\n"), lines("a\nb\n", Ends::Lf));
    assert_eq!(read("a"), lines("a", Ends::Lf));
    assert_eq!(read(""), lines("", Ends::Lf));
    assert_eq!(read("a\rb\r"), lines("a\nb\n", Ends::Cr));
    let some = "a\u{fdd2}\nb\nc\u{fdd2}\n";
    assert_eq!(read("a\r\nb\nc\r\n"), lines(some, Ends::Lf));
    assert_eq!(read("a\rb\n"), lines("a\u{fdd2}b\n", Ends::Lf));
    assert_eq!(read("a\r\r\nb\r\n"), lines("a\u{fdd2}\nb\n", Ends::CrLf));
    let odd = "a\u{a0}b\u{85}\u{c}";
    assert_eq!(read(odd), lines(odd, Ends::Lf));
    for (ends, saved) in [
        (Ends::Lf, "a\nnew\n"),
        (Ends::CrLf, "a\r\nnew\r\n"),
        (Ends::Cr, "a\rnew\r"),
    ] {
        let stored = Stored {
            ends,
            ..Stored::default()
        };
        assert_eq!(encode("a\nnew\n", stored), saved.as_bytes());
        assert_eq!(Ends::named(ends.name()), Some(ends));
    }
}

#[test]
fn names() {
    let names = [Ends::Lf, Ends::CrLf, Ends::Cr].map(Ends::name);
    assert_eq!(names, ["unix", "dos", "mac"]);
    assert_eq!(Ends::named("crlf"), None);
}

/// Every file is saved with the bytes it had, but for what's edited.
#[test]
fn saved_as_it_was() {
    let parts = [
        "a", "\n", "\r", "\r\n", "\u{2028}", "\u{2029}", "\u{a0}", "\u{fdd0}", "\u{fdd1}",
        "\u{feff}", "🍄",
    ];
    let mut texts = vec![String::new()];
    for _ in 0..3 {
        let longer = texts
            .iter()
            .flat_map(|text| parts.map(|part| format!("{text}{part}")));
        texts = texts.iter().cloned().chain(longer).collect();
    }
    for text in texts {
        for encoding in ENCODINGS {
            let bytes = stored(&text, encoding);
            let (shown, how) = decode(bytes.clone()).unwrap();
            assert!(!shown.contains(['\r', '\u{2028}', '\u{2029}', '\u{fdd0}', '\u{fdd1}']));
            assert_eq!(encode(&shown, how), bytes, "{text:?} as {encoding:?}");
        }
    }
    // What stands for them isn't taken from a file, which would change it.
    assert!(decode("a\u{fdd2}".into()).is_err());
    assert_eq!(read("a\u{fdd7}\u{fdcf}").0, "a\u{fdd7}\u{fdcf}");
}

#[test]
fn text_put_in() {
    let put_in = |text: &str| decode_for_editor(text.into(), false);
    assert_eq!(put_in("a\r\nb\nc\rd"), "a\nb\nc\u{fdd2}d");
    assert_eq!(unheld(&put_in("a\rb\u{2028}")), "a\rb\u{2028}");
    assert_eq!(unheld("a\u{a0}“b”"), "a\u{a0}“b”");
    // A filter of lines that only some end so gives them back.
    let some = "a\u{fdd2}\nb";
    assert!(has_cr(some) && has_cr("a\u{fdd2}") && !has_cr("a\u{fdd2}b\n"));
    let filtered = unheld(some).into_owned().into_bytes();
    assert_eq!(decode_for_editor(filtered, true), some);
}

#[test]
fn lossy() {
    assert_eq!(decode_lossy(b"text".to_vec()), "text");
    assert_eq!(decode_lossy(vec![0xff, 0xfe, b'a', 0]), "a");
    assert_eq!(decode_lossy(vec![b'a', 0xff, b'b']), "a\u{fffd}b");
    // A UTF-8 BOM isn't text, nor is half a UTF-16 unit.
    assert_eq!(
        decode_lossy(vec![0xef, 0xbb, 0xbf, b'a', 0xff]),
        "a\u{fffd}"
    );
    assert_eq!(decode_lossy(vec![0xff, 0xfe, b'a', 0, b'b']), "a");
    assert_eq!(
        decode_lossy(vec![0xfe, 0xff, 0xd8, 0, 0, b'a']),
        "\u{fffd}a"
    );
}
