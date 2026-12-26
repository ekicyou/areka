//! 判定 → 読み取りだけの旗 → 置き場の確かめ → ログのファイル、の並びを `main.rs` の本文で固定する。

use areka_runtime::source_text_test_support::{code_only, index_of};

#[test]
fn main_judges_then_checks_the_user_root_before_opening_the_log_file() {
    let code = code_only(include_str!("main.rs"));
    let at: Vec<usize> = [
        "package::run()",
        // 綴りを割る（`engage` の呼び手を本文で数える別の試験が、この行を呼び出しに数えないように）。
        concat!("readonly::eng", "age("),
        "write_failure::check_user_root()",
        "log_file::start()",
    ]
    .into_iter()
    .map(|call| {
        assert_eq!(code.matches(call).count(), 1, "{call} の呼び出しは 1 回");
        index_of(&code, call)
    })
    .collect();
    assert!(at.is_sorted(), "main.rs の並びが違う: {at:?}");
}

/// 守りを読む最初のゴーストより前に、入れ先を守るかを World に据える。
#[test]
fn main_puts_the_install_guard_in_the_world_once_before_the_first_ghost() {
    let code = code_only(include_str!("main.rs"));
    let install = "package::install(";
    assert_eq!(code.matches(install).count(), 1, "据えるのは 1 回");
    assert!(index_of(&code, install) < index_of(&code, "= boot_first_ghost("));
}
