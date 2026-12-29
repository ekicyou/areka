//! 実行系の側の起動（`boot_runtime`）の決定論テスト。
//!
//! 確かめること: 束から sink が `runtime_sinks` の並びで組まれ、先頭が名指しの受け口・最後から 2 本目が読み直しの
//! 受け口・最後がバルーンの面の受け口（表へ届く）であること・
//! 起動に失敗したとき World が変わらないこと・成功したときだけ受信端 7 つが World に据わること。

use crate::ghost_seats_test_support::{ghost_for_test_mut, seat_for_test};
use areka_interface::seat_ghost::SeatGhost;
use areka_placement::seat::SeatMapForTest;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use areka_emo_present::PresentCommand;
use areka_emo_text::actor::{TextLayerRuntime, spawn_emo_text};
use areka_emo_text::state::TextLayerConfig;
use areka_ghost::dispatcher::DispatcherMsg;
use areka_ghost::{GhostBootError, GhostRuntime, ShioriWiring, TickerMode};
use areka_kanade::{BootOrigin, CloseReason, ShioriBackend};
use areka_seriko::{BindResolver, SerikoLoopConfig, SurfaceResolver, spawn_seriko};
use bevy_ecs::world::World;

use super::*;
use crate::ghost_session::GhostSession;
use crate::ghost_switch::ChangeRx;
use crate::ghost_switch_test_support::{TICK_EVERY, TICK_STEP_MS};
use crate::readme::ReadmeWiring;
use crate::shell_balloon_switch::SwitchRx;
use areka_input::user_break::UserBreakWiring;
use areka_runtime::RuntimeInputs;
use areka_runtime::adapter::PresentBridge;
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use areka_runtime::reload_cue::ReloadRx;
use areka_runtime::spine::{
    Progress, ScriptedShioriBackend, ScriptedShioriHandle, run_bounded_watching, wait_until,
};
use areka_runtime::talk_clock::TalkClock;
use areka_runtime::user_break_cue::NoUserBreakSignal;
use sample_ghost_kit::SampleRoot;

/// 窓の側の束の持ち物（seriko と文字の線を生かしておく）。
struct Rig {
    sources: CueSinkSources,
    _present_rx: areka_actor::RetainedReceiver<PresentCommand>,
    move_rx: Receiver<areka_runtime::move_cue::PositionCue>,
    lifecycle_rx: Receiver<areka_runtime::talk_lifecycle::TalkLifecycleSignal>,
    zorder_rx: Receiver<areka_runtime::zorder_cue::ZOrderDirective>,
    /// 常に手前の線の受信端（窓の側が 1 度だけ作る・読み直しで組み直した受け口も同じ線へ送る）。
    window_state_rx: Receiver<areka_runtime::window_state_cue::WindowStateDirective>,
    scope_rx: Receiver<areka_runtime::scope_cue::ScopeNamed>,
    seriko: areka_actor::ActorHandle,
    _text: Box<dyn std::any::Any>,
    _runtime: Rc<RefCell<TextLayerRuntime>>,
}

/// 本物の seriko と文字の線から束を組む（窓は要らない）。
fn rig() -> Rig {
    let runtime = Rc::new(RefCell::new(TextLayerRuntime::new(
        TextLayerConfig::default(),
    )));
    let (text, text_pump) = spawn_emo_text(Rc::clone(&runtime));
    let (present_tx, present_rx) = areka_actor::retained_channel::<PresentCommand>();
    let (surface, seriko) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        areka_seriko::DefaultBinds::uniform(areka_emo_compose::BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        PresentBridge::new(present_tx),
    );
    let (move_tx, move_rx) = mpsc::channel();
    let (lifecycle_tx, lifecycle_rx) = mpsc::channel();
    let (zorder_tx, zorder_rx) = mpsc::channel();
    let (window_state_tx, window_state_rx) = mpsc::channel();
    let (scope_tx, scope_rx) = mpsc::channel();
    let scope_tx = areka_runtime::scope_cue::ScopeNamingTx::new(scope_tx, Arc::default());
    Rig {
        sources: CueSinkSources {
            surface,
            text,
            clock: TalkClock::new(Arc::new(dola::now)),
            balloon_props: Default::default(),
            move_tx,
            lifecycle_tx,
            zorder_tx,
            window_state_tx,
            scope_tx,
        },
        _present_rx: present_rx,
        move_rx,
        lifecycle_rx,
        zorder_rx,
        window_state_rx,
        scope_rx,
        seriko,
        _text: Box::new(text_pump),
        _runtime: runtime,
    }
}

/// 受信端 7 つ（readme・中断・ghost の切替・shell/balloon の切替・読み直し・呼び出し・他のゴーストとの線）のうち World に在る数。
fn installed(world: &World) -> usize {
    [
        world.first_seat_map::<ReadmeWiring>().is_some(),
        world.first_seat_map::<UserBreakWiring>().is_some(),
        world.first_seat_map::<ChangeRx>().is_some(),
        world.first_seat_map::<SwitchRx>().is_some(),
        world.first_seat_map::<ReloadRx>().is_some(),
        world
            .first_seat_map::<crate::ghost_call_progress::CallRx>()
            .is_some(),
        world
            .first_seat_map::<crate::other_ghost_line::OtherGhostLink>()
            .is_some(),
    ]
    .into_iter()
    .filter(|b| *b)
    .count()
}

/// 受け口の列の先頭は名指しの受け口で、スコープ 2 以降の合図を名指しの線へ送る。
#[test]
fn first_sink_sends_scope_naming() {
    let rig = rig();
    let world = World::new();
    let (mut sinks, _lines) = runtime_sinks(&world, &rig.sources, BootKey(1));
    sinks[0].emit(
        areka_runtime::consumer_ledger::test_support::actor_carrier_cue("2", "reload", &["ghost"]),
    );

    assert_eq!(
        rig.scope_rx.try_iter().collect::<Vec<_>>(),
        vec![areka_runtime::scope_cue::ScopeNamed { scope: 2 }]
    );
}

/// 束から組まれる受け口の列は、末尾の 5 本が読み直し・常に手前・呼び出し・バルーンの面・他のゴーストとの線の
/// 受け口の順で、バルーンの面以外は受信端へ届く。
#[test]
fn own_sinks_are_fifteen_ending_with_reload_window_state_call_balloon_face_and_other_ghost() {
    let rig = rig();
    let world = World::new();
    let (mut sinks, lines) = runtime_sinks(&world, &rig.sources, BootKey(1));
    assert_eq!(
        sinks.len(),
        15,
        "名指しの受け口と 9 本の並びの後ろに読み直し・常に手前・呼び出し・バルーンの面・他のゴーストとの線の受け口"
    );

    sinks[10].emit(carrier_cue("reload", &["ghost"]));
    assert_eq!(
        lines.reload_rx.try_iter().count(),
        1,
        "11 本目の受け口は読み直しの受信端へ送る"
    );

    sinks[11].emit(carrier_cue("set", &["windowstate", "stayontop"]));
    assert_eq!(
        rig.window_state_rx.try_iter().count(),
        1,
        "12 本目の受け口は常に手前の受信端へ送る"
    );
    assert_eq!(
        lines.reload_rx.try_iter().count(),
        0,
        "常に手前の指令は読み直しの線へ行かない"
    );

    sinks[12].emit(carrier_cue("call", &["ghost", "B"]));
    assert_eq!(
        lines.call_rx.try_iter().count(),
        1,
        "13 本目の受け口は呼び出しの受信端へ送る"
    );

    sinks[14].emit(carrier_cue("set", &["otherghosttalk", "true"]));
    assert_eq!(
        lines.other_ghost_rx.try_iter().count(),
        1,
        "15 本目の受け口は他のゴーストとの線の受信端へ送る"
    );
    assert_eq!(
        lines.call_rx.try_iter().count(),
        0,
        "知らせの値の指令は呼び出しの線へ行かない"
    );
}

/// 鍵の付いた複製が cue を受けるたびに、自分の名前と鍵を残す受け口。
struct Registered(
    &'static str,
    Option<BootKey>,
    mpsc::Sender<(&'static str, Option<BootKey>)>,
);

impl dola::cue::CueSink for Registered {
    fn emit(&mut self, _cue: dola::cue::TalkCue) {
        let _ = self.2.send((self.0, self.1));
    }
}

impl BootCueSink for Registered {
    fn clone_box(&self) -> Box<dyn BootCueSink> {
        Box::new(Self(self.0, self.1, self.2.clone()))
    }

    fn bind_boot(&mut self, boot: BootKey) {
        self.1 = Some(boot);
    }
}

/// 登録された受け口は、自分の受け口の後ろに登録の順で 1 つずつ並び、合図 1 件はどの受け口にも 1 回だけ届く。
#[test]
fn registered_sinks_follow_the_own_sinks_with_the_boot_key() {
    let rig = rig();
    let mut world = World::new();
    let (tx, rx) = mpsc::channel();
    let mut registered = ScriptCueSinks::default();
    registered.register(Box::new(Registered("first", None, tx.clone())));
    registered.register(Box::new(Registered("second", None, tx)));
    world.insert_resource(registered);

    let (mut sinks, lines) = runtime_sinks(&world, &rig.sources, BootKey(7));
    let mut reached = Vec::new();
    for (at, sink) in sinks.iter_mut().enumerate() {
        sink.emit(carrier_cue("call", &["ghost", "B"]));
        reached.extend(lines.call_rx.try_iter().map(|_| (at, "call", None)));
        reached.extend(rx.try_iter().map(|(name, boot)| (at, name, boot)));
    }

    assert_eq!(
        reached,
        [
            (12, "call", None),
            (15, "first", Some(BootKey(7))),
            (16, "second", Some(BootKey(7))),
        ]
    );
}

/// 14 本目の受け口はバルーンの面の受け口で、頼まれた面を束の表へ書く。
#[test]
fn balloon_face_sink_writes_requested_balloon_face_to_table() {
    use areka_runtime::balloon_props::{BalloonQuantity, FaceProps};
    use dola::cue::{ActorKey, CueCommand, TalkCue};

    let rig = rig();
    let world = World::new();
    let (mut sinks, _lines) = runtime_sinks(&world, &rig.sources, BootKey(1));
    sinks[13].emit(TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from("1".to_owned()),
        CueCommand::BalloonSurface { key: "2".into() },
        dola::TimeSpan::ZERO,
    ));

    let face = FaceProps {
        validwidth: 10,
        validwidth_initial: 9,
        validheight: 20,
        validheight_initial: 19,
        lines: 3,
        lines_initial: 2,
        basepos: (1, 2),
        char_width: Some(8),
        background: None,
        vertical: false,
    };
    let faces: BTreeMap<u32, FaceProps> = [0, 2].into_iter().map(|id| (id, face)).collect();
    rig.sources.balloon_props.install(1, faces, 2);
    assert_eq!(
        rig.sources
            .balloon_props
            .scope_text(1, BalloonQuantity::Num)
            .as_deref(),
        Some("2")
    );
}

/// SHIORI だけの読み直しで受け口を組み直しても、常に手前の指令は窓の側の同じ線に届く
/// （送出端は束が持つ）。
#[test]
fn rebuilt_window_state_sink_reaches_the_same_line() {
    let rig = rig();
    let world = World::new();
    let on = || carrier_cue("set", &["windowstate", "stayontop"]);

    let (mut first, _) = runtime_sinks(&world, &rig.sources, BootKey(1));
    first[11].emit(on());
    drop(first);
    let (mut rebuilt, _) = runtime_sinks(&world, &rig.sources, BootKey(1));
    rebuilt[11].emit(on());

    assert_eq!(
        rig.window_state_rx.try_iter().count(),
        2,
        "組み直す前と後の受け口が同じ受信端へ送る"
    );
}

/// 窓の在るゴーストの起動の選択肢（本番と spine が共に使う）には strict の判定が入る
/// （無いと strict の記録が無言で 0 件になる）。
#[test]
fn runtime_boot_options_carry_strict_judges() {
    let options = runtime_boot_options(
        PathBuf::from("runtime_boot_tests/使わない/ghost"),
        ShioriWiring::Helper {
            helper_dir: PathBuf::from("runtime_boot_tests/使わない/helper"),
        },
        Vec::new(),
        Vec::new(),
        None,
        TickerMode::Disabled,
    );
    assert!(options.strict_judges.is_some(), "strict の判定が入っている");
}

/// 起動に失敗したとき World は変わらない（受信端は 1 つも据わらない）。
#[test]
fn failed_boot_leaves_world_unchanged() {
    let rig = rig();
    let mut world = World::new();
    let inputs = RuntimeInputs {
        ghost_root: PathBuf::from("runtime_boot_tests/無い/ghost"),
        balloon_root: PathBuf::from("runtime_boot_tests/無い/balloon"),
        shiori: ShioriWiring::Helper {
            helper_dir: PathBuf::from("runtime_boot_tests/使わない/helper"),
        },
        ticker: TickerMode::Disabled,
        app_profile_dir: None,
        boot_origin: BootOrigin::Plain,
        roots: None,
    };

    let result = boot_runtime(&mut world, inputs, &rig.sources, mpsc::channel().0, None);

    assert!(matches!(result, Err(GhostBootError::Mount(_))));
    assert_eq!(installed(&world), 0, "失敗では受信端を据えない");
}

/// 起動に成功したときだけ受信端 7 つが World に据わる。
#[test]
fn successful_boot_installs_receivers() {
    let rig = rig();
    let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let (backend, handle) = ScriptedShioriBackend::builder().build();
    let mut world = World::new();
    let inputs = emo2_inputs(&sample, backend);
    assert_eq!(installed(&world), 0);

    let (runtime, _) = boot_runtime(&mut world, inputs, &rig.sources, mpsc::channel().0, None)
        .expect("偽の SHIORI と emo2 検体で実行系が起きる");
    areka_input::seat_route::bind_pending_input(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    crate::readme::bind_pending_readme(&mut world, areka_placement::seat::GhostSeatId::FIRST);
    crate::switch_seat::bind_pending_switch_lines(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    assert_eq!(installed(&world), 7, "成功で受信端 7 つが据わる");

    shut_down("runtime_boot ghost shutdown", runtime, handle);
    drop(sample);
}

/// 起動は渡したバルーンのフォルダの `profile/areka/` をバルーンの層の置き場にし、
/// バルーンの差し替えは層を付け替える: 前のバルーンの揮発の値は読めず、覚える値は戻すと読める。
#[test]
fn boot_and_balloon_switch_place_the_balloon_layer() {
    const VOLATILE: &str = "myplugin.state";
    const KEPT: &str = "areka.boot.count";
    let rig = rig();
    let sample = SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体");
    let temp = temp_path_kit::TempPath::under_target("session-balloon-layer");
    let root = areka_ghost::BasewareRoot::new(temp.path().to_path_buf());
    let (first, second) = (root.balloon_dir("first"), root.balloon_dir("second"));
    for dir in [&first, &second] {
        std::fs::create_dir_all(dir).expect("バルーンのフォルダを作る");
    }
    let (backend, handle) = ScriptedShioriBackend::builder().build();
    let mut world = World::new();
    let inputs = RuntimeInputs {
        balloon_root: first.clone(),
        ..emo2_inputs(&sample, backend)
    };
    let booted = boot_runtime(&mut world, inputs, &rig.sources, mpsc::channel().0, None)
        .expect("偽の SHIORI と emo2 検体で実行系が起きる");
    areka_input::seat_route::bind_pending_input(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
    );
    let kvs = booted
        .0
        .sylphya_reader()
        .kvs(areka_sylphya::AskerId::new("test"));
    let layer = areka_sylphya::PersistScope::Balloon;
    assert_eq!(
        kvs.set(layer, VOLATILE, "v"),
        areka_sylphya::WriteOutcome::Written
    );
    assert_eq!(
        kvs.put(layer, &[(KEPT, "1")]),
        areka_sylphya::WriteOutcome::Written
    );
    let file = |dir: &std::path::Path| dir.join("profile").join("areka").join("sylphya.sqlite");
    assert!(file(&first).is_file());

    world.insert_resource(crate::ghost_switch_test_support::boot_context(
        &root, "emo2",
    ));
    let mut session = GhostSession::for_test(None, sample.folder().to_path_buf());
    let (runtime, boot) = booted;
    session.ghost.attach_runtime(runtime, boot);
    seat_for_test(&mut world, session);
    let candidate = |dir: &PathBuf| areka_interface::skin::SkinCandidate {
        dir: dir.clone(),
        folder: String::new(),
        name: None,
        hidden: false,
        shared: false,
    };

    assert!(areka_runtime::frame::set_current_balloon(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
        &candidate(&second)
    ));
    let after_switch = (kvs.get_in(layer, VOLATILE), kvs.get_in(layer, KEPT));
    assert!(areka_runtime::frame::set_current_balloon(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
        &candidate(&first)
    ));
    let after_return = (kvs.get_in(layer, VOLATILE), kvs.get_in(layer, KEPT));
    drop(kvs);
    let runtime = ghost_for_test_mut(&mut world)
        .and_then(SeatGhost::split_runtime)
        .expect("置き場の実行系");
    shut_down("balloon layer ghost shutdown", runtime, handle);

    assert_eq!(after_switch, (None, None));
    assert_eq!(after_return, (None, Some("1".to_owned())));
    drop(sample);
    drop(temp);
}

/// 偽の SHIORI `backend` で emo2 検体（同梱バルーン `emo2-kakukaku`）を起こす入力（時計は止めたまま）。
/// 子の通しのテスト 2 本も使う。
fn emo2_inputs(sample: &SampleRoot, backend: impl ShioriBackend + Send + 'static) -> RuntimeInputs {
    RuntimeInputs {
        ghost_root: sample.folder().to_path_buf(),
        balloon_root: sample
            .balloon("emo2-kakukaku")
            .expect("emo2 の同梱バルーン")
            .to_path_buf(),
        shiori: ShioriWiring::Custom(Box::new(move || {
            Ok(Box::new(backend) as Box<dyn ShioriBackend>)
        })),
        ticker: TickerMode::Disabled,
        app_profile_dir: None,
        boot_origin: BootOrigin::Plain,
        roots: None,
    }
}

/// 実行系を降ろし、偽の SHIORI の呼び出しの数を進みの目印に終わるまで待つ。子の通しのテスト 2 本も使う。
fn shut_down(what: &str, runtime: GhostRuntime, handle: ScriptedShioriHandle) {
    let calls = move || handle.call_count();
    run_bounded_watching(what, Progress::Count(&calls), move || {
        let _ = runtime.shutdown(CloseReason::User { scope: 0 });
    });
}

/// 中断の線の合図を `Leave` が届くまで読んで返す（同じ読みで後ろの合図まで入ることがある）。
/// 足場は `TickerMode::Disabled` なので、台詞の時計は dispatcher へ合成の Tick を注入して進める
/// （幅と間引きは `SwitchRig` の定数を借りる）。子の通しのテスト 2 本が使う。
fn signals_until_leave(world: &World, runtime: &GhostRuntime) -> Vec<NoUserBreakSignal> {
    let wiring = world
        .first_seat_map::<UserBreakWiring>()
        .expect("成功で中断の持ち物が据わる");
    let mut signals = Vec::new();
    let mut clock = dola::TimePoint::ZERO;
    let mut last_tick: Option<Instant> = None;
    let reached = wait_until("OnBoot の Leave", Progress::Unknown, || {
        if last_tick.is_none_or(|at| at.elapsed() >= TICK_EVERY) {
            last_tick = Some(Instant::now());
            clock = clock + dola::TimeSpan::from_millis(TICK_STEP_MS as u32);
            let _ = runtime
                .dispatcher()
                .send(DispatcherMsg::Tick { now: clock });
        }
        signals.extend(wiring.flag_rx().try_iter());
        signals.contains(&NoUserBreakSignal::Leave)
    });
    assert!(
        reached.is_ok(),
        "Leave まで届かない（届いた分 {signals:?}）: {reached:?}"
    );
    signals
}

// 台本の出どころを起動の道で通すテスト（同じ組み方を借りる）。
#[path = "script_security_e2e_tests.rs"]
mod script_security_e2e;

// 台本の `\![open,readme]` を起動の道で偽の OS まで通すテスト。
#[path = "readme_script_e2e_tests.rs"]
mod readme_script_e2e;

// パラレルの流れに複製する受け口の列のテスト（同じ束と起動の足場を借りる）。
#[path = "runtime_boot_parallel_tests.rs"]
mod parallel;
