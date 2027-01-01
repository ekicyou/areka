//! examples がシェルの読み込みを自前でやり直していないことの見張り。
//!
//! `assets.rs` は `crates/areka-runtime/src/assets_measure_template_tests.rs` が、配置のファイルは
//! `crates/areka-placement/src/measure_template_tests.rs` が見る。走査器は 3 つのファイルが共に使う
//! `areka_placement::test_support::measure_template` に 1 つだけある。

use areka_placement::test_support::measure_template::{
    SHELL_PARSE, assert_no_blind_spot_literals, code_only,
};
use areka_runtime::crate_source;

/// `load_shell_target` を呼ぶ examples のうち `areka` の `emo-present` と `areka-runtime` の
/// `collision-probe` の 2 本も自前でやり直していない（`areka-placement` の `window-placement` は
/// 配置の片割れが見る）。
///
/// examples は製品と同じ入口で絵を読むことが前提の手元確認の道具であり、ここで自前の解析へ
/// 戻ると、目視で見た絵と製品の絵が静かに別物になる。名前を持ち込むだけの
/// `emo-present.rs`・`collision-probe.rs` は読み込みをしないので対象に含めない。
#[test]
fn the_examples_do_not_parse_the_shell_themselves() {
    let files = [
        (
            "examples/emo-present/setup.rs",
            include_str!("../examples/emo-present/setup.rs"),
        ),
        (
            "examples/collision-probe/setup.rs",
            crate_source!("areka-runtime", "examples/collision-probe/setup.rs"),
        ),
    ];
    for (file, raw) in files {
        assert_no_blind_spot_literals(raw, file);
        let code = code_only(raw);
        assert!(
            !code.contains(SHELL_PARSE),
            "{file} の本文にシェルの解析が戻っている（読み込みの権威は load_shell_target 1 本）"
        );
    }
}
