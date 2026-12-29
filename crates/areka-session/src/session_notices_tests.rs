use std::path::PathBuf;
use std::sync::mpsc;

use areka_interface::layer_notice::{LayerNotice, tell, unsettled};
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadStage, ReloadTarget};
use areka_interface::skin::SkinKind;

use areka_kanade::{KanadeMsg, KanadeNotice, MouseButton, MouseEventKind};
use areka_placement::scope_add::remove_scope_windows;
use areka_placement::seat::{GhostSeatId, in_seat_map, in_seat_map_mut, put_in_seat_map};
use areka_placement::seat_windows::seat_windows;
use areka_runtime::balloon_hover::BalloonHover;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;
use wintf::ecs::Point;
use wintf::ecs::pointer::{DoubleClick, OnPointerPressed, Phase, PointerState};
use wintf::ecs::world::tick_waker::testing;

use crate::body_systems::{BodySystems, NO_BODY};
use crate::ghost_seats_pair_input_test_support::{FakeInputEnds, put_fake_input_for_test};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_seats_pair_wiring_test_support::{FakeWiringEnds, put_fake_wiring_for_test};

/// 本体の投げ込みと近道の受け手を付けた席。
#[derive(Resource, Default)]
struct BodyReceivers(Vec<GhostSeatId>);

struct Seat {
    id: GhostSeatId,
    input: FakeInputEnds,
    _wiring: FakeWiringEnds,
    _kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn seat(world: &mut World, name: &str, scopes: Vec<usize>) -> Seat {
    let (kanade, session_kanade) = mpsc::channel();
    let (notice_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        world,
        SeatFixture {
            name: name.to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from(format!("ghost/{name}")),
            kanade,
            notices,
            scopes,
        },
    );
    Seat {
        id,
        input: put_fake_input_for_test(world, id),
        _wiring: put_fake_wiring_for_test(world, id),
        _kanade: session_kanade,
        _notices: notice_tx,
    }
}

fn world_with_receivers() -> World {
    let mut world = World::new();
    areka_input::seat_route::register_notice_receiver(&mut world);
    super::register_notice_receiver(&mut world);
    world.init_resource::<BodyReceivers>();
    world.insert_resource(BodySystems {
        after_balloon_pointer: |w, seat| w.resource_mut::<BodyReceivers>().0.push(seat),
        ..NO_BODY
    });
    world
}

fn deliver(world: &mut World, notice: LayerNotice) {
    let _wakes = testing::lock();
    tell(world, notice);
    drain_layer_notices(world);
}

fn windows_changed(world: &mut World, seat: GhostSeatId) {
    deliver(world, LayerNotice::SeatWindowsChanged { seat });
}

/// 差し替えの相の終わりの知らせで、その席の読み直しが 1 回だけ終わる。
#[test]
fn a_finished_skin_phase_ends_the_reload_of_its_seat_once() {
    let mut world = world_with_receivers();
    let a = seat(&mut world, "Alpha", vec![0]);
    let b = seat(&mut world, "Beta", vec![0]);
    for s in [a.id, b.id] {
        put_in_seat_map(
            &mut world,
            s,
            ReloadInFlight {
                target: ReloadTarget::Shell,
                origin: ReloadOrigin::Script,
                ghost: String::new(),
                stage: ReloadStage::Skins {
                    queue: Default::default(),
                    applied: false,
                    reserved: Some((SkinKind::Shell, PathBuf::from("shell/master"))),
                },
            },
        );
    }

    let ((), events) = log_capture_kit::capture(|| {
        deliver(
            &mut world,
            LayerNotice::SkinPhaseEnded {
                seat: a.id,
                kind: SkinKind::Shell,
                dir: PathBuf::from("shell/master"),
            },
        );
        windows_changed(&mut world, a.id);
    });

    let ends: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("reload_failed"))
        .map(|e| e.field_str("reason"))
        .collect();
    assert_eq!(ends, [Some("skin_failed")]);
    assert!(in_seat_map::<ReloadInFlight>(&world, a.id).is_none());
    assert!(in_seat_map::<ReloadInFlight>(&world, b.id).is_some());
    assert_eq!(unsettled(&world), None);
}

/// 受け手を登録する入口は `register_systems` で、入力の受け手も一緒に据わる。
#[test]
fn registering_the_systems_seats_the_input_and_session_receivers() {
    let mut world = World::new();
    world.init_resource::<bevy_ecs::schedule::Schedules>();
    world.insert_non_send(wintf::AppExit::new());
    world.init_resource::<BodyReceivers>();
    crate::ghost_session::register_systems(
        &mut world,
        BodySystems {
            after_balloon_pointer: |w, seat| w.resource_mut::<BodyReceivers>().0.push(seat),
            ..NO_BODY
        },
    );
    let a = seat(&mut world, "Alpha", vec![0]);
    let win = seat_windows(&world, a.id)
        .and_then(|gw| gw.char_window(0))
        .expect("キャラ窓");
    assert!(world.get::<OnPointerPressed>(win).is_none());

    windows_changed(&mut world, a.id);

    assert!(world.get::<OnPointerPressed>(win).is_some());
    assert_eq!(world.resource::<BodyReceivers>().0, vec![a.id]);
}

/// 窓が増えた席では、足した窓に受け手が付き、そのクリックの Reference はそのスコープの番号で
/// その席のゴーストにだけ届く。投げ込みと近道の受け手もその席へ付く。
#[test]
fn added_window_gets_receivers_and_its_click_reaches_only_its_seat() {
    let mut world = world_with_receivers();
    let a = seat(&mut world, "Alpha", vec![0, 1, 3]);
    let b = seat(&mut world, "Beta", vec![0, 1]);
    let win = seat_windows(&world, a.id)
        .and_then(|gw| gw.char_window(3))
        .expect("スコープ 3 のキャラ窓");
    assert!(world.get::<OnPointerPressed>(win).is_none());

    windows_changed(&mut world, a.id);

    let pressed = world.get::<OnPointerPressed>(win).expect("押下の受け手").0;
    let double = PointerState {
        client_point: Point { x: 10, y: 10 },
        left_down: true,
        double_click: DoubleClick::Left,
        ..Default::default()
    };
    pressed(&mut world, win, win, &Phase::Bubble(double));

    let got: Vec<(u32, MouseEventKind)> = a
        .input
        .kanade
        .try_iter()
        .filter_map(|m| match m {
            KanadeMsg::Mouse(input) => Some((input.scope, input.kind)),
            _ => None,
        })
        .collect();
    assert!(
        got.iter().any(|(scope, kind)| *scope == 3
            && matches!(
                kind,
                MouseEventKind::DoubleClick {
                    button: MouseButton::Left
                }
            )),
        "{got:?}"
    );
    assert_eq!(b.input.kanade.try_iter().count(), 0, "B へは何も届かない");
    assert_eq!(world.resource::<BodyReceivers>().0, vec![a.id]);
}

/// 窓を外した後の知らせで、外したスコープの入力の覚えが消え、ほかの席の覚えは残る。
#[test]
fn removed_scope_leaves_no_input_memory_and_other_seats_keep_theirs() {
    let mut world = world_with_receivers();
    let a = seat(&mut world, "Alpha", vec![0, 1, 3]);
    let b = seat(&mut world, "Beta", vec![0, 1, 3]);
    for s in [a.id, b.id] {
        windows_changed(&mut world, s);
        in_seat_map_mut::<BalloonHover>(&mut world, s)
            .expect("滞在の覚え")
            .set_balloon_hover(3);
    }

    assert!(remove_scope_windows(&mut world, a.id, 3));
    windows_changed(&mut world, a.id);

    let hovered = |world: &World, s| {
        in_seat_map::<BalloonHover>(world, s)
            .unwrap()
            .is_balloon_hovered(3)
    };
    assert!(!hovered(&world, a.id));
    assert!(hovered(&world, b.id));
}

/// 入力の結線を席へ移す前に届いても、起動の閉包が受け手を付けた窓へ重ねて届いても壊れない。
#[test]
fn a_notice_before_input_wiring_and_repeated_notices_are_harmless() {
    let mut world = world_with_receivers();
    let (kanade, _rx) = mpsc::channel();
    let (_tx, notices) = mpsc::channel();
    let id = add_seat_for_test(
        &mut world,
        SeatFixture {
            name: "Alpha".to_string(),
            sakura_name: String::new(),
            ghost_dir: PathBuf::from("ghost/Alpha"),
            kanade,
            notices,
            scopes: vec![0, 1, 2],
        },
    );
    crate::ghost_session::attach_window_receivers(&mut world, id);
    assert!(remove_scope_windows(&mut world, id, 2));
    windows_changed(&mut world, id);
    windows_changed(&mut world, id);

    let gw = seat_windows(&world, id).expect("席の窓");
    assert_eq!(gw.scopes().collect::<Vec<_>>(), vec![0, 1]);
    for scope in [0, 1] {
        let win = gw.char_window(scope).expect("キャラ窓");
        assert!(world.get::<OnPointerPressed>(win).is_some());
    }
    assert_eq!(world.resource::<BodyReceivers>().0, vec![id, id, id]);
}
