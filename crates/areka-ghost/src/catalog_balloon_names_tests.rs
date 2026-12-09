//! バルーンの descript の名前の値（`balloon_descript_names`）のテスト。
//!
//! 一時フォルダは `TempPath::under_target`（ワークツリーの `target\test-roots\` の下）。

use super::test_support::put;
use super::*;
use temp_path_kit::TempPath;

fn names_of(label: &str, body: &str) -> BalloonDescriptNames {
    let tmp = TempPath::under_target(label);
    put(&tmp.path().join("descript.txt"), body.as_bytes());
    balloon_descript_names(tmp.path())
}

/// 5 つの鍵が取れ、前後の空白は落ちる。
#[test]
fn five_keys_are_read_and_trimmed() {
    let got = names_of(
        "balloon-names-five",
        "charset,UTF-8\nname,  海辺  \ncraftman,a\ncraftmanw,あ\ncraftmanurl,http://x/\nhomeurl, http://y/ \n",
    );
    assert_eq!(got.name.as_deref(), Some("海辺"));
    assert_eq!(got.craftman.as_deref(), Some("a"));
    assert_eq!(got.craftmanw.as_deref(), Some("あ"));
    assert_eq!(got.craftmanurl.as_deref(), Some("http://x/"));
    assert_eq!(got.homeurl.as_deref(), Some("http://y/"));
}

/// 無い鍵と空の値は None。
#[test]
fn missing_and_empty_keys_are_none() {
    let got = names_of(
        "balloon-names-missing",
        "charset,UTF-8\nname,x\ncraftman,   \n",
    );
    assert_eq!(got.name.as_deref(), Some("x"));
    assert_eq!(got.craftman, None);
    assert_eq!(got.craftmanw, None);
    assert_eq!(got.craftmanurl, None);
    assert_eq!(got.homeurl, None);
}

/// 鍵の大小は区別しない。
#[test]
fn keys_are_case_insensitive() {
    let got = names_of(
        "balloon-names-case",
        "charset,UTF-8\nName,x\nCRAFTMANW,y\nHomeURL,z\n",
    );
    assert_eq!(got.name.as_deref(), Some("x"));
    assert_eq!(got.craftmanw.as_deref(), Some("y"));
    assert_eq!(got.homeurl.as_deref(), Some("z"));
}

/// 読めないファイル（descript.txt がフォルダ）は 5 つとも None。
#[test]
fn unreadable_descript_yields_all_none() {
    let tmp = TempPath::under_target("balloon-names-unreadable");
    std::fs::create_dir_all(tmp.path().join("descript.txt")).expect("フォルダ作成");
    assert_eq!(
        balloon_descript_names(tmp.path()),
        BalloonDescriptNames::default()
    );
}
