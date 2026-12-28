use super::*;

const ID: TextWindowId = TextWindowId(1);
const OTHER: TextWindowId = TextWindowId(2);

#[test]
fn a_show_after_the_close_is_kept_until_its_window_opens() {
    let mut waiting = Waiting::default();
    waiting.asked(ID, false);
    assert!(!waiting.releases(ID, false));
    waiting.opened(ID, true);
    assert!(waiting.releases(ID, false));
}

#[test]
fn a_show_to_an_open_window_is_not_kept() {
    let mut waiting = Waiting::default();
    waiting.opened(ID, true);
    waiting.asked(ID, true);
    assert!(waiting.releases(ID, false));
}

#[test]
fn a_show_while_the_close_button_closes_the_window_is_kept() {
    let mut waiting = Waiting::default();
    waiting.opened(ID, true);
    // The window is marked as closing, so the show does not reach it.
    waiting.asked(ID, false);
    assert!(!waiting.releases(ID, false));
    waiting.opened(ID, true);
    assert!(waiting.releases(ID, false));
}

#[test]
fn a_show_while_escape_closes_the_window_is_kept() {
    let mut waiting = Waiting::default();
    waiting.opened(ID, true);
    // The handle is already forgotten, so the show does not reach the window.
    waiting.asked(ID, false);
    assert!(!waiting.releases(ID, false));
}

#[test]
fn a_close_right_after_a_show_to_the_open_window_wins() {
    let mut waiting = Waiting::default();
    waiting.asked(ID, false);
    waiting.opened(ID, true);
    waiting.asked(ID, true);
    assert!(waiting.releases(ID, false));
}

#[test]
fn a_show_in_the_same_round_before_the_closed_notice_is_kept() {
    let mut waiting = Waiting::default();
    waiting.opened(ID, true);
    waiting.asked(ID, false);
    assert!(!waiting.releases(ID, false));
}

#[test]
fn a_show_in_the_same_round_after_the_closed_notice_is_kept_again() {
    let mut waiting = Waiting::default();
    waiting.opened(ID, true);
    assert!(waiting.releases(ID, false));
    waiting.asked(ID, false);
    assert!(!waiting.releases(ID, false));
}

#[test]
fn a_show_before_the_opened_notice_is_cleared_by_that_notice() {
    let mut waiting = Waiting::default();
    waiting.asked(ID, false);
    waiting.asked(ID, false);
    waiting.opened(ID, true);
    assert!(waiting.releases(ID, false));
}

#[test]
fn a_window_closed_before_its_opened_notice_leaves_the_show_waiting() {
    let mut waiting = Waiting::default();
    waiting.asked(ID, false);
    waiting.opened(ID, false);
    assert!(!waiting.releases(ID, false));
}

#[test]
fn a_waiting_show_does_not_change_the_answer_for_another_window() {
    let mut waiting = Waiting::default();
    waiting.asked(ID, false);
    assert!(waiting.releases(OTHER, false));
    waiting.asked(OTHER, false);
    waiting.opened(OTHER, true);
    assert!(!waiting.releases(ID, false));
}

#[test]
fn a_late_closed_notice_of_the_old_window_keeps_what_the_new_one_shows() {
    let mut waiting = Waiting::default();
    waiting.asked(ID, false);
    waiting.opened(ID, true);
    assert!(!waiting.releases(ID, true));
}
