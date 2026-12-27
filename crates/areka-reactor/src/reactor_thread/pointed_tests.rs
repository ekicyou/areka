use log_capture_kit::capture;

use super::*;

const ITEM: u32 = 0;
const OTHER: u32 = 1;
const HEADING: u32 = 2;

fn on(row: u32) -> PointedState {
    let mut state = PointedState::default();
    assert!(state.arrive(row));
    state
}

#[test]
fn moving_ends_on_the_new_row_whichever_event_comes_first() {
    let mut leave_first = on(ITEM);
    assert!(leave_first.leave(ITEM));
    assert_eq!(leave_first.0, None);
    assert!(leave_first.arrive(OTHER));
    assert_eq!(leave_first.0, Some(OTHER));

    let mut arrive_first = on(ITEM);
    assert!(arrive_first.arrive(OTHER));
    assert!(!arrive_first.leave(ITEM));
    assert_eq!(arrive_first.0, Some(OTHER));
}

#[test]
fn the_later_of_cursor_and_keyboard_wins() {
    let mut state = on(ITEM);
    assert!(state.arrive(OTHER), "the keyboard moves on");
    assert!(!state.leave(ITEM), "the cursor leaves its older row");
    assert!(state.arrive(ITEM), "the cursor comes back");
    assert!(!state.leave(OTHER), "the keyboard selection goes away");
    assert_eq!(state.0, Some(ITEM));
}

#[test]
fn the_same_row_again_is_no_change() {
    let mut state = on(ITEM);
    assert!(!state.arrive(ITEM));
    assert!(state.leave(ITEM));
    assert!(!state.leave(ITEM));
    assert_eq!(state.0, None);
}

#[test]
fn a_heading_takes_over_from_an_item_like_any_other_row() {
    let mut state = on(ITEM);
    assert!(state.arrive(HEADING));
    assert!(!state.leave(ITEM));
    assert_eq!(state.0, Some(HEADING));
    assert!(state.arrive(ITEM));
    assert!(!state.leave(HEADING));
    assert_eq!(state.0, Some(ITEM));
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRect {
    ScreenRect {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn a_row_is_scaled_and_moved_from_the_host_window_to_the_screen() {
    let row = |origin, scale| screen_rect((10.0, 21.0), (201.0, 33.0), scale, origin);
    assert_eq!(row((300, 400), 1.0), rect(310, 421, 511, 454));
    assert_eq!(row((300, 400), 1.5), rect(315, 432, 617, 481));
    assert_eq!(row((-1920, -200), 1.0), rect(-1910, -179, -1709, -146));
    assert_eq!(row((-1920, -200), 1.5), rect(-1905, -168, -1603, -119));
}

#[test]
fn a_row_left_or_above_the_host_window_keeps_its_offset() {
    assert_eq!(
        screen_rect((-100.0, -40.0), (80.0, 30.0), 1.5, (50, 50)),
        rect(-100, -10, 20, 35)
    );
}

#[test]
fn neighbouring_rows_share_their_edge_at_a_fractional_scale() {
    let row = |y| screen_rect((0.0, y), (100.0, 33.0), 1.5, (0, 0));
    assert_eq!(row(0.0).bottom, row(33.0).top);
}

#[test]
fn only_an_item_that_was_reached_is_told_with_its_rectangles() {
    let id = Some(ItemId(7));
    let row = rect(1, 2, 3, 4);
    let stages = vec![rect(0, 0, 9, 9)];
    let tell = |signal, id| told(signal, id, || Ok(row), || stages.clone());
    let expected = PointedRow {
        id: ItemId(7),
        row,
        stages: stages.clone(),
    };
    for arrival in [Signal::PointerEntered, Signal::GotFocus] {
        assert_eq!(tell(arrival, id), Some(expected.clone()));
        assert_eq!(tell(arrival, None), None, "a heading");
    }
    for departure in [Signal::PointerExited, Signal::LostFocus] {
        assert_eq!(tell(departure, id), None);
    }
}

#[test]
fn an_unreadable_row_is_warned_about_and_told_as_nothing() {
    let (pointed, events) = capture(|| {
        told(
            Signal::PointerEntered,
            Some(ItemId(7)),
            || Err("TransformToVisual: gone".to_string()),
            Vec::new,
        )
    });
    assert_eq!(pointed, None);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].level, tracing::Level::WARN);
    assert_eq!(
        events[0].field_str("event"),
        Some("menu_pointed_row_unreadable")
    );
}
