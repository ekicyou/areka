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
