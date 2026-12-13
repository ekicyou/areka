//! 切り替え・「呼ぶ」の予約のテスト。

use areka_kanade::talk::{StartKind, TalkId};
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

/// 起動を終えていない相手への予約は、起動の台本が並ぶか起動を終えるまで番が来ない。その間、待ち行列は
/// 予約を追い越さず、表示中のゴーストは待たされずに話し始められる。
#[test]
fn reservation_waits_for_the_target_to_finish_booting() {
    for has_script in [true, false] {
        let (mut board, [shown, first]) = board_on();
        let booting = board.enroll();
        let _ = board.bind(booting, crate::seat_roster::tests::seats(3)[2]);
        assert_eq!(
            board.request_handover(booting, SwitchCause::GhostCall),
            Ok(None)
        );
        assert_eq!(board.take_turn(at_ms(0)), Turn::Idle);
        assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS);
        assert!(board.ended(shown, TalkId(1), at_ms(10)));
        assert_eq!(board.admit(first, &idle(2), at_ms(20)), hold(1));
        assert_eq!(board.take_turn(at_ms(20) + OCCUPANCY), Turn::Idle);

        let release = if has_script {
            assert_eq!(board.admit(booting, &replacing(3), at_ms(30)), hold(2));
            Some(3)
        } else {
            assert!(board.is_booting(booting));
            board.booted(booting);
            None
        };
        assert!(!board.is_booting(booting));
        assert_eq!(
            board.take_turn(at_ms(30)),
            reserved(Some(shown), booting, release)
        );
        assert_eq!(board.waiting().len(), 1, "予約の後に先頭の台本が残る");
    }
}

/// 起動を終えていない相手の 0 文字の台本は、起動を終えたことにしない。
#[test]
fn silent_boot_script_does_not_make_the_target_ready() {
    let (mut board, [_shown]) = board_on();
    let booting = board.enroll();
    let _ = board.bind(booting, crate::seat_roster::tests::seats(2)[1]);
    let silent = start(1, "", StartKind::Replacing);
    assert_eq!(board.admit(booting, &silent, at_ms(0)), PASS);
    assert!(board.is_booting(booting));
}

/// 表示中のゴーストが、起動の途中の相手への予約を残して居なくなると、起動を終えたゴーストが間をつなぐ。
/// 予約は残って相手の起動の後に替わり、つなぎのゴーストの待っている台本は相手の後に出る。
#[test]
fn ready_ghost_fills_in_until_the_booting_target_is_ready() {
    for (has_script, waits) in [(true, true), (true, false), (false, true), (false, false)] {
        let label = format!("台本={has_script} 待ち={waits}");
        let (mut board, [shown, ready]) = board_on();
        let booting = board.enroll();
        let _ = board.bind(booting, crate::seat_roster::tests::seats(3)[2]);
        if waits {
            assert_eq!(board.admit(ready, &idle(1), at_ms(0)), hold(1));
        }
        assert_eq!(
            board.request_handover(booting, SwitchCause::GhostCall),
            Ok(None)
        );
        let _ = board.vacate(board.seat_of(shown).expect("席"));

        let fill = Turn::Switch {
            from: None,
            to: ready,
            release: None,
            cause: SwitchCause::Vacancy,
        };
        assert_eq!(
            board.fill_vacancy([booting, ready], at_ms(0)),
            fill,
            "{label}"
        );
        assert_eq!(board.take_turn(at_ms(0) + OCCUPANCY), Turn::Idle, "{label}");
        assert_eq!(board.waiting().len(), usize::from(waits), "{label}");

        let at = at_ms(10) + OCCUPANCY;
        let release = if has_script {
            let position = 1 + usize::from(waits);
            assert_eq!(board.admit(booting, &replacing(2), at), hold(position));
            Some(2)
        } else {
            board.booted(booting);
            None
        };
        assert_eq!(
            board.take_turn(at),
            reserved(Some(ready), booting, release),
            "{label}"
        );
        if has_script {
            assert!(board.ended(booting, TalkId(2), at));
        }
        let end = at + OCCUPANCY;
        let next = if waits {
            switch(booting, ready, 1)
        } else {
            Turn::Idle
        };
        assert_eq!(board.take_turn(end), next, "{label}: 予約は 1 度で済む");
    }
}

/// 起動の途中の相手を待つ間に出すのは、先に起きたゴーストより、待ち行列の先頭の持ち主が先。
#[test]
fn owner_of_the_first_waiting_script_fills_in_before_an_earlier_ghost() {
    let (mut board, [shown, earlier, waiting]) = board_on();
    let booting = board.enroll();
    let _ = board.bind(booting, crate::seat_roster::tests::seats(4)[3]);
    assert_eq!(board.admit(waiting, &idle(1), at_ms(0)), hold(1));
    assert_eq!(
        board.request_handover(booting, SwitchCause::GhostCall),
        Ok(None)
    );
    let _ = board.vacate(board.seat_of(shown).expect("席"));

    assert_eq!(
        board.fill_vacancy([earlier, waiting, booting], at_ms(0)),
        Turn::Switch {
            from: None,
            to: waiting,
            release: None,
            cause: SwitchCause::Vacancy,
        }
    );
    assert_eq!(board.waiting().len(), 1);
    board.booted(booting);
    assert_eq!(
        board.take_turn(at_ms(0)),
        reserved(Some(waiting), booting, None)
    );
}

/// 起動の途中の相手のほかに出せるゴーストが居なければ、相手をそのまま出して予約を済ませる。
#[test]
fn booting_target_fills_the_vacancy_when_nobody_else_can() {
    let (mut board, [shown, closing]) = board_on();
    let booting = board.enroll();
    let _ = board.bind(booting, crate::seat_roster::tests::seats(3)[2]);
    let unseated = board.enroll();
    assert_eq!(board.admit(unseated, &replacing(1), at_ms(0)), hold(1));
    assert_eq!(
        board.request_handover(booting, SwitchCause::GhostCall),
        Ok(None)
    );
    let _ = board.mark_closing(closing);
    let _ = board.vacate(board.seat_of(shown).expect("席"));

    assert_eq!(
        board.fill_vacancy([booting], at_ms(0)),
        reserved(None, booting, None)
    );
    let _ = board.bind(unseated, crate::seat_roster::tests::seats(4)[3]);
    assert_eq!(
        board.take_turn(at_ms(0) + OCCUPANCY),
        switch(booting, unseated, 1),
        "予約は済んでいる"
    );
}
