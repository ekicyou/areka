//! 2 体の World で、シェル・バルーンの切り替えの完了が求めた席にだけ効く檻。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_actor::reply_channel;
use areka_emo_compose::BindSet;
use areka_ghost::BasewareRoot;
use areka_kanade::{KanadeMsg, KanadeNotice, TalkGap};
use areka_placement::seat::{GhostSeatId, in_seat_map, put_in_seat_map};
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::frame::test_support::{headless_wiring_with, zero_clock};
use areka_runtime::shell_balloon_resolve::SkinCandidate;
use areka_runtime::shell_tooltip_table::ShellTooltipTable;
use areka_runtime::skin_switch::{SkinSwitchInFlight, SkinSwitchStage};
use areka_runtime::switch_assets::{SwapBuilt, SwapSlot, SwitchBuildError};
use areka_seriko::{
    BindResolver, MockSurfaceOutput, SerikoLoopConfig, SurfaceResolver, spawn_seriko,
};
use areka_session::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use areka_session::ghost_session::{GhostSeats, GhostSession, seat_current};
use areka_session::ghost_switch_test_support::boot_context;
use areka_session::shell_balloon_switch::SkinKind;
use bevy_ecs::world::World;

use super::run_switch_phase;
use super::tests::{balloon_built, shell_built};

struct Seat {
    id: GhostSeatId,
    wiring: RuntimeWiring,
    swap_slot: SwapSlot,
    kanade: Receiver<KanadeMsg>,
    _notices: Sender<KanadeNotice>,
    _seriko: areka_actor::ActorHandle,
}

/// 席を据え、seriko の送り手を持つセッションへ替え、席ごとの置き場を持つ結線を組む。
fn seat(world: &mut World, name: &str) -> Seat {
    let (kanade_tx, kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade: kanade_tx.clone(),
            notices,
            scopes: vec![0, 1],
        },
    );
    let (sink, seriko) = spawn_seriko(
        SurfaceResolver::new(BTreeMap::new()),
        areka_seriko::DefaultBinds::uniform(BindSet::default()),
        BindResolver::empty(),
        SerikoLoopConfig::disabled(),
        MockSurfaceOutput::new(),
    );
    let session = GhostSession::for_test(Some(kanade_tx), PathBuf::from(format!("ghost/{name}")))
        .with_seriko_sink(sink);
    world.non_send_mut::<GhostSeats>().put(id, session);
    let swap_slot = SwapSlot::default();
    let mut wiring = headless_wiring_with(areka_actor::retained_channel().1, zero_clock());
    wiring.swap_slot = Arc::downgrade(&swap_slot);
    Seat {
        id,
        wiring,
        swap_slot,
        kanade,
        _notices: notice_tx,
        _seriko: seriko,
    }
}

/// 待ちの段の印を席へ置き、切れ目の返事と資産づくりの結果の送り手を返す。
fn waiting_mark(
    world: &mut World,
    seat: GhostSeatId,
    kind: SkinKind,
) -> (
    areka_actor::ReplySender<TalkGap>,
    Sender<Result<SwapBuilt, SwitchBuildError>>,
) {
    let (gap_tx, gap_rx) = reply_channel();
    let (build_tx, build_rx) = mpsc::channel();
    put_in_seat_map(
        world,
        seat,
        SkinSwitchInFlight {
            kind,
            target: SkinCandidate {
                dir: PathBuf::from("target/fluffy"),
                folder: "fluffy".to_owned(),
                name: None,
                hidden: false,
                shared: false,
            },
            stage: SkinSwitchStage::Waiting {
                gap: Some(gap_rx),
                gap_result: None,
                build: build_rx,
                built: None,
            },
        },
    );
    (gap_tx, build_tx)
}

fn frame(world: &mut World, seats: &mut [&mut Seat]) {
    for s in seats {
        run_switch_phase(&mut s.wiring, s.id, world);
    }
}

/// B の切れ目の返事と資産を届け、置き場の荷物へ返信して切り替えを終える。
fn switch_b(
    world: &mut World,
    a: &mut Seat,
    b: &mut Seat,
    gap_b: areka_actor::ReplySender<TalkGap>,
    build_b: Sender<Result<SwapBuilt, SwitchBuildError>>,
    built: SwapBuilt,
) {
    build_b.send(Ok(built)).unwrap();
    gap_b
        .send(TalkGap::Reached {
            marked: None,
            script: None,
        })
        .unwrap();
    frame(world, &mut [a, b]);
    let payload = b
        .swap_slot
        .lock()
        .unwrap()
        .take()
        .expect("B の置き場に荷物");
    for (_, reply) in payload.replies {
        reply.send(Ok(())).unwrap();
    }
    frame(world, &mut [a, b]);
}

fn balloon_folder(world: &World, seat: GhostSeatId) -> Option<String> {
    seat_current(world, seat)?.balloon.folder.clone()
}

fn raised(rx: &Receiver<KanadeMsg>) -> Vec<String> {
    rx.try_iter()
        .filter_map(|m| match m {
            KanadeMsg::RaiseEvent { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

fn mark(world: &World, seat: GhostSeatId) -> Option<&'static str> {
    in_seat_map::<SkinSwitchInFlight>(world, seat).map(|m| match m.stage {
        SkinSwitchStage::Waiting { .. } => "waiting",
        SkinSwitchStage::Committed { .. } => "committed",
    })
}

fn pair_world() -> World {
    let mut world = World::new();
    world.insert_resource(wintf::ecs::FrameTime(dola::time::testing::at_ms(1_000)));
    areka_session::hooks::install(&mut world);
    world.insert_resource(boot_context(
        &BasewareRoot::new(PathBuf::from("switch_seat_pair_tests/root")),
        "Alpha",
    ));
    world
}

/// B のバルーンの切り替えは B の置き場の返信で済み、今のバルーンと通知は B にだけ届く（A は待ちのまま）。
#[test]
fn balloon_switch_on_b_finishes_only_on_b() {
    let mut world = pair_world();
    let mut a = seat(&mut world, "Alpha");
    let mut b = seat(&mut world, "Beta");
    let _a_lines = waiting_mark(&mut world, a.id, SkinKind::Balloon);
    let (gap_b, build_b) = waiting_mark(&mut world, b.id, SkinKind::Balloon);
    let a_balloon = balloon_folder(&world, a.id);

    switch_b(&mut world, &mut a, &mut b, gap_b, build_b, balloon_built());

    assert_eq!(
        (
            balloon_folder(&world, b.id),
            raised(&b.kanade),
            mark(&world, b.id),
        ),
        (
            Some("fluffy".to_owned()),
            vec!["OnBalloonChange".to_owned()],
            None
        ),
        "B: (今のバルーン, 通知, 印)"
    );
    assert_eq!(
        (
            balloon_folder(&world, a.id),
            raised(&a.kanade),
            a.swap_slot.lock().unwrap().is_none(),
            mark(&world, a.id),
        ),
        (a_balloon, Vec::<String>::new(), true, Some("waiting")),
        "A: (今のバルーン, 通知, 置き場は空, 印)"
    );
}

/// 起動で持った定義に、台本の SET（替える・足す）を重ねる。
fn plant_tooltips(seat: &Seat, name: &str) {
    let table = seat.wiring.shell_tooltips();
    table.set_by_name(0, "Head", name).unwrap();
    table.set_by_name(1, "Added", name).unwrap();
}

fn tooltips(table: &ShellTooltipTable) -> [Option<String>; 2] {
    [(0, "Head"), (1, "Added")].map(|(scope, name)| table.by_name(scope, name).map(|e| e.text))
}

/// B のシェルの切り替えは B の定義リストの中身だけを新しいシェルのものへ戻し、前に受け取った取っ手からも
/// 見える。A の定義リストは変わらない。
#[test]
fn shell_switch_on_b_replaces_only_the_tooltips_of_b() {
    let mut world = pair_world();
    let mut a = seat(&mut world, "Alpha");
    let mut b = seat(&mut world, "Beta");
    plant_tooltips(&a, "alpha");
    plant_tooltips(&b, "beta");
    let earlier = b.wiring.property_tables().shell_tooltips;
    let (gap_b, build_b) = waiting_mark(&mut world, b.id, SkinKind::Shell);
    let mut built = shell_built();
    let SwapBuilt::Shell { assets, .. } = &mut built else {
        unreachable!("shell_built はシェルの荷物")
    };
    assets.tooltips.set_by_name(0, "Head", "new shell").unwrap();

    switch_b(&mut world, &mut a, &mut b, gap_b, build_b, built);

    let new_shell = [Some("new shell".to_owned()), None];
    assert_eq!(
        (
            mark(&world, b.id),
            tooltips(b.wiring.shell_tooltips()),
            tooltips(&earlier),
            tooltips(a.wiring.shell_tooltips()),
        ),
        (
            None,
            new_shell.clone(),
            new_shell,
            [Some("alpha".to_owned()), Some("alpha".to_owned())],
        ),
        "(B の印, B の表, 前に受け取った B の取っ手, A の表)"
    );
}
