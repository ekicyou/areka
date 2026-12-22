//! 説明書の名前の候補の兄弟テスト。

use super::{README_NAMES, is_markdown_name, readme_candidates};

const NAMES: [&str; 9] = [
    "readme.md",
    "read me.md",
    "readme.markdown",
    "readme.txt",
    "readme.1st",
    "read me.txt",
    "README",
    "お読みください.txt",
    "はじめにお読みください.txt",
];

#[test]
fn key_present_comes_first_and_the_default_names_follow() {
    let candidates = readme_candidates(Some("guide.txt"));
    assert_eq!(candidates[0], "guide.txt");
    assert_eq!(candidates[1..], NAMES);
}

#[test]
fn key_absent_or_empty_returns_default_names_in_order() {
    assert_eq!(README_NAMES, NAMES);
    assert_eq!(readme_candidates(None), NAMES);
    assert_eq!(readme_candidates(Some("")), NAMES);
}

#[test]
fn markdown_name_is_decided_by_the_ending_ignoring_case() {
    for name in ["readme.md", "GUIDE.MD", "a.Markdown", "説明.md"] {
        assert!(is_markdown_name(name), "{name}");
    }
    for name in ["readme.txt", "README", "md", "readme.md.txt", "説明", ""] {
        assert!(!is_markdown_name(name), "{name}");
    }
}
