//! 待ち時間の預け方（[`visibility_wake`]・[`head_deadline`]）の決定論テストと、相が預けた時刻の配線の確かめ。
//!
//! 純判断は時計にも表示層にも触れない。相から預ける呼出が在ることは
//! `crates/areka/src/tick_gate_config_producers_tests.rs` の `balloon_visibility_phase_arms_the_deadline` が見る。

use std::sync::mpsc;

use areka_sakura::held::HeldQueue;
use wintf::ecs::world::tick_wake;

use super::super::BalloonVisibilityState;
use super::super::test_support::{Frame, TIMEOUT, at_ms, hovered, ms, seen};
use super::test_support::{runtime, world_at};
use super::*;
use crate::frame::shared_test_support::wiring_with;
use crate::frame::test_support::{synth_assets, tick_wake_lock};

/// 計測が動いていないフレームでは何も預けない（起こす相手が居ない）。
#[test]
fn no_measurement_arms_nothing() {
    assert_eq!(
        visibility_wake(Some(at_ms(1000)), None, false),
        VisibilityWake::None,
        "満了予定が無ければ預けない"
    );
    assert_eq!(
        visibility_wake(None, Some(at_ms(5000)), false),
        VisibilityWake::None,
        "現在時刻が分からなければ残り時間を出せない"
    );
    assert_eq!(
        visibility_wake(None, None, false),
        VisibilityWake::None,
        "どちらも無ければ預けない"
    );
}

/// 待ち時間が残っていれば、残りの長さだけ後の時刻に起こす。
#[test]
fn remaining_time_becomes_the_wait() {
    assert_eq!(
        visibility_wake(Some(at_ms(1500)), Some(at_ms(4000)), false),
        VisibilityWake::At(at_ms(1500) + ms(2500)),
        "残り 2500 ms"
    );
    assert_eq!(
        visibility_wake(Some(at_ms(0)), Some(at_ms(1)), false),
        VisibilityWake::At(at_ms(0) + ms(1)),
        "1 ミリ秒でも残っていれば期限として預ける"
    );
}

/// 期限が既に来ていて抑止も無いなら、次の画面更新で見直す。
#[test]
fn due_or_overdue_asks_for_the_next_frame() {
    assert_eq!(
        visibility_wake(Some(at_ms(4000)), Some(at_ms(4000)), false),
        VisibilityWake::Now,
        "ちょうど到来は「来ている」側（判断中核の `now >= deadline` と同じ向き）"
    );
    assert_eq!(
        visibility_wake(Some(at_ms(9000)), Some(at_ms(4000)), false),
        VisibilityWake::Now,
        "超過は次の画面更新で見直す"
    );
}

/// 桁外れに遠い期限は頭打ちにする（時間の長さへ直すときに桁があふれない）。
#[test]
fn absurdly_distant_deadline_is_capped() {
    assert_eq!(
        visibility_wake(Some(at_ms(0)), Some(at_ms(i64::from(u32::MAX))), false),
        VisibilityWake::At(at_ms(0) + MAX_WAIT),
        "遠すぎる期限は 1 時間で切って預け直す"
    );
    assert_eq!(MAX_WAIT, ms(3_600_000), "頭打ちの長さ");
}

/// 抑止中の超過は何も預けない（抑止の解けは入力が起こす）。期限が先なら残りを預ける。
#[test]
fn overdue_while_suppressed_arms_nothing() {
    assert_eq!(
        visibility_wake(Some(at_ms(9000)), Some(at_ms(4000)), true),
        VisibilityWake::None,
        "抑止中の超過"
    );
    assert_eq!(
        visibility_wake(Some(at_ms(4000)), Some(at_ms(4000)), true),
        VisibilityWake::None,
        "抑止中のちょうど到来"
    );
    assert_eq!(
        visibility_wake(Some(at_ms(1000)), Some(at_ms(4000)), true),
        VisibilityWake::At(at_ms(1000) + ms(3000)),
        "抑止中でも期限が先なら残りを預ける"
    );
}

/// 満了の後もポインタがバルーンの上に残る間は起こさず、外れたフレームで計り直しの期限を預ける。
#[test]
fn a_held_timeout_with_the_pointer_still_on_the_balloon_asks_for_no_wake() {
    let after_timeout = |by: u32| at_ms(0) + TIMEOUT + ms(by);
    let mut state = BalloonVisibilityState::default();
    Frame::new(&[(0, seen(2, false))])
        .at(at_ms(0))
        .talk_started()
        .ended_at(at_ms(0))
        .run(&mut state);

    Frame::new(&[(0, hovered(seen(2, true)))])
        .at(after_timeout(1000))
        .run(&mut state);
    assert_eq!(
        visibility_wake(
            Some(after_timeout(1000)),
            state.deadline,
            state.prev_suppressed
        ),
        VisibilityWake::None,
        "満了を過ぎてもポインタが残っている間は預けない"
    );

    Frame::new(&[(0, seen(2, true))])
        .at(after_timeout(2000))
        .run(&mut state);
    assert_eq!(
        visibility_wake(
            Some(after_timeout(2000)),
            state.deadline,
            state.prev_suppressed
        ),
        VisibilityWake::At(after_timeout(2000) + TIMEOUT),
        "外れたフレームで計り直した期限を預ける"
    );
}

/// 上限で切らないとき、預ける時刻は満了予定そのもの。
#[test]
fn an_uncapped_wake_is_the_deadline_itself() {
    let mut state = BalloonVisibilityState::default();
    Frame::new(&[(0, seen(2, false))])
        .at(at_ms(0))
        .talk_started()
        .ended_at(at_ms(0))
        .run(&mut state);
    let deadline = state.deadline.expect("計測が動いている");
    for (now, suppressed) in [(at_ms(0), false), (at_ms(1), true)] {
        assert_eq!(
            visibility_wake(Some(now), state.deadline, suppressed),
            VisibilityWake::At(deadline),
            "{now} / 抑止 {suppressed}"
        );
    }
    assert_eq!(
        visibility_wake(Some(at_ms(0)), Some(at_ms(0) + MAX_WAIT), false),
        VisibilityWake::At(at_ms(0) + MAX_WAIT),
        "ちょうど上限の期限もそのまま"
    );
}

fn held_until(at: TimePoint) -> HeldQueue<TalkLifecycleSignal> {
    let mut held = HeldQueue::new();
    held.push(
        Some(at),
        TalkLifecycleSignal::TalkStarted { at, talk_id: None },
    );
    held
}

/// 列の頭の知らせの時刻は、上限で切らないとき頭の時刻そのもの。
#[test]
fn head_deadline_is_the_head_time_itself_unless_capped() {
    assert_eq!(
        head_deadline(&held_until(at_ms(1_250)), Some(at_ms(1_000))),
        Some(at_ms(1_250))
    );
    assert_eq!(
        head_deadline(&held_until(at_ms(i64::from(u32::MAX))), Some(at_ms(0))),
        Some(at_ms(0) + MAX_WAIT),
        "遠すぎる頭は 1 時間で切る"
    );
    assert_eq!(
        head_deadline(&held_until(at_ms(1_000)), Some(at_ms(1_000))),
        None,
        "頭の時刻が来ていれば預けない"
    );
    assert_eq!(head_deadline(&held_until(at_ms(1_250)), None), None);
    assert_eq!(head_deadline(&HeldQueue::new(), Some(at_ms(0))), None);
}

/// 表示ライフサイクル信号を送って相を回すと、列の頭の時刻で読んだ共有の旗に期限が来ている。
#[test]
fn the_phase_arms_the_held_signal_time() {
    let _wake = tick_wake_lock();
    let (tx, rx) = mpsc::channel::<TalkLifecycleSignal>();
    let mut wiring = wiring_with(synth_assets(&[]), runtime(), EmoPresenter::new());
    wiring.lifecycle_rx = rx;
    let mut world = world_at(at_ms(1_000));
    tx.send(TalkLifecycleSignal::TalkStarted {
        at: at_ms(1_250),
        talk_id: None,
    })
    .expect("受信端は wiring が保持している");
    let _ = tick_wake::take(dola::now());

    run_balloon_visibility_phase(&mut wiring, GhostSeatId::FIRST, &mut world);
    assert!(
        tick_wake::take(at_ms(1_250)).deadline_due,
        "列の頭の時刻で読むと期限が来ている"
    );
}
