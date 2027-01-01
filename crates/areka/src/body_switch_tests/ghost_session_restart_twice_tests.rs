//! 本体の系を登録した World で、同じプロセスの中でゴーストを 2 度起こす決定論テスト。

use areka_input::user_break::UserBreakWiring;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use areka_kanade::CloseReason;
use areka_placement::seat::SeatMapForTest;
use areka_placement::spawn::GhostWindowMarker;
use areka_runtime::app_exit;
use areka_runtime::spine::{Progress, ScriptedShioriHandle, run_bounded_watching};
use areka_session::ghost_session::*;
use areka_session::readme::ReadmeWiring;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use sample_ghost_kit::SampleRoot;
use sample_ghost_kit::emo2::{acquire_emo2, emo2_balloon};
use wintf::AppExit;

use super::ghost_session_switch_tests::{notice_rx_live, scripted_inputs, systems_lens};
use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use crate::menu::{Frame, MenuWiring};

/// 1 周分の結線（argv で決まった体の決定を合成する）。
pub(super) fn boot_round(
    world: &mut World,
    sample: &SampleRoot,
) -> (GhostSession, ScriptedShioriHandle) {
    let descript = StartupDescriptValues {
        scopes: vec![0, 1],
        author_dpi: areka_placement::AuthorDpi::DEFAULT,
        zorder_raw: None,
        default_surfaces: areka_placement::DefaultSurfaces::builtin(),
    };
    let ghost = GhostDecision {
        route: GhostRoute::Argv,
        dir: sample.folder().to_path_buf(),
        folder: None,
    };
    let balloon = BalloonDecision {
        route: BalloonRoute::Argv,
        dir: emo2_balloon(sample),
        folder: None,
    };
    let (inputs, handle) = scripted_inputs(sample);
    let session = boot_ghost(world, inputs, &descript, &ghost, &balloon);
    areka_runtime::layer_notice_drain::drain_layer_notices(world);
    (session, handle)
}

/// 降ろすのを有界に行う（seriko の join を含む）。偽の SHIORI の呼び出し（OnClose・Unload）の数を進みの
/// 目印にして待ち、30 秒進まなければ［止まった］で赤（spine の shutdown_bounded と同じ形）。
pub(super) fn shutdown_bounded(what: &str, session: GhostSession, shiori: &ScriptedShioriHandle) {
    let calls = || shiori.call_count();
    let (session, _wiring) = session.into_sendable_for_test();
    run_bounded_watching(what, Progress::Count(&calls), move || {
        session
            .into_inner()
            .shutdown(CloseReason::User { scope: 0 })
            .expect("降ろすのは成功する");
    });
}

/// 同じプロセスで 2 周する。
///
/// 1 周目を降ろして全窓を閉じ、2 周目を結線した後に、⑴ 系が二重に登録されていない
/// ⑵ 状態が 2 周目のものへ載せ替わっている（説明書の経路が 2 周目の根の下・メニューが 15 枠で、
/// 2 周目の登記が置き換えを 1 件も残さない・2 周目の知らせの受信端と中断の旗の受信端が生きた送出端につながっている）
/// ⑶ 終了が指示されていない、を確かめる。判定は集めてから 1 回。
#[test]
fn boots_twice_in_one_process_without_double_registration() {
    // SAFETY: 資産の焼き込み（WIC）に要る COM 初期化（既初期化の S_FALSE 等は無視）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_non_send(AppExit::new());
    world.spawn(GhostWindowMarker {
        seat: areka_placement::seat::GhostSeatId::FIRST,
    });
    world.spawn(GhostWindowMarker {
        seat: areka_placement::seat::GhostSeatId::FIRST,
    });

    register_systems(&mut world);
    crate::body_register::register_body(&mut world);
    let lens_before = systems_lens(&world);

    // ── 1 周目 ──
    let sample1 = acquire_emo2();
    let (session1, shiori1) = boot_round(&mut world, &sample1);
    areka_session::readme::bind_pending_readme(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    let round1_readme_under_root1 = world
        .first_seat_map::<ReadmeWiring>()
        .is_some_and(|w| w.path().starts_with(sample1.folder()));
    crate::menu::bind_pending_menu(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    let round1_frames = world
        .first_seat_map::<MenuWiring>()
        .map(|w| w.registry.registered_frames());
    shutdown_bounded("1 周目を降ろす", session1, &shiori1);
    let closed =
        app_exit::close_windows_for_restart(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    let closed_count = closed.closed();

    // ── 2 周目（新しい台本・新しい複製） ──
    let sample2 = acquire_emo2();
    let ((session2, shiori2), round2_events) = capture(|| boot_round(&mut world, &sample2));
    let round2_replaced =
        log_capture_kit::events_named(&round2_events, "menu_registration_replaced").len();
    // 起動は席を据える前に走るので、入力の結線は席を据えるまで預かりに在る。
    areka_input::seat_route::bind_pending_input(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    crate::menu::bind_pending_menu(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    areka_session::readme::bind_pending_readme(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );

    // ── 判定（集めてから 1 回） ──
    let readme = world
        .first_seat_map::<ReadmeWiring>()
        .map(|w| w.path().to_path_buf());
    let frames = world
        .first_seat_map::<MenuWiring>()
        .map(|w| w.registry.registered_frames());
    let kanade_stop_live = notice_rx_live(&session2.seated);
    let user_break_live = world
        .first_seat_map_mut::<UserBreakWiring>()
        .is_some_and(|w| w.flag_source_connected());
    let exit_requested = world.non_send::<AppExit>().is_requested();
    let actual = (
        round1_readme_under_root1,
        round1_frames,
        systems_lens(&world),
        readme
            .as_deref()
            .is_some_and(|p| p.starts_with(sample2.folder())),
        frames,
        round2_replaced,
        kanade_stop_live,
        user_break_live,
        exit_requested,
    );

    // ── 後片付け（有界） ──
    shutdown_bounded("2 周目を降ろす", session2, &shiori2);
    let _ =
        app_exit::close_windows_for_restart(&mut world, areka_placement::seat::GhostSeatId::FIRST);

    assert_eq!(
        actual,
        (
            true,
            Some(vec![
                Frame::Ghost,
                Frame::CallGhost,
                Frame::GhostSwap,
                Frame::Shell,
                Frame::Balloon,
                Frame::ResetPosition,
                Frame::ResetBalloonPosition,
                Frame::Update,
                Frame::Install,
                Frame::RootAdd,
                Frame::RootFront,
                Frame::RootRemove,
                Frame::OsNotification,
                Frame::StartMenu,
                Frame::Settings,
                Frame::Info,
                Frame::Close,
                Frame::CloseAll
            ]),
            lens_before,
            true,
            Some(vec![
                Frame::Ghost,
                Frame::CallGhost,
                Frame::GhostSwap,
                Frame::Shell,
                Frame::Balloon,
                Frame::ResetPosition,
                Frame::ResetBalloonPosition,
                Frame::Update,
                Frame::Install,
                Frame::RootAdd,
                Frame::RootFront,
                Frame::RootRemove,
                Frame::OsNotification,
                Frame::StartMenu,
                Frame::Settings,
                Frame::Info,
                Frame::Close,
                Frame::CloseAll
            ]),
            0,
            true,
            true,
            false,
        ),
        "2 周目が 1 周目と同じ姿で起きていない（1 周目の説明書が 1 周目の根の下・1 周目の登記の一覧・\
         系の数 [Input, Update, FrameFinalize]・説明書が \
         2 周目の根の下・登記の一覧・2 周目の登記が置き換えを 1 件も残さない・停止通知の受け口が生きている・中断の旗が生きている・終了の指示）: \
         readme={readme:?} root1={:?} root2={:?} closed={closed_count}",
        sample1.folder(),
        sample2.folder(),
    );
}
