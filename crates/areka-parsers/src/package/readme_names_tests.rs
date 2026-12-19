//! 説明書の名前の候補の兄弟テスト。

use super::{README_NAMES, readme_candidates};

#[test]
fn key_present_returns_only_the_key() {
    assert_eq!(readme_candidates(Some("guide.txt")), vec!["guide.txt"]);
}

#[test]
fn key_absent_returns_default_names_in_order() {
    assert_eq!(readme_candidates(None), vec!["readme.txt", "readme.md"]);
    assert_eq!(README_NAMES, ["readme.txt", "readme.md"]);
}
