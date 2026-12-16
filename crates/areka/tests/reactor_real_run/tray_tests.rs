//! 筋書き `tray` の走りの、画面に触れない読みの決定論テスト。

use super::*;

const TASKBAR: [i32; 4] = [0, 1040, 1920, 1080];
const OVERFLOW: [i32; 4] = [1500, 800, 1800, 1030];

#[test]
fn an_icon_inside_the_open_overflow_is_pressed_there() {
    let icon = [1600, 900, 1632, 932];
    assert_eq!(
        placement(Some(icon), Some(OVERFLOW), Some(TASKBAR)),
        Some("overflow")
    );
}

#[test]
fn an_icon_on_the_taskbar_is_pressed_there_even_without_the_overflow() {
    let icon = [1700, 1044, 1732, 1076];
    assert_eq!(placement(Some(icon), None, Some(TASKBAR)), Some("taskbar"));
}

#[test]
fn an_icon_elsewhere_or_without_a_rect_cannot_be_pressed() {
    assert_eq!(
        placement(Some([10, 10, 42, 42]), Some(OVERFLOW), Some(TASKBAR)),
        None
    );
    assert_eq!(placement(None, Some(OVERFLOW), Some(TASKBAR)), None);
}

#[test]
fn the_overflow_is_opened_from_the_chevron_until_the_icon_sits_inside_it() {
    assert_eq!(
        reveal_step(Some("taskbar"), false, false),
        Reveal::LeftClick
    );
    assert_eq!(reveal_step(Some("overflow"), true, true), Reveal::Ready);
    assert_eq!(reveal_step(Some("taskbar"), true, false), Reveal::LeftClick);
    assert_eq!(reveal_step(None, true, false), Reveal::Escape);
    assert_eq!(reveal_step(None, false, false), Reveal::WinB);
}

#[test]
fn a_taskbar_rect_that_a_click_did_not_open_is_the_icon_itself() {
    assert_eq!(reveal_step(Some("taskbar"), false, true), Reveal::Ready);
}

#[test]
fn arrow_counts_follow_the_icon_cells_from_the_top_left_of_the_overflow() {
    let area = [2073, 1476, 2541, 1704];
    assert_eq!(grid_steps([2107, 1510, 2187, 1590], area), (0, 0));
    assert_eq!(grid_steps([2187, 1510, 2267, 1590], area), (0, 1));
    assert_eq!(grid_steps([2267, 1590, 2347, 1670], area), (1, 2));
}

#[test]
fn the_rect_reader_checks_the_whole_rect_against_the_work_area() {
    let work = [0, 0, 1920, 1040];
    assert!(inside([1700, 800, 1900, 1040], work));
    assert!(!inside([1700, 900, 1900, 1050], work));
    assert!(!inside([-5, 10, 100, 100], work));
}

#[test]
fn notice_fields_are_read_with_negative_coordinates() {
    let line = "INFO areka::reactor::trial_tray: [reactor::trial_tray] icon menu notice \
                event=\"reactor_trial_notice\" kind=\"menu\" id=1 x=-1800 y=1030 accepted=true";
    assert_eq!(field_i32(line, "x"), Some(-1800));
    assert_eq!(field_i32(line, "y"), Some(1030));
    assert_eq!(field_i32(line, "id"), Some(1));
    assert_eq!(
        outcome_word(Some(
            "event=\"reactor_trial_outcome\" outcome=\"dismissed\""
        )),
        "dismissed"
    );
    assert_eq!(outcome_word(None), "none");
}
