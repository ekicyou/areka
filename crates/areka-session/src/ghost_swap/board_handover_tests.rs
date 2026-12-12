//! 切り替え・「呼ぶ」の予約のテスト。

use areka_kanade::talk::TalkId;
use dola::time::testing::at_ms;

use super::test_support::*;
use super::{GateKey, HandoverRefusal, OCCUPANCY, SwitchCause, Turn};

fn reserved(from: Option<GateKey>, to: GateKey, release: Option<u64>) -> Turn {
    Turn::Switch {
        from,
        to,
        release: release.map(TalkId),
        cause: SwitchCause::GhostCall,
    }
}

#[test]
fn reservation_goes_before_the_queue_and_skips_the_rest_time() {
    let (mut board, [shown, first, called]) = board_on();
    assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS);
    assert_eq!(board.admit(first, &idle(2), at_ms(0)), hold(1));
    assert_eq!(
        board.request_handover(called, SwitchCause::GhostCall),
        Ok(None)
    );
    assert_eq!(board.take_turn(at_ms(1)), Turn::Playing, "切れ目を待つ");
    assert!(board.ended(shown, TalkId(1), at_ms(1_000)));
    let due = reserved(Some(shown), called, None);
    assert_eq!(board.turn_due(at_ms(1_000)), due);
    assert_eq!(board.take_turn(at_ms(1_000)), due);
    assert_eq!(board.displayed_seat(), board.seat_of(called));

    let end = at_ms(1_000) + OCCUPANCY;
    assert_eq!(
        board.take_turn(at_ms(1_000)),
        Turn::Until(end),
        "台本の無い相手は、切り替えの時点から占有を数える"
    );
    assert_eq!(board.take_turn(end), switch(called, first, 2));
}

#[test]
fn reserved_ghost_brings_its_own_waiting_script() {
    let (mut board, [shown, first, called]) = board_on();
    assert_eq!(board.admit(first, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(called, &idle(2), at_ms(0)), hold(2));
    assert_eq!(
        board.request_handover(called, SwitchCause::GhostCall),
        Ok(None)
    );
    assert_eq!(
        board.take_turn(at_ms(0)),
        reserved(Some(shown), called, Some(2))
    );
    assert_eq!(board.held_by(called), None);
    assert_eq!(board.turn_due(at_ms(0)), Turn::Playing);
    assert!(board.ended(called, TalkId(2), at_ms(500)));
    assert_eq!(
        board.take_turn(at_ms(500) + OCCUPANCY),
        switch(called, first, 1),
        "予約は 1 度で済む"
    );
}

#[test]
fn second_reservation_replaces_the_first_and_returns_it() {
    let (mut board, [shown, a, b]) = board_on();
    assert_eq!(
        board.request_handover(a, SwitchCause::GhostSwitch),
        Ok(None)
    );
    assert_eq!(
        board.request_handover(b, SwitchCause::GhostCall),
        Ok(Some((a, SwitchCause::GhostSwitch)))
    );
    assert_eq!(board.take_turn(at_ms(0)), reserved(Some(shown), b, None));
}

#[test]
fn reservation_is_refused_when_the_target_cannot_be_shown() {
    let (mut board, [shown, hidden, gone]) = board_off();
    let ask = |board: &mut super::Board, to| board.request_handover(to, SwitchCause::GhostCall);
    assert_eq!(ask(&mut board, hidden), Err(HandoverRefusal::ModeOff));
    board.enter(shown);
    assert_eq!(
        ask(&mut board, shown),
        Err(HandoverRefusal::AlreadyDisplayed)
    );
    let booting = board.enroll();
    let _ = board.retire(gone);
    let _ = board.mark_closing(hidden);
    for to in [booting, gone, hidden] {
        assert_eq!(ask(&mut board, to), Err(HandoverRefusal::TargetStopped));
    }
    assert_eq!(board.turn_due(at_ms(0)), Turn::Idle);
}

#[test]
fn reservation_survives_the_end_of_the_displayed_ghost() {
    let (mut board, [shown, first, called]) = board_on();
    assert_eq!(board.admit(first, &idle(1), at_ms(0)), hold(1));
    assert_eq!(
        board.request_handover(called, SwitchCause::GhostCall),
        Ok(None)
    );
    let _ = board.vacate(board.seat_of(shown).expect("席"));
    assert_eq!(
        board.fill_vacancy(Some(first), at_ms(0)),
        reserved(None, called, None)
    );
    let end = at_ms(0) + OCCUPANCY;
    assert_eq!(board.turn_due(at_ms(0)), Turn::Until(end));
    assert_eq!(board.take_turn(end), switch(called, first, 1));
}
