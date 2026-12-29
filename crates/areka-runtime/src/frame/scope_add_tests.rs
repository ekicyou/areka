//! 作成待ちの表・預かりの列・名指しの相の檻。
//!
//! 席はスコープ 0・1 の窓を装着済みで、組み立ては偽の口が受けて、テストが結果を好きな時に送る。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use areka_actor::reply_channel;
use areka_emo_atlas::WicDecoderArm;
use areka_emo_compose::{BindSet, EmoWorld, PatternState, box_index, fold_boxes};
use areka_emo_present::PresentOutcome;
use areka_emo_text::actor::{TextLayerRuntime, present_frame};
use areka_emo_text::state::TextLayerConfig;
use areka_interface::layer_notice::{LayerNotice, subscribe};
use areka_parsers::shell::{parse, parse_boxes};
use areka_placement::resolver::{ScopeInput, SizePx};
use areka_placement::seat_windows::SeatStateForTest as _;
use areka_seriko::{AnimationTable, DisplayCommand, SerikoLoopConfig};
use dola::cue::{CueCommand, CueProbe, CueSink, TalkCue};
use dola::time::testing::at_ms;
use temp_path_kit::TempPath;
use wintf::ecs::RectI;
use wintf::ecs::window::{StayOnTop, drain_window_pos_commands};

use super::super::shared_test_support::wiring_with;
use super::super::test_support::{
    capture_logs, count_level, gpu_attach_world, placement_basis, synth_assets,
};
use super::super::{run_attach_phase, run_drain_phase};
use super::*;
use crate::assets::build_shell_assets;
use crate::sample_test_support::{emo2_balloon_root, emo2_root};
use crate::session_hooks::NO_BODY;
use crate::session_hooks::test_support::{SeatedSeriko, seated_sink};
use crate::{BootAssets, BootWiringError};

const SEAT: GhostSeatId = GhostSeatId::FIRST;

type BuildResult = Result<ScopeBuilt, ScopeBuildError>;
type Requests = Rc<RefCell<Vec<(ScopeBuildRequest, Sender<BuildResult>)>>>;

fn show(target: TargetId, surface_id: u32) -> PresentCommand {
    PresentCommand::ShowSurface {
        target,
        surface_id,
        binds: BindSet::default(),
        pattern: PatternState::default(),
        reply: None,
    }
}

fn shift(target: TargetId, x: i64) -> PresentCommand {
    PresentCommand::MoveShift { target, x, y: 0 }
}

fn built(scope: u32) -> ScopeBuilt {
    let mut assets = synth_assets(&[(scope, 10)]);
    ScopeBuilt {
        scope,
        shell: assets.shells.remove(0),
        balloon: assets.balloons.remove(0),
        balloon_table: AnimationTable::empty(),
        box_markers: BTreeMap::new(),
        sizes: ScopeInput {
            scope: scope as usize,
            char_size: SizePx { w: 300, h: 400 },
            balloon_size: SizePx { w: 223, h: 158 },
        },
        windowposition: None,
        restored: Vec::new(),
    }
}

fn build_error() -> ScopeBuildError {
    BootWiringError::ShellEmpty {
        path: PathBuf::from("shell/master"),
    }
    .into()
}

/// 偽の組み立ての口を差した結線と、受けた依頼（スコープと結果の送り手）の控え。
fn with_fake_builder(wiring: &mut RuntimeWiring) -> Requests {
    let requests = Requests::default();
    let seen = Rc::clone(&requests);
    wiring.set_scope_builder(Box::new(move |request| {
        let (tx, rx) = mpsc::channel();
        seen.borrow_mut().push((request, tx));
        rx
    }));
    requests
}

fn boot_assets() -> BootAssets {
    synth_assets(&[(0, 0), (1, 10)])
}

fn bare_wiring(assets: BootAssets) -> RuntimeWiring {
    wiring_with(
        assets,
        Rc::new(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        ))),
        EmoPresenter::new(),
    )
}

fn cue(scope: u32, command: CueCommand) -> TalkCue {
    TalkCue::scheduled(
        dola::TimePoint::ZERO,
        dola::TimeSpan::ZERO,
        ActorKey::from(scope.to_string()),
        command,
        dola::TimeSpan::ZERO,
    )
}

/// 箱の名前（畳み込みからしか作れないので、その箱だけを持つシェルを畳む）。
fn box_name(name: &str) -> BoxName {
    let text = format!(
        "balloon.{name}\n{{\nsize,10,10\n}}\nsurface0\n{{\nelement1,balloon,{name},0,0\n}}\n"
    );
    let (layout, _) = fold_boxes(
        &parse_boxes(&text),
        &BTreeMap::new(),
        &EmoWorld::build(&parse(&text)),
    );
    box_index(&layout)
        .remove(&0)
        .and_then(|mut names| names.pop())
        .expect("面 0 に箱が 1 つ在る")
}

/// 面 5 に抽選のアニメ（当たると 6 を重ねる）を持つバルーンのアニメ表。
fn lottery_balloon_table() -> AnimationTable {
    AnimationTable::from_world(&EmoWorld::build(&parse(
        "surface5\n{\nanimation0.interval,random,4\n\
         animation0.pattern0,overlay,6,0,0,0\n\
         animation0.pattern1,overlay,7,150,0,0\n}\n\
         surface6\n{\n}\nsurface7\n{\n}\n",
    )))
}

/// 抽選がいつも当たる seriko を World に据える。
fn seat_seriko(world: &mut World) -> SeatedSeriko {
    SeatedSeriko::seat(
        world,
        SerikoLoopConfig {
            rng: Box::new(|_| 0),
            ..SerikoLoopConfig::disabled()
        },
    )
}

/// emo2 のバルーンに面 2 を足した写し（面 2 の絵は面 0 と同じ）。
fn two_face_balloon_root() -> TempPath {
    let dir = TempPath::under_target("scope-add-balloon");
    for entry in std::fs::read_dir(emo2_balloon_root()).expect("emo2 のバルーン") {
        let entry = entry.expect("一覧の 1 件");
        let name = entry.file_name();
        let name = name.to_str().expect("検体の名前は UTF-8");
        std::fs::copy(entry.path(), dir.child(name)).expect("写し");
        if let Some(series) = name.strip_suffix("0.png") {
            std::fs::copy(entry.path(), dir.child(&format!("{series}2.png"))).expect("面 2");
        }
    }
    dir
}

/// スコープ 0・1 を装着済みの席（実 GPU）と、名指しの線・偽の組み立ての口。
struct Rig {
    world: World,
    wiring: RuntimeWiring,
    named: Sender<ScopeNamed>,
    requests: Requests,
    notices: Receiver<LayerNotice>,
    _gpu: crate::spine::GpuPermit,
}

impl Rig {
    fn new() -> Self {
        Self::booted(boot_assets())
    }

    fn booted(assets: BootAssets) -> Self {
        let (gpu, mut world, _gw) = gpu_attach_world();
        let work = RectI {
            left: 31,
            top: 17,
            right: 2574,
            bottom: 1444,
        };
        world.spawn(Monitor {
            handle: 1,
            bounds: work,
            work_area: work,
            dpi: 96,
            is_primary: true,
        });
        world.put_first_seat_state(placement_basis(BTreeMap::new(), 2));
        let notices = subscribe(&mut world);
        world.insert_resource(SessionHooks {
            seriko_sink: seated_sink,
            ..NO_BODY
        });
        let mut wiring = bare_wiring(assets);
        run_attach_phase(&mut wiring, SEAT, &mut world);
        assert!(wiring.attached(), "前提: 起動の装着が済んでいる");

        let decoder = WicDecoderArm::new().expect("WIC のデコーダ");
        let shell = build_shell_assets(
            &emo2_root(),
            None,
            &areka_emo_present::shell_locator::NoLocator,
            &[0],
            96,
            &DefaultSurfaces::builtin(),
            ComposeMode::U8,
            &decoder,
        )
        .expect("emo2 のシェルは読める")
        .shell_source
        .expect("読み込んだシェルは面の表の元を残す");
        let (named, rx) = mpsc::channel();
        wiring.install_scope_adds(
            rx,
            Arc::default(),
            ScopeSources {
                ghost_root: emo2_root(),
                shell,
                balloon_root: emo2_balloon_root(),
                author_dpi: AuthorDpi::DEFAULT,
                compose_mode: ComposeMode::U8,
                default_surfaces: DefaultSurfaces::builtin(),
            },
        );
        let requests = with_fake_builder(&mut wiring);
        Rig {
            world,
            wiring,
            named,
            requests,
            notices,
            _gpu: gpu,
        }
    }

    fn name(&self, scope: u32) {
        self.named
            .send(ScopeNamed { scope })
            .expect("線は生きている");
    }

    fn phase(&mut self) {
        run_scope_add_phase(&mut self.wiring, SEAT, &mut self.world);
    }

    fn route(&mut self, cmd: PresentCommand) {
        if let Some(cmd) = self.wiring.scope_adds.route(&self.world, SEAT, cmd) {
            self.wiring.presenter.apply(&mut self.world, cmd);
        }
    }

    fn requested(&self) -> Vec<u32> {
        self.requests
            .borrow()
            .iter()
            .map(|(r, _)| r.scope)
            .collect()
    }

    fn deliver(&self, index: usize, result: BuildResult) {
        self.requests.borrow()[index]
            .1
            .send(result)
            .expect("作成待ちが受信端を持っている");
    }

    /// 依頼の材料から本番の組み立てをその場で走らせて届ける（emo2 のシェルとバルーン）。
    fn deliver_real(&self, index: usize) {
        let result = crate::scope_build::build_scope(&self.requests.borrow()[index].0);
        self.deliver(index, result);
    }

    fn window_scopes(&self) -> Vec<usize> {
        seat_windows(&self.world, SEAT)
            .expect("席の窓の表")
            .scopes()
            .collect()
    }

    /// 前に数えてから届いた、席の窓が増減した知らせの数。
    fn window_notices(&self) -> usize {
        self.notices
            .try_iter()
            .filter(|n| matches!(n, LayerNotice::SeatWindowsChanged { seat } if *seat == SEAT))
            .count()
    }

    fn say(&self, scope: u32, text: &str) {
        self.wiring
            .runtime
            .borrow_mut()
            .apply_cue(&cue(scope, CueCommand::Text(text.into())));
    }

    /// 文字の相を 1 回走らせて出た warn の数。
    fn text_warns(&mut self) -> usize {
        let logs = capture_logs(|| {
            present_frame(
                &mut self.wiring.runtime.borrow_mut(),
                &mut self.world,
                at_ms(0),
            )
            .expect("未解決の見送り");
        });
        count_level(&logs, "WARN")
    }

    fn has_targets(&self, scope: u32) -> (bool, bool) {
        let presenter = self.wiring.presenter();
        (
            presenter.surface_ids(shell_target(scope)).is_some(),
            presenter.surface_ids(balloon_target(scope)).is_some(),
        )
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _residue = drain_window_pos_commands();
    }
}

#[test]
fn held_shows_to_one_target_fold_to_the_last_within_a_run() {
    let (a, b) = (shell_target(3), balloon_target(3));
    let (reply_tx, _reply_rx) = reply_channel::<PresentOutcome>();
    let mut held = VecDeque::new();
    for cmd in [
        show(a, 1),
        show(b, 0),
        show(a, 2),
        PresentCommand::ShowSurface {
            target: a,
            surface_id: 3,
            binds: BindSet::default(),
            pattern: PatternState::default(),
            reply: Some(reply_tx),
        },
        show(a, 4),
        shift(a, 1),
        show(a, 5),
        show(a, 6),
    ] {
        hold(&mut held, cmd);
    }
    let seen: Vec<(TargetId, Option<u32>, bool)> = held
        .iter()
        .map(|cmd| match cmd {
            PresentCommand::ShowSurface {
                target,
                surface_id,
                reply,
                ..
            } => (*target, Some(*surface_id), reply.is_some()),
            other => (command_target(other).expect("表示対象つき"), None, false),
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            (b, Some(0), false),
            (a, Some(3), true),
            (a, Some(4), false),
            (a, None, false),
            (a, Some(6), false),
        ],
        "返信の無い続きの面の指令だけが最後の 1 件に畳まれ、返信つきと区切りは残る"
    );
}

#[test]
fn naming_makes_and_attaches_windows_on_the_tick_the_result_arrives_then_replays_held_in_order() {
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    assert_eq!(rig.requested(), vec![3], "組み立ての依頼は 1 件");
    assert!(!rig.wiring.attached(), "作成待ちのあいだは済んでいない");
    assert_eq!(
        rig.requests.borrow()[0].0.open_scopes,
        rig.window_scopes(),
        "依頼は開いているスコープを運ぶ"
    );
    assert_eq!(rig.window_scopes(), vec![0, 1], "結果が届くまで窓は無い");

    let shell = shell_target(3);
    let (show_tx, show_rx) = reply_channel::<PresentOutcome>();
    let (cache_tx, cache_rx) = reply_channel::<PresentOutcome>();
    let (hide_tx, hide_rx) = reply_channel::<PresentOutcome>();
    rig.route(show(shell, 0));
    rig.route(PresentCommand::ShowSurface {
        target: shell,
        surface_id: 10,
        binds: BindSet::default(),
        pattern: PatternState::default(),
        reply: Some(show_tx),
    });
    rig.route(shift(shell, 1));
    rig.route(PresentCommand::InvalidateCache {
        target: shell,
        reply: Some(cache_tx),
    });
    rig.route(shift(shell, 2));
    rig.route(PresentCommand::Hide {
        target: shell,
        reply: Some(hide_tx),
    });
    rig.route(shift(shell_target(0), 7));
    assert_eq!(
        rig.wiring.presenter().move_shift(shell_target(0)),
        (7, 0),
        "作成待ちでないスコープ宛ては待たせずに当てる"
    );
    // 同じ名指しがもう 1 度届いても、作成待ちなら依頼を増やさない。
    rig.name(3);
    rig.phase();
    assert_eq!(rig.requested(), vec![3]);
    assert_eq!(
        rig.wiring.scope_adds.pending[&3].held.len(),
        5,
        "続きの面の指令は最後の 1 件に畳んで預かる"
    );
    assert!(matches!(cache_rx.try_recv(), Ok(None)), "預かりは当てない");

    rig.deliver_real(0);
    let logs = capture_logs(|| rig.phase());

    assert_eq!(rig.window_scopes(), vec![0, 1, 3], "届いた巡に窓ができる");
    assert_eq!(rig.has_targets(3), (true, true), "同じ巡に装着まで済む");
    assert!(
        rig.wiring
            .presenter()
            .text_slot_view(balloon_target(3))
            .is_some()
            && !rig.wiring.unconnected_text.contains_key(&3),
        "同じ巡にバルーンの文字の層まで繋がる"
    );
    assert!(rig.wiring.attached(), "作成待ちが無くなった");
    assert_eq!(rig.window_notices(), 1);
    assert_eq!(count_level(&logs, "ERROR"), 0, "{logs:#?}");
    assert_eq!(
        logs.iter().filter(|l| l.contains("scope_added")).count(),
        1,
        "{logs:#?}"
    );

    assert!(
        matches!(show_rx.try_recv(), Ok(Some(Ok(_)))),
        "預かった面の指令が、できたばかりの窓へ同じ巡に当たる"
    );
    assert!(matches!(cache_rx.try_recv(), Ok(Some(Ok(())))));
    assert!(matches!(hide_rx.try_recv(), Ok(Some(Ok(())))));
    assert_eq!(
        (
            rig.wiring.presenter().move_shift(shell),
            rig.wiring.presenter().current_surface_id(shell)
        ),
        ((2, 0), None),
        "預かりは届いた順に当たる（後のずれが残り、面を出した後の非表示が効く）"
    );
    let at = |needle: &str| {
        let hits: Vec<usize> = logs
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(hits.len(), 1, "{needle} は 1 回だけ当たる: {logs:#?}");
        hits[0]
    };
    assert!(at("apply(InvalidateCache)") < at("apply(Hide)"));

    // 窓ができた後の指令は取り出しがそのまま当てる。
    let (tx, rx) = areka_actor::retained_channel();
    rig.wiring.rx = rx;
    tx.send(shift(shell, 9)).expect("線は生きている");
    run_drain_phase(&mut rig.wiring, SEAT, &mut rig.world);
    assert_eq!(rig.wiring.presenter().move_shift(shell), (9, 0));
}

#[test]
fn naming_scope_five_alone_does_not_make_the_scopes_in_between() {
    let mut rig = Rig::new();
    rig.name(5);
    rig.phase();
    assert_eq!(rig.requested(), vec![5]);
    rig.deliver(0, Ok(built(5)));
    rig.phase();
    assert_eq!(rig.window_scopes(), vec![0, 1, 5]);
    assert_eq!(rig.has_targets(5), (true, true));
    for scope in 2..5 {
        assert_eq!(rig.has_targets(scope), (false, false), "scope {scope}");
    }
}

#[test]
fn build_failure_marks_the_scope_failed_and_the_next_naming_retries() {
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.route(shift(shell_target(3), 1));
    rig.deliver(0, Err(build_error()));
    let logs = capture_logs(|| rig.phase());

    let errors: Vec<&String> = logs.iter().filter(|l| l.contains("level=ERROR")).collect();
    assert_eq!(errors.len(), 1, "{logs:#?}");
    assert!(
        errors[0].contains("scope_add_failed") && errors[0].contains("dropped_held=1"),
        "{errors:#?}"
    );
    assert!(rig.wiring.scope_adds.failed.contains(&3));
    assert!(rig.wiring.scope_adds.pending.is_empty());
    assert!(rig.wiring.attached());
    assert_eq!(rig.window_scopes(), vec![0, 1]);

    // 作れなかったスコープ宛ては、未装着の ERROR を出さずに読み捨てる。
    let logs = capture_logs(|| {
        rig.route(PresentCommand::Hide {
            target: shell_target(3),
            reply: None,
        });
        rig.phase();
    });
    assert_eq!(count_level(&logs, "ERROR"), 0, "{logs:#?}");
    assert_eq!(rig.requested(), vec![3], "名指しが無ければやり直さない");

    rig.name(3);
    rig.phase();
    assert_eq!(rig.requested(), vec![3, 3], "次の名指しでやり直す");
    assert!(!rig.wiring.scope_adds.failed.contains(&3));
    rig.deliver(1, Ok(built(3)));
    rig.phase();
    assert_eq!(rig.window_scopes(), vec![0, 1, 3]);
    assert_eq!(rig.has_targets(3), (true, true));
}

#[test]
fn a_dead_build_worker_fails_the_scope() {
    let mut rig = Rig::new();
    rig.name(4);
    rig.phase();
    rig.requests.borrow_mut().clear();
    let logs = capture_logs(|| rig.phase());
    assert_eq!(count_level(&logs, "ERROR"), 1, "{logs:#?}");
    assert!(logs.iter().any(|l| l.contains("worker_gone")), "{logs:#?}");
    assert!(rig.wiring.scope_adds.failed.contains(&4));
    assert!(rig.wiring.attached());
}

#[test]
fn missing_window_materials_fail_the_scope_without_leaving_a_window() {
    let mut rig = Rig::new();
    let _basis = rig
        .world
        .take_first_seat_state::<areka_placement::reset_pos::DefaultPlacementBasis>();
    rig.name(3);
    rig.phase();
    rig.deliver(0, Ok(built(3)));
    let logs = capture_logs(|| rig.phase());
    assert!(
        logs.iter()
            .any(|l| l.contains("level=ERROR") && l.contains("scope_add_failed")),
        "{logs:#?}"
    );
    assert!(rig.wiring.scope_adds.failed.contains(&3));
    assert_eq!(rig.window_scopes(), vec![0, 1]);
    assert_eq!(rig.has_targets(3), (false, false));
    assert_eq!(rig.window_notices(), 0);
}

#[test]
fn the_naming_line_is_left_alone_until_the_boot_attach_is_done() {
    let mut world = World::new();
    let mut wiring = bare_wiring(boot_assets());
    let requests = with_fake_builder(&mut wiring);
    let (named, rx) = mpsc::channel();
    wiring.scope_adds.rx = rx;
    named.send(ScopeNamed { scope: 3 }).expect("線は生きている");

    run_scope_add_phase(&mut wiring, SEAT, &mut world);
    assert!(requests.borrow().is_empty());
    assert!(wiring.scope_adds.failed.is_empty() && wiring.scope_adds.pending.is_empty());

    // 装着が済めば取り出す。材料を据えていない席では、理由を残して作れなかった印を付ける。
    wiring.attached = true;
    let logs = capture_logs(|| run_scope_add_phase(&mut wiring, SEAT, &mut world));
    assert!(requests.borrow().is_empty());
    assert!(wiring.scope_adds.failed.contains(&3));
    assert!(
        logs.iter()
            .any(|l| l.contains("level=ERROR") && l.contains("no_sources")),
        "{logs:#?}"
    );
}

#[test]
fn a_held_balloon_face_change_goes_through_the_face_writer_on_the_arrival_tick() {
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.route(show(balloon_target(3), 2));
    let balloon = two_face_balloon_root();
    rig.requests.borrow_mut()[0].0.balloon_root = balloon.path().to_path_buf();
    rig.deliver_real(0);
    rig.phase();

    assert_eq!(
        rig.wiring.presenter().current_surface_id(balloon_target(3)),
        Some(2),
        "前提: 預かった面の指令が当たり、バルーンは面 2 を出している"
    );
    assert_eq!(
        rig.wiring.balloon_faces[&3], 2,
        "預かりを当てて替わった面は、取り出しの後と同じ書き手を通る"
    );
}

/// 名指しの相が seriko へ送れなかったときに残す warn の数。
fn seriko_warns(logs: &[String]) -> usize {
    logs.iter()
        .filter(|l| l.contains("level=WARN") && l.contains("seriko へバルーンのアニメ表"))
        .count()
}

#[test]
fn seriko_gets_the_balloon_animation_table_and_the_facts_of_the_added_scope() {
    let mut rig = Rig::new();
    let seriko = seat_seriko(&mut rig.world);
    rig.name(3);
    rig.phase();
    rig.deliver(
        0,
        Ok(ScopeBuilt {
            balloon_table: lottery_balloon_table(),
            ..built(3)
        }),
    );
    let logs = capture_logs(|| rig.phase());
    assert_eq!(seriko_warns(&logs), 0, "{logs:#?}");

    let mut sink = seriko.sink.clone();
    let judged = Arc::new(AtomicUsize::new(0));
    let probe = {
        let judged = Arc::clone(&judged);
        CueProbe::new(move |_| {
            judged.fetch_add(1, Ordering::Relaxed);
        })
    };
    for scope in [3, 0, 4] {
        sink.emit_with(cue(scope, CueCommand::ShowSurface { id: 4_000 }), &probe);
    }
    assert_eq!(
        judged.load(Ordering::Relaxed),
        2,
        "入れ直した事実は足したスコープと前から在るスコープを診て、窓の無いスコープは診ない"
    );

    sink.emit(cue(3, CueCommand::BalloonSurface { key: "5".into() }));
    sink.send_tick(at_ms(0));
    sink.send_tick(at_ms(1000));
    let shown = seriko.finish();
    assert!(
        shown.iter().any(|c| matches!(
            c,
            DisplayCommand::ShowBalloon { scope, pattern, .. }
                if scope.as_str() == "3" && pattern.get(0).is_some_and(|f| f.surface_id == 6)
        )),
        "足したスコープのバルーンのアニメ表が seriko に届いている: {shown:#?}"
    );
}

#[test]
fn a_closed_seriko_leaves_one_warn_and_the_scope_is_still_added() {
    let mut rig = Rig::new();
    let seriko = seat_seriko(&mut rig.world);
    rig.name(3);
    rig.phase();
    seriko.finish();
    rig.deliver(0, Ok(built(3)));
    let logs = capture_logs(|| rig.phase());

    assert_eq!(seriko_warns(&logs), 1, "{logs:#?}");
    assert_eq!(rig.window_scopes(), vec![0, 1, 3]);
    assert_eq!(rig.has_targets(3), (true, true));
}

#[test]
fn no_seriko_sink_leaves_one_warn_and_the_scope_is_still_added() {
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.deliver(0, Ok(built(3)));
    let logs = capture_logs(|| rig.phase());

    let warns = logs
        .iter()
        .filter(|l| l.contains("level=WARN") && l.contains("seriko の送り手が無い"))
        .count();
    assert_eq!(warns, 1, "{logs:#?}");
    assert_eq!(rig.window_scopes(), vec![0, 1, 3]);
}

#[test]
fn settling_a_switch_without_seat_windows_warns_once_and_asks_for_no_build() {
    let mut world = World::new();
    world.insert_resource(NO_BODY);
    let mut wiring = bare_wiring(boot_assets());
    let requests = with_fake_builder(&mut wiring);
    let declared = BTreeSet::from([0, 1, 2]);

    let logs = capture_logs(|| {
        settle_after_switch(&mut wiring, SEAT, &mut world, Some(&declared));
    });

    let warns = logs
        .iter()
        .filter(|l| l.contains("level=WARN") && l.contains("scope_add_settle_no_windows"))
        .count();
    assert_eq!(warns, 1, "{logs:#?}");
    assert!(requests.borrow().is_empty());
}

#[test]
fn the_added_scope_box_markers_join_the_boot_ones_and_reach_the_text_layer() {
    let boot = BTreeMap::from([(
        ActorKey::from("0"),
        BTreeMap::from([(box_name("boot"), MarkerPair::default())]),
    )]);
    let added = BTreeMap::from([(box_name("added"), MarkerPair::default())]);
    let mut assets = boot_assets();
    assets.boxes.markers = boot.clone();
    let mut rig = Rig::booted(assets);
    assert_eq!(
        rig.wiring.scope_adds.box_markers, boot,
        "起動の装着が渡した表の写しを持つ"
    );

    rig.name(3);
    rig.phase();
    rig.deliver(
        0,
        Ok(ScopeBuilt {
            box_markers: added.clone(),
            ..built(3)
        }),
    );
    let ((), events) = log_capture_kit::capture(|| rig.phase());

    let mut merged = boot;
    merged.insert(ActorKey::from("3"), added);
    assert_eq!(rig.wiring.scope_adds.box_markers, merged);
    let handed: Vec<Option<&str>> = events
        .iter()
        .filter(|e| e.message().contains("箱の矢印の絵を受け取った"))
        .map(|e| e.field("boxes"))
        .collect();
    assert_eq!(
        handed,
        vec![Some("2")],
        "文字の層は起動のスコープと足したスコープを合わせた表を 1 回受け取る"
    );
}

#[test]
fn text_for_a_pending_scope_waits_without_a_warn_and_a_failed_build_forgets_it() {
    use wintf::ecs::world::tick_waker::testing;
    let _wake = crate::frame::test_support::tick_wake_lock();
    let mut rig = Rig::new();
    rig.name(3);
    rig.phase();
    rig.say(3, "待つ");
    testing::clear();
    assert_eq!(
        rig.text_warns(),
        0,
        "作成待ちのスコープの未解決は warn にしない"
    );
    assert!(testing::woken(), "作成待ちの間は次のフレームを起こす");

    rig.deliver(0, Err(build_error()));
    rig.phase();
    assert!(
        rig.wiring
            .runtime
            .borrow()
            .state()
            .actor_state(&ActorKey::from("3"))
            .is_none(),
        "作れなかったスコープの溜めた文字を忘れる"
    );
    rig.say(3, "失敗の後");
    assert_eq!(
        rig.text_warns(),
        1,
        "作成待ちの印も消え、未解決は warn に戻る（起こすのは印のある腕だけなので、起こし続けない）"
    );
}

#[path = "scope_remove_tests.rs"]
mod remove;

#[path = "scope_add_hold_tests.rs"]
mod hold;

#[path = "scope_add_move_hold_tests.rs"]
mod move_hold;

#[path = "scope_delta_tests.rs"]
mod delta;

#[path = "balloon_props_display_tests.rs"]
mod props_display;

#[path = "scope_add_scaling_tests.rs"]
mod scaling;

#[path = "scope_add_hidden_tests.rs"]
mod hidden;

/// 「常に手前に表示」がオンの間に足したスコープの窓にも、オフのときは付けない印が付く。
#[test]
fn an_added_scope_joins_the_stay_on_top_state() {
    for on in [true, false] {
        let mut rig = Rig::new();
        rig.wiring.window_state.on = on;
        rig.name(2);
        rig.phase();
        rig.deliver(0, Ok(built(2)));
        rig.phase();
        let gw = seat_windows(&rig.world, SEAT).expect("席の窓の表");
        let marked = [gw.char_window(2), gw.balloon_window(2)].map(|window| {
            let window = window.expect("足したスコープの窓");
            rig.world.get::<StayOnTop>(window).is_some()
        });
        assert_eq!(marked, [on; 2]);
    }
}
