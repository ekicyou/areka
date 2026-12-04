use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

use areka_emo_text::scroll_marker::WheelLines;
use areka_kanade::{ClickButton, KanadeMsg, KanadeNotice, MouseButton, MouseEventKind};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use wintf::ecs::drag::{DragStartEvent, OnDragStart};
use wintf::ecs::pointer::{ButtonReleased, DoubleClick, Phase, PointerState, WheelDelta};
use wintf::ecs::{PhysicalPoint, Point, WindowPos};

use super::{FakeInputEnds, put_fake_input_for_test};
use crate::ghost_seats_pair_test_support::{SeatFixture, add_seat_for_test};
use crate::ghost_seats_pair_wiring_test_support::{FakeWiringEnds, put_fake_wiring_for_test};

struct Seat {
    id: GhostSeatId,
    input: FakeInputEnds,
    _wiring: FakeWiringEnds,
    _session_kanade: mpsc::Receiver<KanadeMsg>,
    _notices: mpsc::Sender<KanadeNotice>,
}

fn seat(world: &mut World, name: &str) -> Seat {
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
            scopes: vec![0, 1],
        },
    );
    let wiring = put_fake_wiring_for_test(world, id);
    let input = put_fake_input_for_test(world, id);
    areka_input::attach_char_pointer_handlers(world, id);
    Seat {
        id,
        input,
        _wiring: wiring,
        _session_kanade: session_kanade,
        _notices: notice_tx,
    }
}

fn char_window(world: &World, seat: GhostSeatId) -> Entity {
    seat_windows(world, seat)
        .expect("席に窓の正本がある")
        .char_window(0)
        .expect("スコープ 0 のキャラ窓")
}

fn mouse_kinds(rx: &mpsc::Receiver<KanadeMsg>) -> Vec<MouseEventKind> {
    rx.try_iter()
        .filter_map(|m| match m {
            KanadeMsg::Mouse(input) => Some(input.kind),
            _ => None,
        })
        .collect()
}

fn bubble(state: PointerState) -> Phase<PointerState> {
    Phase::Bubble(state)
}

/// A の窓の移動・クリック・ダブルクリック・ホイール・なでる・ドラッグは A の偽の kanade にだけ届く。
#[test]
fn mouse_on_a_window_reaches_only_a() {
    let mut world = World::new();
    let a = seat(&mut world, "Alpha");
    let b = seat(&mut world, "Beta");
    let win = char_window(&world, a.id);
    let at = Point { x: 10, y: 10 };

    let moved = PointerState {
        client_point: at,
        ..Default::default()
    };
    areka_input::on_char_pointer_moved(&mut world, win, win, &bubble(moved));

    let double = PointerState {
        client_point: at,
        left_down: true,
        double_click: DoubleClick::Left,
        ..Default::default()
    };
    assert!(areka_input::on_char_pointer_pressed(
        &mut world,
        win,
        win,
        &bubble(double)
    ));
    let press = PointerState {
        client_point: at,
        left_down: true,
        ..Default::default()
    };
    areka_input::on_char_pointer_pressed(&mut world, win, win, &bubble(press));
    let release = PointerState {
        client_point: at,
        released: ButtonReleased {
            left: true,
            ..Default::default()
        },
        ..Default::default()
    };
    areka_input::click::on_char_pointer_released(&mut world, win, win, &bubble(release));

    // 絵の当たった所（窓の子）。窓そのものの上は透けた所でホイールを送らない。
    world.spawn((
        bevy_ecs::hierarchy::ChildOf(win),
        PointerState {
            client_point: at,
            wheel: WheelDelta {
                vertical: 120,
                horizontal: 0,
            },
            ..Default::default()
        },
    ));
    areka_input::char_watch::char_watch_with(&mut world, || WheelLines::Lines(3));

    if let Some(mut pos) = world.get_mut::<WindowPos>(win) {
        pos.position = Some(PhysicalPoint::new(100, 100));
    } else {
        world.entity_mut(win).insert(WindowPos {
            position: Some(PhysicalPoint::new(100, 100)),
            ..Default::default()
        });
    }
    let drag = world.get::<OnDragStart>(win).expect("ドラッグの受け手").0;
    drag(
        &mut world,
        win,
        win,
        &Phase::Bubble(DragStartEvent {
            target: win,
            position: PhysicalPoint::new(110, 110),
            timestamp: Instant::now(),
        }),
    );

    let got = mouse_kinds(&a.input.kanade);
    let has = |pred: &dyn Fn(&MouseEventKind) -> bool| got.iter().any(pred);
    assert!(has(&|k| matches!(k, MouseEventKind::Move)), "{got:?}");
    assert!(
        has(&|k| matches!(
            k,
            MouseEventKind::DoubleClick {
                button: MouseButton::Left
            }
        )),
        "{got:?}"
    );
    assert!(
        has(&|k| matches!(
            k,
            MouseEventKind::ButtonUp {
                button: ClickButton::Left,
                ..
            }
        )),
        "{got:?}"
    );
    assert!(has(&|k| matches!(k, MouseEventKind::Hover(_))), "{got:?}");
    assert!(
        has(&|k| matches!(k, MouseEventKind::Wheel { .. })),
        "{got:?}"
    );
    assert!(has(&|k| matches!(k, MouseEventKind::DragStart)), "{got:?}");
    assert_eq!(mouse_kinds(&b.input.kanade), vec![], "B へは何も届かない");
}
