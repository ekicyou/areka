//! 1 フレームの指令の列から、出直した対象（画面から外れてもう一度出た対象）を控えること。

use areka_actor::reply_channel;
use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::{PresentCommand, PresentOutcome, TargetId};

use super::{DrainFold, MAX_DRAIN_PER_FRAME, drain_present_commands};

fn show(target: u32, surface_id: u32) -> PresentCommand {
    PresentCommand::ShowSurface {
        target: TargetId(target),
        surface_id,
        binds: BindSet::default(),
        pattern: PatternState::default(),
        reply: None,
    }
}

fn hide(target: u32) -> PresentCommand {
    PresentCommand::Hide {
        target: TargetId(target),
        reply: None,
    }
}

fn shift(target: u32) -> PresentCommand {
    PresentCommand::MoveShift {
        target: TargetId(target),
        x: 1,
        y: 0,
    }
}

const NONE: [u32; 0] = [];

/// 1 フレームで `cmds` を取り出し、控えた対象の番号を小さい順に返す。
fn drained(fold: &mut DrainFold, cmds: impl IntoIterator<Item = PresentCommand>) -> Vec<u32> {
    let (tx, rx) = areka_actor::retained_channel::<PresentCommand>();
    for cmd in cmds {
        tx.send(cmd).expect("受信端は生きている");
    }
    drain_present_commands(&rx, fold, drop);
    let mut noted: Vec<u32> = fold.reappeared.iter().map(|t| t.0).collect();
    noted.sort_unstable();
    noted
}

fn reappeared(cmds: impl IntoIterator<Item = PresentCommand>) -> Vec<u32> {
    drained(&mut DrainFold::default(), cmds)
}

#[test]
fn a_surface_that_comes_back_after_another_one_is_noted_once() {
    assert_eq!(reappeared([show(0, 1), show(0, 2), show(0, 1)]), [0]);
    assert_eq!(
        reappeared([
            show(0, 1),
            hide(0),
            show(0, 2),
            show(0, 3),
            hide(0),
            show(0, 1)
        ]),
        [0]
    );
}

#[test]
fn a_different_surface_only_before_a_repeated_last_one_is_noted() {
    assert_eq!(reappeared([show(0, 2), show(0, 1), show(0, 1)]), [0]);
}

#[test]
fn a_target_hidden_before_its_last_show_is_noted() {
    assert_eq!(reappeared([show(0, 1), hide(0), show(0, 1)]), [0]);
    assert_eq!(reappeared([hide(0), show(0, 1)]), [0]);
}

#[test]
fn a_hide_with_no_show_after_it_is_not_noted() {
    assert_eq!(reappeared([show(0, 1), hide(0)]), NONE);
    assert_eq!(reappeared([hide(0)]), NONE);
}

#[test]
fn other_commands_in_between_do_not_break_the_count() {
    let (reply, _outcome) = reply_channel::<PresentOutcome>();
    assert_eq!(
        reappeared([
            show(0, 1),
            shift(0),
            PresentCommand::ShowSurface {
                target: TargetId(0),
                surface_id: 2,
                binds: BindSet::default(),
                pattern: PatternState::default(),
                reply: Some(reply),
            },
            hide(1),
            PresentCommand::StageAck {
                target: TargetId(0),
                generation: 1,
            },
            show(0, 1),
        ]),
        [0]
    );
    assert_eq!(reappeared([hide(0), shift(0), show(0, 1), shift(0)]), [0]);
}

#[test]
fn the_same_surface_again_is_not_noted_and_the_list_takes_no_memory() {
    let mut fold = DrainFold::default();
    let invalidate = PresentCommand::InvalidateCache {
        target: TargetId(0),
        reply: None,
    };
    let cmds = [
        show(0, 1),
        show(0, 1),
        shift(0),
        invalidate,
        show(0, 1),
        show(1, 5),
    ];
    assert_eq!(drained(&mut fold, cmds), NONE);
    assert_eq!(fold.reappeared.capacity(), 0);
}

#[test]
fn each_target_is_judged_on_its_own_commands() {
    assert_eq!(reappeared([show(0, 1), show(1, 2), show(0, 1)]), NONE);
    assert_eq!(reappeared([show(0, 1), hide(1), show(0, 1)]), NONE);
    assert_eq!(
        reappeared([
            show(0, 1),
            show(1, 5),
            show(0, 2),
            show(2, 9),
            hide(1),
            show(1, 5),
            show(0, 1)
        ]),
        [0, 1]
    );
}

#[test]
fn the_list_stays_until_the_next_drain_even_when_nothing_arrives_then() {
    let mut fold = DrainFold::default();
    assert_eq!(drained(&mut fold, [hide(0), show(0, 1)]), [0]);
    assert_eq!(drained(&mut fold, []), NONE);
}

#[test]
fn commands_left_for_the_next_frame_are_not_counted_in_this_one() {
    let (tx, rx) = areka_actor::retained_channel::<PresentCommand>();
    tx.send(show(0, 1)).expect("受信端は生きている");
    for _ in 0..MAX_DRAIN_PER_FRAME - 1 {
        tx.send(show(0, 2)).expect("受信端は生きている");
    }
    tx.send(show(0, 2)).expect("受信端は生きている");
    let mut fold = DrainFold::default();
    drain_present_commands(&rx, &mut fold, drop);
    assert_eq!(fold.reappeared, [TargetId(0)]);
    drain_present_commands(&rx, &mut fold, drop);
    assert_eq!(fold.reappeared, []);
}

#[test]
fn a_number_from_the_frame_before_does_not_count() {
    let mut fold = DrainFold::default();
    for surface in [1, 2, 2] {
        assert_eq!(drained(&mut fold, [show(0, surface)]), NONE);
    }
}
