use super::test_support::Loaded;
use crate::error::SurveyError;

#[track_caller]
fn assert_faults(files: &[(&str, &str)], expected: &str) {
    match Loaded::single(files).build() {
        Err(error @ SurveyError::Sources(_)) => assert_eq!(error.to_string(), expected),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_module_without_a_file_is_a_fault_even_under_a_test_condition() {
    assert_faults(
        &[(
            "src/lib.rs",
            "mod gone;\n#[cfg(test)]\nmod tests;\n#[path = \"../../../../out.rs\"]\nmod far;",
        )],
        "crates/a/src/lib.rs:1: file not found for module gone\n\
         crates/a/src/lib.rs:3: file not found for module tests\n\
         crates/a/src/lib.rs:5: file not found for module far",
    );
}

#[test]
fn faults_of_every_kind_are_gathered_in_order() {
    assert_faults(
        &[
            ("src/lib.rs", "mod open;\nmod gone;\nmod shared;"),
            ("src/main.rs", "mod shared;"),
            ("src/open.rs", "\nfn f() {"),
            (
                "src/lost.rs",
                "#[cfg_attr(windows, path = \"x.rs\")]\nmod x;",
            ),
            ("src/shared.rs", "mod gone;"),
        ],
        "crates/a/src/lib.rs:2: file not found for module gone\n\
         crates/a/src/lost.rs:1: path inside cfg_attr is not supported\n\
         crates/a/src/open.rs:2: unbalanced brackets\n\
         crates/a/src/shared.rs:1: file not found for module gone",
    );
}

#[test]
fn a_missing_root_file_is_a_fault() {
    let manifest = crate::lib_test_support::manifest(
        "a",
        "[[bin]]\nname = \"tool\"\npath = \"src/tool_main.rs\"\n",
    );
    let loaded = Loaded::new(&[
        ("crates/a/Cargo.toml", &manifest),
        ("crates/a/src/lib.rs", ""),
    ]);
    assert_eq!(
        loaded.build().unwrap_err().to_string(),
        "crates/a/src/tool_main.rs: file not found for module tool"
    );
}
