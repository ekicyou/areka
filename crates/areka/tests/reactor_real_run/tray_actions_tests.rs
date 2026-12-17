//! アイコンの操作と閉鎖要求の走りの、画面に触れない読みと答えの決定論テスト。

use super::*;

#[test]
fn the_rect_is_inside_only_when_all_four_edges_are_in_the_work_area() {
    let work = [0, 0, 1920, 1040];
    assert!(inside([1700, 800, 1900, 1040], work));
    assert!(!inside([1700, 900, 1900, 1050], work));
    assert!(!inside([-5, 10, 100, 100], work));
}

#[test]
fn arrow_counts_follow_the_icon_cells_from_the_top_left_of_the_overflow() {
    let area = [2073, 1476, 2541, 1704];
    assert_eq!(grid_steps([2107, 1510, 2187, 1590], area), (0, 0));
    assert_eq!(grid_steps([2187, 1510, 2267, 1590], area), (0, 1));
    assert_eq!(grid_steps([2267, 1590, 2347, 1670], area), (1, 2));
}

#[test]
fn a_menu_counts_only_when_the_click_came_from_the_pressed_ghost() {
    assert_eq!(
        open_answer(None, "emo2", false, false),
        "unmeasured(no_notice)"
    );
    assert_eq!(
        open_answer(Some("Emily/Phase4.5"), "emo2", true, true),
        "unmeasured(other_icon)"
    );
    assert_eq!(open_answer(Some("emo2"), "emo2", true, true), "met");
    assert_eq!(open_answer(Some("emo2"), "emo2", true, false), "not_met");
    assert_eq!(open_answer(Some("emo2"), "emo2", false, true), "not_met");
}

fn win(visible: bool, rect: [i32; 4], tid: u32, title: &str) -> Win {
    Win {
        h: std::ptr::null_mut(),
        tid,
        title: title.into(),
        class: String::new(),
        visible,
        owned: false,
        rect,
    }
}

#[test]
fn ghost_windows_leave_out_hidden_empty_reactor_and_receiver_windows() {
    let r = [10, 10, 200, 300];
    assert!(ghost_window(&win(true, r, 1, ""), Some(2)));
    assert!(!ghost_window(&win(false, r, 1, ""), Some(2)));
    assert!(
        !ghost_window(&win(true, [0, 0, 0, 0], 1, "areka"), Some(2)),
        "タスクバーのボタンの窓は大きさ 0"
    );
    assert!(!ghost_window(&win(true, r, 2, ""), Some(2)));
    assert!(!ghost_window(&win(true, r, 1, NOTIFY_ICON_TITLE), None));
}

#[test]
fn windows_in_front_are_the_ghost_windows_before_the_other_window() {
    let z = [7, 1, 9, 2, 3];
    assert_eq!(in_front_of(&z, &[1, 2, 3], 9), vec![1]);
    assert_eq!(in_front_of(&z, &[1, 2, 3], 7), Vec::<isize>::new());
    assert_eq!(in_front_of(&z, &[1, 2, 3], 42), Vec::<isize>::new());
}

#[test]
fn a_raise_is_met_when_some_but_not_all_ghost_windows_come_in_front() {
    assert_eq!(raise_answer(true, 0, 2, 4), "met");
    assert_eq!(raise_answer(true, 0, 4, 4), "not_met");
    assert_eq!(raise_answer(true, 0, 0, 4), "not_met");
    assert_eq!(raise_answer(false, 0, 2, 4), "not_met");
    assert_eq!(raise_answer(true, 1, 2, 4), "unmeasured(already_in_front)");
}

#[test]
fn the_two_raises_split_the_ghost_windows_without_overlap() {
    assert_eq!(split_answer(&[1, 2], &[3], &[1, 2, 3]), "met");
    assert_eq!(split_answer(&[1, 2], &[2, 3], &[1, 2, 3]), "not_met");
    assert_eq!(split_answer(&[1], &[3], &[1, 2, 3]), "not_met");
    assert_eq!(split_answer(&[], &[3], &[1, 3]), "unmeasured(no_raise)");
}

#[test]
fn every_seat_shakes_hands_and_each_says_farewell_or_stays_silent() {
    assert!(ended_all(2, 2, 2, 0, Some(0)));
    assert!(ended_all(2, 2, 1, 1, Some(0)));
    assert!(!ended_all(2, 1, 1, 0, Some(0)));
    assert!(!ended_all(2, 2, 2, 0, Some(1)));
    assert!(!ended_all(2, 2, 1, 0, Some(0)));
    assert!(ended_all(1, 1, 1, 0, Some(0)));
}

#[test]
fn the_delayed_caption_handler_goes_before_the_returned_table() {
    let lua = "local REG = require \"x\"\nREG.OnBoot = f\n\nreturn REG\n";
    let out = with_delayed_caption(lua, "shellrootbutton.caption", 600).expect("return REG");
    let handler = out
        .find("REG[\"shellrootbutton.caption\"] = function(act)")
        .expect("handler");
    assert!(handler < out.rfind("return REG").unwrap());
    assert!(out.contains("os.clock() + 0.6\n"));
    assert!(out.contains(&format!("return \"{DELAYED_LABEL}\"")));
    assert!(out.starts_with("local REG"));
    assert!(out.ends_with("return REG\n"));
    assert_eq!(with_delayed_caption("print(1)\n", "a", 1), None);
}
