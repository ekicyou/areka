use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use areka_emo_text::actor::{HitRectPx, ShownBox};
use areka_ghost::dispatcher::DispatcherMsg;
use areka_kanade::KanadeMsg;
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, GhostSeatNames, in_seat_map, in_seat_map_mut, put_in_seat_map,
};
use areka_placement::spawn::{BalloonWindowMarker, GhostWindowMarker};
use areka_runtime::balloon_hover::BalloonHover;
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::talk_lifecycle::TalkLifecycleSignal;
use areka_runtime::user_break_cue::NoUserBreakSignal;
use bevy_ecs::world::World;
use wintf::ecs::Point;
use wintf::ecs::pointer::{DoubleClick, Phase, PointerState};

use super::bind_pending_input;
use crate::balloon::on_balloon_pointer_moved;
use crate::balloon::test_support::{
    TWO_BOX_SHELL, anchor_row, box_name, empty_runtime, headless_runtime_wiring, row, zero_clock,
};
use crate::balloon::wire_balloon_choice;
use crate::choice_drain::{drain_choice_selections, wire_choice_drain};
use crate::shell_box::ShellBoxHover;
use crate::shell_box_handler::{BoxPoint, press_with_point};
use crate::user_break::{drain_no_user_break_signals, wire_user_break};
use crate::wire_mouse_input;

struct Seat {
    id: GhostSeatId,
    kanade: Receiver<KanadeMsg>,
    dispatcher: Receiver<DispatcherMsg>,
    lifecycle: Receiver<TalkLifecycleSignal>,
    flag: Sender<NoUserBreakSignal>,
}

/// 本番と同じ結線の口で入力の結線を作り、席を据えて移す。
fn seat(world: &mut World, name: &str) -> Seat {
    let id = GhostSeatIndex::allocate(
        world,
        GhostSeatNames {
            name: name.into(),
            sakura_name: name.into(),
        },
    )
    .0;
    let (kanade_tx, kanade) = mpsc::channel();
    let (dispatcher_tx, dispatcher) = mpsc::channel();
    let (flag, flag_rx) = mpsc::channel();
    let (lifecycle_tx, lifecycle) = mpsc::channel();
    wire_mouse_input(world, kanade_tx.clone(), "");
    wire_balloon_choice(world);
    wire_choice_drain(world, dispatcher_tx);
    wire_user_break(world, flag_rx, lifecycle_tx, kanade_tx, zero_clock());
    bind_pending_input(world, id);
    put_in_seat_map(
        world,
        id,
        headless_runtime_wiring(Rc::clone(&empty_runtime())),
    );
    Seat {
        id,
        kanade,
        dispatcher,
        lifecycle,
        flag,
    }
}

/// 両方の席が台本を再生している World。
fn two_talking_seats() -> (World, Seat, Seat) {
    let mut world = World::new();
    let a = seat(&mut world, "Alpha");
    let b = seat(&mut world, "Beta");
    for s in [&a, &b] {
        s.flag
            .send(NoUserBreakSignal::TalkStarted)
            .expect("受け端は席が持つ");
    }
    drain_no_user_break_signals(&mut world);
    for s in [&a, &b] {
        s.kanade.try_iter().for_each(drop);
    }
    (world, a, b)
}

/// 箱 a（0,0〜100,50）に当たった写し。選択肢の行は (10,10)〜(90,20) の 1 本。
fn on_box(active: bool) -> BoxPoint {
    BoxPoint {
        hit: Some(ShownBox {
            name: box_name(TWO_BOX_SHELL, "a"),
            element: 1,
            rect: HitRectPx {
                left: 0.0,
                top: 0.0,
                right: 100.0,
                bottom: 50.0,
            },
        }),
        rows: vec![row(0, 10.0, 10.0, 90.0, 20.0)],
        active,
        on_marker: false,
    }
}

fn pointer(at: (i32, i32), double_click: DoubleClick) -> PointerState {
    PointerState {
        client_point: Point { x: at.0, y: at.1 },
        double_click,
        left_down: true,
        ..Default::default()
    }
}

/// A の選択は A の dispatcher へだけ届き、B の再生中の台本へは何も送らない。
#[test]
fn a_selection_reaches_only_a_and_leaves_b_playing() {
    let (mut world, a, b) = two_talking_seats();

    assert!(press_with_point(
        &mut world,
        a.id,
        0,
        &pointer((50, 15), DoubleClick::None),
        on_box(true),
    ));
    drain_choice_selections(&mut world);

    let to_a: Vec<_> = a.dispatcher.try_iter().collect();
    assert!(
        matches!(to_a.as_slice(), [DispatcherMsg::Choice(_)]),
        "A へ選択が 1 件"
    );
    assert!(
        b.dispatcher.try_iter().next().is_none(),
        "B へは選択を送らない"
    );
    assert!(b.kanade.try_iter().next().is_none(), "B を中断しない");
    assert!(b.lifecycle.try_iter().next().is_none(), "B を隠さない");
}

fn press_anchor(world: &mut World, seat: GhostSeatId, id: &str) {
    let mut anchor = anchor_row(0, 10.0, 10.0, 90.0, 20.0);
    anchor.id = id.into();
    let point = BoxPoint {
        rows: vec![anchor],
        ..on_box(true)
    };
    assert!(press_with_point(
        world,
        seat,
        0,
        &pointer((50, 15), DoubleClick::None),
        point,
    ));
}

/// 席の文字の層が、飛び先 `x` と `y` を覚えているか。
fn visited(world: &World, seat: GhostSeatId) -> [bool; 2] {
    let wiring = in_seat_map::<RuntimeWiring>(world, seat).expect("文字の層の結線");
    ["x", "y"].map(|id| wiring.runtime().borrow().anchor_visited(id, &[]))
}

/// 押した飛び先の記録は席ごとに分かれ、席の文字の層を差し替えると、その席だけが空から始まる。
#[test]
fn visited_anchors_stay_in_their_seat_and_go_with_its_text_layer() {
    let (mut world, a, b) = two_talking_seats();

    press_anchor(&mut world, a.id, "x");
    press_anchor(&mut world, b.id, "y");
    assert_eq!(visited(&world, a.id), [true, false]);
    assert_eq!(visited(&world, b.id), [false, true]);

    put_in_seat_map(&mut world, a.id, headless_runtime_wiring(empty_runtime()));
    assert_eq!(visited(&world, a.id), [false, false]);
    assert_eq!(visited(&world, b.id), [false, true]);

    press_anchor(&mut world, a.id, "x");
    assert_eq!(visited(&world, a.id), [true, false], "新しい層へ覚える");
}

/// A の中断は A の台本だけを止め、B の台本は止めない。
#[test]
fn a_break_stops_only_a() {
    let (mut world, a, b) = two_talking_seats();

    assert!(press_with_point(
        &mut world,
        a.id,
        0,
        &pointer((50, 40), DoubleClick::Left),
        on_box(false),
    ));

    assert!(
        matches!(
            a.kanade.try_iter().collect::<Vec<_>>().as_slice(),
            [KanadeMsg::UserBreak { scope: 0, .. }]
        ),
        "A へ止める要求が 1 件"
    );
    assert_eq!(a.lifecycle.try_iter().count(), 1, "A を隠す");
    assert!(b.kanade.try_iter().next().is_none(), "B を止めない");
    assert!(b.lifecycle.try_iter().next().is_none(), "B を隠さない");
}

fn balloon_hovered(world: &World, seat: GhostSeatId) -> bool {
    in_seat_map::<BalloonHover>(world, seat).is_some_and(|h| h.is_balloon_hovered(0))
}

fn move_over_balloon(world: &mut World, seat: GhostSeatId) {
    let win = world
        .spawn((BalloonWindowMarker { scope: 0 }, GhostWindowMarker { seat }))
        .id();
    on_balloon_pointer_moved(world, win, win, &Phase::Bubble(PointerState::default()));
}

/// A のスコープ 0 のバルーンの上の滞在は、B のスコープ 0 のバルーンを滞在中にしない。
#[test]
fn hover_on_a_balloon_does_not_hover_b_balloon() {
    let (mut world, a, b) = two_talking_seats();

    move_over_balloon(&mut world, a.id);

    assert!(balloon_hovered(&world, a.id), "A のバルーンは滞在中");
    assert!(!balloon_hovered(&world, b.id), "B のバルーンは滞在中でない");
}

/// B を起こして結線しても、A のバルーンと箱の上の滞在は残る。
#[test]
fn binding_b_keeps_a_hover() {
    let mut world = World::new();
    let a = seat(&mut world, "Alpha");
    move_over_balloon(&mut world, a.id);
    in_seat_map_mut::<ShellBoxHover>(&mut world, a.id)
        .expect("A の箱の上の滞在の記録")
        .set(0, Some(box_name(TWO_BOX_SHELL, "a")));

    let b = seat(&mut world, "Beta");

    assert!(balloon_hovered(&world, a.id), "A のバルーンの滞在は残る");
    assert!(
        in_seat_map::<ShellBoxHover>(&world, a.id).is_some_and(|h| h.get(0).is_some()),
        "A の箱の滞在は残る"
    );
    assert!(!balloon_hovered(&world, b.id));
    assert!(
        in_seat_map::<ShellBoxHover>(&world, b.id).is_some_and(|h| h.get(0).is_none()),
        "B の箱の滞在の記録は空で置かれる"
    );
}
