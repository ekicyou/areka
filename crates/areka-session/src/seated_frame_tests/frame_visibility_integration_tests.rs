// =============================================================================
// フレーム統合の検証のうち、席のゴーストへ届く知らせを見るもの
//
// 実 emo2 fixture ＋ 実 GPU（MTA）で本番の `frame_system` をそのまま駆動する。相順そのものの検証は
// `areka-runtime` の同じ名前のファイルにある。
//
// 時刻はすべて注入（`FrameTime` 資源）で、実時間の待機・スリープ・
// 反復回数のみによる有界化は 1 つも用いない。
// =============================================================================

use crate::ghost_seats_test_support::seat_for_test;
use std::sync::mpsc::{self, Receiver};

use dola::cue::{CueCommand, TalkCue};

use areka_runtime::balloon_visibility::phase::test_support::LINE_TAG;
use areka_runtime::talk_lifecycle::TalkLifecycleSignal;
use log_capture_kit::{CapturedEvent, ExpectField, capture, events_containing};
use sample_ghost_kit::emo2::{emo2_balloon_root, emo2_root};

use areka_emo_present::PresentCommand;
use areka_runtime::frame::gpu_cage_test_support::{
    self, advance_frame, gpu_frame_world, reveal_text,
};
use areka_runtime::frame::test_support::{dress_dpi_windows, spawn_resnap_windows};
use areka_runtime::frame::*;
use areka_runtime::target_map::balloon_target;
use bevy_ecs::world::World;
use dola::cue::ActorKey;
use wintf::ecs::FrameTime;

/// 実 emo2 資産で結線資源を組む。
fn boot_wiring(
    rx: areka_actor::RetainedReceiver<PresentCommand>,
    lifecycle_rx: Receiver<TalkLifecycleSignal>,
) -> RuntimeWiring {
    gpu_cage_test_support::boot_wiring(&emo2_root(), &emo2_balloon_root(), rx, lifecycle_rx)
}

// ---------------------------------------------------------------------------
// ⑷ 見えているバルーンの組をフレームの終わり（提示の後）に kanade へ届ける
// ---------------------------------------------------------------------------
//
// headless の表示層は可視にできないので、照会が「見えている」を読む経路はここ（実 GPU・
// 本番の相順）で踏む。置き場には kanade の送出端だけを持つゴーストを据え、受信端で数える。

/// 置き場に kanade の送出端だけを持つゴーストを据え、その受信端を返す（切替は据え直しで表す）。
fn seat_ghost(world: &mut World) -> mpsc::Receiver<areka_kanade::KanadeMsg> {
    let (tx, rx) = mpsc::channel();
    seat_for_test(
        world,
        crate::ghost_session::GhostSession::for_test(
            Some(tx),
            std::path::PathBuf::from("ghost/test"),
        ),
    );
    rx
}

/// 受信端に溜まったバルーンの組の知らせを `(character_id, balloon_id)` の列で取り出す
/// （それ以外の知らせは失敗）。
fn balloon_reports(rx: &mpsc::Receiver<areka_kanade::KanadeMsg>) -> Vec<Vec<(u32, u32)>> {
    rx.try_iter()
        .map(|msg| match msg {
            areka_kanade::KanadeMsg::ExecutionState(
                areka_kanade::ExecutionStateUpdate::Balloons(bindings),
            ) => bindings
                .iter()
                .map(|b| (b.character_id, b.balloon_id))
                .collect(),
            _ => panic!("バルーンの組の知らせ以外が届いた"),
        })
        .collect()
}

/// 見えたフレームで組が 1 回だけ届き、見えている間は送り直さず、消えたフレームで空の組が届く。
#[test]
fn visible_balloon_is_reported_once_and_its_disappearance_as_an_empty_set() {
    let (_gpu, mut world, _gw) = gpu_frame_world();
    let reports = seat_ghost(&mut world);
    let (present_tx, present_rx) = areka_actor::retained_channel::<PresentCommand>();
    let (_lifecycle_tx, lifecycle_rx) = mpsc::channel::<TalkLifecycleSignal>();
    let mut wiring = boot_wiring(present_rx, lifecycle_rx);
    world.insert_resource(FrameTime(dola::time::testing::at_ms(500)));

    // 装着のフレーム: 何も見えていない＝空の組は「最後に届けた組」と同じなので送らない。
    wiring = advance_frame(&mut world, wiring);
    assert!(
        balloon_reports(&reports).is_empty(),
        "見えていない間は送らない"
    );

    // scope 0 が見えたフレームで 1 回だけ届く（番号は表示層の現サーフェス＝面 0）。
    reveal_text(&wiring, 0, "あい");
    world.insert_resource(FrameTime(dola::time::testing::at_ms(1000)));
    wiring = advance_frame(&mut world, wiring);
    assert_eq!(
        wiring.presenter.target_visible(balloon_target(0)),
        Some(true),
        "前提: scope 0 が実際に見えている"
    );
    assert_eq!(balloon_reports(&reports), vec![vec![(0, 0)]]);

    // 見えたままのフレームでは送り直さない。
    wiring = advance_frame(&mut world, wiring);
    assert!(balloon_reports(&reports).is_empty(), "同じ組は送り直さない");

    // 消えたフレームで空の組が届く。
    present_tx
        .send(PresentCommand::Hide {
            target: balloon_target(0),
            reply: None,
        })
        .expect("受信端は結線資源が保持している");
    wiring = advance_frame(&mut world, wiring);
    assert_eq!(
        wiring.presenter.target_visible(balloon_target(0)),
        Some(false),
        "前提: scope 0 が実際に消えている"
    );
    assert_eq!(balloon_reports(&reports), vec![Vec::new()]);
}

/// 切替で据わる新しい結線状態の台帳は新品で、前のゴーストの組を持ち越さない。
///
/// 持ち越すと、新しいゴーストの最初のフレームで「前の組と違う」として空の組が飛び、
/// 同じ組が見えたフレームでは「前の組と同じ」として知らせが落ちる——その両方を見る。
///
/// 本番の切替と同じく World はそのまま、窓を畳んで開け直す（同じ窓へ装着し直すと前の
/// presenter の子の entity が残る）。
#[test]
fn new_ghost_holdings_start_with_a_fresh_ledger_after_a_switch() {
    let (_gpu, mut world, old_gw) = gpu_frame_world();

    // 前のゴースト: scope 0 が見えて組が届いた状態で降りる。
    let old_reports = seat_ghost(&mut world);
    let (_old_present_tx, old_present_rx) = areka_actor::retained_channel::<PresentCommand>();
    let (_old_lifecycle_tx, old_lifecycle_rx) = mpsc::channel::<TalkLifecycleSignal>();
    let mut old_wiring = boot_wiring(old_present_rx, old_lifecycle_rx);
    world.insert_resource(FrameTime(dola::time::testing::at_ms(1000)));
    old_wiring = advance_frame(&mut world, old_wiring);
    reveal_text(&old_wiring, 0, "あい");
    old_wiring = advance_frame(&mut world, old_wiring);
    assert_eq!(
        balloon_reports(&old_reports),
        vec![vec![(0, 0)]],
        "前提: 前のゴーストは組を届けている"
    );
    drop(old_wiring);

    let _ = areka_runtime::app_exit::close_windows_for_restart(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    let gw = spawn_resnap_windows(&mut world);
    dress_dpi_windows(&mut world, &gw);
    let old_balloon = old_gw.balloon_window(0).expect("balloon 窓がある");
    assert!(
        world.get_entity(old_balloon).is_err() && gw.balloon_window(0) != Some(old_balloon),
        "前提: 前の窓は畳まれ、新しいゴーストは開け直した窓へ据わる"
    );

    // 新しいゴースト: 新しい置き場と新しい結線状態（本番の切替と同じく `RuntimeWiring::new`）。
    let reports = seat_ghost(&mut world);
    let (_present_tx, present_rx) = areka_actor::retained_channel::<PresentCommand>();
    let (_lifecycle_tx, lifecycle_rx) = mpsc::channel::<TalkLifecycleSignal>();
    let mut wiring = boot_wiring(present_rx, lifecycle_rx);

    wiring = advance_frame(&mut world, wiring);
    assert!(
        balloon_reports(&reports).is_empty(),
        "最初のフレームに空の組は飛ばない（前の組を持ち越していない）"
    );

    reveal_text(&wiring, 0, "あい");
    let _wiring = advance_frame(&mut world, wiring);
    assert_eq!(
        balloon_reports(&reports),
        vec![vec![(0, 0)]],
        "前と同じ組でも新しいゴーストへは届く"
    );
    assert!(
        balloon_reports(&old_reports).is_empty(),
        "前のゴーストへは何も届かない"
    );
}

// 箱の結線の通し。本ファイルの檻（GPU の World・runtime の結線・置き場のゴースト）を
// そのまま使うため子に置く。
#[path = "frame_shell_box_integration_tests.rs"]
mod shell_box_integration_tests;

// 受け口から可視性の相までの通し。時間切れの知らせが置き場のゴーストの kanade へ届くまでを、
// 本ファイルの檻をそのまま使って見るため子に置く。
#[path = "frame_balloon_timeout_notice_e2e_tests.rs"]
mod balloon_timeout_notice_e2e_tests;

// 倍率の変わりの相の同じフレームの檻。本ファイルの檻（GPU の World・runtime の結線・
// 置き場のゴースト）をそのまま使うため子に置く。
#[path = "frame_scale_notice_integration_tests.rs"]
mod scale_notice_integration_tests;
