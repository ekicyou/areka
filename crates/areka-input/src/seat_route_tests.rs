use std::sync::mpsc;

use areka_emo_text::scroll_marker::WheelLines;
use areka_kanade::{CloseReason, KanadeMsg};
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, GhostSeatNames, in_seat_map, in_seat_map_mut,
};
use areka_placement::spawn::{CharWindowMarker, GhostWindowMarker};
use areka_runtime::balloon_hover::BalloonHover;
use bevy_ecs::hierarchy::ChildOf;
use log_capture_kit::capture;
use wintf::ecs::Window;
use wintf::ecs::pointer::{Phase, PointerState};

use super::*;
use crate::balloon::{BalloonWiring, wire_balloon_choice};
use crate::shell_box::ShellBoxHover;
use crate::{MouseWiring, wire_mouse_input};

fn seat(world: &mut World, name: &str) -> GhostSeatId {
    GhostSeatIndex::allocate(
        world,
        GhostSeatNames {
            name: name.into(),
            sakura_name: name.into(),
        },
    )
    .0
}

fn char_window(world: &mut World, seat: GhostSeatId) -> Entity {
    world
        .spawn((CharWindowMarker { scope: 0 }, GhostWindowMarker { seat }))
        .id()
}

fn closes(rx: &mpsc::Receiver<KanadeMsg>) -> usize {
    rx.try_iter()
        .filter(|m| matches!(m, KanadeMsg::CloseRequest { .. }))
        .count()
}

/// 席 B を結線しても、席 A のマウスの結線は A の kanade へ送り続ける。
#[test]
fn binding_seat_b_leaves_seat_a_wired_to_its_own_kanade() {
    let mut world = World::new();
    let (a, b) = (seat(&mut world, "a"), seat(&mut world, "b"));
    let (a_tx, a_rx) = mpsc::channel();
    let (b_tx, b_rx) = mpsc::channel();

    wire_mouse_input(&mut world, a_tx, "");
    wire_balloon_choice(&mut world);
    bind_pending_input(&mut world, a);
    wire_mouse_input(&mut world, b_tx, "");
    wire_balloon_choice(&mut world);
    bind_pending_input(&mut world, b);

    in_seat_map_mut::<MouseWiring>(&mut world, a)
        .expect("A の結線")
        .send_close_request(CloseReason::User { scope: 0 });
    assert_eq!((closes(&a_rx), closes(&b_rx)), (1, 0));
    in_seat_map_mut::<MouseWiring>(&mut world, b)
        .expect("B の結線")
        .send_close_request(CloseReason::User { scope: 0 });
    assert_eq!((closes(&a_rx), closes(&b_rx)), (0, 1));
    assert!(in_seat_map::<BalloonWiring>(&world, a).is_some());
    assert!(in_seat_map::<BalloonWiring>(&world, b).is_some());
}

/// 窓の席に結線が無いときは、席と entity の欄つきで警告を 1 件残して捨てる。
#[test]
fn unresolved_seat_wiring_warns_with_seat_and_entity() {
    let mut world = World::new();
    let a = seat(&mut world, "a");
    let window = char_window(&mut world, a);
    let bare = world.spawn(CharWindowMarker { scope: 0 }).id();

    let (found, events) = capture(|| {
        (
            seat_wiring::<MouseWiring>(&world, window).is_some(),
            seat_wiring::<MouseWiring>(&world, bare).is_some(),
        )
    });

    assert_eq!(found, (false, false));
    let warns: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("input_seat_unresolved"))
        .collect();
    assert_eq!(warns.len(), 2, "{events:?}");
    assert!(warns.iter().all(|e| e.level == tracing::Level::WARN));
    assert_eq!(
        warns[0].field("seat"),
        Some(format!("{:?}", Some(a)).as_str())
    );
    assert_eq!(
        warns[0].field("entity"),
        Some(format!("{window:?}").as_str())
    );
    assert_eq!(warns[1].field("seat"), Some("None"));
}

/// 席の入力の結線を消すのはその席だけ。
#[test]
fn forget_seat_input_drops_only_that_seat() {
    let mut world = World::new();
    let (a, b) = (seat(&mut world, "a"), seat(&mut world, "b"));
    for s in [a, b] {
        wire_mouse_input(&mut world, mpsc::channel().0, "");
        wire_balloon_choice(&mut world);
        bind_pending_input(&mut world, s);
    }

    forget_seat_input(&mut world, a);

    assert!(in_seat_map::<MouseWiring>(&world, a).is_none());
    assert!(in_seat_map::<BalloonWiring>(&world, a).is_none());
    assert!(in_seat_map::<MouseWiring>(&world, b).is_some());
    assert!(in_seat_map::<BalloonWiring>(&world, b).is_some());
    assert!(in_seat_map::<BalloonHover>(&world, a).is_none());
    assert!(in_seat_map::<ShellBoxHover>(&world, a).is_none());
    assert!(in_seat_map::<BalloonHover>(&world, b).is_some());
    assert!(in_seat_map::<ShellBoxHover>(&world, b).is_some());
}

/// 結線の無い席の窓の上の移動と毎フレームの見張りは、窓ごとに 1 度だけ警告する。
#[test]
fn unwired_seat_window_warns_once_per_window() {
    let mut world = World::new();
    let (a, b) = (seat(&mut world, "a"), seat(&mut world, "b"));
    wire_mouse_input(&mut world, mpsc::channel().0, "");
    bind_pending_input(&mut world, b);
    let window = world
        .spawn((
            Window::default(),
            CharWindowMarker { scope: 0 },
            GhostWindowMarker { seat: a },
        ))
        .id();
    world.spawn((ChildOf(window), PointerState::default()));
    let moved = Phase::Bubble(PointerState::default());

    let (_, events) = capture(|| {
        for _ in 0..2 {
            crate::on_char_pointer_moved(&mut world, window, window, &moved);
            crate::char_watch::char_watch_with(&mut world, || WheelLines::Lines(3));
        }
    });

    let warns: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("input_seat_unresolved"))
        .collect();
    assert_eq!(warns.len(), 1, "{events:?}");
    assert_eq!(
        warns[0].field("entity"),
        Some(format!("{window:?}").as_str())
    );
}

/// 汲まれていない選択の知らせを持つ席の入力の結線を据え直すと、捨てた数が記録に残る。
#[test]
fn rebinding_a_seat_with_unread_selections_logs_what_it_drops() {
    let mut world = World::new();
    let a = seat(&mut world, "a");
    wire_balloon_choice(&mut world);
    bind_pending_input(&mut world, a);
    let sent = in_seat_map::<BalloonWiring>(&world, a)
        .expect("A の結線")
        .send_selection(crate::balloon::ChoiceSelection {
            kind: areka_emo_text::state::SpanKind::Choice,
            id: "OnA".into(),
            label: "A".into(),
            scope: 0,
            references: Vec::new(),
        });
    assert!(sent);

    wire_balloon_choice(&mut world);
    let ((), events) = capture(|| bind_pending_input(&mut world, a));

    let dropped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("seat_input_requests_dropped"))
        .collect();
    assert_eq!(dropped.len(), 1, "{events:?}");
    assert_eq!(dropped[0].level, tracing::Level::WARN);
    assert_eq!(dropped[0].field("seat"), Some(a.to_string().as_str()));
    assert_eq!(dropped[0].field_str("ghost"), Some("a"));
    assert_eq!(dropped[0].field("choice"), Some("1"));
    assert_eq!(dropped[0].field("user_break"), Some("0"));
}
