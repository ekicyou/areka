//! 次に配る項目の時刻と、止まらずに越えた区切りを 1 件として返すことの檻。

use super::{BarrierKind, CueCommand, CuePlayer, CuePlayerState, at_ms, sheet_at_zero};
use crate::test_support::{barrier, choice, logged_commands, ms, recording_sink, text};
use dola::cue::{Cue, StepOutcome};
use dola::time::TimePoint;

fn t(s: &str) -> CueCommand {
    CueCommand::Text(s.into())
}

fn choice_barrier() -> BarrierKind {
    BarrierKind::WaitForChoice { timeout: None }
}

/// a(0) → 区切り(100) → b(100) → c(200・長さ 50)。起点 0。
fn cues(kind: BarrierKind) -> Vec<Cue> {
    vec![
        text(ms(0), "a", ms(0)),
        barrier(ms(100), kind),
        text(ms(100), "b", ms(0)),
        text(ms(200), "c", ms(50)),
    ]
}

fn player(cues: Vec<Cue>) -> CuePlayer {
    CuePlayer::from_sheet(&sheet_at_zero(cues)).unwrap()
}

#[test]
fn next_due_follows_each_item_and_ends_at_the_occupancy_end() {
    let mut player = player(cues(BarrierKind::WaitForInput));
    assert_eq!(player.next_due(), Some(at_ms(0)));

    assert_eq!(player.step(at_ms(0)), StepOutcome::Delivered);
    assert_eq!(player.next_due(), Some(at_ms(100)), "区切りも 1 件");

    assert_eq!(player.step(at_ms(100)), StepOutcome::Barrier);
    assert_eq!(player.next_due(), None, "待っている間は答えない");

    player.resolve_click();
    assert_eq!(player.next_due(), Some(at_ms(100)));

    player.tick(at_ms(200));
    assert_eq!(player.next_due(), Some(at_ms(250)), "配り終えた後");
    assert_eq!(player.step(at_ms(249)), StepOutcome::Idle);
    assert_eq!(player.next_due(), Some(at_ms(250)));

    assert_eq!(player.step(at_ms(250)), StepOutcome::Completed);
    assert_eq!(player.next_due(), None, "完了の後");
}

#[test]
fn next_due_moves_with_the_origin() {
    let mut player = player(cues(BarrierKind::WaitForRelease));
    player.reanchor(at_ms(0), at_ms(1000), ms(0));
    assert_eq!(player.next_due(), Some(at_ms(1000)));

    player.tick(at_ms(1100));
    assert_eq!(player.next_due(), None);
    player.reanchor(at_ms(1200), at_ms(1200), ms(100));
    assert_eq!(player.next_due(), None, "置き直しでは解けない");

    player.resolve_release(at_ms(1500));
    assert_eq!(player.next_due(), Some(at_ms(1500)));
    player.tick(at_ms(1600));
    assert_eq!(player.next_due(), Some(at_ms(1650)));
}

#[test]
fn next_due_of_an_empty_script_is_its_start() {
    let mut player = player(vec![]);
    assert_eq!(player.next_due(), Some(TimePoint::ZERO));
    assert_eq!(player.step(at_ms(0)), StepOutcome::Completed);
    assert_eq!(player.next_due(), None);
}

/// 覚えた解きで越えた区切りの後ろは、同じ呼び出しでは配らず、動いた起点で次の時刻を答える。
#[test]
fn remembered_release_passes_the_barrier_as_one_step() {
    let mut player = player(cues(BarrierKind::WaitForRelease));
    let (log, sink) = recording_sink();
    player.register_sink(sink);
    player.tick(at_ms(50));
    player.resolve_release(at_ms(120));
    assert_eq!(player.next_due(), Some(at_ms(100)), "区切りの時刻のまま");

    assert_eq!(player.step(at_ms(130)), StepOutcome::Passed);
    assert_eq!(player.state(), &CuePlayerState::Playing);
    assert_eq!(logged_commands(&log), [t("a")]);
    assert_eq!(player.next_due(), Some(at_ms(120)));

    assert_eq!(player.step(at_ms(130)), StepOutcome::Delivered);
    assert_eq!(logged_commands(&log), [t("a"), t("b")]);
}

#[test]
fn choice_barrier_without_choices_passes_as_one_step() {
    let mut player = player(cues(choice_barrier()));
    let (log, sink) = recording_sink();
    player.register_sink(sink);
    player.tick(at_ms(50));
    assert_eq!(player.next_due(), Some(at_ms(100)));

    assert_eq!(player.step(at_ms(100)), StepOutcome::Passed);
    assert_eq!(logged_commands(&log), [t("a")]);
    assert_eq!(player.next_due(), Some(at_ms(100)));

    assert_eq!(player.step(at_ms(100)), StepOutcome::Delivered);
    assert_eq!(logged_commands(&log), [t("a"), t("b")]);
}

#[test]
fn choice_barrier_with_choices_still_stops() {
    let mut cues = cues(choice_barrier());
    cues.insert(0, choice(ms(0), "yes", "はい"));
    let mut player = player(cues);

    player.tick(at_ms(100));

    assert_eq!(player.state(), &CuePlayerState::WaitingForChoice);
    assert_eq!(player.next_due(), None);
}

/// 区切りが続いていても、最後が区切りでも、1 回の `tick` で完了まで進む。
#[test]
fn tick_goes_on_after_passed_barriers() {
    let mut cues = cues(choice_barrier());
    cues.push(barrier(ms(100), BarrierKind::WaitForRelease));
    cues.push(barrier(ms(250), choice_barrier()));
    let mut player = player(cues);
    let (log, sink) = recording_sink();
    player.register_sink(sink);
    player.resolve_release(at_ms(0));

    player.tick(at_ms(1000));

    assert_eq!(logged_commands(&log), [t("a"), t("b"), t("c")]);
    assert_eq!(player.state(), &CuePlayerState::Completed);
}
