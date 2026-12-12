//! 開始の振り分けと、待ち行列の順のテスト。

use areka_kanade::talk::{StartKind, TalkId};
use dola::time::testing::at_ms;

use super::test_support::*;
use super::{Admitted, Mode, OCCUPANCY, SwitchCause, Turn};

#[test]
fn every_start_passes_while_the_mode_is_off_or_everyone_is_closing() {
    for mode in [
        Mode::Off,
        Mode::Suspended { was_on: true },
        Mode::Suspended { was_on: false },
    ] {
        let (mut board, [shown, hidden]) = board_on();
        board.mode = mode;
        let unbound = board.enroll();
        for (n, key) in [shown, hidden, unbound].into_iter().enumerate() {
            let id = n as u64 * 10;
            assert_eq!(board.admit(key, &idle(id), at_ms(0)), PASS);
            assert_eq!(board.admit(key, &replacing(id + 1), at_ms(0)), PASS);
            assert_eq!(board.turn_due(at_ms(0)), Turn::Idle, "番も来ない");
        }
    }
}

#[test]
fn start_of_a_hidden_or_unbound_ghost_waits_whatever_its_kind() {
    let (mut board, [_, a, b]) = board_on();
    let unbound = board.enroll();
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &replacing(2), at_ms(0)), hold(2));
    assert_eq!(board.admit(unbound, &replacing(3), at_ms(0)), hold(3));
}

#[test]
fn displayed_ghost_starts_at_once_unless_an_idle_start_finds_someone_waiting() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.admit(shown, &idle(1), at_ms(0)), PASS, "待ちが無い");
    assert!(board.ended(shown, TalkId(1), at_ms(0)));
    assert_eq!(board.admit(hidden, &idle(2), at_ms(0)), hold(1));
    assert_eq!(board.admit(shown, &idle(3), at_ms(0)), hold(2));
    assert_eq!(
        board.admit(shown, &replacing(4), at_ms(0)),
        Admitted::Pass {
            superseded: Some(TalkId(3))
        },
        "置き換える開始は通り、自分の順番待ちは外れる"
    );
    assert_eq!(board.turn_due(at_ms(0)), Turn::Playing);
    assert!(board.ended(shown, TalkId(4), at_ms(0)));
    let due = at_ms(0) + OCCUPANCY;
    assert_eq!(board.take_turn(due), switch(shown, hidden, 2));
    assert!(board.ended(hidden, TalkId(2), due));
    assert_eq!(board.turn_due(due + OCCUPANCY), Turn::Idle);
}

#[test]
fn idle_start_of_the_displayed_ghost_waits_while_a_handover_is_reserved() {
    let (mut board, [shown, hidden]) = board_on();
    board.handover = Some((hidden, SwitchCause::GhostCall));
    assert_eq!(board.admit(shown, &replacing(1), at_ms(0)), PASS);
    assert!(board.ended(shown, TalkId(1), at_ms(0)));
    assert_eq!(board.admit(shown, &idle(2), at_ms(0)), hold(1));
}

#[test]
fn start_of_a_closing_ghost_is_not_held() {
    let (mut board, [shown, hidden, waiting]) = board_on();
    assert_eq!(board.admit(waiting, &idle(1), at_ms(0)), hold(1));
    for key in [shown, hidden] {
        board.slots.get_mut(&key).expect("鍵").closing = true;
        assert_eq!(board.admit(key, &idle(2), at_ms(0)), PASS);
        assert_eq!(board.admit(key, &replacing(3), at_ms(0)), PASS);
    }
}

#[test]
fn empty_script_passes_without_playing_or_turning() {
    let (mut board, [shown, hidden]) = board_on();
    for key in [shown, hidden] {
        for kind in [StartKind::WhenIdle, StartKind::Replacing] {
            assert_eq!(board.admit(key, &start(1, "", kind), at_ms(0)), PASS);
            assert!(!board.ended(key, TalkId(1), at_ms(0)), "再生中にしない");
        }
    }
    assert_eq!(board.admit(hidden, &idle(2), at_ms(0)), hold(1));
    assert_eq!(
        board.turn_due(at_ms(0)),
        switch(shown, hidden, 2),
        "占有を始めていない"
    );
}

#[test]
fn empty_script_removes_the_waiting_script_it_replaced() {
    let (mut board, [_, hidden]) = board_on();
    assert_eq!(board.admit(hidden, &idle(1), at_ms(0)), hold(1));
    assert_eq!(
        board.admit(hidden, &start(2, "", StartKind::Replacing), at_ms(0)),
        Admitted::Pass {
            superseded: Some(TalkId(1))
        }
    );
    assert_eq!(board.turn_due(at_ms(0)), Turn::Idle);
}

#[test]
fn scripts_from_hidden_and_displayed_ghosts_play_in_arrival_order() {
    let (mut board, [shown, a, b]) = board_on();
    talk_until(&mut board, shown, 1, at_ms(0));
    assert_eq!(board.admit(b, &idle(2), at_ms(1)), hold(1));
    assert_eq!(board.admit(shown, &idle(3), at_ms(2)), hold(2));
    assert_eq!(board.admit(a, &replacing(4), at_ms(3)), hold(3));

    let mut now = at_ms(0) + OCCUPANCY;
    assert_eq!(board.take_turn(now), switch(shown, b, 2));
    assert!(board.ended(b, TalkId(2), now));
    now = now + OCCUPANCY;
    assert_eq!(board.take_turn(now), switch(b, shown, 3));
    assert!(board.ended(shown, TalkId(3), now));
    now = now + OCCUPANCY;
    assert_eq!(board.take_turn(now), switch(shown, a, 4));
    assert!(board.ended(a, TalkId(4), now));
    assert_eq!(board.take_turn(now + OCCUPANCY), Turn::Idle);
}

#[test]
fn waiting_script_of_the_displayed_ghost_plays_without_a_switch() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.admit(hidden, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(shown, &idle(2), at_ms(0)), hold(2));
    assert_eq!(board.admit(shown, &idle(3), at_ms(0)), superseding(2, 2));
    assert_eq!(board.take_turn(at_ms(0)), switch(shown, hidden, 1));
    assert!(board.ended(hidden, TalkId(1), at_ms(0)));
    let mut now = at_ms(0) + OCCUPANCY;
    assert_eq!(board.take_turn(now), switch(hidden, shown, 3));
    assert!(board.ended(shown, TalkId(3), now));

    // 自分の台本が先頭に残るのは、並んだ後に前の台本が外れて自分の番になった時。
    board.handover = Some((hidden, SwitchCause::GhostCall));
    assert_eq!(board.admit(shown, &idle(4), now), hold(1));
    board.handover = None;
    assert_eq!(board.take_turn(now), Turn::Until(now + OCCUPANCY));
    now = now + OCCUPANCY;
    let own = Turn::PlayOwn {
        key: shown,
        talk_id: TalkId(4),
    };
    assert_eq!(board.turn_due(now), own);
    assert_eq!(board.take_turn(now), own);
    assert_eq!(board.turn_due(now), Turn::Playing);
    assert!(board.ended(shown, TalkId(4), now));
    assert_eq!(board.turn_due(now + OCCUPANCY), Turn::Idle);
}

#[test]
fn later_script_never_overtakes_an_earlier_one() {
    let (mut board, [shown, a, b]) = board_on();
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &idle(2), at_ms(1)), hold(2));
    assert_eq!(
        board.admit(a, &replacing(3), at_ms(2)),
        superseding(1, 1),
        "同じゴーストの新しい開始は同じ場所で入れ替わる"
    );
    assert_eq!(board.take_turn(at_ms(2)), switch(shown, a, 3));
}

#[test]
fn script_of_an_unbound_ghost_keeps_its_place_until_a_seat_is_given() {
    let (mut board, [shown, other]) = board_off();
    let booting = board.enroll();
    board.enter(shown);
    assert_eq!(board.admit(booting, &replacing(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(other, &idle(2), at_ms(0)), hold(2));
    assert_eq!(board.take_turn(at_ms(0)), Turn::Idle, "追い越させない");
    let _ = board.bind(booting, crate::seat_roster::tests::seats(3)[2]);
    assert_eq!(board.take_turn(at_ms(0)), switch(shown, booting, 1));
}
