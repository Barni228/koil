use super::*;

/// A folder of rank `rank`, visited last at `last`.
fn folder(path: &str, rank: f64, last: u64) -> Folder {
    Folder {
        path: path.to_string(),
        rank,
        last,
    }
}

fn paths(folders: &[Folder]) -> Vec<&str> {
    folders.iter().map(|f| f.path.as_str()).collect()
}

#[test]
fn test_visit_adds_and_ranks() {
    let mut folders = Vec::new();
    visit(&mut folders, "/a", 10);
    visit(&mut folders, "/b", 20);
    visit(&mut folders, "/a", 30);
    assert_eq!(vec![folder("/a", 2.0, 30), folder("/b", 1.0, 20)], folders);
}

#[test]
fn test_visit_fades_old_ones() {
    // Past MAX_TOTAL they're all cut to 90% of it, and those under 1 go.
    let mut folders = vec![folder("/a", MAX_TOTAL - 1.5, 1), folder("/b", 1.5, 1)];
    visit(&mut folders, "/c", 2);
    let total: f64 = folders.iter().map(|f| f.rank).sum();
    assert_eq!(vec!["/a", "/b"], paths(&folders));
    assert!((total - 0.9 * MAX_TOTAL).abs() < 1.0, "{total}");
    // Not until then.
    let mut folders = vec![folder("/a", MAX_TOTAL - 1.0, 1)];
    visit(&mut folders, "/b", 2);
    assert_eq!(
        vec![folder("/a", MAX_TOTAL - 1.0, 1), folder("/b", 1.0, 2)],
        folders
    );
}

#[test]
fn test_bring_back() {
    // As they were, but one visited again since keeps those visits too.
    let mut folders = vec![folder("/a", 1.0, 30), folder("/b", 1.0, 5)];
    bring_back(
        &mut folders,
        vec![folder("/a", 4.0, 10), folder("/c", 2.5, 20)],
    );
    assert_eq!(
        vec![
            folder("/a", 5.0, 30),
            folder("/b", 1.0, 5),
            folder("/c", 2.5, 20)
        ],
        folders
    );
}

#[test]
fn test_score_by_how_lately() {
    let now = 100 * WEEK;
    let at = |age| score(&folder("/a", 2.0, now - age), now);
    assert_eq!(8.0, at(0));
    assert_eq!(4.0, at(HOUR));
    assert_eq!(1.0, at(DAY));
    assert_eq!(0.5, at(WEEK));
    // One visited after now (another computer's clock) is new.
    assert_eq!(8.0, score(&folder("/a", 2.0, now + 5), now));
}

#[test]
fn test_ranked() {
    let now = 100 * WEEK;
    let folders = vec![
        // Often, but long ago: 2.5.
        folder("/old", 10.0, now - 2 * WEEK),
        // 2.
        folder("/week", 4.0, now - 2 * DAY),
        // As high as /new, 4, but visited before it.
        folder("/day", 2.0, now - 2 * HOUR),
        // Once, lately.
        folder("/new", 1.0, now - 10),
    ];
    let ranked = ranked(folders, now);
    assert_eq!(vec!["/new", "/day", "/old", "/week"], paths(&ranked));
}

#[test]
fn test_matches() {
    let path = "/Users/me/projects/koil-full/koil";
    assert!(matches(path, &[]));
    assert!(matches(path, &["koil"]));
    assert!(matches(path, &["proj", "koil"]));
    assert!(matches(path, &["full/koil"]));
    // In turn.
    assert!(!matches(path, &["koil", "proj"]));
    // The last word in the folder's own name.
    assert!(!matches(path, &["proj"]));
    assert!(!matches(path, &["full"]));
    assert!(matches(path, &["full", "k"]));
    // Each word after the one before, not over it.
    assert!(!matches("/a/koil", &["koil", "koil"]));
    assert!(matches("/koil/koil", &["koil", "koil"]));
    // An accent apart from its letter, as macOS' apps store it.
    assert!(matches("/a/Re\u{301}sume\u{301}", &["r\u{e9}sum\u{e9}"]));
    assert!(!matches("/a/Re\u{301}sume\u{301}", &["resume"]));
    // Smart case.
    assert!(matches("/a/Koil", &["koil"]));
    assert!(!matches("/a/koil", &["Koil"]));
    assert!(matches("/a/Koil", &["Koil"]));
    // A word ending with `/` leaves the name free.
    assert!(matches(path, &["projects/"]));
}

#[test]
fn test_listed() {
    let now = 100 * WEEK;
    let folders = vec![
        folder("/src/koil", 3.0, now),
        folder("/src/koil-core", 2.0, now),
        folder("/notes", 1.0, now),
    ];
    let shown = |words: &[&str], open, most| {
        let listed = listed(folders.clone(), words, open, most, now);
        listed.into_iter().map(|s| s.dir).collect::<Vec<_>>()
    };
    assert_eq!(
        vec!["/src/koil", "/src/koil-core", "/notes"],
        shown(&[], None, 0)
    );
    assert_eq!(
        vec!["/src/koil", "/src/koil-core"],
        shown(&["koil"], None, 0)
    );
    // Not the one open, so `:z koil` there goes to the next.
    assert_eq!(
        vec!["/src/koil-core"],
        shown(&["koil"], Some("/src/koil"), 0)
    );
    assert_eq!(vec!["/src/koil"], shown(&[], None, 1));
}

#[test]
fn test_listed_with_tilde() {
    let Some(home) = std::env::home_dir() else {
        return;
    };
    let home = with_slashes(&home).to_string_lossy().into_owned();
    let dir = format!("{home}/src");
    let listed = listed(vec![folder(&dir, 1.0, 0)], &[], None, 0, 0);
    assert_eq!(
        vec![Shown {
            path: "~/src".to_string(),
            dir
        }],
        listed
    );
}

#[test]
fn test_kept_in_a_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Koil/recent.json");
    let mut one = Recent::at(Some(path.clone()));
    let mut two = Recent::at(Some(path.clone()));
    assert!(one.folders().is_empty());
    one.visit("/a", 1);
    // Another Koil adds to what the first did.
    two.visit("/b", 2);
    two.visit("/a", 3);
    assert_eq!(
        vec![folder("/a", 2.0, 3), folder("/b", 1.0, 2)],
        one.folders()
    );
    let forgotten = one.forget(&["/a".to_string(), "/gone".to_string()]);
    assert_eq!(vec![folder("/a", 2.0, 3)], forgotten);
    assert_eq!(vec![folder("/b", 1.0, 2)], two.folders());
    // Brought back, for the other too, then forgotten again.
    one.bring_back(forgotten);
    assert_eq!(
        vec![folder("/b", 1.0, 2), folder("/a", 2.0, 3)],
        two.folders()
    );
    two.forget(&["/a".to_string()]);
    // A file that can't be read is taken as it was last read.
    fs::write(&path, "not json").unwrap();
    assert_eq!(vec![folder("/b", 1.0, 2)], two.folders());
    two.visit("/c", 4);
    assert_eq!(
        vec![folder("/b", 1.0, 2), folder("/c", 1.0, 4)],
        one.folders()
    );
}

#[test]
fn test_kept_without_a_file() {
    let mut recent = Recent::at(None);
    recent.visit("/a", 1);
    recent.visit("/b", 2);
    recent.forget(&["/b".to_string()]);
    assert_eq!(vec![folder("/a", 1.0, 1)], recent.folders());
}

/// The folders as format 1 has them (see docs/formats.md), which users have:
/// if this fails, the format changed, and needs a migration, not another
/// sample.
#[test]
fn test_reads_format_1() {
    let temp = tempfile::tempdir().unwrap();
    let sample = include_str!("../../tests/formats/recent-1.json");
    fs::write(temp.path().join("recent.json"), sample).unwrap();
    let mut recent = Recent::at(Some(temp.path().join(FILE)));
    let folders = vec![
        folder("/Users/me/src", 3.0, 1766000000),
        folder("C:/Users/me/docs", 0.9, 1765000000),
    ];
    assert_eq!(folders, recent.folders());
}
