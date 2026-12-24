use std::fs;

use super::*;

/// `dirs` as koil-core gives them, each with how many entries it has itself.
fn dirs(dirs: &[(&str, u64)]) -> Vec<FindDir> {
    let mut dirs: Vec<FindDir> = (dirs.iter())
        .map(|&(path, entries)| FindDir {
            path: path.into(),
            entries,
        })
        .collect();
    dirs.sort_by(|a, b| a.path.cmp(&b.path));
    dirs
}

/// What's suggested for `dirs`, where git ignores what's in a folder named
/// one of `ignored`: each name, how much is in its folders, how many they
/// are, and whether git ignores them.
fn suggested(folders: &[(&str, u64)], ignored: &[&str]) -> Vec<(String, u64, usize, bool)> {
    let ignored = |dir: &Path| {
        dir.iter()
            .any(|part| ignored.contains(&part.to_str().unwrap()))
    };
    (suggest(&dirs(folders), ignored).names.into_iter())
        .map(|name| (name.name, name.items, name.folders, name.ignored))
        .collect()
}

fn name(name: &str, items: u64, folders: usize, ignored: bool) -> (String, u64, usize, bool) {
    (name.to_string(), items, folders, ignored)
}

#[test]
fn what_git_ignores() {
    let folders = [
        ("", 1),
        // holds everything, but only one folder does
        ("src", 2),
        ("src/app", 2),
        ("src/app/src", 150),
        ("src/app/target", 1),
        ("src/app/target/debug", 1),
        ("src/app/target/debug/deps", 5000),
        ("src/web", 1),
        ("src/web/target", 1),
        ("src/web/target/debug", 1),
        ("src/web/target/debug/deps", 700),
    ];
    // not the names in it, though they have as much
    let target = name("target", 5704, 2, true);
    assert_eq!(suggested(&folders, &["target"]), [target]);
    let all = suggest(&dirs(&folders), |_| false);
    assert_eq!(all.items, 5860);
    // one is enough, if git ignores it
    let one = [("", 1), ("app", 1), ("app/out", 300)];
    assert_eq!(suggested(&one, &["out"]), [name("out", 300, 1, true)]);
    assert_eq!(suggested(&one, &[]), []);
}

#[test]
fn what_several_folders_have() {
    let folders = [
        ("", 4),
        ("a", 2),
        ("a/images", 400),
        ("a/node_modules", 1),
        ("a/node_modules/x", 1),
        // counted in the one it's in
        ("a/node_modules/x/node_modules", 200),
        ("b", 2),
        ("b/images", 600),
        ("b/node_modules", 900),
        // too few to matter
        ("c/docs", 40),
        ("d/docs", 50),
    ];
    // git's come first
    assert_eq!(
        suggested(&folders, &["node_modules"]),
        [
            name("node_modules", 1102, 2, true),
            name("images", 1000, 2, false)
        ]
    );
    let all = suggest(&dirs(&folders), |_| false);
    assert_eq!(all.names[0].biggest, "b/node_modules");
    // ignored in one place, but not where most of it is
    let mostly = |dir: &Path| dir.ends_with("a/images");
    let images = &suggest(&dirs(&folders), mostly).names[1];
    assert_eq!((images.name.as_str(), images.ignored), ("images", false));
}

#[test]
fn the_narrower_name() {
    let folders = [
        ("", 2),
        ("a", 1),
        ("a/Lib", 100),
        ("a/Lib/site-packages", 1000),
        ("b", 1),
        ("b/Lib", 100),
        ("b/Lib/site-packages", 1000),
    ];
    let packages = name("site-packages", 2000, 2, false);
    assert_eq!(suggested(&folders, &[]), [packages]);
    // unless there's more in the other one
    let mut folders = folders;
    folders[2].1 = 2000;
    assert_eq!(suggested(&folders, &[]), [name("Lib", 4100, 2, false)]);
    // nor if git ignores the other one, all of which is made
    let lib = name("Lib", 4100, 2, true);
    assert_eq!(suggested(&folders, &["Lib"]), [lib]);
}

#[test]
fn as_findskip_takes_them() {
    // skipping one ignores case, unless it has an uppercase letter
    let folders = [
        ("", 4),
        ("a/Cache", 200),
        ("b/Cache", 200),
        ("c/Build", 150),
        ("d/build", 150),
        ("e/x, y", 500),
        ("f/x, y", 500),
    ];
    assert_eq!(
        suggested(&folders, &[]),
        [name("Cache", 400, 2, false), name("build", 300, 2, false)]
    );
}

#[test]
fn on_disk() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for dir in ["repo/.git", "repo/out/in", "repo/src", ".hidden"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(temp.path().join("repo/.git/HEAD"), "").unwrap();
    fs::write(root.join("repo/.gitignore"), "/out").unwrap();
    for i in 0..120 {
        for dir in ["repo/out/in", "repo/src", ".hidden"] {
            fs::write(root.join(dir).join(i.to_string()), "").unwrap();
        }
    }
    let skips = |settings| {
        let (koil, dir) = (Koil::default(), root.to_str().unwrap());
        super::skips(&koil, dir, settings, Arc::default()).unwrap()
    };
    let found = skips(Settings::default());
    assert_eq!(found.items, 244);
    let out = Name {
        name: "out".into(),
        items: 121,
        folders: 1,
        ignored: true,
        biggest: "repo/out".into(),
    };
    assert_eq!(found.names, [out]);
    // left out already, it's not suggested
    let skipped = skips(Settings {
        find_skip: vec!["out".into()],
        ..Settings::default()
    });
    assert_eq!((skipped.items, skipped.names.len()), (122, 0));
    let hidden = skips(Settings {
        respect_gitignore: true,
        ..Settings::default()
    });
    assert_eq!((hidden.items, hidden.names.len()), (122, 0));
}
