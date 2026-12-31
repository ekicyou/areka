//! 送れたマウスの操作が応答の履歴に積まれることの檻。

use std::sync::mpsc;

use areka_kanade::{
    ClickButton, CloseReason, HoverEdge, KanadeMsg, MouseButton, MouseEventKind, MouseInput,
};
use areka_runtime::hit_region::HitRegion;
use bevy_ecs::world::World;
use log_capture_kit::capture;
use tracing::Level;
use wintf::ecs::world::tick_waker::testing;

use crate::user_response::{KindSet, ResponseBody, latest_id, snapshot};
use crate::{MouseWiring, seat_route, wire_mouse_input};

fn head(scope: u32, x: i64, y: i64) -> HitRegion {
    HitRegion {
        scope,
        region: Some("Head".to_string()),
        surface_point: (x, y),
    }
}

fn wired(ghost: &str) -> (MouseWiring, mpsc::Receiver<KanadeMsg>) {
    let (tx, rx) = mpsc::channel();
    let mut world = World::new();
    wire_mouse_input(&mut world, tx, ghost);
    let mut wiring = seat_route::pending(&mut world)
        .mouse
        .take()
        .expect("結線の口が預ける");
    wiring.region_source = crate::RegionSource::Mock(head);
    wiring.now_ms = Box::new(|| 0);
    (wiring, rx)
}

fn input(kind: MouseEventKind) -> MouseInput {
    MouseInput {
        scope: 1,
        x: 3,
        y: 4,
        region: Some("Head".to_string()),
        kind,
    }
}

fn recorded(ghost: &str, since: u64) -> Vec<MouseInput> {
    snapshot(KindSet::ALL, since)
        .records
        .iter()
        .filter(|r| &*r.ghost == ghost)
        .map(|r| match &r.body {
            ResponseBody::Mouse(m) => m.clone(),
            ResponseBody::Answer(a) => panic!("マウスの記録のはず: {a:?}"),
        })
        .collect()
}

fn sent(rx: &mpsc::Receiver<KanadeMsg>) -> Vec<MouseInput> {
    rx.try_iter()
        .map(|m| match m {
            KanadeMsg::Mouse(m) => m,
            _ => panic!("マウスの知らせのはず"),
        })
        .collect()
}

#[test]
fn sent_mouse_inputs_are_recorded_with_the_sent_values() {
    let ghost = "sent_mouse_inputs_are_recorded_with_the_sent_values";
    let before = latest_id();
    let (mut wiring, rx) = wired(ghost);

    assert!(wiring.plan_and_send_move(1, (3, 4), (3, 4), Some("Head".to_string())));
    for kind in [
        MouseEventKind::ButtonUp {
            button: ClickButton::Left,
            second_of_double: true,
        },
        MouseEventKind::Wheel { delta: -120 },
        MouseEventKind::DragStart,
        MouseEventKind::DragEnd,
    ] {
        assert!(wiring.send_mouse(input(kind), "test"));
    }
    wiring.send_double_click(1, (3, 4), Some("Head".to_string()), MouseButton::Right);

    let sent = sent(&rx);
    assert_eq!(sent.len(), 6);
    assert_eq!(recorded(ghost, before), sent);
}

#[test]
fn hover_and_failed_sends_are_not_recorded() {
    let ghost = "hover_and_failed_sends_are_not_recorded";
    let before = latest_id();
    let (mut wiring, rx) = wired(ghost);

    assert!(wiring.send_mouse(input(MouseEventKind::Hover(HoverEdge::Enter)), "hover"));
    assert!(wiring.send_mouse(input(MouseEventKind::Hover(HoverEdge::LeaveAll)), "hover"));
    assert_eq!(sent(&rx).len(), 2);
    drop(rx);
    assert!(!wiring.plan_and_send_move(1, (3, 4), (3, 4), None));
    assert!(!wiring.send_mouse(input(MouseEventKind::Wheel { delta: 120 }), "wheel"));
    wiring.send_double_click(1, (3, 4), None, MouseButton::Left);

    assert!(recorded(ghost, before).is_empty());
}

/// 閉じている間は移動・クリック・出入りのどれも送らず、終了指示だけは届く。開けば届く。
#[test]
fn muted_wiring_drops_mouse_but_not_close_and_resumes_when_opened() {
    let ghost = "muted_wiring_drops_mouse_but_not_close_and_resumes_when_opened";
    let before = latest_id();
    let (mut wiring, rx) = wired(ghost);
    let _lock = testing::lock();

    wiring.set_muted(true);
    let (_, events) = capture(|| {
        assert!(!wiring.plan_and_send_move(1, (3, 4), (3, 4), None));
        wiring.send_double_click(1, (3, 4), None, MouseButton::Left);
        for edge in [HoverEdge::Enter, HoverEdge::LeaveAll] {
            assert!(!wiring.send_mouse(input(MouseEventKind::Hover(edge)), "hover"));
        }
    });
    assert!(sent(&rx).is_empty());
    assert!(recorded(ghost, before).is_empty());
    let dropped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("mouse_muted"))
        .collect();
    assert_eq!(dropped.len(), 4, "捨てた知らせごとに 1 行: {events:?}");
    assert!(dropped.iter().all(|e| e.level == Level::TRACE));

    wiring.send_close_request(CloseReason::User { scope: 0 });
    assert!(matches!(rx.try_recv(), Ok(KanadeMsg::CloseRequest { .. })));

    wiring.set_muted(false);
    assert!(wiring.send_mouse(input(MouseEventKind::Hover(HoverEdge::Enter)), "hover"));
    assert_eq!(sent(&rx).len(), 1);
}

#[test]
fn the_ghost_name_is_fitted_once_at_wiring() {
    let long = "長".repeat(2000);
    let (wiring, _rx) = wired(&long);
    assert_eq!(wiring.ghost.chars().count(), 1024 + " ...(truncated)".len());
}

#[test]
fn test_wiring_reads_400_ms_and_no_button_held() {
    let wiring = MouseWiring::with_clock(
        mpsc::channel().0,
        crate::RegionSource::Mock(head),
        Box::new(|| 0),
    );
    assert_eq!((wiring.hover_ms)(), 400);
    assert!(!(wiring.buttons_held)());
}

#[test]
fn gate_is_closed_for_menu_hold_and_for_muted_only() {
    let (mut wiring, _rx) = wired("gate_is_closed_for_menu_hold_and_for_muted_only");
    let _lock = testing::lock();
    assert!(!wiring.is_closed());
    {
        let _guard = areka_runtime::hold::engage();
        assert!(wiring.is_closed());
    }
    assert!(!wiring.is_closed());
    wiring.set_muted(true);
    assert!(wiring.is_closed());
    wiring.set_muted(false);
    assert!(!wiring.is_closed());
}

#[test]
fn unmuting_wakes_the_tick_but_muting_and_repeats_do_not() {
    let (mut wiring, _rx) = wired("unmuting_wakes_the_tick_but_muting_and_repeats_do_not");
    let _lock = testing::lock();
    testing::clear();
    wiring.set_muted(false);
    wiring.set_muted(true);
    assert!(
        !testing::due_by(dola::TimePoint::MAX),
        "閉じる側と偽→偽は起こさない"
    );
    wiring.set_muted(false);
    assert!(testing::due_by(dola::now()), "開く側で刻みを起こす");
}
