//! 時刻を差し込んで、時間つきの値の変化の途中・重ね・止め・終わり・飛ばしを固定する檻。

use std::collections::BTreeSet;

use areka_sakura::EasingChoice;
use areka_talk::TalkId;
use dola::CssEasing;
use dola::runtime::DirectRejection;
use dola::time::testing::{at_ms, ms};

use super::{Channel, TimedCore, TimedStartError, Transition, variable_name};
use crate::move_cue::MotionSpec;

const CHANNELS: [Channel; 5] = [
    Channel::MoveX,
    Channel::MoveY,
    Channel::ScaleX,
    Channel::ScaleY,
    Channel::Alpha,
];

fn css(text: &str) -> EasingChoice {
    EasingChoice::Css(text.parse().expect("CSS の形として読める"))
}

fn transition(
    channel: Channel,
    to: f64,
    start_ms: i64,
    len_ms: u32,
    easing: EasingChoice,
) -> Transition {
    Transition {
        scope: 0,
        channel,
        to,
        motion: MotionSpec {
            duration: ms(len_ms),
            easing,
        },
        start: at_ms(start_ms),
        talk: None,
    }
}

fn value_at(core: &mut TimedCore, channel: Channel, now_ms: i64) -> f64 {
    core.tick(at_ms(now_ms));
    core.value(0, channel).expect("値を持つ")
}

#[test]
fn linear_runs_through_the_middle_and_lands_exactly_on_the_end() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::MoveX, 100.0, 0, 1000, EasingChoice::Linear),
        0.0,
    )
    .unwrap();
    assert!(core.running());
    assert_eq!(value_at(&mut core, Channel::MoveX, 0), 0.0);
    assert_eq!(value_at(&mut core, Channel::MoveX, 500), 50.0);
    assert!(!core.finished(0, Channel::MoveX, at_ms(500)));
    assert_eq!(value_at(&mut core, Channel::MoveX, 1000), 100.0);
    assert!(core.finished(0, Channel::MoveX, at_ms(1000)));
    assert!(!core.running());
}

#[test]
fn css_shape_gives_the_css_value_in_the_middle() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::MoveY, 200.0, 0, 1000, css("ease-in")),
        0.0,
    )
    .unwrap();
    let expected = 200.0 * "ease-in".parse::<CssEasing>().unwrap().evaluate(0.5);
    let mid = value_at(&mut core, Channel::MoveY, 500);
    assert!((mid - expected).abs() < 1e-9, "{mid} != {expected}");
    assert!(mid < 100.0, "ease-in は前半が遅い: {mid}");
    assert_eq!(value_at(&mut core, Channel::MoveY, 1000), 200.0);
}

#[test]
fn not_running_starts_from_the_current_value() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::ScaleX, 200.0, 0, 1000, EasingChoice::Linear),
        100.0,
    )
    .unwrap();
    assert_eq!(value_at(&mut core, Channel::ScaleX, 0), 100.0);
    assert_eq!(value_at(&mut core, Channel::ScaleX, 500), 150.0);
}

#[test]
fn a_new_directive_mid_way_starts_from_the_value_at_its_fire_time() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::MoveX, 100.0, 0, 1000, EasingChoice::Linear),
        0.0,
    )
    .unwrap();
    assert_eq!(value_at(&mut core, Channel::MoveX, 250), 25.0);
    // 走っている間の current は使わない
    core.start(
        transition(Channel::MoveX, 0.0, 500, 1000, EasingChoice::Linear),
        999.0,
    )
    .unwrap();
    assert_eq!(value_at(&mut core, Channel::MoveX, 500), 50.0);
    assert_eq!(value_at(&mut core, Channel::MoveX, 1000), 25.0);
    assert!(!core.finished(0, Channel::MoveX, at_ms(1000)));
    assert_eq!(value_at(&mut core, Channel::MoveX, 1500), 0.0);
    assert!(core.finished(0, Channel::MoveX, at_ms(1500)));
}

#[test]
fn after_the_end_the_next_start_uses_the_current_value() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::MoveX, 100.0, 0, 1000, EasingChoice::Linear),
        0.0,
    )
    .unwrap();
    core.tick(at_ms(1000));
    core.start(
        transition(Channel::MoveX, 0.0, 2000, 1000, EasingChoice::Linear),
        40.0,
    )
    .unwrap();
    assert_eq!(value_at(&mut core, Channel::MoveX, 2000), 40.0);
}

#[test]
fn stop_returns_the_value_at_that_time_and_holds_it() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::Alpha, 0.0, 0, 1000, EasingChoice::Linear),
        100.0,
    )
    .unwrap();
    core.tick(at_ms(100));
    assert_eq!(core.stop(0, Channel::Alpha, at_ms(250)), Some(75.0));
    assert_eq!(core.value(0, Channel::Alpha), Some(75.0));
    assert!(core.finished(0, Channel::Alpha, at_ms(250)));
    assert_eq!(value_at(&mut core, Channel::Alpha, 1000), 75.0);
    assert_eq!(core.stop(0, Channel::Alpha, at_ms(1000)), None);
    assert!(!core.running());
}

#[test]
fn stop_of_a_value_that_is_not_moving_returns_none() {
    let mut core = TimedCore::default();
    assert_eq!(core.stop(0, Channel::MoveX, at_ms(0)), None);
    core.start(
        transition(Channel::MoveX, 10.0, 0, 100, EasingChoice::Linear),
        0.0,
    )
    .unwrap();
    core.tick(at_ms(100));
    assert_eq!(core.stop(0, Channel::MoveX, at_ms(200)), None);
    assert_eq!(core.value(0, Channel::MoveX), Some(10.0));
}

#[test]
fn restarting_one_axis_leaves_the_other_axis_running() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::MoveX, 100.0, 0, 1000, EasingChoice::Linear),
        0.0,
    )
    .unwrap();
    core.start(
        transition(Channel::MoveY, 100.0, 0, 1000, EasingChoice::Linear),
        0.0,
    )
    .unwrap();
    core.tick(at_ms(500));
    core.start(
        transition(Channel::MoveY, 0.0, 500, 500, EasingChoice::Linear),
        0.0,
    )
    .unwrap();
    core.tick(at_ms(750));
    assert_eq!(core.value(0, Channel::MoveX), Some(75.0));
    assert_eq!(core.value(0, Channel::MoveY), Some(25.0));
}

#[test]
fn scopes_and_channels_change_independently() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::ScaleX, 200.0, 0, 1000, EasingChoice::Linear),
        100.0,
    )
    .unwrap();
    let mut other = transition(Channel::ScaleX, 0.0, 0, 1000, EasingChoice::Linear);
    other.scope = 1;
    core.start(other, 100.0).unwrap();
    core.tick(at_ms(500));
    assert_eq!(core.value(0, Channel::ScaleX), Some(150.0));
    assert_eq!(core.value(1, Channel::ScaleX), Some(50.0));
    assert_eq!(core.value(0, Channel::ScaleY), None);
}

#[test]
fn conclude_talk_jumps_only_that_talk_to_its_end() {
    let mut core = TimedCore::default();
    let mut seven = transition(Channel::MoveX, 100.0, 0, 1000, EasingChoice::Linear);
    seven.talk = Some(TalkId(7));
    let mut eight = transition(Channel::MoveY, 100.0, 0, 1000, EasingChoice::Linear);
    eight.talk = Some(TalkId(8));
    let none = transition(Channel::Alpha, 0.0, 0, 1000, EasingChoice::Linear);
    core.start(seven, 0.0).unwrap();
    core.start(eight, 0.0).unwrap();
    core.start(none, 100.0).unwrap();
    core.tick(at_ms(100));

    assert_eq!(core.conclude_talk(TalkId(7), at_ms(100)), 1);
    assert_eq!(core.value(0, Channel::MoveX), Some(100.0));
    assert!(core.finished(0, Channel::MoveX, at_ms(100)));
    assert_eq!(
        core.end(0, Channel::MoveX),
        Some(at_ms(100)),
        "飛ばした時刻に終わった"
    );
    assert!(!core.finished(0, Channel::MoveY, at_ms(100)));
    assert_eq!(core.conclude_talk(TalkId(0), at_ms(100)), 0);

    core.tick(at_ms(500));
    assert_eq!(core.value(0, Channel::MoveX), Some(100.0));
    assert_eq!(core.value(0, Channel::MoveY), Some(50.0));
    assert_eq!(core.value(0, Channel::Alpha), Some(50.0));
}

/// 終わりの値へ飛ばす口は、走っている変化を止めて行き先の値を返し、変化の無い値には None を返す。
#[test]
fn conclude_returns_the_end_value_and_forgets_the_change() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::ScaleX, 200.0, 0, 1000, EasingChoice::Linear),
        100.0,
    )
    .unwrap();
    core.tick(at_ms(250));

    assert_eq!(core.conclude(0, Channel::ScaleX, at_ms(400)), Some(200.0));
    assert!(core.finished(0, Channel::ScaleX, at_ms(400)));
    assert!(!core.running());
    assert_eq!(core.conclude(0, Channel::ScaleX, at_ms(400)), None);
    assert_eq!(core.conclude(0, Channel::Alpha, at_ms(400)), None);
}

#[test]
fn alpha_is_clamped_to_0_100_but_position_may_overshoot() {
    let overshoot = || css("cubic-bezier(0.3, 1.8, 0.7, 1.8)");
    let mut core = TimedCore::default();
    core.start(transition(Channel::Alpha, 100.0, 0, 1000, overshoot()), 0.0)
        .unwrap();
    core.start(transition(Channel::MoveX, 100.0, 0, 1000, overshoot()), 0.0)
        .unwrap();
    let mut alpha_max = f64::MIN;
    let mut move_max = f64::MIN;
    for t in (0..=1000).step_by(50) {
        core.tick(at_ms(t));
        alpha_max = alpha_max.max(core.value(0, Channel::Alpha).unwrap());
        move_max = move_max.max(core.value(0, Channel::MoveX).unwrap());
    }
    assert_eq!(alpha_max, 100.0);
    assert!(move_max > 100.0, "位置は行き過ぎてよい: {move_max}");
    assert_eq!(core.value(0, Channel::MoveX), Some(100.0));
}

#[test]
fn zero_length_is_not_started() {
    let mut core = TimedCore::default();
    core.start(
        transition(Channel::MoveX, 100.0, 0, 0, EasingChoice::Linear),
        0.0,
    )
    .unwrap();
    assert!(!core.running());
    core.tick(at_ms(0));
    assert_eq!(core.value(0, Channel::MoveX), None);
}

#[test]
fn a_rejected_start_returns_the_variable_and_reason() {
    let mut core = TimedCore::default();
    let err = core
        .start(
            transition(Channel::ScaleY, f64::NAN, 0, 1000, EasingChoice::Linear),
            0.0,
        )
        .unwrap_err();
    assert_eq!(
        err,
        TimedStartError::Rejected {
            variable: variable_name(0, Channel::ScaleY),
            reason: DirectRejection::NotFinite,
        }
    );
    assert!(!core.running());
}

#[test]
fn variable_names_are_the_window_scope_and_the_value_kind() {
    let names = CHANNELS.map(|c| variable_name(3, c));
    assert_eq!(names, ["w3.mx", "w3.my", "w3.sx", "w3.sy", "w3.alpha"]);
}

#[test]
fn variable_names_are_five_per_scope_and_do_not_grow_with_directives() {
    let names: BTreeSet<String> = (0..3)
        .flat_map(|scope| CHANNELS.map(|c| variable_name(scope, c)))
        .collect();
    assert_eq!(names.len(), 15);

    let mut core = TimedCore::default();
    for i in 0..200 {
        for channel in CHANNELS {
            core.start(
                transition(
                    channel,
                    f64::from(i % 50),
                    i64::from(i) * 10,
                    1000,
                    EasingChoice::Linear,
                ),
                0.0,
            )
            .unwrap();
        }
        core.tick(at_ms(i64::from(i) * 10));
    }
    assert_eq!(core.live.len(), 5);
}
