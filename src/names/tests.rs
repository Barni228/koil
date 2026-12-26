use super::*;

#[test]
fn test_can_be() {
    for name in ["a", "a b.txt", ".a", "COMA.txt", "nullable", "é", "a~$%"] {
        assert!(can_be(name), "{name}");
    }
    for name in ["", ".", "..", "a\0b"] {
        assert!(!can_be(name), "{name}");
    }
    for name in [
        "nul", "Aux.txt", "com1", "con .a", "a:b", "a?", "a.", "a ", "a\nb",
    ] {
        assert_eq!(!cfg!(windows), can_be(name), "{name}");
    }
    assert!(can_be(&"n".repeat(255)));
    assert!(!can_be(&"n".repeat(256)));
    // 255 characters, whose bytes are twice as many
    assert_eq!(cfg!(windows), can_be(&"é".repeat(255)));
}

#[test]
fn test_exact() {
    let is = |path: &str, exact_path: &str| {
        let expected = Path::new(if cfg!(windows) { exact_path } else { path });
        assert_eq!(expected, &*exact(Path::new(path)), "{path}");
        assert_eq!(expected.as_os_str(), exact(Path::new(path)).as_os_str());
    };
    is("C:/a/b c.txt", "C:/a/b c.txt");
    is("C:/a/x.", r"\\?\C:\a\x.");
    is("C:/a./../b /nul", r"\\?\C:\b \nul");
    is("C:/a/b.txt:stream", r"\\?\C:\a\b.txt:stream");
    is("C:/a/d:b", r"\\?\C:\a\d:b");
    is("//server/share/a/x ", r"\\?\UNC\server\share\a\x ");
    // it isn't known where these are, or they're for the system as they are
    for path in ["x.", "a/x.", "/a/x.", "C:x.", r"\\?\C:\x.", r"\\.\nul"] {
        is(path, path);
    }
}
