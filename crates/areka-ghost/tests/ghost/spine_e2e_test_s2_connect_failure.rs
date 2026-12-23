// ===================== S2: 接続失敗シナリオ =====================
//
// 接続失敗: connect が Err→ShioriDown→Unloading{Fault}→全 join（有界）。起動から実 ghost スタック
// （shiori actor→down_tx→down-relay→kanade_tx の実結線一式）を通して駆動する。Tick 注入は一切不要。
// kanade が Fault へ入る入口は 2 つある: ① `KanadeMsg::ShioriDown`（`run_inbox` が受領のたびに step へ即座に
// 投入する横断メッセージ）、② 起動の `Boot` が先に届いたときの最初の要求への答え（接続失敗後の shiori actor は
// 要求に `Handshake` で答える・real.rs `answer_after_connect_failure`）。どちらが先でも種類は
// 「接続できなかった」になる。

use super::*;

use areka_ghost::dispatcher::DispatcherMsg;
use areka_ghost::{
    GhostBootOptions, GhostHandles, GhostParts, ShioriWiring, SystemVarWiring, TickerMode,
    boot_with_kanade_stop,
};
use areka_kanade::{KanadeNotice, KanadeStopCause, KanadeStopped, ShioriFault, ShioriFaultKind};
use areka_parsers::charset::DefaultEncoding;

/// S2: 接続失敗——connect が即 `Err` を返しても `boot()` 自体は成功する
/// （connect 失敗は shiori アクタースレッド**内部**で非同期に起こるため、`boot()`
/// 自身の同期的な返り値には影響しない。`GhostBootError::Mount` のみが `boot` を
/// 失敗させる）。その後、接続の失敗が（`ShioriDown`
/// か、最初の要求への `Handshake` の答えとして）kanade へ届き、
/// kanade は本テストから一切 `Close`/`ForceQuit` を送られることなく自律的に
/// Unloading{Fault}→best-effort Unload→Stopped→StopSelf へ倒れて終了する
/// （`into_parts()` で得た `handles.kanade` を直接 join して確認）。加えて残る全コンポーネント
/// （shiori／dispatcher／両 relay）も有界時間内に後始末されることを確認する。
#[test]
fn s2_connect_failure_drives_autonomous_kanade_termination_and_full_teardown() {
    let temp = write_ghost_fixture("S2TestGhost", "S2TestShell");
    let root = temp.path().to_path_buf();

    let options = GhostBootOptions {
        strict_judges: None,
        ghost_root: root.clone(),
        default_encoding: DefaultEncoding::Utf8,
        shiori: ShioriWiring::Custom(Box::new(|| Err("simulated connect failure".to_string()))),
        parallel_sinks: Vec::new(),
        sinks: vec![
            Box::new(RecordingSink::new()),
            Box::new(RecordingSink::new()),
        ],
        system_vars: SystemVarWiring::Custom(crate::common::test_system_vars()),
        app_profile_dir: None,
        ticker: TickerMode::Disabled,
    };

    // 停止通知の投函端つきで起動する。
    let (stop_tx, stop_rx) = std::sync::mpsc::channel::<KanadeNotice>();
    // boot() 自体は connect の成否と無関係に成功する——connect 失敗は非同期に
    // shiori アクタースレッド内部で起こるため、これは「接続失敗は boot 失敗では
    // ない」ことの重要な、逆に取り違えやすい直接証跡になる。
    let runtime = boot_with_kanade_stop(options, Some(stop_tx)).expect(
        "boot must succeed even though the SHIORI connect will fail asynchronously \
         inside the shiori actor thread — a connect failure is NOT a boot failure",
    );

    let parts = runtime.into_parts();
    let GhostParts {
        dispatcher,
        handles,
        ..
    } = parts;
    let GhostHandles {
        kanade: kanade_handle,
        dispatcher: dispatcher_handle,
        shiori: shiori_handle,
        start_relay: start_relay_handle,
        down_relay: down_relay_handle,
        choice_wake_relay: _,
        ticker: _,
        prop_writes: prop_writes_handle,
        sylphya: _,
    } = handles;

    // ---- 主観測: kanade の自律終了（外部からの Close/ForceQuit を一切送らない）----
    // 接続の失敗が kanade へ届き、kanade 自身の Fault 系列が完走したことの直接証跡
    // ——このテストは kanade へ一度もメッセージを送っていない。
    join_bounded(
        "kanade autonomous termination on connect failure",
        kanade_handle,
    )
    .expect(
        "kanade should autonomously terminate once a genuine connect failure reaches it \
         (ShioriDown or the first request's Handshake answer) — no external shutdown \
         trigger should be necessary",
    );

    // 停止通知は「接続できなかった」の種類と、接続失敗の理由を運ぶ。
    // 理由は届いた入口の `error!` と同じ文言: `Boot` が先（ほぼ常に）なら
    // "shiori handshake failure: simulated connect failure"、`ShioriDown` が先なら
    // "simulated connect failure"。どちらでも接続失敗の理由を含む。
    let stopped = stop_rx
        .recv_timeout(BOUND)
        .expect("kanade should post a stop notice after the connect failure");
    let KanadeNotice::Stopped(KanadeStopped {
        cause: KanadeStopCause::Fault(ShioriFault { kind, reason }),
        handoff: None,
        closing_script: None,
    }) = &stopped
    else {
        panic!("the stop notice must be a Fault, got {stopped:?}");
    };
    assert_eq!(
        *kind,
        ShioriFaultKind::ConnectFailed,
        "the stop notice must carry the connect-failed kind, got {stopped:?}"
    );
    assert!(
        reason.contains("simulated connect failure"),
        "the stop notice must carry the connect failure reason, got {stopped:?}"
    );

    // 接続失敗後の shiori actor は run_shiori_loop に入らず要求に接続の失敗で答えるだけで、
    // kanade が止まるときに送る Close を受けて終わる（real.rs `answer_after_connect_failure`）。
    join_bounded(
        "shiori actor exit after kanade's Close (connect-failure answering loop)",
        shiori_handle,
    )
    .expect("shiori actor should finish once kanade has stopped and sent Close");

    // ---- 副観測: 残る全コンポーネントも有界時間内に後始末される----
    // dispatcher は自身の Sender を保持し自然終了しない（「アクター別の停止経路」表）
    // ため、明示的に Close を送出する。
    let _ = dispatcher.send(DispatcherMsg::Close);
    join_bounded("dispatcher join after Close", dispatcher_handle)
        .expect("dispatcher should terminate after Close");

    // start-relay／down-relay は上流（kanade 自身の start_tx／shiori 自身の down_tx）が
    // 既に drop 済み（kanade・shiori 双方のアクタースレッドが既に終了している）ため、
    // メッセージを送らずとも自然終了する。
    join_bounded("start-relay natural termination", start_relay_handle)
        .expect("start-relay should terminate naturally once kanade's start_tx is dropped");
    join_bounded("down-relay natural termination", down_relay_handle)
        .expect("down-relay should terminate naturally once shiori's down_tx is dropped");
    join_bounded("prop-write-queue natural termination", prop_writes_handle)
        .expect("prop-write-queue should terminate once kanade and dispatcher are gone");
}
