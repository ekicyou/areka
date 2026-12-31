//! シェル・バルーンの切替の入口の断りと、受理の送りの順の決定論テスト（GPU なし）。

use crate::ghost_seats_test_support::seat_for_test;
use areka_interface::marks::BusyMarks;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat::SeatMapForTest as _;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use areka_emo_compose::BindSet;
use areka_seriko::{
    BindResolver, MockSurfaceOutput, SerikoLoopConfig, SurfaceResolver, spawn_seriko,
};
use log_capture_kit::{LineFormat, capture_lines};
use wintf::ecs::world::tick_waker::testing;

use super::*;
use crate::ghost_session::GhostSession;
use crate::ghost_switch::BUSY_INSTALL;

fn menu_or_script(origin: SkinOrigin) -> SkinRequest {
    SkinRequest {
        kind: SkinKind::Balloon,
        target: SkinSpec::Folder("planted".to_owned()),
        origin,
    }
}

fn lines_with(logs: &[String], event: &str) -> usize {
    logs.iter().filter(|l| l.contains(event)).count()
}

/// インストール中はメニューの要求だけを `Installing` で断り、台本の要求は断らない
/// （文脈の無い World なので台本は `NoContext` まで進む）。
#[test]
fn installing_refuses_menu_requests_only() {
    let mut world = World::new();
    world
        .get_resource_or_init::<BusyMarks>()
        .set(BUSY_INSTALL, true);

    let (menu, menu_logs) = capture_lines(LineFormat::LevelTargetFields, || {
        request_skin_switch(
            &mut world,
            GhostSeatId::FIRST,
            menu_or_script(SkinOrigin::Menu),
        )
    });
    let (script, script_logs) = capture_lines(LineFormat::LevelTargetFields, || {
        request_skin_switch(
            &mut world,
            GhostSeatId::FIRST,
            menu_or_script(SkinOrigin::Script { raise_event: false }),
        )
    });

    assert_eq!(
        (
            menu,
            lines_with(&menu_logs, "skin_switch_installing"),
            script,
            lines_with(&script_logs, "skin_switch_installing"),
        ),
        (SkinVerdict::Installing, 1, SkinVerdict::NoContext, 0),
        "(メニューの判定, 断りの行, 台本の判定, 断りの行) が違う"
    );
}

fn spawn_windows(world: &mut World, scopes: &[usize]) {
    let seat = areka_placement::test_support::ensure_first_seat(world);
    crate::ghost_seats_pair_test_support::spawn_seat_windows_for_test(world, seat, scopes, "A");
}

fn world_with_windows(scopes: &[usize]) -> World {
    let mut world = World::new();
    spawn_windows(&mut world, scopes);
    world
}

fn context(kanade: mpsc::Sender<KanadeMsg>) -> SwitchContext {
    SwitchContext {
        roots: areka_ghost::BasewareRoots::single(PathBuf::from("root")),
        ghost_dir: PathBuf::from("ghost"),
        kanade,
        current_shell: None,
        current_shell_dir: None,
        current_balloon: None,
        balloon_dir: PathBuf::from("balloon"),
        compose_mode: areka_emo_compose::ComposeMode::F16,
    }
}

fn candidate() -> SkinCandidate {
    SkinCandidate {
        dir: PathBuf::from("balloon2"),
        folder: "balloon2".to_owned(),
        name: None,
        hidden: false,
        shared: false,
    }
}

/// 受理の後半を、kanade の受信端が生きている／落ちている送出端で 1 回ずつ回し、
/// (判定, 送れなかった行, 組み立ての回数, 印の有無) を返す。
fn accept_once(receiver_alive: bool) -> (SkinVerdict, usize, usize, bool) {
    let (tx, rx) = mpsc::channel::<KanadeMsg>();
    let _rx = receiver_alive.then_some(rx);
    let ctx = context(tx);
    let mut world = world_with_windows(&[0, 1]);
    let spawned = Cell::new(0);
    let (verdict, logs) = capture_lines(LineFormat::LevelTargetFields, || {
        accept_skin_with(
            &mut world,
            GhostSeatId::FIRST,
            &ctx,
            SkinKind::Balloon,
            candidate(),
            None,
            |_| {
                spawned.set(spawned.get() + 1);
                mpsc::channel().1
            },
        )
    });
    (
        verdict,
        lines_with(&logs, "skin_switch_send_failed"),
        spawned.get(),
        world.first_seat_map::<SkinSwitchInFlight>().is_some(),
    )
}

/// kanade へ待ちを頼めなかった回は組み立てを起こさず印も置かない。頼めた回は 1 回だけ起こす。
#[test]
fn a_failed_gap_request_starts_no_build() {
    assert_eq!(
        (accept_once(false), accept_once(true)),
        (
            (SkinVerdict::NoContext, 1, 0, false),
            (SkinVerdict::Accepted, 0, 1, true),
        ),
        "(判定, 送れなかった行, 組み立ての回数, 印) が 送れない・送れる の順で違う"
    );
}

/// シェルとバルーンの組み立ての依頼は、どちらも文脈に写したゴーストの合成の色空間を運ぶ。
#[test]
fn both_skin_kinds_carry_the_ghosts_compose_mode() {
    let carried = |kind: SkinKind| {
        let (tx, _rx) = mpsc::channel::<KanadeMsg>();
        let mut seen = None;
        accept_skin_with(
            &mut world_with_windows(&[0, 1]),
            GhostSeatId::FIRST,
            &context(tx),
            kind,
            candidate(),
            None,
            |request| {
                seen = Some(match request {
                    SwitchBuildRequest::Shell { compose_mode, .. }
                    | SwitchBuildRequest::Balloon { compose_mode, .. } => compose_mode,
                });
                mpsc::channel().1
            },
        );
        seen
    };
    let f16 = Some(areka_emo_compose::ComposeMode::F16);
    assert_eq!(
        (carried(SkinKind::Shell), carried(SkinKind::Balloon)),
        (f16, f16)
    );
}

/// 起動の文脈・置き場（kanade の送出端と seriko の送り手）・結線をそろえた World と、kanade の受信端。
/// 根（記憶の置き場を含む）は返す一時の置き場の下。
fn world_with_context() -> (World, mpsc::Receiver<KanadeMsg>, temp_path_kit::TempPath) {
    let tmp = temp_path_kit::TempPath::under_target("shell-balloon-switch-context");
    let root = areka_ghost::BasewareRoot::new(tmp.child("root"));
    let (tx, kanade) = mpsc::channel();
    let seriko = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        areka_seriko::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    )
    .0;
    let mut world = World::new();
    world.insert_resource(crate::ghost_switch_test_support::boot_context(&root, "A"));
    seat_for_test(
        &mut world,
        GhostSession::for_test(Some(tx), root.ghost_dir("A")).with_seriko_sink(seriko),
    );
    world.put_first_seat_map(areka_runtime::frame::shared_test_support::wiring().1);
    spawn_windows(&mut world, &[0, 1]);
    (world, kanade, tmp)
}

fn balloon_named(name: &str) -> SkinRequest {
    SkinRequest {
        kind: SkinKind::Balloon,
        target: SkinSpec::Name(name.to_owned()),
        origin: SkinOrigin::Script { raise_event: false },
    }
}

/// 1 回の取り出しで同じ解けない名 3 件・解ける名・解けない名を渡すと、該当なしは 3 行・進行中は 1 行で、
/// 候補は 1 度だけ読む。受理の後は埋めた候補を捨て、次の要求で 1 度だけ読み直す。
#[test]
fn unresolved_names_in_one_drain_read_the_catalog_once() {
    let (mut world, _kanade, _tmp) = world_with_context();
    let (tx, rx) = mpsc::channel();
    wire_switch_rx(&mut world, GhostSeatId::FIRST, rx);
    for name in ["Nobody", "Nobody", "Nobody", "balloon2", "Nobody"] {
        tx.send(SkinRequestRaw {
            kind: SkinKind::Balloon,
            name: name.to_owned(),
            raise_event: false,
        })
        .expect("送れる");
    }
    let reads = Cell::new(0);
    let mut read = |_: SkinKind, _: &SwitchContext| {
        reads.set(reads.get() + 1);
        vec![candidate()]
    };

    let spawned = Cell::new(0);
    let mut spawn = |_| {
        spawned.set(spawned.get() + 1);
        mpsc::channel().1
    };

    let ((), logs) = capture_lines(LineFormat::LevelTargetFields, || {
        drain_switch_requests_with(&mut world, &mut read, &mut spawn)
    });
    let drained = (
        lines_with(&logs, "skin_switch_unknown"),
        lines_with(&logs, "skin_switch_busy"),
        reads.get(),
    );
    world.take_first_seat_map::<SkinSwitchInFlight>();
    let mut catalog = [None, None];
    let accepted = request_skin_switch_with(
        &mut world,
        GhostSeatId::FIRST,
        balloon_named("balloon2"),
        |_| 0,
        &mut catalog,
        &mut read,
        &mut spawn,
    );
    world.take_first_seat_map::<SkinSwitchInFlight>();
    let after = request_skin_switch_with(
        &mut world,
        GhostSeatId::FIRST,
        balloon_named("Nobody"),
        |_| 0,
        &mut catalog,
        &mut read,
        &mut spawn,
    );

    assert_eq!(
        (drained, accepted, after, reads.get(), spawned.get()),
        (
            (3, 1, 1),
            SkinVerdict::Accepted,
            SkinVerdict::NotFound,
            3,
            2
        ),
        "((取り出しの該当なし, 進行中, 読んだ回数), 受理, 受理の後, 読んだ回数の合計, 組み立ての回数): {logs:?}"
    );
}

/// シェルとバルーンの組み立ての依頼は、受理の時点の席の窓のスコープの列を運ぶ。
#[test]
fn both_skin_kinds_carry_the_seats_window_scopes() {
    let carried = |kind: SkinKind| {
        let mut world = world_with_windows(&[0, 2]);
        let (tx, _rx) = mpsc::channel::<KanadeMsg>();
        let mut seen = None;
        accept_skin_with(
            &mut world,
            GhostSeatId::FIRST,
            &context(tx),
            kind,
            candidate(),
            None,
            |request| {
                seen = Some(match request {
                    SwitchBuildRequest::Shell { scopes, .. }
                    | SwitchBuildRequest::Balloon { scopes, .. } => scopes,
                });
                mpsc::channel().1
            },
        );
        seen
    };
    assert_eq!(
        (carried(SkinKind::Shell), carried(SkinKind::Balloon)),
        (Some(vec![0, 2]), Some(vec![0, 2]))
    );
}

/// 席の窓が無ければ文脈なしの断りを 1 行だけ残し、kanade へ何も送らず組み立ても印も起こさない。
#[test]
fn a_seat_without_windows_starts_no_build() {
    let (tx, rx) = mpsc::channel::<KanadeMsg>();
    let mut world = World::new();
    let spawned = Cell::new(0);
    let (verdict, logs) = capture_lines(LineFormat::LevelTargetFields, || {
        accept_skin_with(
            &mut world,
            GhostSeatId::FIRST,
            &context(tx),
            SkinKind::Shell,
            candidate(),
            None,
            |_| {
                spawned.set(spawned.get() + 1);
                mpsc::channel().1
            },
        )
    });
    assert_eq!(
        (
            verdict,
            lines_with(&logs, "skin_switch_no_context"),
            logs.iter().filter(|l| l.contains("seat_windows")).count(),
            rx.try_recv().is_ok(),
            spawned.get(),
            world.first_seat_map::<SkinSwitchInFlight>().is_some(),
        ),
        (SkinVerdict::NoContext, 1, 1, false, 0, false),
        "(判定, 文脈なしの行, 窓の理由の行, kanade へ送ったか, 組み立ての回数, 印): {logs:?}"
    );
}

/// シェルの組み立ての依頼の欄は候補のフォルダから作る: ゴーストの中のシェルはフォルダ名、エイリアスと
/// 最上位のシェルは、ゴーストの中に同じ名前が在っても絶対パス。
#[test]
fn a_shell_outside_the_ghost_switches_with_its_absolute_folder() {
    let wip = PathBuf::from(r"C:\dev\wip");
    let alias = |ghost: &str, dir: &PathBuf| areka_ghost::ShellAlias {
        ghost: ghost.to_owned(),
        dir: dir.clone(),
    };
    let carried = |dir: &Path| {
        let (tx, _rx) = mpsc::channel::<KanadeMsg>();
        let mut ctx = context(tx);
        ctx.roots = ctx.roots.with_aliases(areka_ghost::Aliases {
            shells: vec![alias("Ghost", &wip)],
            ..Default::default()
        });
        let mut seen = None;
        accept_skin_with(
            &mut world_with_windows(&[0]),
            GhostSeatId::FIRST,
            &ctx,
            SkinKind::Shell,
            SkinCandidate {
                dir: dir.to_owned(),
                folder: "wip".to_owned(),
                name: None,
                hidden: false,
                shared: false,
            },
            None,
            |request| {
                if let SwitchBuildRequest::Shell { folder, .. } = request {
                    seen = Some(folder);
                }
                mpsc::channel().1
            },
        );
        seen
    };
    let top = PathBuf::from(r"C:\root\shell\wip");
    let (tx, _rx) = mpsc::channel::<KanadeMsg>();
    let inner = context(tx).ghost_dir.join("shell").join("wip");
    let absolute = |dir: &Path| Some(dir.to_string_lossy().into_owned());
    assert_eq!(
        (carried(&wip), carried(&top), carried(&inner)),
        (absolute(&wip), absolute(&top), Some("wip".to_owned()))
    );
}

/// シェルの切替を受けたら、組み立ての終わりを待たずに次の刻みを起こす。
#[test]
fn an_accepted_shell_switch_wakes_the_tick() {
    let _lock = testing::lock();
    let (mut world, _kanade, _tmp) = world_with_context();
    let verdict = request_skin_switch_with(
        &mut world,
        GhostSeatId::FIRST,
        SkinRequest {
            kind: SkinKind::Shell,
            ..balloon_named("balloon2")
        },
        |_| 0,
        &mut [None, None],
        &mut |_, _| vec![candidate()],
        &mut |_| {
            testing::clear();
            mpsc::channel().1
        },
    );
    assert_eq!((verdict, testing::woken()), (SkinVerdict::Accepted, true));
}
