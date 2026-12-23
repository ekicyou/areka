//! 預かりの窓の集合（`Blocked`）の件数の形と、区切りを解く札を持つ指令の預かりの檻。

use std::collections::{BTreeSet, VecDeque};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use areka_emo_present::NeverShown;
use areka_kanade::talk::{FlowId, ReleaseLine};
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_sakura::{EasingChoice, TalkId};
use dola::TimePoint;
use dola::time::testing::{at_ms, ms};

use super::super::default_pos_query::ResetGate;
use super::super::reset_hold_test_support::SettledSource;
use super::super::shared_test_support::steady_harness;
use super::super::test_support::{capture_logs, zero_clock};
use super::{BaseAt, Blocked, HeldCue, PositionCue, forget_scope_cues, release_ready};
use crate::move_cue::{
    CueStamp, MotionSpec, MoveBase, MoveMode, ReleaseToken, parse_move_directive,
};

#[test]
fn blocked_keeps_one_entry_per_window_however_many_cues_wait() {
    let mut blocked = Blocked::default();
    for _ in 0..1_000 {
        blocked.add(Some(vec![0, 1]));
    }
    assert_eq!(blocked.scopes.len(), 2);
    assert!(blocked.overlaps(&Some(vec![1])));
    assert!(!blocked.overlaps(&Some(vec![2])));
}

type Released = Receiver<(FlowId, TimePoint)>;

/// スコープ 1 の窓を横 10 へ 500ms で動かす同期の移動（札は `release` に付ける）。
fn move_of_scope1(release: Option<ReleaseToken>) -> PositionCue {
    let tokens = ["--X=10", "--base=global"].map(String::from);
    PositionCue::Move {
        directive: parse_move_directive(1, &tokens).directive,
        motion: MotionSpec {
            duration: ms(500),
            easing: EasingChoice::Linear,
        },
        mode: MoveMode::Sync {
            event: Some("OnDone".into()),
        },
        stamp: CueStamp {
            fire_time: TimePoint::ZERO,
            flow: Some(FlowId::Main(TalkId(7))),
        },
        release,
    }
}

fn token() -> (ReleaseToken, Released) {
    let (tx, rx) = channel();
    let line = ReleaseLine::new(move |flow, at| tx.send((flow, at)).is_ok());
    (
        ReleaseToken::for_test(FlowId::Main(TalkId(7)), line, zero_clock()),
        rx,
    )
}

/// 預かりの判定を 1 巡回す（トークの終わりの番号はどちらも 0 のまま）。
fn round(
    held: &mut VecDeque<HeldCue>,
    arrived: Vec<PositionCue>,
    now: TimePoint,
    shown: &SettledSource,
) -> Vec<PositionCue> {
    let harness = steady_harness();
    let windows = seat_windows(&harness.world, GhostSeatId::FIRST)
        .cloned()
        .expect("席の窓の表");
    release_ready(
        held,
        arrived,
        &mut Default::default(),
        0,
        0,
        Some(now),
        &windows,
        &BTreeSet::new(),
        shown,
        None,
        &|_: &MoveBase| BaseAt::Unwaited,
        &mut ResetGate::default(),
    )
}

fn never_requested() -> SettledSource {
    SettledSource::new()
        .shown(0, (100, 100))
        .unshown(1, NeverShown::NotRequested)
}

/// 区切りを解く札を持つ指令は、トークが終わらなくても（区切りで待つトークは終わらない）合図の終わりの
/// 時刻で放す。
#[test]
fn a_token_cue_for_a_never_requested_window_is_released_at_its_end_time() {
    let (token, _released) = token();
    let mut held = VecDeque::new();

    let ready = round(
        &mut held,
        vec![move_of_scope1(Some(token))],
        at_ms(499),
        &never_requested(),
    );
    assert!(ready.is_empty(), "終わりの時刻の前は預かる: {ready:?}");

    let ready = round(&mut held, Vec::new(), at_ms(500), &never_requested());
    assert_eq!(ready.len(), 1, "終わりの時刻に放す");
    assert!(held.is_empty());
}

/// 札の無い指令は今どおりトークの終わりを待つ。
#[test]
fn a_cue_without_token_still_waits_for_the_talk_end() {
    let mut held = VecDeque::new();
    let ready = round(
        &mut held,
        vec![move_of_scope1(None)],
        at_ms(10_000),
        &never_requested(),
    );
    assert!(ready.is_empty(), "{ready:?}");
    assert_eq!(held.len(), 1);
}

fn dropped_reason(logs: &[String]) -> Vec<&String> {
    logs.iter()
        .filter(|l| l.contains("move_release_dropped"))
        .collect()
}

/// 預かったまま捨てた指令の札は、`scope_forgotten` で 1 回だけ区切りを解く。
#[test]
fn forgetting_a_scope_releases_the_held_token_with_scope_forgotten() {
    let (token, released) = token();
    let mut held = VecDeque::new();
    round(
        &mut held,
        vec![move_of_scope1(Some(token))],
        TimePoint::ZERO,
        &SettledSource::new(),
    );
    assert_eq!(held.len(), 1, "前提: 表示の前なので預かる");
    assert_eq!(released.try_recv(), Err(TryRecvError::Empty));

    let logs = capture_logs(|| assert_eq!(forget_scope_cues(&mut held, 1), 1));

    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), TimePoint::ZERO))
    );
    assert!(released.try_recv().is_err(), "解くのは 1 回");
    let dropped = dropped_reason(&logs);
    assert_eq!(dropped.len(), 1, "{logs:?}");
    assert!(
        dropped[0].contains("reason=\"scope_forgotten\""),
        "{logs:?}"
    );
}

/// `resetwindowpos` に置き換えられた預かりの指令の札は、`superseded` で 1 回だけ区切りを解く。
#[test]
fn reset_window_pos_releases_the_held_token_with_superseded() {
    let (token, released) = token();
    let mut held = VecDeque::new();
    round(
        &mut held,
        vec![move_of_scope1(Some(token))],
        TimePoint::ZERO,
        &SettledSource::new(),
    );
    assert_eq!(held.len(), 1, "前提: 表示の前なので預かる");

    let logs = capture_logs(|| {
        round(
            &mut held,
            vec![PositionCue::ResetWindowPos { flow: None }],
            TimePoint::ZERO,
            &SettledSource::new(),
        );
    });

    assert_eq!(
        released.try_recv(),
        Ok((FlowId::Main(TalkId(7)), TimePoint::ZERO))
    );
    assert!(released.try_recv().is_err(), "解くのは 1 回");
    let dropped = dropped_reason(&logs);
    assert_eq!(dropped.len(), 1, "{logs:?}");
    assert!(dropped[0].contains("reason=\"superseded\""), "{logs:?}");
}
