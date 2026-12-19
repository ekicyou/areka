//! 席への結び・席の出入り・止まりかけのテスト。

use areka_kanade::talk::{StartKind, TalkId};
use dola::time::testing::at_ms;

use super::test_support::*;
use super::{Admitted, GateKey, Held, OCCUPANCY, Removed, SwitchCause, Turn};
use crate::seat_roster::tests::seats;

/// 話していないときだけ始まる開始を 1 つ外した答え。
fn removed(key: GateKey, talk_id: u64) -> Removed {
    Removed {
        held: vec![Held {
            key,
            talk_id: TalkId(talk_id),
            kind: StartKind::WhenIdle,
            lane: super::Lane::Ordinary,
        }],
        handover: None,
    }
}

/// 表示中が空いた後に `to` を出す番。
fn fill(to: GateKey, release: Option<u64>) -> Turn {
    Turn::Switch {
        from: None,
        to,
        release: release.map(TalkId),
        cause: SwitchCause::Vacancy,
    }
}

#[test]
fn retired_key_gives_back_its_script_and_reservation_once() {
    let (mut board, [_, a, b]) = board_on();
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &idle(2), at_ms(0)), hold(2));
    assert_eq!(board.request_handover(a, SwitchCause::GhostCall), Ok(None));
    assert_eq!(
        board.retire(b),
        removed(b, 2),
        "ほかのゴーストへの予約は残る"
    );
    assert_eq!(
        board.retire(a),
        Removed {
            handover: Some((a, SwitchCause::GhostCall)),
            ..removed(a, 1)
        }
    );
    for key in [a, b] {
        assert_eq!(board.retire(key), Removed::default(), "2 度目");
    }
    assert_eq!(board.turn_due(at_ms(0)), Turn::Idle);
}

#[test]
fn start_from_a_retired_key_passes() {
    let (mut board, [shown, hidden, other]) = board_on();
    assert_eq!(board.admit(other, &idle(1), at_ms(0)), hold(1));
    let _ = board.retire(hidden);
    let _ = board.vacate(board.seat_of(shown).expect("席"));
    for key in [hidden, shown] {
        assert_eq!(board.admit(key, &idle(2), at_ms(0)), PASS);
        assert_eq!(board.admit(key, &replacing(3), at_ms(0)), PASS);
        assert!(!board.ended(key, TalkId(3), at_ms(0)));
        assert_eq!(board.held_by(key), None);
    }
}

#[test]
fn reseated_ghost_stays_shown_and_nothing_moves_in_between() {
    let (mut board, [old, hidden]) = board_on();
    let seat = board.seat_of(old).expect("席");
    assert_eq!(board.admit(hidden, &idle(1), at_ms(0)), hold(1));
    let new = board.enroll();
    assert_eq!(board.admit(new, &replacing(2), at_ms(0)), hold(2));
    let _ = board.retire(old);
    let late = at_ms(0) + OCCUPANCY;
    assert_eq!(board.displayed_seat(), Some(seat));
    assert_eq!(board.take_turn(late), Turn::Idle);
    assert_eq!(board.fill_vacancy(Some(hidden), late), Turn::Idle);
    assert_eq!(board.displayed_seat(), Some(seat));

    assert_eq!(board.bind(new, seat), Removed::default());
    assert_eq!(board.key_at(seat), Some(new));
    assert_eq!(
        board.admit(new, &replacing(3), late),
        Admitted::Pass {
            superseded: Some(TalkId(2)),
        }
    );
    assert!(board.ended(new, TalkId(3), late));
    assert_eq!(
        board.take_turn(late + OCCUPANCY),
        switch(new, hidden, 1),
        "待っていた台本は残っている"
    );
}

#[test]
fn binding_over_a_live_key_retires_it() {
    for displayed in [true, false] {
        let (mut board, [shown, hidden]) = board_on();
        let old = if displayed { shown } else { hidden };
        let seat = board.seat_of(old).expect("席");
        assert_eq!(
            board.request_handover(hidden, SwitchCause::GhostCall),
            Ok(None)
        );
        assert_eq!(board.admit(old, &idle(1), at_ms(0)), hold(1));
        let new = board.enroll();
        assert_eq!(
            board.bind(new, seat),
            Removed {
                handover: (!displayed).then_some((hidden, SwitchCause::GhostCall)),
                ..removed(old, 1)
            }
        );
        assert_eq!(board.bind(new, seat), Removed::default(), "結び直し");
        assert_eq!(board.key_at(seat), Some(new));
        assert_eq!(board.seat_of(old), None);
        assert_eq!(board.is_hidden(seat), !displayed);
        assert_eq!(board.retire(old), Removed::default(), "遅れて落ちた門");
        assert_eq!(board.key_at(seat), Some(new));
    }
}

#[test]
fn late_bind_of_a_retired_key_leaves_the_seat_alone() {
    let (mut board, [shown, hidden]) = board_on();
    let _ = board.retire(hidden);
    let seat = board.seat_of(shown).expect("席");
    assert_eq!(board.bind(hidden, seat), Removed::default());
    assert_eq!(board.key_at(seat), Some(shown));
}

#[test]
fn vacated_seat_drops_its_script_before_the_next_ghost_is_chosen() {
    let (mut board, [shown, a, b]) = board_on();
    let seat = board.seat_of(shown).expect("席");
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(shown, &idle(2), at_ms(0)), hold(2));
    assert_eq!(board.vacate(board.seat_of(a).expect("席")), removed(a, 1));
    assert_eq!(board.displayed_seat(), Some(seat), "隠れている席の降り");
    assert_eq!(board.vacate(seat), removed(shown, 2));
    assert_eq!(board.displayed_seat(), None);
    assert_eq!(board.vacate(seat), Removed::default());
    assert_eq!(board.retire(shown), Removed::default(), "遅れて落ちた門");
    assert_eq!(board.take_turn(at_ms(0)), Turn::Idle);
    assert_eq!(board.fill_vacancy(Some(b), at_ms(0)), fill(b, None));
    assert_eq!(board.displayed_seat(), board.seat_of(b));
    assert_eq!(board.fill_vacancy(Some(b), at_ms(0)), Turn::Idle);
}

#[test]
fn seat_whose_key_went_first_still_becomes_vacant() {
    let (mut board, [shown, other]) = board_on();
    let seat = board.seat_of(shown).expect("席");
    let _ = board.retire(shown);
    assert_eq!(board.vacate(seat), Removed::default());
    assert_eq!(board.fill_vacancy(Some(other), at_ms(0)), fill(other, None));
}

#[test]
fn vacancy_goes_to_the_owner_of_the_first_waiting_script() {
    let (mut board, [shown, earliest, b]) = board_on();
    talk_until(&mut board, shown, 1, at_ms(0));
    assert_eq!(board.admit(b, &idle(2), at_ms(1)), hold(1));
    assert_eq!(board.admit(earliest, &idle(3), at_ms(2)), hold(2));
    let _ = board.vacate(board.seat_of(shown).expect("席"));
    assert_eq!(
        board.fill_vacancy(Some(earliest), at_ms(3)),
        fill(b, Some(2)),
        "居なくなったゴーストの占有は待たない"
    );
    assert_eq!(board.turn_due(at_ms(3)), Turn::Playing);
    assert!(board.ended(b, TalkId(2), at_ms(4)));
    assert_eq!(
        board.take_turn(at_ms(4) + OCCUPANCY),
        switch(b, earliest, 3)
    );
}

#[test]
fn vacancy_filled_without_a_script_is_not_occupied() {
    let (mut board, [shown, earliest, b]) = board_on();
    let _ = board.vacate(board.seat_of(shown).expect("席"));
    assert_eq!(
        board.fill_vacancy(Some(earliest), at_ms(0)),
        fill(earliest, None)
    );
    assert_eq!(board.admit(b, &idle(1), at_ms(1)), hold(1));
    assert_eq!(board.take_turn(at_ms(1)), switch(earliest, b, 1));
}

#[test]
fn vacancy_never_shows_a_ghost_without_a_seat() {
    let (mut board, [shown, earliest]) = board_on();
    let booting = board.enroll();
    assert_eq!(board.admit(booting, &replacing(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(earliest, &idle(2), at_ms(0)), hold(2));
    let _ = board.vacate(board.seat_of(shown).expect("席"));
    for nobody in [None, Some(booting), Some(shown)] {
        assert_eq!(board.fill_vacancy(nobody, at_ms(0)), Turn::Idle);
    }
    assert_eq!(
        board.fill_vacancy(Some(earliest), at_ms(0)),
        fill(earliest, None),
        "起動の途中の持ち主の台本を追い越して再生しない"
    );
    let _ = board.bind(booting, seats(3)[2]);
    assert_eq!(board.take_turn(at_ms(0)), switch(earliest, booting, 1));
}

#[test]
fn newly_seated_ghost_takes_the_vacancy_only_when_nobody_else_is_seated() {
    let seats = seats(3);
    let (mut board, [shown, other]) = board_on();
    let _ = board.vacate(seats[0]);
    let late = board.enroll();
    let _ = board.bind(late, seats[2]);
    assert_eq!(board.displayed_seat(), None, "選びは空きの埋めに任せる");
    assert_eq!(board.seat_of(shown), None);
    let _ = board.vacate(seats[1]);
    let _ = board.vacate(seats[2]);
    assert_eq!(board.seat_of(other), None);
    let alone = board.enroll();
    let _ = board.bind(alone, seats[2]);
    assert_eq!(board.displayed_seat(), Some(seats[2]));
}

#[test]
fn closing_ghost_gives_back_its_script_and_its_farewell_passes() {
    let (mut board, [shown, hidden, waiting]) = board_on();
    assert_eq!(board.admit(hidden, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(waiting, &idle(2), at_ms(0)), hold(2));
    assert_eq!(board.admit(shown, &idle(3), at_ms(0)), hold(3));
    assert_eq!(
        board.request_handover(hidden, SwitchCause::GhostCall),
        Ok(None)
    );
    assert_eq!(
        board.mark_closing(hidden),
        Removed {
            handover: Some((hidden, SwitchCause::GhostCall)),
            ..removed(hidden, 1)
        }
    );
    assert_eq!(board.mark_closing(shown), removed(shown, 3));
    for key in [hidden, shown] {
        assert_eq!(board.mark_closing(key), Removed::default());
        assert_eq!(board.admit(key, &replacing(4), at_ms(0)), PASS);
        assert_eq!(board.admit(key, &idle(5), at_ms(0)), PASS);
    }
}

#[test]
fn no_switch_while_the_displayed_ghost_is_closing() {
    let (mut board, [shown, a, b]) = board_on();
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    let _ = board.mark_closing(shown);
    assert_eq!(
        board.request_handover(b, SwitchCause::GhostSwitch),
        Ok(None)
    );
    let late = at_ms(0) + OCCUPANCY;
    assert_eq!(board.take_turn(late), Turn::Idle);
    assert_eq!(board.admit(shown, &replacing(2), late), PASS);
    assert_eq!(board.take_turn(late), Turn::Playing);
    assert!(board.ended(shown, TalkId(2), late));
    assert_eq!(board.take_turn(late + OCCUPANCY), Turn::Idle);
    assert_eq!(board.displayed_seat(), board.seat_of(shown));
}

#[test]
fn closing_mark_set_before_entering_survives() {
    let (mut board, [shown, hidden]) = board_off();
    let _ = board.mark_closing(hidden);
    board.enter(shown);
    assert_eq!(board.admit(hidden, &replacing(1), at_ms(0)), PASS);
}

#[test]
fn dropping_one_waiting_script_keeps_the_others_in_order() {
    let (mut board, [shown, a, b]) = board_on();
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &idle(2), at_ms(0)), hold(2));
    assert_eq!(board.admit(shown, &idle(3), at_ms(0)), hold(3));
    assert_eq!(board.held_by(a), Some(removed(a, 1).held[0]));
    assert_eq!(board.drop_held(a), Some(removed(a, 1).held[0]));
    assert_eq!(board.drop_held(a), None);
    assert_eq!(board.take_turn(at_ms(0)), switch(shown, b, 2));
    assert_eq!(board.admit(a, &idle(4), at_ms(0)), hold(2), "また並べる");
}
