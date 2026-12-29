//! 起こし直しの単位（`ghost_session`）の決定論テスト。

use areka_placement::seat::SeatMapForTest;
use areka_placement::seat_windows::SeatStateForTest as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::bindings::{COINIT_MULTITHREADED, CoInitializeEx};
use areka_kanade::CloseReason;
use sample_ghost_kit::SampleRoot;
use wintf::AppExit;
use wintf::ecs::Input;

use super::ghost_session_switch_tests::{
    emo2_balloon, notice_rx_live, scripted_inputs, systems_lens,
};
use crate::menu::{Frame, MenuWiring};
use crate::sample_test_support::acquire_emo2;
use areka_input::user_break::UserBreakWiring;
use areka_interface::seat_current::BalloonDecision;
use areka_interface::seat_current::ConfigInputs;
use areka_interface::seat_current::GhostDecision;
use areka_interface::seat_current::{BalloonRoute, GhostRoute};
use areka_placement::spawn::GhostWindowMarker;
use areka_runtime::spine::{Progress, ScriptedShioriHandle, run_bounded_watching, wait_until};
use areka_session::app_exit;
use areka_session::ghost_session::*;
use areka_session::readme::ReadmeWiring;
use bevy_ecs::schedule::Schedules;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use wintf::ecs::widget::bitmap_source::CommandSender;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

/// 作業プール（`WintfTaskPool`）の無い素の World では、窓を作る関数は配置の準備に入らず
/// `TaskPoolMissing` で失敗し、`task_pool_missing` を error で残す。閉じた証を受ける `reopen_ghost_windows` も
/// 同じ関数へ委譲するので同じ失敗になる。
///
/// ゴーストの根は実在しない経路にしてある——有無の確認が準備より後ろへずれると
/// `Placement` の失敗が返って赤になる（「最初に確かめる」順序もここで固定する）。
/// 判定は集めてから 1 回（面ごとに止めると赤が 1 面しか見えない）。
#[test]
fn prepare_ghost_windows_without_task_pool_fails_before_preparing() {
    let mut world = World::new();
    let cfg = ConfigInputs {
        ghost_root: std::path::PathBuf::from("ghost_session_restart_tests/無い/ghost"),
        balloon_root: std::path::PathBuf::from("ghost_session_restart_tests/無い/balloon"),
    };

    let ((opened, reopened), events) = capture(|| {
        let opened = prepare_ghost_windows(&mut world, &cfg);
        let closed = app_exit::close_windows_for_restart(
            &mut world,
            areka_placement::seat::GhostSeatId::FIRST,
        );
        let reopened = reopen_ghost_windows(&mut world, &cfg, closed, None);
        (opened, reopened)
    });

    let missing = super::levels_of(&events, "task_pool_missing");
    assert_eq!(
        (
            matches!(opened, Err(OpenWindowsError::TaskPoolMissing)),
            matches!(reopened, Err(OpenWindowsError::TaskPoolMissing)),
            missing,
        ),
        (true, true, vec![tracing::Level::ERROR; 2]),
        "作業プールの欠落を最初に確かめて失敗していない: opened={:?} reopened={:?} events={events:?}",
        opened.as_ref().err(),
        reopened.as_ref().err(),
    );
}

/// 作業プールの閉包を回す `Input` 段を、`done` が真になるまで回す。
/// 閉包は作業プールの別スレッドから届くので、届くまで待つ。打ち切りは進みの目印（`Input` 段に届いた
/// 閉包の数・[`drain_counting`] が数える）で
/// 決め、相手が 30 秒進まなければ［止まった］。打ち切ったら、呼び出しの場所を添えた文言を標準エラーへ
/// 1 行出して `false`。
#[track_caller]
fn run_input_until(world: &mut World, done: impl Fn(&mut World) -> bool) -> bool {
    let at = std::panic::Location::caller();
    let arrived = Arc::clone(
        &world
            .get_resource_or_insert_with(ArrivedCommands::default)
            .0,
    );
    let mark = || arrived.load(Ordering::SeqCst);
    wait_until(
        &format!("{}:{}", at.file(), at.line()),
        Progress::Count(&mark),
        || {
            world.run_schedule(Input);
            done(world)
        },
    )
    .inspect_err(|failure| eprintln!("{failure}"))
    .is_ok()
}

/// `Input` 段に届いた作業プールの閉包の数（[`run_input_until`] の進みの目印）。
#[derive(bevy_ecs::resource::Resource, Default)]
struct ArrivedCommands(Arc<AtomicU64>);

/// 本番の `drain_task_pool_commands` と同じく届いた閉包を全部当て、その数を [`ArrivedCommands`] に足す。
fn drain_counting(world: &mut World) {
    let commands = world
        .get_resource::<WintfTaskPool>()
        .map(WintfTaskPool::drain_commands)
        .unwrap_or_default();
    world
        .get_resource_or_insert_with(ArrivedCommands::default)
        .0
        .fetch_add(commands.len() as u64, Ordering::SeqCst);
    for cmd in commands {
        cmd(world);
    }
}

fn ghost_window_count(world: &mut World) -> usize {
    world
        .query_filtered::<(), bevy_ecs::query::With<GhostWindowMarker>>()
        .iter(world)
        .count()
}

/// 作業プールの閉包が届いたことの目印（準備だけで窓が生えないことの対照）。
#[derive(bevy_ecs::resource::Resource)]
struct SentinelArrived;

/// 窓を作る手順は「準備」と「投函」に分かれる。
///
/// 準備（[`prepare_ghost_windows`]）だけでは窓は 1 枚も生えない——準備の後に作業プールへ
/// 投げた目印の閉包が `Input` 段で届いても、窓は 0 枚のまま。投函
/// （[`commit_ghost_windows`]）の後、次の `Input` 段で窓が生える（emo2 はスコープ 2 つ＝
/// キャラ窓とバルーン窓で 4 枚）。
/// 判定は集めてから 1 回。
#[test]
fn prepare_spawns_no_window_until_commit() {
    // SAFETY: 資産の採寸（WIC）に要る COM 初期化（既初期化の S_FALSE 等は無視）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let sample = acquire_emo2();
    let cfg = ConfigInputs {
        ghost_root: sample.folder().to_path_buf(),
        balloon_root: emo2_balloon(&sample),
    };
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_resource(WintfTaskPool::with_threads(1));
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, drain_counting);

    let prepared = prepare_ghost_windows(&mut world, &cfg).expect("emo2 の窓の準備は通る");
    world
        .resource::<WintfTaskPool>()
        .spawn(|tx: CommandSender| async move {
            let _ = tx.send(Box::new(|world: &mut World| {
                world.insert_resource(SentinelArrived);
            }));
        });
    let sentinel_arrived =
        run_input_until(&mut world, |w| w.contains_resource::<SentinelArrived>());
    let after_prepare = ghost_window_count(&mut world);

    {
        let seat = areka_placement::test_support::ensure_first_seat(&mut world);
        commit_ghost_windows(&mut world, prepared, seat)
    };
    let spawned = run_input_until(&mut world, |w| ghost_window_count(w) > 0);
    let after_commit = ghost_window_count(&mut world);

    assert_eq!(
        (sentinel_arrived, after_prepare, spawned, after_commit),
        (true, 0, true, 4),
        "準備だけで窓が生えた／投函の後に窓が生えない（目印が届いた・準備後の窓の数・\
         投函後に生えた・投函後の窓の数）"
    );
}

/// 投函した窓の閉包が `Input` 段に着く前に席の窓を閉じたら、着いた閉包は窓を 1 枚も作らない
/// （切替先の非同期の失敗が窓の生成より先に届き既定へ戻す形＝壊れた切替先の窓が孤児として
/// 生えない）。閉包が着いたことを着いた数で確かめてから数える。
#[test]
fn close_before_commit_arrives_spawns_no_window() {
    // SAFETY: 資産の採寸（WIC）に要る COM 初期化（既初期化の S_FALSE 等は無視）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let sample = acquire_emo2();
    let cfg = ConfigInputs {
        ghost_root: sample.folder().to_path_buf(),
        balloon_root: emo2_balloon(&sample),
    };
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_resource(WintfTaskPool::new());
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, drain_counting);

    let prepared = prepare_ghost_windows(&mut world, &cfg).expect("emo2 の窓の準備は通る");
    let seat = areka_placement::test_support::ensure_first_seat(&mut world);
    commit_ghost_windows(&mut world, prepared, seat);
    let _closed = app_exit::close_windows_for_restart(&mut world, seat);
    let arrived = run_input_until(&mut world, |w| {
        w.get_resource::<ArrivedCommands>()
            .is_some_and(|n| n.0.load(Ordering::SeqCst) >= 1)
    });

    assert_eq!(
        (arrived, ghost_window_count(&mut world)),
        (true, 0),
        "(閉包が着いた・窓の数): 閉じたあとに着いた閉包が窓を作った"
    );
}

/// 窓を作る閉包は、World にもうあるモニタの写し（席をまたいで 1 つ・毎フレームの同期が新しくする）を
/// 準備の時点の写しで上書きしない。
#[test]
fn the_window_closure_keeps_the_monitor_tables_already_in_the_world() {
    use areka_placement::follow::{MonitorDpiTable, MonitorSnapshot};
    use areka_placement::resolver::RectPx;
    // SAFETY: 資産の採寸（WIC）に要る COM 初期化（既初期化の S_FALSE 等は無視）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let sample = acquire_emo2();
    let cfg = ConfigInputs {
        ghost_root: sample.folder().to_path_buf(),
        balloon_root: emo2_balloon(&sample),
    };
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_resource(WintfTaskPool::new());
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, drain_counting);
    let live = MonitorSnapshot {
        work_areas: vec![RectPx {
            left: 7,
            top: 7,
            right: 1007,
            bottom: 707,
        }],
    };
    world.insert_resource(live.clone());
    world.insert_resource(MonitorDpiTable::default());

    let prepared = prepare_ghost_windows(&mut world, &cfg).expect("emo2 の窓の準備は通る");
    let seat = areka_placement::test_support::ensure_first_seat(&mut world);
    commit_ghost_windows(&mut world, prepared, seat);
    let spawned = run_input_until(&mut world, |w| ghost_window_count(w) > 0);

    assert_eq!(
        (
            spawned,
            world.get_resource::<MonitorSnapshot>(),
            world.get_resource::<MonitorDpiTable>(),
        ),
        (true, Some(&live), Some(&MonitorDpiTable::default())),
        "(窓が生えた, モニタの写し, モニタ別の拡大率の表)"
    );
}

/// emo2 の複製のシェルの descript に 1 行（`seriko.sticky-window`・`kero.balloon.dontmove` ほか）を書き足し、窓を準備して投函し、窓が
/// 生えるまで `Input` 段を回す。戻り値は窓が生えた後の World と、回したあいだの記録。
fn boot_windows_with_descript_line(line: &str) -> (World, Vec<log_capture_kit::CapturedEvent>) {
    // SAFETY: 資産の採寸（WIC）に要る COM 初期化（既初期化の S_FALSE 等は無視）。
    unsafe {
        let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED as u32);
    }
    let sample = acquire_emo2();
    let descript = sample.folder().join("shell/master/descript.txt");
    let mut text = std::fs::read(&descript).expect("emo2 のシェルの descript を読める");
    text.extend_from_slice(format!("\r\n{line}\r\n").as_bytes());
    std::fs::write(&descript, text).expect("emo2 の複製のシェルの descript へ書ける");
    let cfg = ConfigInputs {
        ghost_root: sample.folder().to_path_buf(),
        balloon_root: emo2_balloon(&sample),
    };
    let mut world = World::new();
    world.init_resource::<Schedules>();
    world.insert_resource(WintfTaskPool::new());
    world
        .resource_mut::<Schedules>()
        .add_systems(Input, drain_counting);
    let (spawned, events) = capture(|| {
        let prepared = prepare_ghost_windows(&mut world, &cfg).expect("emo2 の窓の準備は通る");
        let seat = areka_placement::test_support::ensure_first_seat(&mut world);
        commit_ghost_windows(&mut world, prepared, seat);
        run_input_until(&mut world, |w| ghost_window_count(w) > 0)
    });
    assert!(spawned, "窓が生えない: {events:?}");
    (world, events)
}

/// 起動で descript の組が帳簿に入る: 窓を作る閉包が
/// `GhostWindows` と一緒に帳簿を据え、シェルの `seriko.sticky-window` の組を入れる。
#[test]
fn boot_seeds_the_sticky_ledger_with_the_descript_group() {
    use areka_placement::sticky_group_ledger::{StickyGroupLedger, StickySource};

    let (world, events) = boot_windows_with_descript_line("seriko.sticky-window,0,1");

    let groups: Vec<(Vec<u32>, StickySource)> = world
        .first_seat_state::<StickyGroupLedger>()
        .map(|ledger| {
            ledger
                .groups()
                .iter()
                .map(|g| (g.members.iter().copied().collect(), g.source))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        (
            world.first_seat_state::<StickyGroupLedger>().is_some(),
            groups
        ),
        (true, vec![(vec![0, 1], StickySource::Descript)]),
        "起動で帳簿に descript の組が入っていない: {events:?}"
    );
}

/// 起動で descript の段が動かせない指定の帳簿に入る: 窓を作る閉包が
/// 窓を作った後に帳簿を据えるので、シェルの `kero.balloon.dontmove` のスコープ 1 のバルーンの窓だけが
/// 動かせない（据える前に作った窓へ書き手が届く）。
#[test]
fn boot_seeds_the_balloon_lock_ledger_with_the_descript_tier() {
    use areka_placement::balloon_lock::{BalloonLockLedger, HoldReason, hold_reason};
    use areka_placement::spawn::BalloonWindowMarker;
    use wintf::ecs::drag::DragConfig;

    let (mut world, events) = boot_windows_with_descript_line("kero.balloon.dontmove,1");

    let reasons = world
        .first_seat_state::<BalloonLockLedger>()
        .map(|ledger| (hold_reason(ledger, 0), hold_reason(ledger, 1)));
    assert_eq!(
        reasons,
        Some((
            None,
            Some(HoldReason {
                descript: true,
                script: false
            })
        )),
        "起動で帳簿に descript の段が入っていない: {events:?}"
    );
    let mut movable: Vec<(usize, bool)> = world
        .query::<(&BalloonWindowMarker, &DragConfig)>()
        .iter(&world)
        .map(|(m, d)| (m.scope, d.move_window))
        .collect();
    movable.sort();
    assert_eq!(movable, vec![(0, true), (1, false)], "(スコープ, 動かせる)");
}

/// 捨てる書き方（ID が 1 つ）なら組を作らずに記録し、起動は続く（窓は 4 枚・帳簿は空で据わる）。
#[test]
fn boot_with_a_rejected_sticky_value_logs_and_keeps_booting() {
    use areka_placement::sticky_group_ledger::StickyGroupLedger;

    let (mut world, events) = boot_windows_with_descript_line("seriko.sticky-window,0");

    let rejected = super::levels_of(&events, "sticky_group_rejected");
    let groups = world
        .first_seat_state::<StickyGroupLedger>()
        .map(|ledger| ledger.groups().len());
    assert_eq!(
        (rejected, groups, ghost_window_count(&mut world)),
        (vec![tracing::Level::WARN], Some(0), 4),
        "(拒否の記録, 帳簿の組の数, 窓の数): {events:?}"
    );
}

/// 投函の時点で作業プールが無ければ、閉包を捨てた上で `task_pool_missing` を error で残す
/// （黙って捨てない）。
#[test]
fn commit_without_task_pool_logs_error() {
    let mut world = World::new();
    let prepared = PreparedWindows {
        descript: StartupDescriptValues {
            scopes: vec![0, 1],
            author_dpi: areka_placement::AuthorDpi::DEFAULT,
            zorder_raw: None,
            default_surfaces: areka_placement::DefaultSurfaces::builtin(),
        },
        ghost_root: std::path::PathBuf::new(),
        raise_on_talk: true,
        spawn: Box::new(|_: &mut World, _| {}),
    };
    let ((), events) = capture(|| {
        commit_ghost_windows(
            &mut world,
            prepared,
            areka_placement::seat::GhostSeatId::FIRST,
        )
    });
    assert_eq!(
        super::levels_of(&events, "task_pool_missing"),
        [tracing::Level::ERROR],
        "作業プールの欠落が記録されない: {events:?}"
    );
}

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

    register_systems(&mut world, crate::BODY_SYSTEMS);
    // 本体の口は最初の巡より前に据わる（据え忘れは本番で `session_hooks_missing` の縮退になる）。
    assert!(
        world.contains_resource::<areka_runtime::session_hooks::SessionHooks>(),
        "register_systems が本体の口を据えていない"
    );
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
    let round2_replaced = super::events_named(&round2_events, "menu_registration_replaced").len();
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
