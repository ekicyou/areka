//! 入力の門の檻。

use wintf::ecs::pointer::{ButtonReleased, PointerState};
use wintf::ecs::window::key_run;
use wintf::ecs::world::tick_waker::testing;

use super::{engage, is_held, note_press, take_swallowed_release};

fn left_down() -> PointerState {
    PointerState {
        left_down: true,
        ..Default::default()
    }
}

fn right_down() -> PointerState {
    PointerState {
        right_down: true,
        ..Default::default()
    }
}

fn left_up() -> PointerState {
    PointerState {
        released: ButtonReleased {
            left: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn right_up() -> PointerState {
    PointerState {
        released: ButtonReleased {
            right: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn guard_closes_the_gate_and_drop_opens_it() {
    let _lock = testing::lock();
    assert!(!is_held());
    let guard = engage();
    assert!(is_held());
    drop(guard);
    assert!(!is_held());
}

#[test]
fn closing_the_gate_breaks_the_key_run_and_opening_does_not() {
    let _lock = testing::lock();
    let before = key_run();
    let guard = engage();
    let closed = key_run();
    assert_ne!(closed, before);
    drop(guard);
    assert_eq!(key_run(), closed);
}

#[test]
fn press_while_closed_is_swallowed_and_its_release_after_opening_is_dropped() {
    let _lock = testing::lock();
    let guard = engage();
    assert!(note_press(&left_down()));
    drop(guard);
    assert!(take_swallowed_release(&left_up()));
    assert!(!take_swallowed_release(&left_up()), "mark is consumed once");
}

#[test]
fn release_of_another_button_is_not_dropped() {
    let _lock = testing::lock();
    let guard = engage();
    assert!(note_press(&left_down()));
    drop(guard);
    assert!(!take_swallowed_release(&right_up()));
    assert!(take_swallowed_release(&left_up()));
}

#[test]
fn press_while_open_is_not_swallowed_and_clears_the_mark() {
    let _lock = testing::lock();
    let guard = engage();
    assert!(note_press(&right_down()));
    drop(guard);
    assert!(!note_press(&right_down()));
    assert!(!take_swallowed_release(&right_up()));
}

#[test]
fn press_while_open_leaves_other_buttons_marks() {
    let _lock = testing::lock();
    let guard = engage();
    assert!(note_press(&left_down()));
    drop(guard);
    assert!(!note_press(&right_down()));
    assert!(take_swallowed_release(&left_up()));
}

#[test]
fn release_without_mark_passes() {
    assert!(!take_swallowed_release(&left_up()));
}

#[test]
#[should_panic(expected = "hold engaged twice")]
#[cfg(debug_assertions)]
fn engaging_a_closed_gate_panics() {
    let _lock = testing::lock();
    let _a = engage();
    let _b = engage();
}

#[test]
fn dropping_the_handle_wakes_the_tick_once_now() {
    let _lock = testing::lock();
    let guard = engage();
    testing::clear();
    drop(guard);
    assert!(testing::due_by(dola::now()), "門が開いたら刻みを起こす");
}
