//! タグ入口の結線の字面（受け渡し口・入口の登録・受け渡し構造）の決定論テスト。
//!
//! 配線の欠けは挙動に現れにくいので、削っても挙動に現れない所を名指しで塞ぐ。
//! 字面の走査は説明文を落とした本文へ当てる。素の全文には本ファイルと相手ファイルの説明の語も入り、検査が恒真になる。
//! `the_boot_wires_the_channel_the_sink_and_the_handoff` が読む `areka-runtime` の `src/lib.rs` の対照は、`areka-runtime` の `zorder_wiring_tests.rs` の `the_frame_system_is_ordered_before_the_chain_apply` の末尾にある。
//!
//! 設定の値を `main` から結線へ運ぶ行の字面は、`areka` の `main_zorder_wiring_tests.rs` にある。
//! 到達性・相順と相の呼出・基底を据える順は、`areka-runtime` の `zorder_wiring_tests.rs` にある。

use areka_runtime::crate_source;
use areka_runtime::source_text_test_support::{code_only, squeeze};

/// 受け渡し口・入口の登録・受け渡し構造への引き渡しが、本番の結線に在る。
///
/// 受け口と入口の登録は実行系の側の起動（`runtime_boot.rs`）にあるので、そこは
/// `runtime_boot.rs` の字面で押さえる（窓の側の送出端は束で渡る）。
#[test]
fn the_boot_wires_the_channel_the_sink_and_the_handoff() {
    let raw = crate_source!("areka-runtime", "src/lib.rs");
    let code = code_only(raw);
    let squeezed = squeeze(&code);
    let runtime_squeezed = squeeze(&code_only(include_str!("runtime_boot.rs")));

    assert!(
        squeezed.contains(
            "let (zorder_tx, zorder_rx) = std::sync::mpsc::channel::<ZOrderDirective>();"
        ),
        "指令の受け渡し口（チャネル 1 組）が本文に無い: {squeezed}"
    );
    assert!(
        squeezed.contains("zorder_tx, window_state_tx, scope_tx, };"),
        "送出端が受け口の送出端の束（CueSinkSources）へ渡されていない"
    );
    assert!(
        runtime_squeezed.contains(
            "vec![ Box::new(ScopeCueSink::new(scope_tx)), Box::new(ScopeGate::new(surface)), Box::new(ScopeGate::new(text)), Box::new(MoveCueSink::new(move_tx, clock.clone())), Box::new(BalloonLifecycleSink::new(lifecycle_tx, clock)), Box::new(ZOrderCueSink::new(zorder_tx)), Box::new(ReadmeCueSink::new(readme_tx)), Box::new(NoUserBreakCueSink::new(no_user_break_tx)), Box::new(ChangeCueSink::new(change_tx)), Box::new(SwitchCueSink::new(switch_tx)), Box::new(ReloadCueSink::new(reload_tx)), Box::new(WindowStateCueSink::new(window_state_tx)), Box::new(CallCueSink::new(call_tx)), Box::new(BalloonFaceCueSink::new(balloon_props)), Box::new(OtherGhostCueSink::new(other_ghost_tx)), ]; if let Some(registered) = world.get_resource::<ScriptCueSinks>() { sinks.extend(registered.for_boot(boot)); }"
        ),
        "入口の登録（配送の sinks）が名指しの受け口＋包んだ seriko と文字＋move と lifecycle の 2 本＋重なりの受け口＋説明書の受け口＋中断を禁じる旗の受け口＋切替の受け口＋シェル・バルーンの切替の受け口＋読み直しの受け口＋常に手前の受け口＋呼び出しの受け口＋バルーンの面の受け口＋他のゴーストとの線の受け口＋登録された受け口の複製の形になっていない"
    );
    assert!(
        squeezed.contains(
            "RuntimeWiring::new( presenter, rx, move_rx, lifecycle_rx, zorder_rx, runtime,"
        ),
        "受信端が受け渡し構造（RuntimeWiring::new）へ渡されていない＝取り出しの相が読む先が無い"
    );
}
