//! 翻訳の口（`TranslateSeams`）の兄弟テスト。

use super::*;

/// 素通しは展開も MAKOTO の口も台詞を 1 文字も変えずに返す。
/// 環境変数の綴り・さくらスクリプトのタグ・全角・空文字を混ぜて、どれも手を付けないことを見る。
#[test]
fn passthrough_returns_the_script_unchanged() {
    let seams = TranslateSeams::passthrough();
    for script in [
        "",
        "\\0\\s[0]こんにちは、%username さん。\\e",
        "%(selfname)\\_q%month月\\n[half]%%\\![raise,OnTest]",
        "  前後の空白と\r\n改行\t",
    ] {
        assert_eq!(
            (seams.expand)(script),
            script,
            "展開の素通しは台詞を変えない"
        );
        assert_eq!(
            (seams.makoto)(script, "OnBoot"),
            script,
            "MAKOTO の素通しは台詞を変えない"
        );
    }
}

#[test]
fn passthrough_never_discards_the_backlog() {
    assert!(!(TranslateSeams::passthrough().discard_backlog)());
}
