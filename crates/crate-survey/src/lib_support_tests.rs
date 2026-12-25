use std::process::Command;

use crate::lib_test_support::{Fixture, changed_files, manifest};

fn package_names(fixture: &Fixture) -> Vec<String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .current_dir(fixture.root())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut names: Vec<String> = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|package| package["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn cargo_sees_only_the_two_crates_of_the_fixture() {
    let fixture = Fixture::new(&[
        ("crates/alpha/Cargo.toml", &manifest("alpha", "")),
        ("crates/alpha/src/lib.rs", "pub struct A;\n"),
        (
            "crates/beta/Cargo.toml",
            &manifest("beta", "[dependencies]\nalpha = { path = \"../alpha\" }\n"),
        ),
        ("crates/beta/src/lib.rs", "pub use alpha::A;\n"),
    ]);
    assert_eq!(package_names(&fixture), ["alpha", "beta"]);
}

#[test]
fn given_root_manifest_is_kept() {
    let root = "[workspace]\nmembers = [\"tools/only\"]\nresolver = \"3\"\n";
    let fixture = Fixture::new(&[
        ("Cargo.toml", root),
        ("tools/only/Cargo.toml", &manifest("only", "")),
        ("tools/only/src/lib.rs", ""),
        ("crates/other/Cargo.toml", &manifest("other", "")),
        ("crates/other/src/lib.rs", ""),
    ]);
    assert_eq!(fixture.snapshot()["Cargo.toml"], root.as_bytes());
    assert_eq!(package_names(&fixture), ["only"]);
}

#[test]
fn snapshot_has_every_file_with_its_exact_bytes() {
    let fixture = Fixture::new(&[
        ("Cargo.toml", "[workspace]\r\n"),
        ("crates/a/src/lib.rs", "mod b;\r\n"),
    ]);
    fixture.write("crates/a/src/b.rs", b"\xff\xfe");
    let files: Vec<(String, Vec<u8>)> = fixture.snapshot().into_iter().collect();
    assert_eq!(
        files,
        [
            ("Cargo.toml".to_string(), b"[workspace]\r\n".to_vec()),
            ("crates/a/src/b.rs".to_string(), b"\xff\xfe".to_vec()),
            ("crates/a/src/lib.rs".to_string(), b"mod b;\r\n".to_vec()),
        ]
    );
}

#[test]
fn changed_files_names_added_removed_and_rewritten_files() {
    let fixture = Fixture::new(&[("kept.rs", "k"), ("gone.rs", "g"), ("edited.rs", "e")]);
    let before = fixture.snapshot();
    assert!(changed_files(&before, &fixture.snapshot()).is_empty());

    fixture.write("out/added.rs", "");
    fixture.remove("gone.rs");
    fixture.write("edited.rs", "E");

    assert_eq!(
        changed_files(&before, &fixture.snapshot()),
        ["edited.rs", "gone.rs", "out/added.rs"]
    );
}
