use super::count;
use crate::modules::test_support::Loaded;

/// クレート `a` の `合計 本番 テスト` と、`接頭辞 ファイル数` の並び。
fn survey(files: &[(&str, &str)]) -> (String, Vec<String>) {
    let loaded = Loaded::single(files);
    let tree = loaded.build().unwrap();
    let found = count(&tree).remove(0);
    let root = found.src_root;
    let counts = format!("{} {} {}", root.total, root.prod, root.test);
    let groups = found.prefix_groups.iter();
    let groups = groups.map(|group| format!("{} {}", group.prefix, group.files));
    (counts, groups.collect())
}

#[test]
fn only_the_files_directly_under_src_are_counted_by_class() {
    let (counts, _) = survey(&[
        (
            "src/lib.rs",
            "mod own; #[cfg(test)] mod own_tests; mod deep;",
        ),
        ("src/own.rs", ""),
        ("src/own_tests.rs", ""),
        ("src/loose.rs", ""),
        ("src/deep/mod.rs", ""),
        ("src/notes.txt", ""),
        ("build.rs", "fn main() {}"),
        ("tests/run.rs", ""),
    ]);

    assert_eq!(counts, "4 3 1");
}

#[test]
fn every_leading_run_of_name_parts_shared_by_two_files_is_a_group() {
    let (_, groups) = survey(&[
        ("src/lib.rs", ""),
        ("src/balloon.rs", ""),
        ("src/balloon_visibility.rs", ""),
        ("src/scope_rect_read.rs", ""),
        ("src/scope_rect_write.rs", ""),
        ("src/scope_point.rs", ""),
        ("src/lone_file.rs", ""),
        ("src/balloonist.rs", ""),
        ("src/other/balloon_deep.rs", ""),
    ]);

    assert_eq!(groups, ["balloon 2", "scope 3", "scope_rect 2"]);
}

#[test]
fn empty_name_parts_make_no_empty_prefix() {
    let (counts, groups) = survey(&[
        ("src/lib.rs", ""),
        ("src/_a.rs", ""),
        ("src/_b.rs", ""),
        ("src/c__d.rs", ""),
        ("src/c__e.rs", ""),
    ]);

    assert_eq!(counts, "5 5 0");
    assert_eq!(groups, ["c 2"]);
}

#[test]
fn a_crate_without_files_under_src_is_zero() {
    let manifest = crate::lib_test_support::manifest("a", "[lib]\npath = \"lib.rs\"\n");
    let loaded = Loaded::new(&[
        ("crates/a/Cargo.toml", manifest.as_str()),
        ("crates/a/lib.rs", ""),
    ]);
    let tree = loaded.build().unwrap();

    let found = count(&tree);

    assert_eq!(found[0].src_root.total, 0);
    assert!(found[0].prefix_groups.is_empty());
}
