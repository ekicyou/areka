//! 別のゴーストへの返事を待ち行列の先頭側へ置く列のテスト。

use areka_kanade::talk::{StartKind, StartTalk, TalkId, TalkSender};
use dola::time::testing::at_ms;

use super::test_support::*;
use super::{GateKey, Lane, OCCUPANCY, SwitchCause, Turn};

/// 別のゴーストの頼みへの返事の開始。
fn answer(talk_id: u64) -> StartTalk {
    let mut start = start(talk_id, "x", StartKind::WhenIdle);
    start.meta.sender = TalkSender::Ghost("asker".into());
    start
}

fn order(board: &super::Board) -> Vec<(GateKey, u64, Lane)> {
    board
        .waiting()
        .iter()
        .map(|held| (held.key, held.talk_id.0, held.lane))
        .collect()
}

#[test]
fn answer_is_placed_after_the_reservation_and_before_ordinary_scripts() {
    let (mut board, [shown, a, b, c]) = board_on();
    board.handover = Some((c, SwitchCause::GhostCall));
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &answer(2), at_ms(0)), hold(1));
    assert_eq!(
        order(&board),
        [(b, 2, Lane::Answer), (a, 1, Lane::Ordinary)]
    );
    assert_eq!(
        board.take_turn(at_ms(0)),
        Turn::Switch {
            from: Some(shown),
            to: c,
            release: None,
            cause: SwitchCause::GhostCall,
        },
        "予約は列より先"
    );
}

#[test]
fn answer_goes_after_answers_that_came_back_earlier() {
    let (mut board, [_, a, b, c]) = board_on();
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &answer(2), at_ms(0)), hold(1));
    assert_eq!(board.admit(c, &answer(3), at_ms(0)), hold(2));
    assert_eq!(
        order(&board),
        [
            (b, 2, Lane::Answer),
            (c, 3, Lane::Answer),
            (a, 1, Lane::Ordinary)
        ]
    );
}

#[test]
fn answer_drops_the_waiting_start_of_the_same_owner_and_keeps_one_per_owner() {
    let (mut board, [_, a, b]) = board_on();
    assert_eq!(board.admit(a, &idle(1), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &idle(2), at_ms(0)), hold(2));
    assert_eq!(board.admit(b, &answer(3), at_ms(0)), superseding(1, 2));
    assert_eq!(board.admit(b, &answer(4), at_ms(0)), superseding(1, 3));
    assert_eq!(
        order(&board),
        [(b, 4, Lane::Answer), (a, 1, Lane::Ordinary)]
    );
}

#[test]
fn answer_takes_the_turn_as_soon_as_the_shown_talk_ends() {
    let (mut board, [shown, hidden]) = board_on();
    assert_eq!(board.admit(shown, &replacing(1), at_ms(0)), PASS);
    assert_eq!(board.admit(hidden, &answer(2), at_ms(0)), hold(1));
    assert_eq!(board.turn_due(at_ms(10)), Turn::Playing);
    assert!(board.ended(shown, TalkId(1), at_ms(10)));
    assert_eq!(board.take_turn(at_ms(10)), switch(shown, hidden, 2));
}

#[test]
fn answer_of_the_shown_ghost_plays_without_waiting_for_occupancy() {
    let (mut board, [shown, hidden]) = board_on();
    talk_until(&mut board, shown, 1, at_ms(0));
    assert_eq!(board.admit(hidden, &idle(2), at_ms(0)), hold(1));
    assert_eq!(board.admit(shown, &answer(3), at_ms(0)), hold(1));
    assert_eq!(
        board.take_turn(at_ms(0)),
        Turn::PlayOwn {
            key: shown,
            talk_id: TalkId(3)
        }
    );
}

#[test]
fn ordinary_scripts_keep_their_rules_beside_answers() {
    let (mut board, [shown, a, b, c]) = board_on();
    talk_until(&mut board, shown, 1, at_ms(0));
    assert_eq!(board.admit(a, &idle(2), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &answer(3), at_ms(0)), hold(1));
    assert_eq!(
        board.admit(c, &idle(4), at_ms(0)),
        hold(3),
        "普通の列は後ろへ"
    );
    assert_eq!(
        board.admit(a, &replacing(5), at_ms(0)),
        superseding(2, 2),
        "普通の列は場所を保って入れ替える"
    );
    assert_eq!(
        order(&board),
        [
            (b, 3, Lane::Answer),
            (a, 5, Lane::Ordinary),
            (c, 4, Lane::Ordinary)
        ]
    );
    assert_eq!(board.take_turn(at_ms(0)), switch(shown, b, 3));
    assert!(board.ended(b, TalkId(3), at_ms(1)));
    assert_eq!(
        board.take_turn(at_ms(1)),
        Turn::Until(at_ms(1) + OCCUPANCY),
        "普通の列の先頭は占有を待つ"
    );
}

#[test]
fn ordinary_start_replacing_a_waiting_answer_goes_to_the_back() {
    let (mut board, [shown, a, b, c]) = board_on();
    assert_eq!(board.admit(shown, &replacing(1), at_ms(0)), PASS);
    assert_eq!(board.admit(a, &idle(2), at_ms(0)), hold(1));
    assert_eq!(board.admit(b, &answer(3), at_ms(0)), hold(1));
    assert_eq!(board.admit(c, &answer(4), at_ms(0)), hold(2));
    assert_eq!(board.admit(b, &idle(5), at_ms(0)), superseding(3, 3));
    assert_eq!(
        order(&board),
        [
            (c, 4, Lane::Answer),
            (a, 2, Lane::Ordinary),
            (b, 5, Lane::Ordinary)
        ]
    );
    assert!(board.ended(shown, TalkId(1), at_ms(10)));
    assert_eq!(board.take_turn(at_ms(10)), switch(shown, c, 4));
}
