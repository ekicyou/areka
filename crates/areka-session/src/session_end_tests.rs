//! OS のセッションの終了の受け手 [`on_os_session_end`] のうち、実行系の要らない場面のテスト。
//!
//! 置き場に実行系の無い単位を入れた素の World で、切替の予約・未処理の通知・先に届いた失敗を見る。
//! 偽の SHIORI の土台で起こした A に当てる場面は本体の `session_tests/session_end_tests.rs` が見る。

use crate::ghost_seats_test_support::seat_for_test;
use crate::ghost_seats_test_support::{first_seat, session_for_test};
use areka_placement::seat::SeatMapForTest as _;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use areka_ghost::BasewareRoot;
use areka_kanade::{
    CancelReason, ChangeHandoff, KanadeNotice, KanadeStopCause, KanadeStopped, ShioriFaultKind,
};
use bevy_ecs::prelude::*;
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::AppExit;

use super::test_support::{event_field, fault, levels_of, reservation};
use super::{end_session_from, on_os_session_end};
use crate::body_systems::{BodySystems, NO_BODY};
use crate::boot_resolve::{read_session_mark, seed_session_mark};
use crate::exit_wait::{WorkGate, register_gate};
use crate::ghost_session::GhostSession;
use crate::reload::test_support::boot_context_named;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::switch_in_flight::{SwitchInFlight, SwitchStage};
use areka_kanade::WaitBudget;
use areka_runtime::app_exit::quit_app;

/// 実行系の無い単位を置き場に持つ素の World（記憶の置き場は `tmp` の下・印＝A を書いておく）。
/// 戻りの送出端から運行の通知を席の受信端へ積める。
fn bare_world(tmp: &TempPath) -> (World, mpsc::Sender<KanadeNotice>) {
    let ctx = boot_context_named(
        tmp.path(),
        &BasewareRoot::new(tmp.path().to_path_buf()),
        "A",
        "b",
    );
    let ghost_dir = ctx.startup.ghost.dir.clone();
    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    let (tx, rx) = mpsc::channel();
    seed_session_mark(&ctx.app_profile_dir, "A").expect("印を書く");
    world.insert_resource(ctx);
    seat_for_test(&mut world, GhostSession::for_test(None, ghost_dir));
    crate::ghost_seats_test_support::seat_notices_for_test(&mut world, rx);
    (world, tx)
}

fn first_exit(world: &World) -> Option<ExitOrigin> {
    world.get_resource::<FirstExit>().map(|f| f.0.clone())
}

fn slot_empty(world: &World) -> bool {
    first_seat(world).is_some() && session_for_test(world).is_none()
}

/// 切替の予約が在る World → 予約が消え `info!(ghost_switch_cancelled, reason=session_end)` 1 件・
/// 最初の出所はセッションの終了・印が消える。
#[test]
fn session_end_drops_switch_reservation() {
    let tmp = TempPath::new("session-end-reservation");
    let (mut world, _tx) = bare_world(&tmp);
    world.put_first_seat_map(reservation(SwitchStage::SendOff));

    let ((), events) = capture(|| on_os_session_end(&mut world, Entity::PLACEHOLDER));
    let cancelled_reason = event_field(&events, "ghost_switch_cancelled", "reason");

    assert_eq!(
        (
            world.first_seat_map::<SwitchInFlight>().is_some(),
            levels_of(&events, "ghost_switch_cancelled"),
            cancelled_reason,
            first_exit(&world),
            slot_empty(&world),
            read_session_mark(&tmp.child("profile")),
        ),
        (
            false,
            vec![tracing::Level::INFO],
            Some("session_end".to_owned()),
            Some(ExitOrigin::SessionEnd),
            true,
            None,
        ),
        "予約が下りない（予約・記録・理由・最初の出所・置き場・印）: {events:?}"
    );
}

/// 予約（送り出し）の下で、切替の握手を終えた停止（中身あり）が未処理のまま受け口に在る → 予約を
/// 先に下ろしてから捌くので、停止は予約の無い停止として終了（最初の出所は `KanadeStopped(Quit)`）になり、
/// 切替の経路（降ろす・切替先を起こす）へは入らない。
///
/// # 非空虚性
/// 捌くのを予約を下ろすより先にすると、停止は切替として捌かれ、置き場のゴーストを降ろして
/// 切替先を起こそうとする（`ghost_switch_down_ms` が 1 件・起こす文脈が無いので `ghost_switch_no_context`）。
#[test]
fn pending_switch_stop_is_quit_not_switch() {
    let tmp = TempPath::new("session-end-pending-switch-stop");
    let (mut world, tx) = bare_world(&tmp);
    world.put_first_seat_map(reservation(SwitchStage::SendOff));
    tx.send(KanadeNotice::Stopped(KanadeStopped {
        cause: KanadeStopCause::Quit,
        handoff: Some(ChangeHandoff { script: None }),
        closing_script: None,
    }))
    .expect("停止通知を積める");

    let ((), events) = capture(|| on_os_session_end(&mut world, Entity::PLACEHOLDER));
    let switch_path: Vec<usize> = [
        "ghost_switch_down_ms",
        "ghost_switch_booted",
        "ghost_switch_boot_failed",
        "ghost_switch_no_context",
    ]
    .iter()
    .map(|event| levels_of(&events, event).len())
    .collect();

    assert_eq!(
        (
            first_exit(&world),
            switch_path,
            world.first_seat_map::<SwitchInFlight>().is_some(),
            levels_of(&events, "ghost_quit"),
            slot_empty(&world),
        ),
        (
            Some(ExitOrigin::KanadeStopped(KanadeStopCause::Quit)),
            vec![0, 0, 0, 0],
            false,
            vec![tracing::Level::INFO],
            true,
        ),
        "未処理の切替の停止が切替として捌かれた（最初の出所・切替の経路の記録 [降ろした・起こした・起こせない・文脈なし]・予約・終了の記録・置き場）: {events:?}"
    );
}

/// 予約を下ろした後に届いていた切替の中止の通知は、セッションの終了の中では警告にしない
/// （`debug!`・予約は既にセッションの終了で下ろした）。
#[test]
fn pending_change_cancelled_is_quiet_during_session_end() {
    let tmp = TempPath::new("session-end-pending-cancel");
    let (mut world, tx) = bare_world(&tmp);
    world.put_first_seat_map(reservation(SwitchStage::SendOff));
    tx.send(KanadeNotice::ChangeCancelled {
        reason: CancelReason::CloseRequest,
    })
    .expect("中止の通知を積める");

    let ((), events) = capture(|| on_os_session_end(&mut world, Entity::PLACEHOLDER));

    assert_eq!(
        (
            levels_of(&events, "ghost_switch_cancelled"),
            first_exit(&world),
        ),
        (
            vec![tracing::Level::INFO, tracing::Level::DEBUG],
            Some(ExitOrigin::SessionEnd),
        ),
        "中止の通知の記録（予約を下ろした info・遅れた中止の debug）・最初の出所: {events:?}"
    );
}

/// 先に SHIORI の失敗で終了を指示した World → 最初の出所は失敗のまま・印が残る（`Keep("fault")`）。
#[test]
fn session_end_after_fault_exit_keeps_mark() {
    let tmp = TempPath::new("session-end-after-fault");
    let (mut world, _tx) = bare_world(&tmp);
    let fault_origin =
        ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault(ShioriFaultKind::Disconnected)));
    quit_app(&mut world, fault_origin.clone());

    let ((), events) = capture(|| on_os_session_end(&mut world, Entity::PLACEHOLDER));
    let kept_reason = event_field(&events, "session_mark_kept", "reason");

    assert_eq!(
        (
            first_exit(&world),
            slot_empty(&world),
            read_session_mark(&tmp.child("profile")),
            kept_reason,
            levels_of(&events, "os_session_end_done"),
        ),
        (
            Some(fault_origin),
            true,
            Some("A".to_owned()),
            Some("fault".to_owned()),
            vec![tracing::Level::INFO],
        ),
        "失敗が先の終了で印が消えた（最初の出所・置き場・印・残す理由・所要）: {events:?}"
    );
}

thread_local! {
    static STOP_CALLS: std::cell::RefCell<Vec<(Instant, Duration, Duration)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// 呼ばれた予算と、本番の窓口と同じ数え方の残りを記録し、記録の並びに印を 1 件出す偽の組。
const STOP_RECORDING: BodySystems = BodySystems {
    stop_reactor: |_, budget| {
        let remaining = budget.limit.saturating_sub(budget.started.elapsed());
        STOP_CALLS.with(|calls| {
            calls
                .borrow_mut()
                .push((budget.started, budget.limit, remaining))
        });
        tracing::info!(event = "fake_stop_reactor");
    },
    ..NO_BODY
};

/// 書いている最中の背景の仕事 1 本と偽の組を据えて `budget` で後始末を通し、呼ばれた予算と記録の名前の並びを返す。
fn end_with_writing_work(budget: WaitBudget) -> (Vec<(Instant, Duration, Duration)>, Vec<String>) {
    let tmp = TempPath::new("session-end-stop-reactor");
    let (mut world, _tx) = bare_world(&tmp);
    world.insert_resource(STOP_RECORDING);
    let gate = Arc::new(WorkGate::default());
    register_gate(&mut world, "test-work", gate.clone(), |_| {});
    assert!(gate.enter_write());
    STOP_CALLS.with(|calls| calls.borrow_mut().clear());

    let ((), events) = capture(|| end_session_from(&mut world, budget));
    let names = events
        .iter()
        .filter_map(|e| e.field_str("event").map(str::to_owned))
        .collect();
    (STOP_CALLS.with(|calls| calls.take()), names)
}

fn position(names: &[String], event: &str) -> usize {
    names
        .iter()
        .position(|n| n == event)
        .unwrap_or_else(|| panic!("{event} が無い: {names:?}"))
}

/// 土台を止める口は背景の書き込みの待ちの後・所要の記録の前に、同じ予算で 1 回呼ばれる。
#[test]
fn session_end_stops_reactor_once_after_background_wait_with_same_budget() {
    let budget = WaitBudget {
        started: Instant::now(),
        limit: Duration::from_millis(200),
    };
    let (calls, names) = end_with_writing_work(budget);

    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!((calls[0].0, calls[0].1), (budget.started, budget.limit));
    let stopped = position(&names, "fake_stop_reactor");
    assert!(position(&names, "exit_wait_timeout") < stopped, "{names:?}");
    assert!(
        stopped < position(&names, "os_session_end_done"),
        "{names:?}"
    );
}

/// 予算を使い切った後でも止める口は呼ばれ、待つ残りは 0（後始末の全体が上限を越えない）。
#[test]
fn session_end_stops_reactor_even_after_budget_is_spent() {
    let limit = Duration::from_secs(3);
    let budget = WaitBudget {
        started: Instant::now() - limit,
        limit,
    };
    let (calls, _) = end_with_writing_work(budget);

    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!((calls[0].0, calls[0].1), (budget.started, budget.limit));
    assert_eq!(calls[0].2, Duration::ZERO);
}
