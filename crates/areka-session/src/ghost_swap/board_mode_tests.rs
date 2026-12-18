//! 入り切りと全員の終了のテスト。

use areka_kanade::talk::{StartKind, TalkId};
use dola::time::testing::at_ms;

use super::test_support::*;
use super::{Board, HandoverRefusal, Held, Mode, OCCUPANCY, Removed, SwitchCause, Turn};
use crate::seat_roster::tests::seats;

#[test]
fn entering_shows_the_operated_ghost_and_lists_only_hidden_talks() {
    let (mut board, [a, shown, b, silent]) = board_off();
    let booting = board.enroll();
    for (key, id) in [(a, 1), (shown, 2), (b, 3), (booting, 4)] {
        assert_eq!(board.admit(key, &idle(id), at_ms(0)), PASS);
    }
    assert_eq!(
        board.enter(shown),
        [(a, TalkId(1)), (b, TalkId(3)), (booting, TalkId(4))]
    );
    assert_eq!(board.mode(), Mode::On);
    assert_eq!(board.displayed_seat(), board.seat_of(shown));
    for (key, hidden) in [(a, true), (shown, false), (b, true), (silent, true)] {
        let seat = board.seat_of(key).expect("席");
        assert_eq!(board.is_hidden(seat), hidden);
    }
    assert_eq!(
        board.turn_due(at_ms(0)),
        Turn::Playing,
        "表示中のトークは続く"
    );
}

#[test]
fn hidden_talk_interrupted_on_enter_does_not_look_finished_when_its_ghost_is_shown() {
    let (mut board, [shown, hidden]) = board_off();
    assert_eq!(board.admit(hidden, &idle(1), at_ms(0)), PASS);
    board.enter(shown);
    assert_eq!(
        board.request_handover(hidden, SwitchCause::GhostCall),
        Ok(None)
    );
    board.take_turn(at_ms(0));
    assert_eq!(board.turn_due(at_ms(0)), Turn::Playing);
    assert!(board.ended(hidden, TalkId(1), at_ms(10)));
}

#[test]
fn leaving_returns_every_held_script_in_order() {
    let (mut board, [shown, a, b]) = board_on();
    assert_eq!(board.admit(b, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(shown, &idle(2), at_ms(0)), hold(2));
    assert_eq!(board.admit(a, &replacing(3), at_ms(0)), hold(3));
    assert_eq!(board.request_handover(a, SwitchCause::GhostCall), Ok(None));
    assert_eq!(
        board.leave(),
        Removed {
            held: vec![
                held(b, 1, StartKind::WhenIdle),
                held(shown, 2, StartKind::WhenIdle),
                held(a, 3, StartKind::Replacing),
            ],
            handover: Some((a, SwitchCause::GhostCall)),
        }
    );
    assert_eq!(board.mode(), Mode::Off);
    assert_eq!(board.displayed_seat(), None);
    for key in [shown, a, b] {
        assert!(!board.is_hidden(board.seat_of(key).expect("席")));
        assert_eq!(board.held_by(key), None);
    }
    assert_eq!(board.leave(), Removed::default());
}

#[test]
fn scripts_released_on_leave_count_as_playing_when_the_mode_comes_back() {
    let (mut board, [shown, a, b]) = board_on();
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    let _ = board.leave();
    assert_eq!(board.enter(a), [], "表示中にする側のトークは止めない");
    assert_eq!(board.admit(b, &idle(2), at_ms(0)), hold(1));
    assert_eq!(board.turn_due(at_ms(0)), Turn::Playing);
    assert!(board.ended(a, TalkId(1), at_ms(100)));
    assert_eq!(
        board.turn_due(at_ms(100)),
        Turn::Until(at_ms(100) + OCCUPANCY)
    );

    let _ = board.leave();
    assert_eq!(
        board.enter(shown),
        [(b, TalkId(2))],
        "切で放された台本も、次に入れた時は隠す側の再生中"
    );
}

#[test]
fn closing_everyone_drops_all_and_keeps_the_answers_to_the_end() {
    let (mut board, [shown, a, b]) = board_on();
    assert_eq!(board.admit(b, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(a, &replacing(2), at_ms(0)), hold(2));
    assert_eq!(
        board.request_handover(b, SwitchCause::GhostSwitch),
        Ok(None)
    );
    let [shown_seat, a_seat, b_seat] = [shown, a, b].map(|key| board.seat_of(key).expect("席"));
    assert_eq!(
        board.suspend(),
        Removed {
            held: vec![
                held(b, 1, StartKind::WhenIdle),
                held(a, 2, StartKind::Replacing),
            ],
            handover: Some((b, SwitchCause::GhostSwitch)),
        }
    );
    assert_eq!(board.suspend(), Removed::default(), "重ねても同じ");
    for key in [shown, a, b] {
        assert_eq!(board.admit(key, &idle(3), at_ms(0)), PASS);
    }
    assert_eq!(board.enter(a), [], "もう入り切りしない");
    assert_eq!(board.leave(), Removed::default());
    board.enter_remembered();
    assert_eq!(
        board.request_handover(a, SwitchCause::GhostCall),
        Err(HandoverRefusal::ModeOff)
    );
    for seat in [shown_seat, a_seat] {
        let _ = board.vacate(seat);
        assert_eq!(board.fill_vacancy(Some(b), at_ms(0)), Turn::Idle);
    }
    assert_eq!(board.mode(), Mode::Suspended { was_on: true });
    assert_eq!(board.displayed_seat(), Some(shown_seat));
    assert!(!board.is_hidden(shown_seat));
    assert!(board.is_hidden(b_seat));
}

#[test]
fn closing_everyone_from_the_off_mode_hides_nobody() {
    let (mut board, [a, b]) = board_off();
    assert_eq!(board.suspend(), Removed::default());
    assert_eq!(board.mode(), Mode::Suspended { was_on: false });
    assert_eq!(board.displayed_seat(), None);
    for key in [a, b] {
        assert!(!board.is_hidden(board.seat_of(key).expect("席")));
    }
}

#[test]
fn remembered_mode_shows_the_first_seated_ghost() {
    let mut board = Board::default();
    board.enter_remembered();
    let seats = seats(2);
    let [first, second] = std::array::from_fn(|_| board.enroll());
    assert_eq!(board.admit(second, &replacing(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(first, &replacing(2), at_ms(0)), hold(2));
    assert!(board.is_hidden(seats[0]), "結ぶ前は誰も出ていない");
    let _ = board.bind(first, seats[0]);
    let _ = board.bind(second, seats[1]);
    assert_eq!(board.displayed_seat(), Some(seats[0]));
    assert!(board.is_hidden(seats[1]));
    assert_eq!(board.take_turn(at_ms(0)), switch(first, second, 1));
}

#[test]
fn single_ghost_stays_shown_and_every_start_plays_at_once() {
    let (mut board, [only]) = board_on();
    let seat = board.seat_of(only).expect("席");
    for (id, now) in [(1, 0), (2, 100), (3, 20_000)] {
        assert_eq!(board.admit(only, &idle(id), at_ms(now)), PASS);
        assert!(board.ended(only, TalkId(id), at_ms(now)));
        assert_eq!(board.take_turn(at_ms(now)), Turn::Idle);
        assert!(!board.is_hidden(seat));
    }
    let _ = board.leave();
    assert!(!board.is_hidden(seat));
}

fn held(key: super::GateKey, talk_id: u64, kind: StartKind) -> Held {
    Held {
        key,
        talk_id: TalkId(talk_id),
        kind,
        lane: super::Lane::Ordinary,
    }
}
