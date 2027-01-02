//! shell 設定の値（`seriko.zorder`）を起動の段まで運ぶ経路の字面の決定論テスト。
//!
//! 途中の 1 行を落としても「設定を書いていないゴースト」と同じ挙動になるので、字面を押さえる。
//! 据えた値が実際に効くことは `areka-runtime` の `frame/zorder_descript_tests.rs` が挙動で受け持つ。
//!
//! 字面の走査は説明文を落とした本文へ当てる。素の全文には本ファイルと相手ファイルの
//! 説明の語も入り、検査が恒真になる（末尾に両方向の対照がある）。
//!
//! 受け渡し口と入口の登録の字面は、`areka-session` の `runtime_boot_zorder_wiring_tests.rs` にある。

use areka_runtime::crate_source;
use areka_runtime::source_text_test_support::{code_only, squeeze};

/// 起動窓の準備が読んだ `seriko.zorder` の生の値が、`main` の 1 本道で結線へ渡る。
///
/// 落としても挙動が変わらないので、運ぶ側の字面をここが唯一押さえる。
#[test]
fn the_entry_point_carries_the_shell_setting_into_the_wiring() {
    // 窓を作る側（重なりの生の値の写し）と結線へ渡す行は `ghost_session.rs`、その戻りを受けて
    // ゴーストごとの結線へ運ぶ行は `fn main`（`main.rs`）に在る。
    let session_raw = crate_source!("areka-session", "src/ghost_session.rs");
    let session_code = code_only(session_raw);
    let session = squeeze(&session_code);
    let main_raw = include_str!("main.rs");
    let squeezed = squeeze(&code_only(main_raw));

    assert!(
        session.contains("let zorder_raw = prepared.zorder_raw.clone();"),
        "準備の結果から重なりの生の値を取り出す行が本文に無い"
    );
    assert!(
        squeezed.contains(
            "let prepared = ghost_session::prepare_ghost_windows(app.world().borrow_mut().world_mut(), &cfg); let prepared = match prepared {"
        ),
        "起動窓の戻り値から重なりの生の値を受け取る行が本文に無い"
    );
    assert!(
        squeezed.contains(
            "&prepared.descript, &ghost_decision, &balloon_decision, ) .inspect_err(|_| hold.let_go()) .map_err(write_failure::stop_boot)?;"
        ),
        "起動窓の戻り値がゴーストごとの結線（boot_ghost）へ渡されていない: {squeezed}"
    );
    assert!(
        session.contains("prepared.finish(descript.zorder_raw.as_deref())"),
        "重なりの生の値が結線（finish）へ渡されていない＝設定が台帳へ届かない: {session}"
    );

    // 対照——落とし過ぎ／落とし漏れが無いこと。
    assert!(
        session_code.contains("pub fn prepare_ghost_windows("),
        "説明文を落とす処理が本文まで落としている"
    );
    assert!(
        !session_code.contains("起動窓の準備が descript から**1 度だけ**読み取った値"),
        "説明文が落ちていない（走査が恒真になっている）"
    );
    assert!(
        session_raw.contains("起動窓の準備が descript から**1 度だけ**読み取った値"),
        "対照の前提が崩れている（素の全文に説明文が無い）"
    );
}
