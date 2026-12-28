use super::*;

/// `command` expanded for sh in `/home/me/dir`, with `files` (relative to
/// it) for `%`.
fn sh(command: &str, files: &[&str]) -> Result<String, String> {
    expanded(command, Kind::Sh, files)
}

fn expanded(command: &str, kind: Kind, files: &[&str]) -> Result<String, String> {
    let cwd = Path::new("/home/me/dir");
    let files: Vec<PathBuf> = files.iter().map(|f| cwd.join(f)).collect();
    let file = match files.is_empty() {
        true => Err("no file".to_string()),
        false => Ok(files.as_slice()),
    };
    expand(command, kind, cwd, file, Err("no cfile".to_string()))
}

/// `command` expanded for sh in `/`, with `file` for `%`, and nothing for
/// `<cfile>`.
fn in_root(command: &str, file: &str) -> Result<String, String> {
    let file = [PathBuf::from(file)];
    expand(
        command,
        Kind::Sh,
        Path::new("/a"),
        Ok(&file),
        Err(String::new()),
    )
}

#[test]
fn test_kind() {
    assert_eq!(Kind::of("/bin/zsh"), Kind::Sh);
    assert_eq!(Kind::of(r"C:\Program Files\Git\bin\bash.exe"), Kind::Sh);
    assert_eq!(Kind::of(r"C:\Windows\system32\cmd.exe"), Kind::Cmd);
    assert_eq!(Kind::of("CMD.EXE"), Kind::Cmd);
    assert_eq!(Kind::of("pwsh"), Kind::PowerShell);
    assert_eq!(Kind::of("/opt/homebrew/bin/fish"), Kind::Fish);
    assert_eq!(Kind::of("/bin/csh"), Kind::Csh);
    assert_eq!(Kind::of("tcsh"), Kind::Csh);
    assert_eq!(
        Kind::of(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"),
        Kind::PowerShell
    );
}

#[test]
fn test_quoted() {
    assert_eq!(quoted("src/main.rs", Kind::Sh), "src/main.rs");
    assert_eq!(quoted("café.txt", Kind::Sh), "café.txt");
    assert_eq!(quoted("my file", Kind::Sh), "'my file'");
    assert_eq!(quoted("it's", Kind::Sh), r"'it'\''s'");
    assert_eq!(quoted("$HOME", Kind::Sh), "'$HOME'");
    assert_eq!(quoted("~x", Kind::Sh), "'~x'");
    assert_eq!(quoted("", Kind::Sh), "''");
    assert_eq!(quoted(r"src\a b.rs", Kind::Cmd), r#""src\a b.rs""#);
    assert_eq!(quoted("a&b", Kind::Cmd), r#""a&b""#);
    assert_eq!(quoted(r"C:\src\a.rs", Kind::PowerShell), r"C:\src\a.rs");
    assert_eq!(quoted("it's here", Kind::PowerShell), "'it''s here'");
    assert_eq!(quoted("$x", Kind::PowerShell), "'$x'");
    // which takes a curly quote for a straight one
    assert_eq!(quoted("John’s", Kind::PowerShell), "'John’’s'");
    assert_eq!(typed("a”b", Kind::PowerShell, Quote::Double), "a`”b");
    let (word, quote, _) = word_before("ls ‘a b", Kind::PowerShell);
    assert_eq!((word.len(), quote), (3, Quote::Single));
    // fish's escapes in single quotes, and csh's
    assert_eq!(quoted(r"a\\b's\", Kind::Fish), r"'a\\\\b\'s\\'");
    assert_eq!(quoted("it's!", Kind::Csh), r"'it'\''s\!'");
    assert_eq!(quoted("a\nb", Kind::Csh), "'a\\\nb'");
}

#[test]
fn test_expand() {
    assert_eq!(sh("git add %", &["a.rs"]), Ok("git add a.rs".into()));
    assert_eq!(sh("git add %", &["a b.rs"]), Ok("git add 'a b.rs'".into()));
    assert_eq!(sh("rm %", &["a", "b c"]), Ok("rm a 'b c'".into()));
    // the dir itself, one outside it, and a name like an option
    assert_eq!(sh("du %", &[""]), Ok("du .".into()));
    assert_eq!(sh("ls %", &["../x"]), Ok("ls ../x".into()));
    assert_eq!(in_root("ls %", "/b/c d"), Ok("ls '/b/c d'".into()));
    assert_eq!(sh("rm %", &["-rf"]), Ok("rm ./-rf".into()));
    // no %: as it is, and \% is a %
    assert_eq!(sh("date +\\%s", &[]), Ok("date +%s".into()));
    assert_eq!(sh(r"echo a\ b", &[]), Ok(r"echo a\ b".into()));
    assert_eq!(sh("ls %", &[]), Err("no file".into()));
}

#[test]
fn test_expand_modifiers() {
    assert_eq!(
        sh("echo %:p", &["src/a.rs"]),
        Ok("echo /home/me/dir/src/a.rs".into())
    );
    assert_eq!(sh("echo %:h", &["src/a.rs"]), Ok("echo src".into()));
    assert_eq!(sh("echo %:h", &["a.rs"]), Ok("echo .".into()));
    assert_eq!(sh("echo %:p:h", &["a.rs"]), Ok("echo /home/me/dir".into()));
    assert_eq!(sh("echo %:t", &["src/a.rs"]), Ok("echo a.rs".into()));
    assert_eq!(
        sh("echo %:r", &["src/a.tar.gz"]),
        Ok("echo src/a.tar".into())
    );
    assert_eq!(sh("echo %:e", &["src/a.rs"]), Ok("echo rs".into()));
    assert_eq!(sh("echo %:r", &[".bashrc"]), Ok("echo .bashrc".into()));
    assert_eq!(sh("echo %:e", &["Makefile"]), Ok("echo ''".into()));
    assert_eq!(sh("echo %:t:r", &["src/a.rs"]), Ok("echo a".into()));
    assert_eq!(in_root("echo %:h", "/x"), Ok("echo /".into()));
    // not a modifier: as it is
    assert_eq!(sh("echo %:x %:", &["a"]), Ok("echo a:x a:".into()));
}

#[test]
fn test_expand_cfile() {
    let cwd = Path::new("/home/me/dir");
    let file = [cwd.join("a b.rs")];
    let cfile = [cwd.join("src/x.rs"), cwd.join("y")];
    let sh = |command| expand(command, Kind::Sh, cwd, Ok(&file), Ok(&cfile));
    assert_eq!(sh("cp <cfile> %:h"), Ok("cp src/x.rs y .".into()));
    assert_eq!(sh("echo <cfile>:t:r"), Ok("echo x y".into()));
    assert_eq!(sh("echo \"<cfile>\""), Ok("echo src/x.rs y".into()));
    // \<cfile> is a <cfile>; anything else with < is as it is
    assert_eq!(
        sh(r"echo \<cfile> <cfil > \<a <CFILE>"),
        Ok(r"echo <cfile> <cfil > \<a <CFILE>".into())
    );
    // Only what the command has must be there.
    let none = || Err("E446".to_string());
    assert_eq!(
        expand("ls <cfile>", Kind::Sh, cwd, Ok(&file), none()),
        Err("E446".into())
    );
    assert_eq!(
        expand("ls %", Kind::Sh, cwd, Ok(&file), none()),
        Ok("ls 'a b.rs'".into())
    );
    // after cmd's escape, as %, with cmd's `\` on Windows
    let cmd = expand("type ^<cfile>", Kind::Cmd, cwd, Ok(&file), Ok(&cfile));
    let x = if cfg!(windows) {
        r"src\x.rs"
    } else {
        "src/x.rs"
    };
    assert_eq!(cmd, Ok(format!("type ^{x} y")));
}

#[test]
fn test_expand_in_quotes() {
    assert_eq!(sh("git add \"%\"", &["a b"]), Ok("git add \"a b\"".into()));
    assert_eq!(sh("echo \"%\"", &["$x`y"]), Ok(r#"echo "\$x\`y""#.into()));
    assert_eq!(sh("echo '%'", &["it's"]), Ok(r"echo 'it'\''s'".into()));
    // several are each a word, in quotes of their own
    assert_eq!(sh("echo '%'", &["a b", "c"]), Ok("echo 'a b' c".into()));
    assert_eq!(
        sh("echo 'x %'y", &["a b", "c"]),
        Ok("echo 'x ''a b' c''y".into())
    );
    // as in vim, a % in quotes is one too
    assert_eq!(sh("printf '%s'", &["a"]), Ok("printf 'as'".into()));
    // a quote that's escaped doesn't open one
    assert_eq!(sh(r#"echo \" %"#, &["a b"]), Ok(r#"echo \" 'a b'"#.into()));
    assert_eq!(
        sh(r#"echo "\"" %"#, &["a b"]),
        Ok(r#"echo "\"" 'a b'"#.into())
    );
    // cmd has no single quotes
    let cmd = |command, files: &[&str]| expanded(command, Kind::Cmd, files);
    assert_eq!(cmd("type '%'", &["a b"]), Ok("type '\"a b\"'".into()));
    assert_eq!(cmd("type \"%\"", &["a b"]), Ok("type \"a b\"".into()));
    // where one right after another would be a character
    let two = &["a & b", "c d"];
    assert_eq!(cmd("type \"%\"", two), Ok(r#"type "a & b" "c d""#.into()));
    assert_eq!(
        cmd("type \"x %\"", two),
        Ok(r#"type "x " "a & b" "c d" """#.into())
    );
    let ps = |command, files: &[&str]| expanded(command, Kind::PowerShell, files);
    assert_eq!(ps("findstr '%'", two), Ok("findstr 'a & b' 'c d'".into()));
    assert_eq!(
        ps("findstr 'x %'", two),
        Ok("findstr 'x ' 'a & b' 'c d' ''".into())
    );
    assert_eq!(ps("cat '%'", &["it's"]), Ok("cat 'it''s'".into()));
    assert_eq!(ps("cat 'x''%'", &["it's"]), Ok("cat 'x''it''s'".into()));
    assert_eq!(ps("cat \"%\"", &["$a"]), Ok("cat \"`$a\"".into()));
}

#[test]
fn test_expand_powershell_names() {
    let ps = |command, files: &[&str]| expanded(command, Kind::PowerShell, files).unwrap();
    // a pattern's characters, escaped as its own Tab does (see names.ps1)
    assert_eq!(ps("cat %", &["a[1].txt"]), "cat 'a`[1`].txt'");
    assert_eq!(ps("cat \"%\"", &["a[1]"]), "cat \"a``[1``]\"");
    assert!(has_pattern_escape("cat 'a`[1`]'") && has_pattern_escape("cat \"``[\""));
    assert!(!has_pattern_escape("cat a[1] `a `` '`"));
    // `~` is the home dir, in quotes too
    let here = if cfg!(windows) { r".\~" } else { "./~" };
    assert_eq!(ps("rm %", &["~"]), format!("rm {here}"));
    assert_eq!(ps("rm %", &["~/a"]).replace('\\', "/"), "rm ./~/a");
    assert_eq!(ps("rm %", &["~a"]), "rm ~a");
    assert_eq!(typed("~", Kind::PowerShell, Quote::None), "./~");
    // read back as they are, once Tab wrote them
    for name in ["a[1].txt", "x`[", "~[`a]", "a b [1]/"] {
        for (open, quote) in [
            ("", Quote::None),
            ("\"", Quote::Double),
            ("'", Quote::Single),
        ] {
            let command = format!("ls {open}{}", typed(name, Kind::PowerShell, quote));
            let (word, left, _) = word_before(&command, Kind::PowerShell);
            let read: String = word.iter().map(|&(c, _, _)| c).collect();
            assert_eq!((read.as_str(), left), (name, quote), "{command}");
        }
    }
}

/// What PowerShell drops at the start of a word though it's escaped.
#[test]
fn test_typed_powershell_blank() {
    let ps = |name, quote| typed(name, Kind::PowerShell, quote);
    assert_eq!(ps(" a.txt", Quote::None), "./` a.txt");
    assert_eq!(ps("\u{a0}a/", Quote::None), "./`\u{a0}a/");
    assert_eq!(ps(" a.txt", Quote::Single), " a.txt");
    assert_eq!(typed(" a", Kind::Sh, Quote::None), r"\ a");
}

/// PowerShell's own commands take several paths as a list, `a, b`, and a
/// program each as an argument.
#[test]
fn test_expand_powershell_list() {
    let ps = |command: &str| expanded(command, Kind::PowerShell, &["a b", "c"]).unwrap();
    for (command, list) in [
        ("Remove-Item %", true),
        ("remove-item -Force '%'", true),
        ("gci . | % ; gc %", true),
        ("(gi %).Name", true),
        ("$x = Get-Item %", true),
        ("if (1) { gci % }", true),
        ("findstr x %", false),
        ("gc x | findstr x %", false),
        ("git-lfs %", false),
        (r"& '.\Get-It.exe' %", false),
        ("'gi' %", false),
    ] {
        let command = command.replace("| % ;", "| sort ;");
        let names = if list { "'a b', c" } else { "'a b' c" };
        let expected = command.replace("'%'", "%").replace('%', names);
        assert_eq!(ps(&command), expected);
    }
}

/// What a command wrote is kept, however long after it ended Koil gets to
/// read it: on a busy computer (Windows' CI), a quick one showed nothing.
#[test]
fn test_read_late() {
    for filter in [false, true] {
        // It ends at once, with nothing to run.
        let child = Command::new(default_shell())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let (sender, output) = mpsc::sync_channel(16);
        thread::spawn(move || {
            if filter {
                read(Some(&b"wrong"[..]), 1, sender.clone());
            }
            thread::sleep(AFTER_EXIT * 2);
            read(Some(&b"late"[..]), 0, sender);
        });
        let started = Started {
            child,
            output,
            filter,
            keep_cr: false,
            scratchpad: false,
            size: (COLUMNS, ROWS),
            pace: Pace::default(),
        };
        let ran = started.finish(&Running::default(), |_| {});
        let errors = if filter { "wrong" } else { "" };
        assert_eq!((ran.output.as_str(), ran.errors.as_str()), ("late", errors));
    }
}

/// cmd fills in variables in quotes too, so a name that could be one's has
/// its `%`s written by a variable that holds one.
#[test]
fn test_expand_cmd_variables() {
    let cmd = |command, files: &[&str]| expanded(command, Kind::Cmd, files).unwrap();
    assert_eq!(
        cmd("del %", &["%CD%"]),
        "del \"%KOIL_PERCENT%CD%KOIL_PERCENT%\""
    );
    assert_eq!(
        cmd("type \"x %\"", &["%OS% a"]),
        "type \"x %KOIL_PERCENT%OS%KOIL_PERCENT% a\""
    );
    // one alone can't, and the user's own are as they are
    assert_eq!(
        cmd(r"type % \%OS\%", &["100%.txt"]),
        "type \"100%.txt\" %OS%"
    );
    assert_eq!(
        expanded("cat %", Kind::Sh, &["%CD%"]),
        Ok("cat '%CD%'".into())
    );
    // as Tab writes it, which it reads back as the name
    for (name, quote, written) in [
        ("%OS%", Quote::None, r"\%KOIL_PERCENT\%OS\%KOIL_PERCENT\%"),
        (
            "%OS% a",
            Quote::Double,
            r"\%KOIL_PERCENT\%OS\%KOIL_PERCENT\% a",
        ),
        ("100%", Quote::None, r"100\%"),
    ] {
        assert_eq!(typed(name, Kind::Cmd, quote), written);
        let open = if quote == Quote::Double { "\"" } else { "" };
        let (word, _, _) = word_before(&format!("type {open}{written}"), Kind::Cmd);
        let read: String = word.iter().map(|&(c, _, _)| c).collect();
        assert_eq!(read, name);
    }
}

#[test]
fn test_msvc_quoted() {
    assert_eq!(msvc_quoted("ls"), r#""ls""#);
    assert_eq!(msvc_quoted(r#"echo "a b""#), r#""echo \"a b\"""#);
    assert_eq!(msvc_quoted(r"a\b\"), r#""a\b\\""#);
    assert_eq!(msvc_quoted(r#"a\"b"#), r#""a\\\"b""#);
}

#[test]
fn test_as_shown() {
    let shown = |s: &str| as_shown(s.as_bytes().to_vec(), false);
    assert_eq!(shown("a\r\nb\n\n\n"), "a\nb");
    assert_eq!(shown("\x1b[1;31mred\x1b[0m done"), "red done");
    assert_eq!(shown("\x1b]0;title\x07x\x1b]8;;url\x1b\\y"), "xy");
    assert_eq!(shown("10%\r20%\r100%\n"), "100%");
    assert_eq!(shown("abc\rx"), "xbc");
    assert_eq!(shown("b\x08bo\x08old"), "bold");
    assert_eq!(shown("a\tb\n\tc"), "a       b\n        c");
    assert_eq!(shown("a  \nb"), "a\nb");
    // kept, each a column
    let with_tabs = |s: &str| as_shown(s.as_bytes().to_vec(), true);
    assert_eq!(with_tabs("a\tb\n\tc\t\n"), "a\tb\n\tc");
    assert_eq!(with_tabs("\t10%\r\t100%"), "\t100%");
}

#[test]
fn test_screen() {
    // given in pieces, it's as given at once: an escape, a character and a
    // line can each come in two
    let text = "a\x1b[1;31mred\x1b[0m\r\né\x1b]0;title\x1b\\x\n10%\r20%";
    for at in 0..=text.len() {
        let mut screen = Screen::default();
        screen.write(&text.as_bytes()[..at]);
        screen.write(&text.as_bytes()[at..]);
        screen.end();
        assert_eq!(screen.text(), "ared\néx\n20%", "cut at {at}");
        let red = Style {
            color: Color::Named(1),
            look: BOLD,
            ..Style::default()
        };
        let spans = vec![vec![span(1, 3, red)], vec![], vec![]];
        assert_eq!(colors_of(&screen.shown()), spans, "cut at {at}");
    }
    // the last lines are kept, and those before are counted
    let mut screen = Screen::default();
    for n in 1..=SHOWN_LINES + 5 {
        screen.write(format!("{n}\n").as_bytes());
    }
    screen.write(b"\n\n");
    assert_eq!(screen.cut(), 7);
    let text = screen.text();
    assert_eq!(text.lines().next(), Some("8"));
    assert_eq!(text.lines().count(), SHOWN_LINES - 2);
    assert_eq!(
        text.lines().last(),
        Some((SHOWN_LINES + 5).to_string().as_str())
    );
    // a line's end past SHOWN_COLUMNS is left out, and counted
    let mut screen = Screen::default();
    let start = "x".repeat(SHOWN_COLUMNS);
    screen.write(format!("{start}yyyyyyyyy\nz").as_bytes());
    let line = format!("{start} … 9 more characters");
    assert_eq!(screen.text(), format!("{line}\nz"));
    let dim = span(SHOWN_COLUMNS, 20, style("2"));
    assert_eq!(colors_of(&screen.shown()), [vec![dim], vec![]]);
    // while it stays: erased from the cursor on, and written shorter
    screen.write(b"\x1b[A\ry");
    assert!(screen.text().ends_with("x … 9 more characters\nz"));
    screen.write(format!("\r{start}y\x1b[K").as_bytes());
    assert!(screen.text().ends_with("x … 1 more character\nz"));
    screen.write(b"\rhi\x1b[K");
    assert_eq!(screen.text(), "hi\nz");
    // but all of it is kept where it isn't shown
    let long = format!("{start}yyyyyyyyy");
    assert_eq!(as_shown(long.clone().into_bytes(), false), long);
    // UTF-16 after its BOM, which can come a byte at a time, and what
    // isn't text
    let mut screen = Screen::default();
    for byte in [0xff, 0xfe, b'a', 0, 0x3d, 0xd8, 0x00, 0xde, b'b', 0, 7] {
        screen.write(&[byte]);
    }
    screen.end();
    assert_eq!(screen.text(), "a😀b");
    let mut screen = Screen::default();
    screen.write(&[0xef, 0xbb]);
    screen.write(&[0xbf, b'a', 0xff, b'b', 0xe2, 0x82]);
    screen.end();
    assert_eq!(screen.text(), "a\u{fffd}b\u{fffd}");
    let mut screen = Screen::default();
    screen.write(&[0xef]);
    screen.end();
    assert_eq!(screen.text(), "\u{fffd}");
}

#[test]
fn test_cursor() {
    let shown = |s: &str| as_shown(s.as_bytes().to_vec(), false);
    // erasing a line: from the cursor, to it, or all of it, which stays
    // where it is
    assert_eq!(shown("abc\x1b[2D\x1b[KX"), "aX");
    assert_eq!(shown("abcdef\x1b[3G\x1b[1K"), "   def");
    assert_eq!(shown("abc\x1b[2Kx"), "   x");
    // characters erased, deleted or inserted
    assert_eq!(shown("abcdef\x1b[3G\x1b[2X"), "ab  ef");
    assert_eq!(shown("abcdef\x1b[3G\x1b[2P"), "abef");
    assert_eq!(shown("abcdef\x1b[3G\x1b[2@"), "ab  cdef");
    // up, then written over, as the bars of many lines are
    let bars = "a 1\nb 1\n\x1b[2A\x1b[2Ka 2\n\x1b[2Kb 2\n";
    assert_eq!(shown(bars), "a 2\nb 2");
    assert_eq!(shown("a\nb\x1b[1F\x1b[Kc\x1b[1Ed"), "c\nd");
    assert_eq!(shown("a\nb\x1bMX"), "aX\nb");
    // down, to rows that weren't written to
    assert_eq!(shown("a\x1b[2Bb"), "a\n\n b");
    assert_eq!(shown("a\x1b[3;2Hb\x1b[1dc"), "a c\n\n b");
    // to a row and a column, from the screen's top
    assert_eq!(shown("abc\ndef\x1b[1;2HX"), "aXc\ndef");
    assert_eq!(shown("abc\x1b[2;1fX"), "abc\nX");
    // a tab moves past what it doesn't write
    assert_eq!(shown("abcdefghij\r\tX"), "abcdefghXj");
    // a wide character takes two columns, and an accent of its own none,
    // as those that write in columns count on
    assert_eq!(shown("日本\tx\nabcd\tx"), "日本    x\nabcd    x");
    assert_eq!(shown("🍄\x1b[5Gx"), "🍄  x");
    assert_eq!(shown("e\u{301}e\u{301}\x1b[4Gx"), "e\u{301}e\u{301} x");
    assert_eq!(shown("日\u{301}x\ry"), "y x");
    // half of one written over takes the other half with it
    assert_eq!(shown("日本\x1b[2Gx"), " x本");
    assert_eq!(shown("日本\x1b[2G\x1b[K"), "");
    assert_eq!(shown("日本\x1b[3G\x1b[1Kx"), "  x");
    assert_eq!(shown("日本語\x1b[2G\x1b[2Px"), " x語");
    assert_eq!(shown("日本\r\x1b[1Xx"), "x 本");
    // an accent with nothing before it stays
    assert_eq!(shown("\u{301}a"), "\u{301}a");
    // the screen erased from the cursor, to it, or all of it
    assert_eq!(shown("a\nb\nc\x1b[2A\x1b[J"), "a");
    assert_eq!(shown("ab\ncde\x1b[2D\x1b[1J"), "\n  e");
    assert_eq!(shown("a\nb\x1b[2Jc"), "\n c");
    assert_eq!(shown("a\x1b[3Jb"), "ab");
    // the cursor saved and gone back to
    assert_eq!(shown("ab\x1b7\ncd\x1b8X"), "abX\ncd");
    assert_eq!(shown("ab\x1b[s\ncd\x1b[uX"), "abX\ncd");
    // what doesn't change it: a character set, a DCS, a mode, a cursor's
    // look, a private SGR
    assert_eq!(shown("a\x1b(Bb\x1b)0c"), "abc");
    assert_eq!(shown("a\x1bPq#0;2\x1b\\b"), "ab");
    assert_eq!(shown("\x1b[?25la\x1b[?25hb"), "ab");
    assert_eq!(shown("a\x1b[2 qb\x1b[>4;2mc"), "abc");
    // only the screen's rows can be gone back to: those that went past
    // its top stay as they were, also when it's erased
    let mut screen = Screen::last((80, 2));
    screen.write(b"1\n2\n3\x1b[5Ax");
    assert_eq!(screen.text(), "1\n2x\n3");
    screen.write(b"\x1b[H\x1b[2J");
    assert_eq!(screen.text(), "1");
    screen.write(b"\x1b[9;1HX");
    assert_eq!(screen.text(), "1\n\nX");
    // the cursor stops at the screen's last column, however far it's told
    // to go, but what's written goes on past it
    let mut screen = Screen::last((10, 2));
    screen.write(b"a\x1b[999Cb\n\x1b[1;999Hcd");
    assert_eq!(screen.text(), "a        cd");
    for column in ["999G", "1;1000000000000000000H", "99999999999999999999999C"] {
        let mut screen = Screen::all(true).sized((10, 2));
        screen.write(format!("a\x1b[{column}b").as_bytes());
        assert_eq!(screen.text(), "a        b", "{column}");
    }
    let shown_in_10 = |s: &str| shown_on(s.as_bytes().to_vec(), false, (10, 2));
    assert_eq!(
        shown_in_10("ab\r\x1b[1000000000000000000@c"),
        "c         ab"
    );
    // from past it, the last one of that row of a terminal's
    assert_eq!(shown_in_10("123456789012\x1b[2Cx"), "123456789012  x");
    let row = shown_in_10("123456789012\x1b[999Cx");
    assert_eq!(row, "123456789012       x");
    // the alternate screen, which only a terminal shows: what's written
    // after it is left out
    let mut screen = Screen::default();
    screen.write(b"before\n\x1b[?1049h\x1b[Hdrawn");
    assert!(screen.full_screen);
    assert_eq!(screen.text(), "before");
    let mut screen = Screen::default();
    screen.write(b"\x1b[?25h\x1b[?1049l\x1b[?2004h");
    assert!(!screen.full_screen);
}

fn span(start: usize, length: usize, style: Style) -> Span {
    Span {
        start,
        length,
        style,
    }
}

/// The spans of each line `text` shows, as written all at once.
fn colors(text: &str) -> Vec<Vec<Span>> {
    let mut screen = Screen::default();
    screen.write(text.as_bytes());
    colors_of(&screen.shown())
}

/// The style of what `sgr`, an SGR's parameters, writes.
fn style(sgr: &str) -> Style {
    let mut style = Style::default();
    style.set(sgr);
    style
}

#[test]
fn test_colors() {
    let named = |n| Style {
        color: Color::Named(n),
        ..Style::default()
    };
    // in UTF-16 units, the same style together, none for the default
    assert_eq!(
        colors("a\x1b[31mé😀\x1b[31mb\x1b[39mc\x1b[32md\x1b[0m"),
        [[span(1, 4, named(1)), span(6, 1, named(2))]]
    );
    // none, if no line has any
    assert_eq!(colors("a\n\x1b[1m\x1b[0mb"), Vec::<Vec<Span>>::new());
    assert_eq!(
        colors("a\n\x1b[1mb"),
        [vec![], vec![span(0, 1, style("1"))]]
    );
    // written over, as the text is
    assert_eq!(colors("\x1b[31mabc\r\x1b[0mx"), [[span(1, 2, named(1))]]);
    // blanks at a line's end are left out unless they show, as a
    // background does; a tab writes nothing
    let green = Style {
        background: Color::Named(2),
        ..Style::default()
    };
    assert_eq!(colors("\x1b[4ma \x1b[24m  "), [[span(0, 2, style("4"))]]);
    assert_eq!(colors("a\x1b[42m  \x1b[0m "), [[span(1, 2, green)]]);
    assert_eq!(
        colors("\x1b[42ma\tb"),
        [[span(0, 1, green), span(8, 1, green)]]
    );
    // and the text keeps those
    let mut screen = Screen::default();
    screen.write(b"a\x1b[42m \n\n");
    assert_eq!(screen.text(), "a ");
    // one too long sets nothing, but is left out
    let long = format!("\x1b[{}31mx\x1b[32my", "0;".repeat(CSI_LENGTH));
    assert_eq!(colors(&long), [[span(1, 1, named(2))]]);
    // which the scratchpad's leaves out
    assert_eq!(as_shown(b"\x1b[31mred".to_vec(), false), "red");
}

#[test]
fn test_sgr() {
    let color = |sgr| style(sgr).color;
    let background = |sgr| style(sgr).background;
    // the 16, and the default
    assert_eq!(color("33"), Color::Named(3));
    assert_eq!(color("97"), Color::Named(15));
    assert_eq!(background("41"), Color::Named(1));
    assert_eq!(background("107"), Color::Named(15));
    assert_eq!(color("31;39"), Color::Default);
    assert_eq!(background("41;49"), Color::Default);
    // the 256: the 16, xterm's cube and its grays
    assert_eq!(color("38;5;9"), Color::Named(9));
    assert_eq!(color("38;5;196"), Color::Rgb(255, 0, 0));
    assert_eq!(color("38;5;110"), Color::Rgb(135, 175, 215));
    assert_eq!(color("38;5;232"), Color::Rgb(8, 8, 8));
    assert_eq!(color("38;5;255"), Color::Rgb(238, 238, 238));
    assert_eq!(background("48;5;16"), Color::Rgb(0, 0, 0));
    assert_eq!(color("38;5;256"), Color::Default);
    // red, green and blue, also with `:`s, with a color space or none
    assert_eq!(color("38;2;1;2;3"), Color::Rgb(1, 2, 3));
    assert_eq!(color("38:2::1:2:3"), Color::Rgb(1, 2, 3));
    assert_eq!(color("38:2:1:2:3"), Color::Rgb(1, 2, 3));
    assert_eq!(color("38:5:208"), Color::Rgb(255, 135, 0));
    assert_eq!(background("48;2;10;20;30"), Color::Rgb(10, 20, 30));
    // what comes after one is taken too, but not its values
    assert_eq!(
        style("38;5;1;4"),
        Style {
            look: UNDERLINE,
            ..style("31")
        }
    );
    assert_eq!(style("48;2;1;2;3;1").look, BOLD);
    assert_eq!(color("38;2;300;0;0;32"), Color::Named(2));
    // the underline's color isn't shown
    assert_eq!(style("58;5;1;31"), style("31"));
    assert_eq!(style("58;2;1;2;3"), Style::default());
    // its look, and what takes it away
    assert_eq!(
        style("1;2;3;4;7;9").look,
        BOLD | DIM | ITALIC | UNDERLINE | REVERSED | STRUCK
    );
    assert_eq!(style("1;2;22").look, 0);
    assert_eq!(style("3;23;4;24;7;27;9;29").look, 0);
    assert_eq!(style("4:3").look, UNDERLINE);
    assert_eq!(style("4;4:0").look, 0);
    assert_eq!(style("21").look, UNDERLINE);
    // none, or an empty one, resets it
    assert_eq!(style("1;31;"), Style::default());
    assert_eq!(style("1;31;0"), Style::default());
    let mut screen = Screen::default();
    screen.write(b"\x1b[31m\x1b[mx");
    assert_eq!(screen.shown()[0].spans, []);
    // a private one, or one too big, sets nothing
    assert_eq!(style(">4;2"), Style::default());
    assert_eq!(style("99999;31"), style("31"));
    // as Koil is given it
    let span = span(1, 2, style("1;38;5;196;44"));
    let json = serde_json::to_string(&span).unwrap();
    assert_eq!(json, r##"[1,2,"#ff0000","4",1]"##);
}

/// What Koil shows of a running command's output, `shown`, as `output`
/// changes it (see HelpPanel's addOutput).
fn apply(shown: &mut Vec<String>, output: &Output) {
    match output.reset {
        true => shown.clear(),
        false => drop(shown.drain(..output.drop.min(shown.len()))),
    }
    shown.truncate(output.kept);
    shown.extend(output.lines.iter().cloned());
}

#[test]
fn test_live() {
    let output = |drop, kept, lines: &[&str], cut| Output {
        reset: false,
        drop,
        kept,
        lines: lines.iter().map(|l| l.to_string()).collect(),
        colors: Vec::new(),
        cut,
    };
    let mut live = Live::default();
    // what's told is what's shown
    let mut shown = Vec::new();
    let mut due = |live: &mut Live, now| {
        let told = live.due(now);
        if let Some(told) = &told {
            apply(&mut shown, told);
            assert_eq!(shown.join("\n"), live.screen.text());
        }
        told
    };
    assert_eq!(due(&mut live, true), None);
    live.add(b"one\ntwo\nha");
    assert_eq!(
        due(&mut live, false),
        Some(output(0, 0, &["one", "two", "ha"], 0))
    );
    // not again so soon, but `now`: the line being written, in place of
    // the others
    live.add(b"lf\r");
    assert_eq!(due(&mut live, false), None);
    assert_eq!(due(&mut live, true), Some(output(0, 2, &["half"], 0)));
    // nor what's the same
    live.add(b"half\r");
    assert_eq!(due(&mut live, true), None);
    // blank lines at the end wait for what comes after them
    live.add(b"\n\n\n");
    assert_eq!(due(&mut live, true), None);
    live.add(b"x");
    assert_eq!(due(&mut live, true), Some(output(0, 3, &["", "", "x"], 0)));
    // the lines from the first the cursor went back up to and changed
    live.add(b"\x1b[4A\r\x1b[2KTWO\x1b[4B\r");
    let lines = ["TWO", "half", "", "", "x"];
    assert_eq!(due(&mut live, true), Some(output(0, 1, &lines, 0)));
    live.add(b"\x1b[2A\x1b[J");
    assert_eq!(due(&mut live, true), Some(output(0, 3, &[], 0)));
    live.add(b"\x1b[2Bx");
    assert_eq!(due(&mut live, true), Some(output(0, 3, &["", "", "x"], 0)));
    assert_eq!(live.screen.text(), "one\nTWO\nhalf\n\n\nx");
    // the first lines told go as more are kept than SHOWN_LINES
    let more: String = (0..SHOWN_LINES - 4).map(|n| format!("\n{n}")).collect();
    live.add(more.as_bytes());
    let told = due(&mut live, true).unwrap();
    assert_eq!(
        (told.reset, told.drop, told.kept, told.cut),
        (false, 1, 5, 1)
    );
    assert_eq!(told.lines.len(), SHOWN_LINES - 4);
    // and all of them, once so many more were written
    let many: String = (0..2 * SHOWN_LINES).map(|n| format!("\n{n}")).collect();
    live.add(many.as_bytes());
    let told = due(&mut live, true).unwrap();
    assert_eq!(
        (told.reset, told.drop, told.kept),
        (true, SHOWN_LINES + 1, 0)
    );
    assert_eq!(told.lines.len(), SHOWN_LINES + 1);
    assert_eq!(told.cut, 1 + 2 * SHOWN_LINES);
    // the screen's rows, but not those that went up past its top
    live.add(b"\x1b[999Ay");
    let told = due(&mut live, true).unwrap();
    assert_eq!(told.kept, SHOWN_LINES + 1 - usize::from(ROWS));
    assert_eq!(told.lines.len(), usize::from(ROWS));
    // with the colors of each line, when one has any
    let mut live = Live::default();
    live.add(b"a\n\x1b[31mb\n\x1b[1mc");
    let told = live.due(true).unwrap();
    let red = style("31");
    let both = vec![
        vec![],
        vec![span(0, 1, red)],
        vec![span(0, 1, style("1;31"))],
    ];
    assert_eq!(told.colors, both);
    // whose lengths are the text's, not the columns'
    let colored = colors("日\x1b[31m本\u{301}x\x1b[m🍄\x1b[31my");
    assert_eq!(colored, [[span(1, 3, red), span(6, 1, red)]]);
    // a line written again in another color alone is told again
    live.add(b"\r\x1b[32mc");
    let told = live.due(true).unwrap();
    assert_eq!((told.kept, told.lines), (2, vec!["c".to_string()]));
    assert_eq!(told.colors, [[span(0, 1, style("1;32"))]]);
    live.add(b"\x1b[0m\n");
    assert_eq!(live.due(true), None);
}

/// Whether all of `bytes`, as written, is found not to be text.
fn is_binary(bytes: &[u8]) -> bool {
    let mut binary = Binary::default();
    // However it's read.
    for part in bytes.chunks(1000) {
        binary.add(part);
    }
    assert_eq!(binary.written, bytes.len() as u64);
    binary.found
}

#[test]
fn test_binary() {
    // Packed data: any byte as often as another.
    let mut seed = 1u32;
    let packed: Vec<u8> = std::iter::repeat_with(|| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 24) as u8
    })
    .take(20_000)
    .collect();
    assert!(is_binary(&packed));
    // Also after text (a tar).
    let after = ["some text\n".repeat(2000).as_bytes(), &packed].concat();
    assert!(is_binary(&after));
    // Little of it is shown as it is.
    assert!(!is_binary(&packed[..1000]));
    // Text: in colors, with a progress bar, in another encoding (CP 866's
    // Cyrillic), with NULs between names, or UTF-16.
    for text in [
        "\x1b[1;31mred\x1b[0m\t1\r\n",
        "50%\x08\x08\x08\r",
        "naïve ファイル\n",
        "a\0b\0",
    ] {
        assert!(!is_binary(text.repeat(5000).as_bytes()), "{text:?}");
    }
    assert!(!is_binary(&b"\x8f\xe0\xa8\xa2\xa5\xe2\r\n".repeat(5000)));
    let utf16 = |text: &str| -> Vec<u8> {
        let units = text.encode_utf16();
        units.flat_map(u16::to_le_bytes).collect()
    };
    assert!(!is_binary(&utf16(&"plain\n".repeat(5000))));
    assert!(!is_binary(&utf16(&format!(
        "\u{feff}{}",
        "Привет\n".repeat(5000)
    ))));
}

#[test]
fn test_pace() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let pace = Pace::default();
    assert!(pace.is_ready() && pace.is_ready_at(at(0)));
    // Not while what it was told isn't shown, however long that takes.
    pace.told_at(at(0));
    assert!(!pace.is_ready_at(at(0)));
    assert!(!pace.clone().is_ready_at(at(60_000)));
    // Then not at once, but after as long again.
    pace.shown_at(at(60));
    assert!(!pace.is_ready_at(at(60)));
    assert!(!pace.is_ready_at(at(119)));
    assert!(pace.is_ready_at(at(120)));
    // Shown again with nothing told, it isn't left alone for longer.
    pace.shown_at(at(150));
    assert!(pace.is_ready_at(at(150)));
    // By the clock, as Koil has it.
    pace.told();
    assert!(!pace.is_ready());
}

#[cfg(unix)]
mod running {
    use super::*;

    /// Runs `command` in sh, in `cwd`, with `input` for a filter.
    fn run(command: &str, cwd: &Path, input: Option<&str>) -> Ran {
        run_request(Request {
            shell: "/bin/sh".into(),
            command: command.into(),
            cwd: cwd.into(),
            input: input.map(String::from),
            ..Request::default()
        })
    }

    fn run_request(request: Request) -> Ran {
        let running = Running::default();
        let (_, started) = start(&request, &running).unwrap();
        started.finish(&running, |_| {})
    }

    #[test]
    fn test_run() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("a b"), "").unwrap();
        let ran = run("ls; echo oops >&2; exit 3", temp.path(), None);
        assert_eq!(ran.output, "a b\noops");
        assert_eq!(ran.colors, Vec::<Vec<Span>>::new());
        assert_eq!(ran.code, Some(3));
        let ran = run(r"printf 'a\n\033[1mbold\033[0m\n'", temp.path(), None);
        assert_eq!(ran.output, "a\nbold");
        assert_eq!(ran.colors, [vec![], vec![span(0, 4, style("1"))]]);
        assert!(!ran.stopped);
        // a file, with %
        let request = Request {
            shell: "/bin/sh".into(),
            command: r"printf '[\%s]' %".into(),
            cwd: temp.path().into(),
            file: Paths {
                paths: vec![temp.path().join("a b")],
                message: String::new(),
            },
            ..Request::default()
        };
        let running = Running::default();
        let (line, started) = start(&request, &running).unwrap();
        assert_eq!(line, "printf '[%s]' 'a b'");
        assert_eq!(started.finish(&running, |_| {}).output, "[a b]");
        // <cfile> with none: vim's error, or why
        let request = Request {
            command: "ls <cfile>".into(),
            ..request
        };
        let e446 = "E446: No file name under cursor".to_string();
        assert_eq!(start(&request, &running).err(), Some(e446));
        let request = Request {
            cfile: Paths {
                paths: Vec::new(),
                message: "No path on this line".into(),
            },
            ..request
        };
        let why = "No path on this line".to_string();
        assert_eq!(start(&request, &running).err(), Some(why));
    }

    /// What a command is given for a name, however it's written: with %, bare
    /// and in quotes, and as Tab completes it, in each shell there is.
    #[test]
    fn test_shells() {
        let temp = tempfile::tempdir().unwrap();
        let names = [
            "a b",
            "it's",
            "a\"b",
            "$HOME",
            "`x`",
            "a\\b",
            "a\\\\b",
            "ends\\",
            "\\'; echo hi; '",
            "a!b",
            "!!",
            "a\nb",
            "a\\\nb",
            "\\!",
            "~",
            "*",
            "{a,b}",
            "#x",
            "é 日",
            "-x",
            "<cfile>",
        ];
        let shells = ["sh", "bash", "zsh", "dash", "ksh", "csh", "tcsh", "fish"];
        for shell in shells {
            let there = Command::new(shell)
                .args(["-c", "true"])
                .stdin(Stdio::null())
                .status();
            if !there.is_ok_and(|status| status.success()) {
                continue;
            }
            let kind = Kind::of(shell);
            let (mut line, mut wanted) = ("/usr/bin/printf '[%s]'".to_string(), String::new());
            for name in names {
                let file = [temp.path().join(name)];
                let given = match name.starts_with('-') {
                    true => format!("./{name}"),
                    false => name.to_string(),
                };
                for (command, given) in [
                    ("%".to_string(), given.clone()),
                    ("\"x %\"".to_string(), format!("x {given}")),
                    ("'x %'".to_string(), format!("x {given}")),
                    (typed(name, kind, Quote::None), name.to_string()),
                    (
                        format!("\"{}\"", typed(name, kind, Quote::Double)),
                        name.to_string(),
                    ),
                    (
                        format!("'{}'", typed(name, kind, Quote::Single)),
                        name.to_string(),
                    ),
                ] {
                    line.push(' ');
                    line +=
                        &expand(&command, kind, temp.path(), Ok(&file), Err("".into())).unwrap();
                    wanted += &format!("[{given}]");
                }
            }
            let out = Command::new(shell).args(["-c", &line]).output().unwrap();
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                wanted,
                "{shell}: {out:?}"
            );
        }
    }

    #[test]
    fn test_left_running() {
        // what it starts with `&` is read only a moment longer, also if it
        // never stops writing
        let temp = tempfile::tempdir().unwrap();
        for command in ["yes &", "echo y; sleep 100 &"] {
            let request = Request {
                shell: "/bin/sh".into(),
                command: format!("{command}\necho $! > pid"),
                cwd: temp.path().into(),
                ..Request::default()
            };
            let running = Running::default();
            let (_, started) = start(&request, &running).unwrap();
            // Esc, so a test that fails ends
            let stop = running.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(20));
                stop.stop();
            });
            let ran = started.finish(&running, |_| {});
            assert!(!ran.stopped && ran.output.starts_with('y'), "{command}");
            let pid = std::fs::read_to_string(temp.path().join("pid")).unwrap();
            let _ = Command::new("kill").arg(pid.trim()).status();
        }
    }

    #[test]
    fn test_hang_up() {
        // Koil quits: one that ignores Ctrl-C ends too, with no one left to
        // kill it
        let temp = tempfile::tempdir().unwrap();
        let request = Request {
            shell: "/bin/sh".into(),
            command: "trap '' INT; sleep 100; sleep 100".into(),
            cwd: temp.path().into(),
            ..Request::default()
        };
        let running = Running::default();
        let (_, started) = start(&request, &running).unwrap();
        let pid = started.child.id();
        // Once it's past its `trap`.
        thread::sleep(Duration::from_millis(300));
        send(pid, Signal::Interrupt);
        thread::sleep(Duration::from_millis(300));
        let at = Instant::now();
        send(pid, Signal::HangUp);
        assert_eq!(started.finish(&running, |_| {}).code, None);
        assert!(at.elapsed() < Duration::from_secs(50));
        // and what's closed is stopped, as by Esc
        let (_, started) = start(&request, &running).unwrap();
        running.hang_up();
        assert!(started.finish(&running, |_| {}).stopped);
        running.hang_up();
    }

    #[test]
    fn test_panic() {
        // Koil hears that the command is done, and can run another
        let temp = tempfile::tempdir().unwrap();
        let running = Running::default();
        let request = Request {
            shell: "/bin/sh".into(),
            command: "echo hi; sleep 100".into(),
            cwd: temp.path().into(),
            ..Request::default()
        };
        let (_, started) = start(&request, &running).unwrap();
        let at = Instant::now();
        let ran = started.finish(&running, |_| panic!("on purpose"));
        assert!(ran.error.contains("a bug in Koil"), "{ran:?}");
        assert!(!running.is_running() && at.elapsed() < Duration::from_secs(50));
    }

    #[test]
    fn test_written() {
        // what the "! register holds: all of it, with its tabs, where the
        // box shows its last lines, tabs as spaces
        let temp = tempfile::tempdir().unwrap();
        let ran = run(r"printf 'a\tb\n'; seq 1 3000", temp.path(), None);
        assert_eq!(ran.cut, 3001 - SHOWN_LINES);
        let Some(Written::Text(text)) = &ran.written else {
            panic!("{:?}", ran.written);
        };
        assert_eq!(text.lines().count(), 3001);
        assert!(text.starts_with("a\tb\n1\n2\n"));
        assert!(text.ends_with("\n3000"));
        // a bar as it was drawn last, and no colors
        let script = r"printf '\033[31m10 of 100\r50 of 100\r\033[0mdone\033[K\n'";
        let ran = run_in_terminal(script, temp.path());
        assert_eq!(ran.written, Some(Written::Text("done".into())));
        // nothing, rather than a part, of one too long to keep
        let script = format!("head -c {} /dev/zero | tr '\\0' x", REGISTER_BYTES + 1);
        let ran = run(&script, temp.path(), None);
        assert_eq!(
            (ran.written, ran.error.as_str()),
            (Some(Written::TooLong), "")
        );
        // :_!'s too, but no filter's, which leaves it as it was
        let ran = run_request(Request {
            shell: "/bin/sh".into(),
            command: r"printf 'x\ty'".into(),
            cwd: temp.path().into(),
            scratchpad: true,
            ..Request::default()
        });
        assert_eq!(ran.written, Some(Written::Text("x\ty".into())));
        let ran = run("tr a-z A-Z", temp.path(), Some("a\n"));
        assert_eq!((ran.output.as_str(), ran.written), ("A", None));
        // both with what stands for a character the editor would break the
        // line at, as in a file
        for scratchpad in [false, true] {
            let ran = run_request(Request {
                shell: "/bin/sh".into(),
                command: r"printf 'a\342\200\250b\n'".into(),
                cwd: temp.path().into(),
                scratchpad,
                ..Request::default()
            });
            assert_eq!(ran.written, Some(Written::Text("a\u{fdd3}b".into())));
        }
    }

    #[test]
    fn test_filter() {
        let temp = tempfile::tempdir().unwrap();
        let ran = run("tr a-z A-Z; echo note >&2", temp.path(), Some("one\ntwo\n"));
        assert_eq!(ran.output, "ONE\nTWO");
        assert_eq!(ran.errors, "note");
        assert!(!ran.nothing);
        // a blank line isn't nothing
        let ran = run("sed 's/.*//'", temp.path(), Some("one\n"));
        assert_eq!((ran.output.as_str(), ran.nothing), ("", false));
        let ran = run("cat > /dev/null", temp.path(), Some("one\n"));
        assert_eq!((ran.output.as_str(), ran.nothing), ("", true));
        // the colors of what's shown: a filter's stderr, not its stdout
        let ran = run(
            r"printf '\033[31mA\n'; printf 'x\n\033[32mB' >&2",
            temp.path(),
            Some(""),
        );
        assert_eq!(ran.output, "\x1b[31mA");
        assert_eq!(ran.errors, "x\nB");
        assert_eq!(ran.colors, [vec![], vec![span(0, 1, style("32"))]]);
        assert_eq!(ran.code, Some(0));
        // one that doesn't read it all
        let input = "x\n".repeat(1 << 20);
        assert_eq!(run("head -n 1", temp.path(), Some(&input)).output, "x");
    }

    #[test]
    fn test_scratchpad() {
        // all of it, stderr too, with its tabs
        let temp = tempfile::tempdir().unwrap();
        let command = format!("seq {}; printf 'a\\tb\\n'; echo oops >&2", SHOWN_LINES + 5);
        let ran = run_request(Request {
            shell: "/bin/sh".into(),
            command,
            cwd: temp.path().into(),
            scratchpad: true,
            ..Request::default()
        });
        let lines: Vec<&str> = ran.output.lines().collect();
        assert_eq!(lines.len(), SHOWN_LINES + 7);
        assert_eq!(lines[SHOWN_LINES + 5..], ["a\tb", "oops"]);
        assert_eq!(ran.cut, 0);
        // with the lines of a range on its stdin
        let ran = run_request(Request {
            shell: "/bin/sh".into(),
            command: "sort -r; exit 2".into(),
            cwd: temp.path().into(),
            input: Some("a\nb\n".into()),
            scratchpad: true,
            ..Request::default()
        });
        assert_eq!(ran.output, "b\na");
        assert_eq!(ran.code, Some(2));
    }

    #[test]
    fn test_cant_run() {
        let temp = tempfile::tempdir().unwrap();
        let request = Request {
            shell: "/no/such/shell".into(),
            command: "ls".into(),
            cwd: temp.path().into(),
            ..Request::default()
        };
        let running = Running::default();
        let error = start(&request, &running).err().unwrap();
        assert!(error.starts_with("Can't run /no/such/shell"), "{error}");
        assert!(!running.is_running());
        // the dir is gone
        let request = Request {
            shell: "/bin/sh".into(),
            cwd: temp.path().join("gone"),
            command: "ls".into(),
            ..Request::default()
        };
        assert!(
            start(&request, &running)
                .err()
                .unwrap()
                .ends_with("isn't there any more")
        );
    }

    #[test]
    fn test_stop() {
        let temp = tempfile::tempdir().unwrap();
        let request = Request {
            shell: "/bin/sh".into(),
            // what it starts too: the second sleep
            command: "echo started; sleep 30; sleep 30".into(),
            cwd: temp.path().into(),
            ..Request::default()
        };
        let running = Running::default();
        let (_, started) = start(&request, &running).unwrap();
        assert!(running.is_running());
        assert!(start(&request, &running).is_err());
        let stopper = running.clone();
        let begun = Instant::now();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            stopper.stop();
        });
        let ran = started.finish(&running, |_| {});
        assert!(ran.stopped);
        assert_eq!(ran.output, "started");
        assert!(begun.elapsed() < Duration::from_secs(5));
        assert!(!running.is_running());
    }

    #[test]
    fn test_live_output() {
        // what it writes is told as it comes: a progress bar as \r wrote it
        // last, and in the end all of it, as `output` has it
        let temp = tempfile::tempdir().unwrap();
        // it goes on once its last line was told, which makes a file named
        // like it, as a busy machine may take longer than any sleep here to
        // tell it (or after ten seconds at least, so that it ends anyway)
        let request = |input: Option<&str>| Request {
            shell: "/bin/sh".into(),
            command:
                r"told() { n=0; until [ -e $1 ] || [ $n = 1000 ]; do sleep 0.01; n=$((n+1)); done; }
                printf 'one\nhalf\r'; told half; printf 'most\r'; told most; printf '\ndone\n\n'"
                    .into(),
            cwd: temp.path().into(),
            input: input.map(String::from),
            ..Request::default()
        };
        let running = Running::default();
        let (_, started) = start(&request(None), &running).unwrap();
        let mut told = Vec::new();
        let (mut shown, mut last) = (Vec::new(), Vec::new());
        let ran = started.finish(&running, |output| {
            apply(&mut shown, &output);
            last.push(shown.last().cloned().unwrap_or_default());
            if let Some(line @ ("half" | "most")) = last.last().map(String::as_str) {
                std::fs::write(temp.path().join(line), "").unwrap();
            }
            told.push(output);
        });
        // the shell's printf writes a line at a time, and a read may get
        // "one\n" without "half\r"
        last.dedup();
        assert_eq!(last[last.len() - 3..], ["half", "most", "done"]);
        assert_eq!(shown.join("\n"), "one\nmost\ndone");
        assert!(told.iter().all(|o| !o.reset && o.drop == 0 && o.cut == 0));
        assert_eq!(ran.output, "one\nmost\ndone");
        // not a filter's, which are the lines it gives back (and what
        // stands for a \r in the editor)
        let (_, started) = start(&request(Some("a")), &running).unwrap();
        let mut told = Vec::new();
        let ran = started.finish(&running, |output| told.push(output));
        assert_eq!(told, []);
        assert_eq!(ran.output, "one\nhalf\u{fdd2}most\ndone\n");
        // the last lines of a long one, and how many came before
        let mut told = Vec::new();
        let (_, started) = start(
            &Request {
                shell: "/bin/sh".into(),
                command: "seq 1 3000".into(),
                cwd: temp.path().into(),
                ..Request::default()
            },
            &running,
        )
        .unwrap();
        let ran = started.finish(&running, |output| told.push(output));
        assert_eq!(ran.cut, 3000 - SHOWN_LINES);
        assert_eq!(ran.output.lines().count(), SHOWN_LINES);
        assert_eq!(ran.output.lines().last(), Some("3000"));
        assert_eq!(told.last().unwrap().cut, ran.cut);
    }

    /// Runs `command` in sh, in `cwd`, writing to a terminal of Koil's of
    /// 77 columns by 20 rows.
    fn run_in_terminal(command: &str, cwd: &Path) -> Ran {
        run_request(Request {
            shell: "/bin/sh".into(),
            command: command.into(),
            cwd: cwd.into(),
            terminal: true,
            columns: 77,
            rows: 20,
            ..Request::default()
        })
    }

    #[test]
    fn test_terminal() {
        let temp = tempfile::tempdir().unwrap();
        // a terminal of that size, xterm's, with cat as the pager, but not
        // the controlling one, which would ask for a password and wait
        let script = r#"[ -t 1 ] && [ -t 2 ] && echo terminal; [ -t 0 ] || echo "no input";
            tput cols; tput lines; echo "$TERM $COLORTERM $PAGER $GIT_PAGER $MANPAGER";
            (: < /dev/tty) 2> /dev/null || echo "no /dev/tty"; printf 'oops' >&2"#;
        let ran = run_in_terminal(script, temp.path());
        let lines = [
            "terminal",
            "no input",
            "77",
            "20",
            "xterm-256color truecolor cat cat cat",
            "no /dev/tty",
            "oops",
        ];
        assert_eq!(ran.output, lines.join("\n"));
        assert_eq!(ran.code, Some(3 - 3));
        // its exit code, and all it wrote before it ended
        let ran = run_in_terminal("printf 'a\\nb'; exit 4", temp.path());
        assert_eq!((ran.output.as_str(), ran.code), ("a\nb", Some(4)));
        // in color, as ls is on a terminal
        let ran = run_in_terminal(r"printf '\033[31mred\033[0m\n'", temp.path());
        assert_eq!(ran.colors, [[span(0, 3, style("31"))]]);
        // a pipe for a filter, and for the scratchpad, whose output is text
        let ran = run_request(Request {
            input: Some(String::new()),
            ..Request {
                shell: "/bin/sh".into(),
                command: "[ -t 1 ] && echo terminal || echo pipe".into(),
                cwd: temp.path().into(),
                terminal: true,
                ..Request::default()
            }
        });
        assert_eq!(ran.output, "pipe");
        let ran = run_request(Request {
            shell: "/bin/sh".into(),
            command: "[ -t 1 ] && echo terminal || echo pipe".into(),
            cwd: temp.path().into(),
            terminal: true,
            scratchpad: true,
            ..Request::default()
        });
        assert_eq!(ran.output, "pipe");
        // and without it
        let ran = run("[ -t 1 ] && echo terminal || echo pipe", temp.path(), None);
        assert_eq!(ran.output, "pipe");
        // stopped, its whole group
        let running = Running::default();
        let request = Request {
            shell: "/bin/sh".into(),
            command: "sleep 30 & sleep 30; echo no".into(),
            cwd: temp.path().into(),
            terminal: true,
            ..Request::default()
        };
        let (_, started) = start(&request, &running).unwrap();
        let stopper = running.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            stopper.stop();
        });
        let at = Instant::now();
        let ran = started.finish(&running, |_| {});
        assert!(ran.stopped);
        assert!(at.elapsed() < Duration::from_secs(5), "{:?}", at.elapsed());
    }

    #[test]
    fn test_full_screen() {
        // stopped as it switches to the alternate screen, with what it
        // wrote before, as it's not one the user stopped
        let temp = tempfile::tempdir().unwrap();
        let at = Instant::now();
        let script = r"printf 'before\n\033[?1049h\033[Hdrawn'; sleep 30";
        let ran = run_in_terminal(script, temp.path());
        assert!(at.elapsed() < Duration::from_secs(5), "{:?}", at.elapsed());
        assert_eq!(ran.output, "before");
        assert_eq!(ran.error, FULL_SCREEN);
        assert!(!ran.stopped);
    }

    #[test]
    fn test_in_background() {
        // what it leaves running keeps its output open, which isn't waited for
        let temp = tempfile::tempdir().unwrap();
        let begun = Instant::now();
        let ran = run("sleep 5 & echo done", temp.path(), None);
        assert_eq!(ran.output, "done");
        assert!(begun.elapsed() < Duration::from_secs(3));
    }

    /// A shell named `name` in `dir`, which runs `profile`, then the
    /// command it's given (after `-l -i -c`) in sh.
    fn fake_shell(dir: &Path, name: &str, profile: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        let script = format!("#!/bin/sh\n{profile}\nexec /bin/sh -c \"$4\"\n");
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn var<'a>(vars: &'a [(OsString, OsString)], name: &str) -> Option<&'a str> {
        let mut found = vars.iter().filter(|(n, _)| n == name);
        found.next().map(|(_, value)| value.to_str().unwrap())
    }

    #[test]
    fn test_read_environment() {
        let temp = tempfile::tempdir().unwrap();
        let second = Duration::from_secs(5);
        // what the profile prints goes around it
        let profile = "echo hello; export FROM_RC='a\nb'; export SAW=$KOIL_RESOLVING_ENVIRONMENT";
        let shell = fake_shell(temp.path(), "zsh", profile);
        let vars = read_environment(&shell, temp.path(), second).unwrap();
        assert_eq!(var(&vars, "FROM_RC"), Some("a\nb"));
        assert_eq!(var(&vars, "SAW"), Some("1"));
        assert!(var(&vars, "PATH").is_some());
        for name in NOT_ENVIRONMENT {
            assert_eq!(var(&vars, name), None);
        }
        // not a shell whose environment can be read
        let shell = fake_shell(temp.path(), "nu", "");
        assert_eq!(read_environment(&shell, temp.path(), second), None);
        // one that fails, or has no PATH
        let shell = fake_shell(temp.path(), "bash", "exit 1");
        assert_eq!(read_environment(&shell, temp.path(), second), None);
        let shell = fake_shell(temp.path(), "dash", "unset PATH");
        assert_eq!(read_environment(&shell, temp.path(), second), None);
        // one that hangs is stopped
        let shell = fake_shell(temp.path(), "ksh", "sleep 30");
        let begun = Instant::now();
        let short = Duration::from_millis(300);
        assert_eq!(read_environment(&shell, temp.path(), short), None);
        assert!(begun.elapsed() < Duration::from_secs(3));
    }
}

#[cfg(windows)]
mod running_on_windows {
    use super::*;

    /// Runs `command` in `shell`, in `cwd`, with `input` for a filter.
    fn run(shell: &str, command: &str, cwd: &Path, input: Option<&str>) -> Ran {
        let request = Request {
            shell: shell.into(),
            command: command.into(),
            cwd: cwd.into(),
            input: input.map(String::from),
            ..Request::default()
        };
        let running = Running::default();
        let (_, started) = start(&request, &running).unwrap();
        started.finish(&running, |_| {})
    }

    #[test]
    fn test_utf8() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("naïve Москва 日本.txt"), "").unwrap();
        // cmd's own commands, in the console's code page, now UTF-8
        let ran = run(
            "cmd.exe",
            "dir /b & echo é€!OS!^&\"&\"& exit /b 3",
            temp.path(),
            None,
        );
        assert_eq!(ran.output, "naïve Москва 日本.txt\né€!OS!&\"&\"");
        assert_eq!(ran.code, Some(3));
        // PowerShell reads its stdin in it, and pipes to a program in UTF-8
        let command = r#"Get-ChildItem -Name; $input | ForEach-Object { "$_ $($_.Length)" }; 'é€' | findstr ."#;
        let ran = run("powershell", command, temp.path(), Some("zé\nm日\n"));
        assert_eq!(ran.output, "naïve Москва 日本.txt\nzé 2\nm日 2\né€");
        // one too long to go through cmd runs itself
        let long = format!("'ok' # {}", "x".repeat(UTF8_CONSOLE_LINE));
        assert!(in_utf8_console("powershell", &windows_arguments("powershell", &long)).is_none());
        assert_eq!(run("powershell", &long, temp.path(), None).output, "ok");
    }

    /// What PowerShell says is wrong is text, which it was given as XML,
    /// and it reads the command as it's written.
    #[test]
    fn test_powershell_errors() {
        let temp = tempfile::tempdir().unwrap();
        for input in [None, Some("a\n")] {
            let ran = run("powershell", "Get-Item nope", temp.path(), input);
            let said = format!("{}{}", ran.output, ran.errors);
            assert!(said.starts_with("Get-Item : Cannot find path"), "{said}");
            assert_eq!(ran.code, Some(1));
        }
        let ran = run("powershell", "Write-Warning 'é'", temp.path(), None);
        assert_eq!(ran.output, "WARNING: é");
        let command = r#"'say "hi" \" \' + "a b""c"; cmd /c exit 3; exit $LASTEXITCODE # x"#;
        let ran = run("powershell", command, temp.path(), None);
        assert_eq!(ran.output, r#"say "hi" \" \a b"c"#);
        assert_eq!(ran.code, Some(3));
        // a filter's program gets its lines
        let ran = run("powershell", "findstr z", temp.path(), Some("zé\nb\n"));
        assert_eq!(ran.output, "zé");
    }

    /// PowerShell's commands take a path as a pattern, also in quotes, so a
    /// name with brackets was another file's: `Remove-Item` on `a[1].txt`
    /// deleted `a1.txt`. As `%`, and as Tab writes it, it's the file itself.
    #[test]
    fn test_powershell_brackets() {
        let name = "a[1].txt";
        let written = [
            "%".to_string(),
            "\"%\"".to_string(),
            "'%'".to_string(),
            typed(name, Kind::PowerShell, Quote::None),
            format!("'{}'", typed(name, Kind::PowerShell, Quote::Single)),
            format!("\"{}\"", typed(name, Kind::PowerShell, Quote::Double)),
        ];
        // What each prints, and what's left: `a[1].txt`, `a1.txt`, `b`.
        let both = (Some("brackets"), Some("plain"));
        let cases = [
            ("Get-Content F", "brackets", both, None),
            ("rm F", "", (None, both.1), None),
            ("cat -Path F", "brackets", both, None),
            (
                "(Get-ChildItem F, a1.txt).Name",
                "a[1].txt\na1.txt",
                both,
                None,
            ),
            ("(Select-String . F).Line", "brackets", both, None),
            ("cmd /c type F", "brackets", both, None),
            ("echo F", name, both, None),
            ("Set-Content F new", "", (Some("new\r\n"), both.1), None),
            ("'new' > F", "", (Some("new\r\n"), both.1), None),
            ("cp F b", "", both, both.0),
            ("ren F b", "", (None, both.1), both.0),
            ("cp a1.txt F", "", (both.1, both.1), None),
        ];
        let temp = tempfile::tempdir().unwrap();
        thread::scope(|scope| {
            for (n, (command, output, left, b)) in cases.into_iter().enumerate() {
                for (m, path) in written.iter().enumerate() {
                    // each way for one, one way for the others
                    if n % written.len() != m && n > 1 && m > 0 {
                        continue;
                    }
                    let dir = temp.path().join(format!("{n}-{m}"));
                    scope.spawn(move || {
                        std::fs::create_dir(&dir).unwrap();
                        std::fs::write(dir.join(name), "brackets").unwrap();
                        std::fs::write(dir.join("a1.txt"), "plain").unwrap();
                        let command = command.replace('F', path);
                        let request = Request {
                            shell: "powershell".into(),
                            command: command.clone(),
                            cwd: dir.clone(),
                            file: Paths {
                                paths: vec![dir.join(name)],
                                ..Paths::default()
                            },
                            ..Request::default()
                        };
                        let running = Running::default();
                        let (_, started) = start(&request, &running).unwrap();
                        let ran = started.finish(&running, |_| {});
                        assert_eq!(
                            (ran.output.as_str(), ran.code),
                            (output, Some(0)),
                            "{command}"
                        );
                        let text = |name| {
                            let bytes = std::fs::read(dir.join(name)).ok()?;
                            Some(stored::decode_lossy(bytes))
                        };
                        assert_eq!(
                            (text(name), text("a1.txt")),
                            (left.0.map(String::from), left.1.map(String::from)),
                            "{command}"
                        );
                        assert_eq!(text("b").as_deref(), b, "{command}");
                    });
                }
            }
        });
        // Several, for one of its own commands.
        for name in ["y[1]", "z z", "z"] {
            std::fs::write(temp.path().join(name), "").unwrap();
        }
        let request = Request {
            shell: "powershell".into(),
            command: "rm %".into(),
            cwd: temp.path().into(),
            file: Paths {
                paths: ["y[1]", "z z"].map(|name| temp.path().join(name)).into(),
                ..Paths::default()
            },
            ..Request::default()
        };
        let running = Running::default();
        let ran = (start(&request, &running).unwrap().1).finish(&running, |_| {});
        assert_eq!((ran.output.as_str(), ran.code), ("", Some(0)));
        let there = |name| temp.path().join(name).exists();
        assert!(!there("y[1]") && !there("z z") && there("z"));
        // One that starts with a blank, as Tab writes it.
        std::fs::write(temp.path().join(" lead.txt"), "L").unwrap();
        let command = format!("gc {}", typed(" lead.txt", Kind::PowerShell, Quote::None));
        assert_eq!(run("powershell", &command, temp.path(), None).output, "L");
        // One that failed is said to have.
        std::fs::write(temp.path().join("x[1]"), "X").unwrap();
        let ran = run("powershell", "gc 'x`[1`]'; gi nope", temp.path(), None);
        assert_eq!((&ran.output[..2], ran.code), ("X\n", Some(1)));
        let ran = run("powershell", "gc \"$pwd\\x``[1``]\"", temp.path(), None);
        assert_eq!(ran.output, "X");
        // A filter's lines still come.
        let command = "$input | ForEach-Object { \"$_ $((gc 'x`[1`]'))\" }";
        let ran = run("powershell", command, temp.path(), Some("a\nb\n"));
        assert_eq!(ran.output, "a X\nb X");
    }

    /// A file named as a variable is, isn't what that holds: `del` on
    /// `%CD%` deleted all the dir's files.
    #[test]
    fn test_cmd_variables() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        for name in ["a", "100%.txt", "%CD%", "%OS%.txt", "%TEMP% & echo RAN"] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        let run_on = |command: &str, names: &[&str]| {
            let request = Request {
                shell: "cmd".into(),
                command: command.into(),
                cwd: dir.into(),
                file: Paths {
                    paths: names.iter().map(|name| dir.join(name)).collect(),
                    ..Paths::default()
                },
                ..Request::default()
            };
            let running = Running::default();
            let (_, started) = start(&request, &running).unwrap();
            let ran = started.finish(&running, |_| {});
            assert_eq!((ran.code, ran.error.as_str()), (Some(0), ""), "{command}");
            ran.output
        };
        assert_eq!(run_on("type %", &["%OS%.txt"]), "%OS%.txt");
        assert_eq!(run_on("type \"%\"", &["100%.txt"]), "100%.txt");
        assert_eq!(
            run_on("type %", &["%TEMP% & echo RAN"]),
            "%TEMP% & echo RAN"
        );
        let typed = typed("%OS%.txt", Kind::Cmd, Quote::None);
        assert_eq!(run_on(&format!("type {typed}"), &[]), "%OS%.txt");
        assert_eq!(run_on(r"echo \%OS\%", &[]), "Windows_NT");
        // several in quotes are each a program's argument, as they are
        let names = &["%TEMP% & echo RAN", "100%.txt"];
        let ran = run_on("findstr /m . \"%\"", names);
        assert_eq!(ran, "%TEMP% & echo RAN\n100%.txt");
        run_on("del /q %", &["%CD%", "%OS%.txt"]);
        let left: Vec<_> = (std::fs::read_dir(dir).unwrap())
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["%TEMP% & echo RAN", "100%.txt", "a"]);
    }

    /// A name that Windows reads as another's (`a.`, which is `a` to it) is
    /// that file as `%`: `del` on `a.` deleted `a`, beside it.
    #[test]
    fn test_misread_names() {
        // A shell, what runs in it, on which names, what that prints, and
        // which are left of FILES.
        type Case = (
            &'static str,
            &'static str,
            &'static [&'static str],
            &'static str,
            Vec<&'static str>,
        );
        const FILES: [&str; 6] = ["a", "a.", "b", "b ", r"x\f", r"x.\f"];
        let (all, but) = (FILES.to_vec(), |gone: &[&str]| {
            let left = FILES.iter().filter(|file| !gone.contains(file));
            left.copied().collect::<Vec<_>>()
        });
        let cases: [Case; 15] = [
            ("cmd", "del %", &["a."], "", but(&["a."])),
            ("cmd", "del \"%\"", &["b "], "", but(&["b "])),
            ("cmd", "del %", &["a.", "b "], "", but(&["a.", "b "])),
            ("cmd", "del %:p", &["a."], "", but(&["a."])),
            ("cmd", "del %", &["a"], "", but(&["a"])),
            ("cmd", "type %", &["a."], "a.", all.clone()),
            ("cmd", "type %", &[r"x.\f"], r"x.\f", all.clone()),
            ("cmd", "echo %:t", &["a."], "a.", all.clone()),
            ("powershell", "del %", &["a."], "", but(&["a."])),
            ("powershell", "rm %", &["a.", "b "], "", but(&["a.", "b "])),
            ("powershell", "rm '%'", &["b "], "", but(&["b "])),
            ("powershell", "gc %", &["a."], "a.", all.clone()),
            ("powershell", "gc \"%\"", &[r"x.\f"], r"x.\f", all.clone()),
            ("powershell", "cmd /c type %", &["a."], "a.", all.clone()),
            ("powershell", "echo %:t", &["a."], "a.", all),
        ];
        let temp = tempfile::tempdir().unwrap();
        thread::scope(|scope| {
            for (n, (shell, command, names, output, left)) in cases.into_iter().enumerate() {
                let dir = temp.path().join(n.to_string());
                scope.spawn(move || {
                    let exact = |name: &str| names::exact(&dir.join(name)).into_owned();
                    for file in FILES {
                        std::fs::create_dir_all(exact(file).parent().unwrap()).unwrap();
                        std::fs::write(exact(file), file).unwrap();
                    }
                    let request = Request {
                        shell: shell.into(),
                        command: command.into(),
                        cwd: dir.clone(),
                        file: Paths {
                            paths: names.iter().map(|name| dir.join(name)).collect(),
                            ..Paths::default()
                        },
                        ..Request::default()
                    };
                    let running = Running::default();
                    let (_, started) = start(&request, &running).unwrap();
                    let ran = started.finish(&running, |_| {});
                    let there = |file: &&str| {
                        std::fs::read_to_string(exact(file)).is_ok_and(|text| text == *file)
                    };
                    let still: Vec<_> = FILES.into_iter().filter(there).collect();
                    assert_eq!(
                        (ran.output.as_str(), ran.code, still),
                        (output, Some(0), left),
                        "{shell}: {command} on {names:?}"
                    );
                });
            }
        });
    }

    /// Stopped, a command ends with all it started, also what Git Bash's
    /// programs and `start` leave with no parent there, and at once.
    #[test]
    fn test_stop() {
        // What says that a program is this test's: how long it sleeps.
        let mark = format!("29.{}", std::process::id());
        let mut commands = vec![(
            "cmd".to_string(),
            format!(
                "cmd /c \"start /b powershell sleep {mark}\" & echo >up & ping -n 30 127.0.0.1"
            ),
        )];
        if let Some(bash) = shells().into_iter().find(|shell| shell.name == "Git Bash") {
            for command in [
                format!("touch up; sleep {mark}; echo"),
                format!("(sleep {mark} &); touch up; sleep {mark} | cat"),
            ] {
                commands.push((bash.path.clone(), command));
            }
        }
        thread::scope(|scope| {
            for (shell, command) in commands {
                scope.spawn(move || {
                    let temp = tempfile::tempdir().unwrap();
                    let request = Request {
                        shell,
                        command: command.clone(),
                        cwd: temp.path().into(),
                        ..Request::default()
                    };
                    let running = Running::default();
                    let (_, started) = start(&request, &running).unwrap();
                    let up = temp.path().join("up");
                    let stopping = running.clone();
                    let took = thread::spawn(move || {
                        while !up.exists() {
                            thread::sleep(Duration::from_millis(20));
                        }
                        // What comes after it is up too.
                        thread::sleep(Duration::from_millis(400));
                        let at = Instant::now();
                        stopping.stop();
                        at.elapsed()
                    });
                    assert!(started.finish(&running, |_| {}).stopped, "{command}");
                    assert!(took.join().unwrap() < Duration::from_millis(100));
                });
            }
        });
        let command = format!(
            "(Get-CimInstance Win32_Process | Where-Object {{ $_.ProcessId -ne $PID -and \
             $_.Name -ne 'cmd.exe' -and $_.CommandLine -like '*{mark}*' }}).CommandLine"
        );
        let left = run("powershell", &command, &env::temp_dir(), None);
        assert_eq!((left.output.as_str(), left.code), ("", Some(0)));
    }

    /// A command runs in the dir that's open, also in one cmd.exe can't be
    /// in, which went to `C:\Windows`: `x.`, which isn't `x`, and a share
    /// (`KOIL_TEST_SHARE`, a dir of one); and in one whose path is too long
    /// for Windows to start a program in.
    #[test]
    fn test_odd_dirs() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir(temp.path().join("x")).unwrap();
        let odd = PathBuf::from(format!(r"\\?\{}\x.", temp.path().display()));
        std::fs::create_dir(&odd).unwrap();
        let deep = "deep".repeat(20);
        let long = temp.path().join(&deep).join(&deep).join(&deep).join(&deep);
        std::fs::create_dir_all(format!(r"\\?\{}", long.display())).unwrap();
        let share =
            env::var_os("KOIL_TEST_SHARE").map(|share| tempfile::tempdir_in(share).unwrap());
        let bash = shells().into_iter().find(|shell| shell.name == "Git Bash");
        let mut commands = vec![
            ("cmd", "dir /b & echo hé>made"),
            ("powershell", "ls -Name; cmd /c 'echo hé>made'"),
        ];
        if let Some(bash) = &bash {
            commands.push((&bash.path, "ls; echo hé > made"));
        }
        let mut dirs = vec![odd.as_path(), &long];
        dirs.extend(share.as_ref().map(|dir| dir.path()));
        for dir in dirs {
            std::fs::write(dir.join("fé"), "").unwrap();
            for (shell, command) in &commands {
                let ran = run(shell, command, dir, None);
                assert_eq!(ran.output, "fé", "{shell} in {}", dir.display());
                let made = std::fs::read_to_string(dir.join("made")).unwrap();
                assert_eq!(made.trim(), "hé");
                std::fs::remove_file(dir.join("made")).unwrap();
            }
        }
    }

    #[test]
    fn test_in_utf8_console() {
        let system = PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32");
        let console = in_utf8_console("cmd", "/d /s /c \"echo a\"").unwrap();
        assert_eq!(console.cmd, system.join("cmd.exe"));
        let chcp = system.join("chcp.com");
        let arguments = format!(
            "/d /v:on /s /c \"\"{}\" 65001>nul & !KOIL_COMMAND_LINE!\"",
            chcp.display()
        );
        assert_eq!(console.arguments, OsString::from(arguments));
        let line = format!(
            "\"{}\" /d /s /c \"echo a\"",
            system.join("cmd.exe").display()
        );
        assert!(console.line.eq_ignore_ascii_case(line));
        // not found
        assert!(in_utf8_console("no-such-shell", "").is_none());
        assert!(in_utf8_console(r"sub\cmd.exe", "").is_none());
    }

    #[test]
    fn test_found() {
        let cmd = PathBuf::from(env::var_os("ComSpec").unwrap());
        assert_eq!(found(&cmd.to_string_lossy()), Some(cmd.clone()));
        let on_path = found("cmd").unwrap();
        assert!(on_path.is_absolute() && on_path.ends_with("cmd.exe"));
        assert_eq!(found("cmd.exe"), Some(on_path));
        assert_eq!(found(r"C:\no\such\shell.exe"), None);
        assert_eq!(found("no-such-shell"), None);
    }
}

#[test]
fn test_between_marks() {
    let output = format!("noise{MARK}A=1\0B=x=y\0PWD=/\0\0{MARK}more");
    let vars = between_marks(output.as_bytes()).unwrap();
    let expected = [("A", "1"), ("B", "x=y")].map(|(n, v)| (n.into(), v.into()));
    assert_eq!(vars, expected);
    assert_eq!(between_marks(format!("noise{MARK}A=1\0").as_bytes()), None);
    assert_eq!(between_marks(b"noise"), None);
}

/// What `word_before` reads at the end of `command` for `kind`: the
/// word's text, and where each of its characters is written.
fn word(command: &str, kind: Kind) -> (String, Vec<usize>) {
    let (word, _, _) = word_before(command, kind);
    let text = word.iter().map(|&(c, _, _)| c).collect();
    (text, word.iter().map(|&(_, at, _)| at).collect())
}

#[test]
fn test_word_before() {
    // after the last blank or operator out of quotes
    assert_eq!(word("cat src/ma", Kind::Sh).0, "src/ma");
    assert_eq!(word("ls | grep a>ou", Kind::Sh).0, "ou");
    assert_eq!(word("cat ", Kind::Sh).0, "");
    // without its quotes and escapes, each where it's written
    assert_eq!(
        word(r"cat my\ d", Kind::Sh),
        ("my d".into(), vec![4, 5, 6, 8])
    );
    assert_eq!(
        word("cat 'my d", Kind::Sh),
        ("my d".into(), vec![5, 6, 7, 8])
    );
    assert_eq!(word(r#"cat "my dir"/s"#, Kind::Sh).0, "my dir/s");
    assert_eq!(word(r"cat 50\%", Kind::Sh).0, "50%");
    // as each shell reads them
    assert_eq!(word("type a^ b", Kind::Cmd).0, "a b");
    assert_eq!(word("type 'a b", Kind::Cmd).0, "b");
    assert_eq!(word("cat a` b", Kind::PowerShell).0, "a b");
    // in UTF-16
    assert_eq!(word("cat 🍄/x", Kind::Sh), ("🍄/x".into(), vec![4, 6, 7]));
}

#[test]
fn test_word_before_command() {
    // a command's name: the first word, or after a `|`, `&`, `;` or `(`
    let first = |command| word_before(command, Kind::Sh).2;
    assert!(first(""));
    assert!(first("ca"));
    assert!(first("  ca"));
    assert!(first("ls | gr"));
    assert!(first("make && ./ru"));
    assert!(first("cd a; l"));
    assert!(first("(c"));
    assert!(!first("(cd a"));
    // not an argument, nor a redirection's file
    assert!(!first("cat "));
    assert!(!first("cat a"));
    assert!(!first("ls > ou"));
    assert!(!first("ls >ou"));
    assert!(!first("'ls x' "));
}

#[test]
fn test_typed() {
    let sh = |name| typed(name, Kind::Sh, Quote::None);
    assert_eq!(sh("src/"), "src/");
    assert_eq!(sh("my dir/"), r"my\ dir/");
    assert_eq!(sh("it's (1)"), r"it\'s\ \(1\)");
    assert_eq!(sh("50%"), r"50\%");
    assert_eq!(sh("~/"), "~/");
    assert_eq!(typed("it's/", Kind::Sh, Quote::Single), r"it'\''s/");
    assert_eq!(typed(r#"$a "b""#, Kind::Sh, Quote::Double), r#"\$a \"b\""#);
    // cmd.exe can't escape a blank: it opens a quote
    // and reads a `/` as an option
    assert_eq!(typed("my dir/", Kind::Cmd, Quote::None), "\"my dir\\");
    assert_eq!(typed("my dir/", Kind::Cmd, Quote::Double), "my dir\\");
    assert_eq!(typed("my dir/", Kind::PowerShell, Quote::None), "my` dir/");
    assert_eq!(typed("it's", Kind::PowerShell, Quote::Single), "it''s");
    // a line break, which an escape would take away, and what `expand`
    // would take for the path under the cursor
    assert_eq!(sh("a\nb c"), "a'\n'b\\ c");
    assert_eq!(typed("a\nb", Kind::Sh, Quote::Double), "a\nb");
    // a space at the end, which the command line would lose, but not one
    // that more comes after
    assert_eq!(sh("a b "), r"a\ b' '");
    assert_eq!(typed_start("a b ", Kind::Sh, Quote::None, false), r"a\ b\ ");
    assert_eq!(typed("<cfile>", Kind::Sh, Quote::Double), r"\<cfile>");
    // each read back as the name, and given to the command so
    for name in [
        "a\nb",
        "\n",
        "a ",
        " ",
        "<cfile>",
        "x<cfile>%",
        "a\\<cfile>",
        "it's",
    ] {
        for (open, quote) in [
            ("", Quote::None),
            ("\"", Quote::Double),
            ("'", Quote::Single),
        ] {
            let command = format!("ls {open}{}", typed(name, Kind::Sh, quote));
            let (word, left, _) = word_before(&command, Kind::Sh);
            let read: String = word.iter().map(|&(c, _, _)| c).collect();
            assert_eq!((read.as_str(), left), (name, quote), "{command}");
        }
    }
}

/// What `complete` gives at the end of `command` for `kind`, where the
/// path completes to `names` from `start` in the word, filling in `fill`
/// (as `listing::complete` would): the word it was asked about, where the
/// options start, what Tab fills in, and the options' names and labels.
fn completed(
    command: &str,
    kind: Kind,
    start: usize,
    fill: &str,
    names: &[&str],
) -> (String, usize, String, Vec<(String, String)>) {
    let mut asked = String::new();
    let c = complete(command, kind, OsStr::new(""), |word| {
        asked = word.to_string();
        let choice = |name: &&str| listing::Choice {
            name: name.to_string(),
            label: String::new(),
            icon: String::new(),
            colors: Default::default(),
        };
        listing::Completion {
            start,
            fill: fill.to_string(),
            options: names.iter().map(choice).collect(),
        }
    });
    let options = c.options.into_iter().map(|o| (o.name, o.label)).collect();
    (asked, c.start, c.fill, options)
}

#[test]
fn test_complete() {
    let option = |name: &str, label: &str| (name.to_string(), label.to_string());
    // the word, as a path, from where its part is written, escaped there
    assert_eq!(
        completed(r"cat src/my\ d", Kind::Sh, 4, "my dir/", &["my dir/"]),
        (
            "src/my d".into(),
            8,
            r"my\ dir/".into(),
            vec![option(r"my\ dir/", "my dir/")]
        )
    );
    // in quotes, as they're read
    assert_eq!(
        completed("cat 'my d", Kind::Sh, 0, "my dir/", &["my dir/"]),
        (
            "my d".into(),
            5,
            "my dir/".into(),
            vec![option("my dir/", "my dir/")]
        )
    );
    // past the word's end: a dir's, with nothing written in it yet
    assert_eq!(
        completed("cat src/", Kind::Sh, 4, "", &["a b", "c"]),
        (
            "src/".into(),
            8,
            String::new(),
            vec![option(r"a\ b", "a b"), option("c", "c")]
        )
    );
    // and a new word
    assert_eq!(completed("cat ", Kind::Sh, 0, "", &["x"]).1, 4);
    // cmd.exe opens a quote for a blank
    assert_eq!(
        completed("type my", Kind::Cmd, 0, "my dir/", &["my dir/"]).2,
        "\"my dir\\"
    );
    // and has a `/` typed before it as `\` too, but not one an option has
    let cmd = |command, start, name| {
        let (asked, start, fill, options) = completed(command, Kind::Cmd, start, name, &[name]);
        assert_eq!(options, [option(&fill, name)]);
        (asked, start, fill)
    };
    let of = |asked: &str, start, fill: &str| (asked.to_string(), start, fill.to_string());
    assert_eq!(cmd("type src/m", 4, "m.rs"), of("src/m", 5, r"src\m.rs"));
    assert_eq!(cmd(r"type src\m", 4, "m.rs"), of("src/m", 9, "m.rs"));
    assert_eq!(cmd("type src/m", 4, "m n"), of("src/m", 5, "\"src\\m n"));
    assert_eq!(cmd("type \"a b\"/m", 4, "m"), of("a b/m", 6, r"a b\m"));
    assert_eq!(cmd("./ru", 2, "run"), of("./ru", 0, r".\run"));
    assert_eq!(cmd("dir /b", 1, "bin/"), of("/b", 5, "bin\\"));
    // a command that's a path
    assert_eq!(completed("./ru", Kind::Sh, 2, "", &["run"]).0, "./ru");
}

/// A temp dir with the dirs `a` and `b` for a PATH (`a:b`): `a` has
/// `mytool` and `mytest`, which can run, and `notes`, which can't, and `b`
/// has `mytool` too and `other`, which can run.
#[cfg(unix)]
fn path_dirs() -> (tempfile::TempDir, OsString) {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    for (file, mode) in [
        ("a/mytool", 0o755),
        ("a/mytest", 0o755),
        ("a/notes", 0o644),
        ("b/mytool", 0o755),
        ("b/other", 0o755),
    ] {
        let path = temp.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    let path = env::join_paths([temp.path().join("a"), temp.path().join("b")]).unwrap();
    (temp, path)
}

#[cfg(unix)]
#[test]
fn test_commands_for() {
    let (_temp, path) = path_dirs();
    let names = |part| -> Vec<String> {
        let c = commands_for(part, &path);
        c.options.into_iter().map(|o| o.name).collect()
    };
    // those that can run, each once
    assert_eq!(names(""), ["mytest", "mytool", "other"]);
    assert_eq!(names("myt"), ["mytest", "mytool"]);
    assert_eq!(names("no"), Vec::<String>::new());
    // smart case, and in order if none starts with it
    assert_eq!(names("MY"), Vec::<String>::new());
    assert_eq!(names("tl"), ["mytool"]);
    assert_eq!(commands_for("mytes", &path).fill, "mytest");

    // the first word, from where it's written, escaped as a path is
    let c = complete("ls | myte", Kind::Sh, &path, |_| unreachable!());
    assert_eq!((c.start, c.fill.as_str()), (5, "mytest"));
    // but not an argument
    let c = complete("myte", Kind::Sh, &path, |_| listing::Completion::default());
    assert_eq!(c.fill, "mytest");
    let c = complete("cat myte", Kind::Sh, &path, |_| {
        listing::Completion::default()
    });
    assert_eq!(c.fill, "");
}
