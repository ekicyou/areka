use log_capture_kit::capture;

use super::*;

const ITEM: u32 = 0;
const OTHER: u32 = 1;
const HEADING: u32 = 2;

const HERE: Cursor = Some((100, 200));
const THERE: Cursor = Some((101, 200));
const KEY: Signal = Signal::GotFocus(FocusState::Keyboard);

fn row_of(state: &PointedState) -> Option<u32> {
    state.current().map(|(row, _)| row)
}

/// カーソルが `HERE` で `ITEM` に乗った状態。
fn pointed_at() -> PointedState {
    let mut state = PointedState::default();
    assert!(state.apply(Signal::PointerEntered, ITEM, HERE).changed);
    state
}

/// カーソルが `HERE` に在るまま、キーで `ITEM` を選んだ状態。
fn chosen_by_key() -> PointedState {
    let mut state = PointedState::default();
    assert!(state.apply(KEY, ITEM, HERE).changed);
    state
}

#[test]
fn moving_ends_on_the_new_row_whichever_event_comes_first() {
    let mut leave_first = pointed_at();
    assert!(
        leave_first
            .apply(Signal::PointerExited, ITEM, THERE)
            .changed
    );
    assert_eq!(leave_first.current(), None);
    assert!(
        leave_first
            .apply(Signal::PointerEntered, OTHER, THERE)
            .changed
    );
    assert_eq!(row_of(&leave_first), Some(OTHER));

    let mut arrive_first = pointed_at();
    assert!(
        arrive_first
            .apply(Signal::PointerEntered, OTHER, THERE)
            .changed
    );
    assert!(
        !arrive_first
            .apply(Signal::PointerExited, ITEM, THERE)
            .changed
    );
    assert_eq!(row_of(&arrive_first), Some(OTHER));
}

#[test]
fn the_later_of_cursor_and_keyboard_wins() {
    let mut state = pointed_at();
    assert!(state.apply(KEY, OTHER, HERE).changed);
    assert_eq!(state.current(), Some((OTHER, Setter::Key)));
    assert!(!state.apply(Signal::PointerExited, ITEM, THERE).changed);
    assert!(state.apply(Signal::PointerEntered, HEADING, THERE).changed);
    assert!(!state.apply(Signal::LostFocus, OTHER, THERE).changed);
    assert_eq!(state.current(), Some((HEADING, Setter::Pointer)));
}

#[test]
fn a_heading_takes_over_from_an_item_like_any_other_row() {
    let mut state = pointed_at();
    assert!(state.apply(Signal::PointerEntered, HEADING, THERE).changed);
    assert!(!state.apply(Signal::PointerExited, ITEM, THERE).changed);
    assert_eq!(row_of(&state), Some(HEADING));
}

#[test]
fn a_focus_moved_by_anything_but_a_key_changes_nothing() {
    for focus in [
        FocusState::Pointer,
        FocusState::Programmatic,
        FocusState::Unfocused,
    ] {
        let mut state = pointed_at();
        let applied = state.apply(Signal::GotFocus(focus), HEADING, HERE);
        assert!(!applied.changed && !applied.tell && applied.record);
        assert_eq!(state.current(), Some((ITEM, Setter::Pointer)));

        let mut nothing = PointedState::default();
        assert!(!nothing.apply(Signal::GotFocus(focus), OTHER, HERE).changed);
        assert_eq!(nothing.current(), None);
    }
}

#[test]
fn losing_the_focus_leaves_the_row() {
    let mut state = chosen_by_key();
    assert!(state.apply(Signal::LostFocus, ITEM, HERE).changed);
    assert_eq!(state.current(), None);
    assert!(state.apply(KEY, OTHER, HERE).changed);
}

#[test]
fn rows_scrolled_under_a_resting_pointer_do_not_replace_the_row_chosen_by_key() {
    let mut state = chosen_by_key();
    for signal in [
        Signal::PointerEntered,
        Signal::PointerMoved,
        Signal::PointerExited,
    ] {
        for row in [ITEM, OTHER] {
            assert!(!state.apply(signal, row, HERE).changed, "{signal:?} {row}");
            assert_eq!(state.current(), Some((ITEM, Setter::Key)));
        }
    }
}

#[test]
fn the_pointer_counts_again_once_the_hand_moves_it() {
    let mut entered = chosen_by_key();
    assert!(entered.apply(Signal::PointerEntered, OTHER, THERE).changed);
    assert_eq!(entered.current(), Some((OTHER, Setter::Pointer)));
    assert!(
        entered.apply(Signal::PointerExited, OTHER, HERE).changed,
        "back at the old position the pointer still counts"
    );

    let mut moved = chosen_by_key();
    assert!(!moved.apply(Signal::PointerEntered, OTHER, HERE).changed);
    assert!(moved.apply(Signal::PointerMoved, OTHER, THERE).changed);
    assert_eq!(moved.current(), Some((OTHER, Setter::Pointer)));

    let mut exited = chosen_by_key();
    assert!(exited.apply(Signal::PointerExited, ITEM, THERE).changed);
    assert_eq!(exited.current(), None);
}

#[test]
fn the_next_key_holds_the_pointer_at_its_new_position() {
    let mut state = chosen_by_key();
    assert!(state.apply(Signal::PointerMoved, OTHER, THERE).changed);
    assert!(state.apply(KEY, ITEM, THERE).changed);
    assert!(!state.apply(Signal::PointerEntered, OTHER, THERE).changed);
    assert!(state.apply(Signal::PointerEntered, OTHER, HERE).changed);
}

#[test]
fn an_unreadable_cursor_does_not_silence_the_pointer() {
    let mut state = PointedState::default();
    state.apply(KEY, ITEM, None);
    assert!(state.apply(Signal::PointerEntered, OTHER, None).changed);

    let mut state = chosen_by_key();
    assert!(state.apply(Signal::PointerEntered, OTHER, None).changed);
}

#[test]
fn the_same_row_keeps_the_later_of_pointer_and_key_as_its_setter() {
    let mut state = pointed_at();
    assert_eq!(state.leavable(), Some(ITEM));

    assert!(!state.apply(KEY, ITEM, HERE).changed);
    assert_eq!(state.current(), Some((ITEM, Setter::Key)));
    assert_eq!(state.leavable(), None);

    let applied = state.apply(Signal::PointerMoved, ITEM, THERE);
    assert!(!applied.changed && !applied.tell && applied.record);
    assert_eq!(state.leavable(), Some(ITEM));
}

#[test]
fn leaving_the_menu_ends_the_row_and_a_move_on_it_brings_it_back() {
    let mut state = pointed_at();
    assert!(state.apply(Signal::PointerOutside, ITEM, THERE).changed);
    assert_eq!((state.current(), state.leavable()), (None, None));
    assert!(state.apply(Signal::PointerMoved, ITEM, HERE).changed);
    assert_eq!(row_of(&state), Some(ITEM));
}

#[test]
fn repeated_moves_on_the_same_row_are_neither_told_nor_recorded() {
    let mut state = pointed_at();
    assert_eq!(
        state.apply(Signal::PointerMoved, ITEM, THERE),
        Applied {
            changed: false,
            tell: false,
            record: false
        }
    );
}

#[test]
fn only_the_current_row_is_told_again_when_it_moves() {
    for mut state in [pointed_at(), chosen_by_key()] {
        let before = state.current();
        let applied = state.apply(Signal::ViewportChanged, ITEM, HERE);
        assert!(!applied.changed && applied.tell && applied.record);
        let applied = state.apply(Signal::ViewportChanged, OTHER, HERE);
        assert!(!applied.changed && !applied.tell && !applied.record);
        assert_eq!(state.current(), before);
    }
}

#[test]
fn a_point_is_outside_only_when_no_stage_holds_it() {
    let stages = [rect(-10, 0, 10, 20), rect(10, 5, 30, 40)];
    for inside in [(-10, 0), (9, 19), (10, 5), (29, 39)] {
        assert!(!is_outside(inside, &stages), "{inside:?}");
    }
    for outside in [(-11, 0), (30, 10), (0, 20), (15, 4)] {
        assert!(is_outside(outside, &stages), "{outside:?}");
    }
    assert!(is_outside((0, 0), &[]));
}

#[test]
fn the_record_names_what_moved_the_focus() {
    let named = [
        (FocusState::Unfocused, "Unfocused"),
        (FocusState::Pointer, "Pointer"),
        (FocusState::Keyboard, "Keyboard"),
        (FocusState::Programmatic, "Programmatic"),
    ];
    for (state, name) in named {
        assert_eq!(Signal::GotFocus(state).focus_state(), Some(name));
    }
    assert_eq!(Signal::LostFocus.focus_state(), None);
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
fn only_an_item_is_told_with_its_rectangles() {
    let row = rect(1, 2, 3, 4);
    let stages = vec![rect(0, 0, 9, 9)];
    let tell = |id| told(id, || Ok(row), || stages.clone());
    let expected = PointedRow {
        id: ItemId(7),
        row,
        stages: stages.clone(),
    };
    assert_eq!(tell(Some(ItemId(7))), Some(expected));
    assert_eq!(tell(None), None);
}

#[test]
fn an_unreadable_row_is_warned_about_and_told_as_nothing() {
    let (pointed, events) = capture(|| {
        told(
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
