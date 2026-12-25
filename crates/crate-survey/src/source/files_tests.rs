use super::{Sources, read};
use crate::error::{SourceReason, SurveyError};
use crate::lib_test_support::{Fixture, manifest};
use crate::workspace::{Workspace, load};

fn read_all(fixture: &Fixture) -> (Workspace, Result<Sources, SurveyError>) {
    let workspace = load(fixture.root()).unwrap();
    let sources = read(&workspace);
    (workspace, sources)
}

fn paths(fixture: &Fixture) -> Vec<String> {
    let sources = read_all(fixture).1.unwrap();
    sources.files.into_iter().map(|file| file.path).collect()
}

#[test]
fn files_are_listed_in_byte_order_with_their_crate_and_text() {
    let fixture = Fixture::new(&[
        ("crates/b/Cargo.toml", &manifest("b", "")),
        ("crates/b/src/lib.rs", "\u{feff}pub mod x;\r\n"),
        ("crates/b/src/x/y.rs", "// y\n"),
        ("crates/b/src/x-z.rs", ""),
        ("crates/b/src/notes.txt", "not rust"),
        ("crates/b/tests/t.rs", ""),
        ("crates/b/build.rs", "fn main() {}\n"),
        ("crates/a/Cargo.toml", &manifest("z-last", "")),
        ("crates/a/src/lib.rs", "pub struct A;\n"),
    ]);
    let (workspace, sources) = read_all(&fixture);
    let sources = sources.unwrap();
    let listed: Vec<(&str, &str, &str)> = sources
        .files
        .iter()
        .map(|file| {
            (
                workspace.packages[file.package].name.as_str(),
                file.path.as_str(),
                file.text.as_str(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("z-last", "crates/a/src/lib.rs", "pub struct A;\n"),
            ("b", "crates/b/build.rs", "fn main() {}\n"),
            ("b", "crates/b/src/lib.rs", "pub mod x;\r\n"),
            ("b", "crates/b/src/x-z.rs", ""),
            ("b", "crates/b/src/x/y.rs", "// y\n"),
            ("b", "crates/b/tests/t.rs", ""),
        ]
    );
    assert_eq!(sources.index_of("crates/b/src/x/y.rs"), Some(4));
    assert_eq!(sources.index_of("crates/b/src/none.rs"), None);
}

#[test]
fn nested_workspace_and_build_output_are_not_entered() {
    let nested = format!("{}[workspace]\n", manifest("nested", ""));
    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("a", "")),
        ("crates/a/src/lib.rs", ""),
        ("crates/a/examples/nested/Cargo.toml", &nested),
        ("crates/a/examples/nested/src/main.rs", "fn main() {}\n"),
        ("crates/a/target/debug/out.rs", ""),
        ("crates/a/src/target/kept.rs", ""),
    ]);
    // 入らないことを、読めば失敗になる中身で確かめる。
    fixture.write("crates/a/examples/nested/src/bad.rs", b"\xff");
    fixture.write("crates/a/target/debug/bad.rs", b"\xff");
    assert_eq!(
        paths(&fixture),
        ["crates/a/src/lib.rs", "crates/a/src/target/kept.rs"]
    );
}

#[test]
fn member_inside_another_member_owns_its_files() {
    let fixture = Fixture::new(&[
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"outer\", \"outer/inner\"]\nresolver = \"3\"\n",
        ),
        ("outer/Cargo.toml", &manifest("outer", "")),
        ("outer/src/lib.rs", ""),
        ("outer/inner/Cargo.toml", &manifest("inner", "")),
        ("outer/inner/src/lib.rs", ""),
    ]);
    let (workspace, sources) = read_all(&fixture);
    let owners: Vec<(String, String)> = sources
        .unwrap()
        .files
        .into_iter()
        .map(|file| (workspace.packages[file.package].name.clone(), file.path))
        .collect();
    assert_eq!(
        owners,
        [
            ("inner".to_string(), "outer/inner/src/lib.rs".to_string()),
            ("outer".to_string(), "outer/src/lib.rs".to_string()),
        ]
    );
}

#[test]
fn every_unreadable_file_of_every_crate_is_reported() {
    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("a", "")),
        ("crates/a/src/lib.rs", ""),
        ("crates/b/Cargo.toml", &manifest("b", "")),
        ("crates/b/src/lib.rs", ""),
    ]);
    fixture.write("crates/b/src/two.rs", b"\xff\xfe");
    fixture.write("crates/b/src/one.rs", b"// \x82\xa0\n");
    fixture.write("crates/a/src/deep/three.rs", b"\x80");
    let Err(SurveyError::Sources(faults)) = read_all(&fixture).1 else {
        panic!("reading must fail");
    };
    assert!(
        faults
            .iter()
            .all(|fault| matches!(fault.reason, SourceReason::NotUtf8) && fault.line.is_none())
    );
    let paths: Vec<&str> = faults.iter().map(|fault| fault.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "crates/a/src/deep/three.rs",
            "crates/b/src/one.rs",
            "crates/b/src/two.rs",
        ]
    );
}

#[test]
fn missing_crate_folder_is_a_fault() {
    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("a", "")),
        ("crates/a/src/lib.rs", ""),
    ]);
    let mut workspace = load(fixture.root()).unwrap();
    workspace.packages[0].dir = workspace.root.join("crates").join("gone");
    let error = read(&workspace).unwrap_err().to_string();
    assert!(
        error.starts_with("crates/gone: cannot read: NotFound"),
        "{error}"
    );
}

#[cfg(unix)]
#[test]
fn symbolic_links_are_not_followed() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("a", "")),
        ("crates/a/src/lib.rs", ""),
        ("shared/linked.rs", ""),
    ]);
    let src = fixture.root().join("crates").join("a").join("src");
    symlink(fixture.root().join("shared"), src.join("folder")).unwrap();
    symlink(
        fixture.root().join("shared").join("linked.rs"),
        src.join("file.rs"),
    )
    .unwrap();
    symlink(&src, src.join("cycle")).unwrap();
    assert_eq!(paths(&fixture), ["crates/a/src/lib.rs"]);
}

#[cfg(target_os = "linux")]
#[test]
fn file_name_that_is_not_unicode_is_still_read() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let fixture = Fixture::new(&[
        ("crates/a/Cargo.toml", &manifest("a", "")),
        ("crates/a/src/lib.rs", ""),
    ]);
    let src = fixture.root().join("crates").join("a").join("src");
    std::fs::write(src.join(OsStr::from_bytes(b"z\xff.rs")), "").unwrap();
    assert_eq!(
        paths(&fixture),
        ["crates/a/src/lib.rs", "crates/a/src/z\u{fffd}.rs"]
    );
}
