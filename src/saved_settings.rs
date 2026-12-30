//! Only a test: the settings main.qml saves are those of their format's
//! sample, `tests/formats/settings-N.txt` for `settingsVersion` N, a line
//! each, as main.qml declares them. What users saved is read by name and
//! type, and their old defaults are saved too, so changing one takes a
//! migration (see docs/formats.md).

use std::fs;
use std::path::Path;

/// The settings that the `Settings` of `qml` declares, a line each.
fn settings(qml: &str) -> Vec<&str> {
    (qml.lines().map(str::trim))
        .skip_while(|line| *line != "id: settings")
        .take_while(|line| *line != "}")
        .filter(|line| line.starts_with("property "))
        .collect()
}

#[test]
fn test_settings_are_their_formats() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let qml = fs::read_to_string(root.join("qml/main.qml")).unwrap();
    let settings = settings(&qml);
    let version = (settings.iter())
        .find_map(|line| line.strip_prefix("property int settingsVersion: "))
        .expect("the settings have a version");
    let name = format!("tests/formats/settings-{version}.txt");
    let sample = fs::read_to_string(root.join(&name))
        .unwrap_or_else(|error| panic!("{name}, the new format's sample: {error}"));
    let sample: Vec<&str> = sample.lines().collect();

    let without = |all: &[&str], some: &[&str]| -> Vec<String> {
        let left = all.iter().filter(|line| !some.contains(line));
        left.map(|line| line.to_string()).collect()
    };
    let changed = without(&sample, &settings);
    assert!(
        changed.is_empty(),
        "users have these saved: a change needs a migration (docs/formats.md): {changed:#?}"
    );
    let new = without(&settings, &sample);
    assert!(new.is_empty(), "add the new ones to {name}: {new:#?}");
}
