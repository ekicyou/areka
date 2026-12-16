//! 占有の始まり・終わり・数え直しのテスト。

use areka_kanade::talk::{StartKind, TalkId};
use dola::time::testing::{at_ms, ms};

use super::test_support::*;
use super::{OCCUPANCY, Turn};

#[test]
fn idle_board_switches_to_a_hidden_ghost_at_once() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.turn_due(at_ms(0)), Turn::Idle);
    assert_eq!(board.admit(hidden, &idle(1), at_ms(0)), hold(1));
    let due = switch(shown, hidden, 1);
    assert_eq!(board.turn_due(at_ms(0)), due);
    assert_eq!(board.turn_due(at_ms(0)), due, "読むだけでは変わらない");
    assert_eq!(board.take_turn(at_ms(0)), due);
    assert_eq!(
        board.turn_due(at_ms(0)),
        Turn::Playing,
        "確定で再生中になる"
    );
    assert_eq!(
        board.admit(shown, &idle(2), at_ms(0)),
        hold(1),
        "替わった後は前のゴーストが隠れている側"
    );
}

#[test]
fn no_switch_while_the_displayed_ghost_plays() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS);
    assert_eq!(board.admit(hidden, &replacing(2), at_ms(0)), hold(1));
    let late = at_ms(0) + OCCUPANCY + OCCUPANCY;
    assert_eq!(board.take_turn(late), Turn::Playing);
    assert!(!board.ended(shown, TalkId(9), late), "違う番号の終わり");
    assert!(
        !board.ended(hidden, TalkId(1), late),
        "違うゴーストの終わり"
    );
    assert_eq!(board.take_turn(late), Turn::Playing);
}

#[test]
fn a_waiting_choice_keeps_the_occupancy() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS);
    assert_eq!(board.admit(hidden, &idle(2), at_ms(0)), hold(1));
    // 選択肢の答えを待つ間、再生機は終わりを出さない。
    let answered = at_ms(24 * 60 * 60 * 1_000);
    assert_eq!(board.take_turn(answered), Turn::Playing);
    assert!(board.ended(shown, TalkId(1), answered));
    assert_eq!(board.take_turn(answered), Turn::Until(answered + OCCUPANCY));
    assert_eq!(
        board.take_turn(answered + OCCUPANCY),
        switch(shown, hidden, 2),
        "待っていた台本は捨てられていない"
    );
}

#[test]
fn no_switch_before_the_rest_time_passes() {
    let (mut board, [shown, hidden]) = board_on();
    talk_until(&mut board, shown, 1, at_ms(500));
    let end = at_ms(500) + OCCUPANCY;
    assert_eq!(board.admit(hidden, &idle(2), at_ms(600)), hold(1));
    for now in [at_ms(600), end - ms(1)] {
        assert_eq!(board.turn_due(now), Turn::Until(end));
        assert_eq!(board.take_turn(now), Turn::Until(end));
    }
}

#[test]
fn switch_becomes_due_exactly_at_rest_plus_occupancy() {
    let (mut board, [shown, hidden]) = board_on();
    talk_until(&mut board, shown, 1, at_ms(500));
    assert_eq!(board.admit(hidden, &idle(2), at_ms(600)), hold(1));
    assert_eq!(board.take_turn(at_ms(15_500)), switch(shown, hidden, 2));
}

#[test]
fn a_replacing_talk_restarts_the_count() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS);
    assert_eq!(board.admit(hidden, &idle(2), at_ms(0)), hold(1));
    assert_eq!(board.admit(shown, &replacing(3), at_ms(1_000)), PASS);
    assert!(!board.ended(shown, TalkId(1), at_ms(1_001)), "古いトーク");
    assert_eq!(board.turn_due(at_ms(1_001)), Turn::Playing);
    assert!(board.ended(shown, TalkId(3), at_ms(2_000)));
    assert_eq!(
        board.turn_due(at_ms(2_000)),
        Turn::Until(at_ms(2_000) + OCCUPANCY)
    );
    // 再生の終わりの後の余韻の間に始まった新しいトークも数え直す。
    talk_until(&mut board, shown, 4, at_ms(9_000));
    assert_eq!(
        board.turn_due(at_ms(2_000) + OCCUPANCY),
        Turn::Until(at_ms(9_000) + OCCUPANCY)
    );
}

#[test]
fn empty_script_ends_the_talk_it_replaced_but_never_extends_the_rest() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS);
    assert_eq!(board.admit(hidden, &idle(2), at_ms(0)), hold(1));
    let end = at_ms(1_000) + OCCUPANCY;
    for now in [1_000, 2_000, 3_000] {
        let silent = start(3, "", StartKind::Replacing);
        assert_eq!(board.admit(shown, &silent, at_ms(now)), PASS);
        assert_eq!(board.turn_due(at_ms(now)), Turn::Until(end));
    }
}

#[test]
fn held_start_of_a_playing_ghost_ends_its_talk_now() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS);
    assert_eq!(board.admit(hidden, &idle(2), at_ms(0)), hold(1));
    assert_eq!(board.admit(shown, &idle(3), at_ms(1_000)), hold(2));
    let end = at_ms(1_000) + OCCUPANCY;
    assert_eq!(board.turn_due(at_ms(1_000)), Turn::Until(end));
    assert_eq!(board.take_turn(end), switch(shown, hidden, 2));
}

#[test]
fn talk_started_while_the_mode_was_off_keeps_the_occupancy() {
    let (mut board, [shown, hidden]) = board_off();
    assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS);
    board.enter(shown);
    assert_eq!(board.admit(hidden, &idle(2), at_ms(0)), hold(1));
    assert_eq!(board.turn_due(at_ms(0) + OCCUPANCY), Turn::Playing);

    let (mut board, [shown, hidden]) = board_off();
    talk_until(&mut board, shown, 1, at_ms(3_000));
    board.enter(shown);
    assert_eq!(board.admit(hidden, &idle(2), at_ms(4_000)), hold(1));
    assert_eq!(
        board.turn_due(at_ms(4_000)),
        Turn::Until(at_ms(3_000) + OCCUPANCY),
        "切の間に終わった時刻から数える"
    );
}
