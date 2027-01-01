//! OS のセッションの終了の受け手 [`on_os_session_end`] のテスト。
//!
//! 受け手は窓の手続きの中で同期に後始末まで済ませるので、偽の SHIORI の土台（`SwitchRig`）で
//! 起こした A に直接呼んで、呼出列（`OnClose` の Ref0＝`system`）・最初の出所・終了の指示・置き場・
//! 起動中の印を見る。未処理の失敗の通知と `run()` の後の後始末は置き場に実行系の無い単位を
//! 入れた素の World で見る（予約と先に指示した失敗の場面は `areka-session` の `session_end_tests.rs`）。

use areka_session::ghost_seats_test_support::seat_for_test;
use areka_session::ghost_seats_test_support::{first_seat, session_for_test};
use std::sync::mpsc;
use std::time::Duration;

use areka_kanade::{KanadeNotice, KanadeStopCause, KanadeStopped, ShioriFaultKind};
use bevy_ecs::prelude::*;
use log_capture_kit::{capture, levels_of};
use temp_path_kit::TempPath;
use wintf::AppExit;

use crate::sample_test_support::switch_rig;
use crate::session_end_body::on_os_session_end;
use crate::{after_run, finish_after_run};
use areka_interface::boot_context::BootContext;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::seat_current::{
    BalloonDecision, BalloonRoute, ConfigInputs, CurrentGhost, GhostDecision, GhostRoute,
};
use areka_session::boot_resolve::{read_session_mark, seed_session_mark};
use areka_session::ghost_session::GhostSession;
use areka_session::ghost_switch_test_support::{FakeShiori, standard_script};
use areka_session::session_end::SessionEnded;
use areka_session::session_end::test_support::{end_session, fault, on_close_ref0};

/// 実行系の無い単位を置き場に持つ素の World（記憶の置き場は `tmp` の下・印＝A を書いておく）。
/// 戻りの送出端から運行の通知を席の受信端へ積める。
fn bare_world(tmp: &TempPath) -> (World, mpsc::Sender<KanadeNotice>) {
    let ghost_dir = tmp.child("ghost").join("A");
    let balloon_dir = tmp.child("balloon").join("b");
    let mut world = World::new();
    world.insert_non_send(AppExit::new());
    let (tx, rx) = mpsc::channel();
    world.insert_resource(BootContext {
        roots: areka_ghost::BasewareRoots::single(tmp.path().to_path_buf()),
        roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
        app_profile_dir: tmp.child("app-profile"),
        helper_dir: tmp.child("helper"),
        argv_session: false,
        modules: areka_interface::boot_context::ModulePolicy::Load,
        startup: CurrentGhost {
            cfg: ConfigInputs {
                ghost_root: ghost_dir.clone(),
                balloon_root: balloon_dir.clone(),
            },
            ghost: GhostDecision {
                route: GhostRoute::Memory,
                dir: ghost_dir.clone(),
                folder: Some("A".to_owned()),
            },
            balloon: BalloonDecision {
                route: BalloonRoute::Default,
                dir: balloon_dir,
                folder: Some("b".to_owned()),
            },
        },
    });
    seat_for_test(&mut world, GhostSession::for_test(None, ghost_dir));
    areka_session::ghost_seats_test_support::seat_notices_for_test(&mut world, rx);
    seed_session_mark(&tmp.child("app-profile"), "A").expect("印を書く");
    (world, tx)
}

fn first_exit(world: &World) -> Option<ExitOrigin> {
    world.get_resource::<FirstExit>().map(|f| f.0.clone())
}

fn slot_empty(world: &World) -> bool {
    first_seat(world).is_some() && session_for_test(world).is_none()
}

/// 定常の A にセッションの終了 → `OnClose`（NOTIFY・Ref0＝`system`）が 1 件・最初の出所は
/// セッションの終了・終了の指示あり・置き場が空・印が消え・済みの印が在る・所要 ms と打ち切りなし
/// （`shiori_cut=false`）の記録が 1 件。上限は負荷で揺れないよう大きく取って引数の入口で渡す。
/// 2 回目（守りの判定）は呼出列が増えず `debug!(os_session_end_again)` 1 件だけ。
#[test]
fn session_end_takes_ghost_down_with_system_close_and_clears_mark() {
    let mut rig = switch_rig(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| standard_script("\\0A\\e"))),
    )]);
    rig.plant_boot_record("A");
    rig.boot("A");
    let app = rig.world.resource::<BootContext>().app_profile_dir.clone();
    seed_session_mark(&app, "A").expect("印を書く");
    let steady = rig.wait_steady();

    let ((), first_events) = capture(|| end_session(&mut rig.world, Duration::from_secs(60)));
    let calls_after_first = rig.calls("A").last().cloned().unwrap_or_default();
    let observed = (
        steady,
        on_close_ref0(&calls_after_first),
        first_exit(&rig.world),
        rig.exit_requested(),
        slot_empty(&rig.world),
        read_session_mark(&app),
        rig.world.contains_resource::<SessionEnded>(),
        levels_of(&first_events, "os_session_end_begin"),
        levels_of(&first_events, "session_mark_cleared"),
        levels_of(&first_events, "os_session_end_done"),
        log_capture_kit::events_named(&first_events, "os_session_end_done")
            .first()
            .map(|e| (e.field("ms").is_some(), e.field("shiori_cut"))),
    );

    let ((), again_events) = capture(|| on_os_session_end(&mut rig.world, Entity::PLACEHOLDER));
    let calls_after_again = rig.calls("A").last().cloned().unwrap_or_default();
    let again = (
        calls_after_again.len() == calls_after_first.len(),
        levels_of(&again_events, "os_session_end_again"),
        levels_of(&again_events, "os_session_end_begin"),
        levels_of(&again_events, "os_session_end_done"),
    );
    let down = rig.shutdown();

    assert_eq!(
        observed,
        (
            true,
            vec!["system".to_owned()],
            Some(ExitOrigin::SessionEnd),
            true,
            true,
            None,
            true,
            vec![tracing::Level::INFO],
            vec![tracing::Level::INFO],
            vec![tracing::Level::INFO],
            Some((true, Some("false"))),
        ),
        "セッションの終了がきれいな終わりにならない（定常・OnClose の Ref0・最初の出所・終了の指示・\
         置き場・印・済みの印・開始・印の消去・所要・(ms, 打ち切り)）: {first_events:?}"
    );
    assert_eq!(
        (again, down),
        ((true, vec![tracing::Level::DEBUG], vec![], vec![]), true),
        "2 回目が無操作でない（呼出列・読み捨ての記録・開始・所要）／置き場が空で降ろせる: {again_events:?}"
    );
}

/// 受け口に未処理の SHIORI の失敗の停止通知が積まれた World → 受け手が先に捌くので最初の出所は
/// 失敗・印が残る・`run()` の後の後始末は告知の場面を組まず、終了コードの材料は失敗（1）。
///
/// # 非空虚性
/// 未処理の通知を捌かずに終了を指示すると最初の出所はセッションの終了になり、印が消え、
/// 終了コードの材料は 0 になる。
#[test]
fn pending_fault_notice_wins_over_session_end() {
    let tmp = TempPath::new("session-end-pending-fault");
    let (mut world, tx) = bare_world(&tmp);
    tx.send(KanadeNotice::Stopped(KanadeStopped {
        cause: KanadeStopCause::Fault(fault(ShioriFaultKind::Disconnected)),
        handoff: None,
        closing_script: None,
    }))
    .expect("停止通知を積める");

    let ((), events) = capture(|| on_os_session_end(&mut world, Entity::PLACEHOLDER));
    let (after, after_events) = capture(|| after_run(&mut world));
    let code_failed = finish_after_run(Ok(()), after.fault, || Ok(())).is_err();

    assert_eq!(
        (
            first_exit(&world),
            read_session_mark(&tmp.child("app-profile")),
            after.scene.is_none(),
            after.mark.is_none(),
            after.seats.is_empty(),
            after.fault,
            code_failed,
            levels_of(&after_events, "session_end_already_handled"),
        ),
        (
            Some(ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault(
                ShioriFaultKind::Disconnected
            )))),
            Some("A".to_owned()),
            true,
            true,
            true,
            true,
            true,
            vec![tracing::Level::INFO],
        ),
        "未処理の失敗がセッションの終了に覆われた（最初の出所・印・告知の場面なし・印の判定なし・\
         置き場・終了コードの材料・終了コード 1・後始末の記録）: {events:?} / {after_events:?}"
    );
}

/// 済みの印が在る後始末: 失敗でない出所なら告知の場面も印の判定も組まず、終了コードは 0。
#[test]
fn after_run_after_session_end_skips_alert_and_mark() {
    let tmp = TempPath::new("session-end-after-run");
    let (mut world, _tx) = bare_world(&tmp);
    on_os_session_end(&mut world, Entity::PLACEHOLDER);

    let (after, events) = capture(|| after_run(&mut world));
    let code_zero = finish_after_run(Ok(()), after.fault, || Ok(())).is_ok();

    assert_eq!(
        (
            after.seats.is_empty(),
            after.scene.is_none(),
            after.mark.is_none(),
            after.fault,
            code_zero,
            levels_of(&events, "session_end_already_handled"),
        ),
        (true, true, true, false, true, vec![tracing::Level::INFO]),
        "セッションの終了の後の後始末が崩れた（置き場・告知・印の判定・終了コードの材料・終了コード 0・記録）: {events:?}"
    );
}
