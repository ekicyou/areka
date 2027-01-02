//! 次に変わる時刻（待ちの終わり・次の点・毎フレーム・無し）と、種による間の長さのテスト。

use super::*;
use crate::document::DolaDocument;
use crate::runtime::keyframe_types::{FillMode, KeyframePoint, PointValue, SampleValue};
use crate::runtime::types::{DirectRequest, DirectTarget};
use crate::storyboard::{Storyboard, StoryboardEntry};
use crate::time::testing::{at_ms, delta_ms, ms};
use crate::transition::{TransitionDef, TransitionRef, TransitionValue};
use crate::value::DynamicValue;
use crate::variable::AnimationVariableDef;
use std::num::NonZeroU32;

fn scalar(offset: f64, value: f64) -> KeyframePoint {
    KeyframePoint {
        offset,
        value: PointValue::Scalar(value),
        easing: None,
    }
}

fn discrete(offset: f64, text: &str) -> KeyframePoint {
    KeyframePoint {
        offset,
        value: PointValue::Discrete(DynamicValue::String(text.to_string())),
        easing: None,
    }
}

fn ramp_on(variable: &str, start_ms: i64) -> KeyframeRequest {
    KeyframeRequest::new(
        variable,
        vec![scalar(0.0, 0.0), scalar(1.0, 1.0)],
        ms(1000),
        at_ms(start_ms),
    )
}

fn count(n: u32) -> IterationCount {
    IterationCount::Finite(NonZeroU32::new(n).expect("non-zero"))
}

fn fixed_gap(iterations: u32, gap_ms: u32, delay_ms: i64) -> KeyframeRequest {
    let mut request = ramp_on("x", 0);
    request.delay = delta_ms(delay_ms);
    request.iterations = count(iterations);
    request.iteration_delay = IterationDelay::Fixed(ms(gap_ms));
    request
}

fn answer_after_tick(rt: &mut DolaRuntime, t_ms: i64) -> NextChange {
    rt.tick(at_ms(t_ms));
    rt.next_change()
}

fn linear_storyboard(loop_count: i32, loop_offset: Option<LoopOffset>) -> Storyboard {
    Storyboard {
        time_scale: 1.0,
        loop_count,
        interruption_policy: InterruptionPolicy::Trim,
        loop_offset,
        entry: vec![StoryboardEntry {
            variable: Some("y".to_string()),
            transition: Some(TransitionRef::Inline(TransitionDef {
                from: Some(TransitionValue::Scalar(0.0)),
                to: Some(TransitionValue::Scalar(1.0)),
                duration: Some(ms(1000)),
                ..Default::default()
            })),
            ..Default::default()
        }],
    }
}

fn document_with(storyboard: Storyboard) -> DolaDocument {
    DolaDocument {
        schema_version: "1.0".to_string(),
        variable: BTreeMap::from([(
            "y".to_string(),
            AnimationVariableDef::Float {
                initial: 0.0,
                min: None,
                max: None,
            },
        )]),
        transition: BTreeMap::new(),
        storyboard: BTreeMap::from([("play".to_string(), storyboard)]),
    }
}

fn runtime_with(seed: u64, storyboard: Storyboard) -> DolaRuntime {
    let mut rt = DolaRuntime::with_seed(seed);
    rt.load_document(document_with(storyboard)).expect("loads");
    rt
}

#[test]
fn delay_and_gap_answer_the_end_of_the_wait_whatever_the_tick_interval() {
    for interval in [1, 7, 16, 33, 100] {
        let mut rt = DolaRuntime::with_seed(0);
        rt.start_keyframe(fixed_gap(2, 500, 300)).expect("accepted");
        let mut t = 0;
        while t < 300 {
            assert_eq!(
                answer_after_tick(&mut rt, t),
                NextChange::At(at_ms(300)),
                "delay, interval {interval}, t={t}"
            );
            t += interval;
        }
        rt.tick(at_ms(1300));
        let mut t = 1300 + interval;
        while t < 1800 {
            assert_eq!(
                answer_after_tick(&mut rt, t),
                NextChange::At(at_ms(1800)),
                "gap, interval {interval}, t={t}"
            );
            t += interval;
        }
    }
}

#[test]
fn inside_an_iteration_and_while_fading_every_frame_after_the_end_never() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(fixed_gap(2, 500, 0)).expect("accepted");
    assert_eq!(answer_after_tick(&mut rt, 400), NextChange::EveryFrame);
    assert_eq!(
        answer_after_tick(&mut rt, 1200),
        NextChange::At(at_ms(1500))
    );
    assert_eq!(answer_after_tick(&mut rt, 1700), NextChange::EveryFrame);
    assert_eq!(answer_after_tick(&mut rt, 2500), NextChange::Never);

    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(ramp_on("x", 0)).expect("accepted");
    rt.tick(at_ms(500));
    rt.fade_keyframe("x", at_ms(500), ms(400), None, 1);
    assert_eq!(answer_after_tick(&mut rt, 600), NextChange::EveryFrame);
    assert_eq!(answer_after_tick(&mut rt, 800), NextChange::EveryFrame);
    assert_eq!(answer_after_tick(&mut rt, 900), NextChange::Never);
}

#[test]
fn stopping_at_once_leaves_nothing_to_wake_for() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp_on("x", 0);
    request.fill_mode = FillMode::Forwards;
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(500));
    assert_eq!(rt.next_change(), NextChange::EveryFrame);
    rt.stop_keyframe("x");
    assert_eq!(rt.next_change(), NextChange::Never);

    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(fixed_gap(2, 500, 0)).expect("accepted");
    rt.tick(at_ms(1200));
    rt.stop_keyframe("x");
    assert_eq!(rt.next_change(), NextChange::Never);
}

#[test]
fn the_earliest_of_several_playbacks_wins() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut late = ramp_on("a", 0);
    late.delay = delta_ms(900);
    let mut early = ramp_on("b", 0);
    early.delay = delta_ms(400);
    let mut middle = ramp_on("c", 0);
    middle.delay = delta_ms(600);
    for request in [late, early, middle] {
        rt.start_keyframe(request).expect("accepted");
    }
    assert_eq!(answer_after_tick(&mut rt, 100), NextChange::At(at_ms(400)));
    assert_eq!(answer_after_tick(&mut rt, 450), NextChange::EveryFrame);

    let mut rt = DolaRuntime::with_seed(0);
    let mut waiting = ramp_on("a", 0);
    waiting.delay = delta_ms(900);
    rt.start_keyframe(waiting).expect("accepted");
    rt.start_keyframe(ramp_on("b", 0)).expect("accepted");
    assert_eq!(answer_after_tick(&mut rt, 100), NextChange::EveryFrame);
}

#[test]
fn before_any_tick_instances_mean_every_frame() {
    let mut rt = DolaRuntime::with_seed(0);
    assert_eq!(rt.next_change(), NextChange::Never);
    let mut request = ramp_on("x", 0);
    request.delay = delta_ms(5000);
    rt.start_keyframe(request).expect("accepted");
    assert_eq!(rt.next_change(), NextChange::EveryFrame);
}

#[test]
fn discrete_only_track_answers_the_next_point_and_numeric_steps_answer_the_next_jump() {
    let mut rt = DolaRuntime::with_seed(0);
    rt.start_keyframe(KeyframeRequest::new(
        "x",
        vec![
            discrete(0.0, "a"),
            discrete(0.25, "b"),
            discrete(0.75, "c"),
            discrete(1.0, "d"),
        ],
        ms(1000),
        at_ms(0),
    ))
    .expect("accepted");
    assert_eq!(answer_after_tick(&mut rt, 100), NextChange::At(at_ms(250)));
    assert_eq!(answer_after_tick(&mut rt, 250), NextChange::At(at_ms(750)));
    assert_eq!(answer_after_tick(&mut rt, 800), NextChange::At(at_ms(1000)));

    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp_on("x", 0);
    request.easing = EasingFunction::Named(EasingName::Linear);
    request.points[0].easing = Some(EasingFunction::Css(
        "steps(4)".parse().expect("steps easing"),
    ));
    rt.start_keyframe(request).expect("accepted");
    assert_eq!(answer_after_tick(&mut rt, 100), NextChange::At(at_ms(250)));
}

fn css(text: &str) -> EasingFunction {
    EasingFunction::Css(text.parse().expect("css easing"))
}

fn sample(rt: &DolaRuntime) -> Option<f64> {
    match rt.value("x") {
        Some(EvaluatedValue::Keyframe(KeyframeSample::Applied {
            value: SampleValue::Scalar(v),
            ..
        })) => Some(*v),
        _ => None,
    }
}

/// 答えた時刻の直前（2 刻み前と 1 刻み前）まで値が変わらないことを見てから、その時刻を刻む。
fn tick_to_the_answer(rt: &mut DolaRuntime, case: &str) -> TimePoint {
    let NextChange::At(answer) = rt.next_change() else {
        panic!("{case}: expected a time, got {:?}", rt.next_change());
    };
    let before = rt.value("x").cloned();
    for ticks in [2, 1] {
        rt.tick(answer - TimeDelta::from_ticks(ticks));
        assert_eq!(
            rt.value("x"),
            before.as_ref(),
            "{case}: {ticks} ticks before"
        );
    }
    rt.tick(answer);
    answer
}

#[test]
fn stepped_segments_sleep_until_each_jump_and_show_the_new_value_on_waking() {
    let kinds: [(&str, &[f64]); 8] = [
        ("step-start", &[1.0]),
        ("step-end", &[0.0]),
        ("steps(4)", &[0.0, 0.25, 0.5, 0.75]),
        ("steps(4, start)", &[0.25, 0.5, 0.75, 1.0]),
        (
            "steps(7, end)",
            &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0].map(|n| n / 7.0),
        ),
        ("steps(3, jump-start)", &[1.0, 2.0, 3.0].map(|n| n / 3.0)),
        ("steps(3, jump-none)", &[0.0, 0.5, 1.0]),
        ("steps(4, jump-both)", &[0.2, 0.4, 0.6, 0.8]),
    ];
    for (easing, levels) in kinds {
        for duration_ms in [1, 333, 1001, 60_000, 86_400_000] {
            for offset in [0.07, 1.0 / 3.0, 0.577] {
                let case = format!("{easing}, {duration_ms} ms, point at {offset}");
                let mut rt = DolaRuntime::with_seed(0);
                let mut request = KeyframeRequest::new(
                    "x",
                    vec![scalar(0.0, 0.0), scalar(offset, 10.0), scalar(1.0, 30.0)],
                    ms(duration_ms),
                    at_ms(0),
                );
                request.easing = css(easing);
                request.fill_mode = FillMode::Forwards;
                rt.start_keyframe(request).expect("accepted");
                let mut now = at_ms(0);
                rt.tick(now);
                for (from, to) in [(0.0, 10.0), (10.0, 30.0)] {
                    if levels[0] != 0.0 && rt.next_change() == NextChange::EveryFrame {
                        assert_eq!(sample(&rt), Some(from), "{case}: on the point");
                        rt.tick(now + TimeDelta::from_ticks(1));
                    }
                    for level in levels {
                        let expected = from + (to - from) * level;
                        let got = sample(&rt).expect("applied");
                        assert!((got - expected).abs() < 1e-9, "{case}: {got} != {expected}");
                        now = tick_to_the_answer(&mut rt, &case);
                    }
                }
                assert_eq!(now, at_ms(i64::from(duration_ms)), "{case}");
                assert_eq!(sample(&rt), Some(30.0), "{case}");
                assert_eq!(rt.next_change(), NextChange::Never, "{case}");
            }
        }
    }
}

#[test]
fn stepped_laps_sleep_through_delays_gaps_scales_and_pauses() {
    for scale in [0.3, 1.0, 7.0] {
        for (gap, between) in [
            (IterationDelay::None, None),
            (IterationDelay::Fixed(ms(11)), Some(None)),
        ] {
            for pause_ticks in [0, 37] {
                let case = format!("scale {scale}, gap {gap:?}, pause {pause_ticks}");
                let mut rt = DolaRuntime::with_seed(0);
                let mut request = ramp_on("x", 0);
                request.easing = css("steps(4)");
                request.time_scale = TimeScale::new(scale).expect("valid scale");
                request.delay = delta_ms(37);
                request.iterations = count(3);
                request.iteration_delay = gap;
                let group_id = rt.start_keyframe(request).expect("accepted").group_id;
                rt.tick(at_ms(0));
                assert_eq!(tick_to_the_answer(&mut rt, &case), at_ms(37), "{case}");
                rt.pause(group_id, at_ms(37)).expect("pause");
                let resumed = at_ms(37) + TimeDelta::from_ticks(pause_ticks);
                rt.resume(group_id, resumed).expect("resume");
                rt.tick(resumed);

                let mut seen = vec![sample(&rt)];
                while rt.next_change() != NextChange::Never {
                    tick_to_the_answer(&mut rt, &case);
                    seen.push(sample(&rt));
                }
                let lap = [Some(0.0), Some(0.25), Some(0.5), Some(0.75)];
                let mut expected = Vec::new();
                for last in [false, false, true] {
                    expected.extend(lap);
                    expected.extend(if last { Some(None) } else { between });
                }
                assert_eq!(seen, expected, "{case}");
            }
        }
    }
}

#[test]
fn equal_points_and_flat_stretches_sleep_until_they_end() {
    let mut rt = DolaRuntime::with_seed(0);
    let mut request = ramp_on("x", 0);
    request.points = vec![
        scalar(0.0, 5.0),
        scalar(0.3, 5.0),
        scalar(0.6, 10.0),
        scalar(1.0, 20.0),
    ];
    request.points[2].easing = Some(css("linear(0, 0.5 25%, 0.5 75%, 1)"));
    rt.start_keyframe(request).expect("accepted");
    rt.tick(at_ms(0));
    assert_eq!(tick_to_the_answer(&mut rt, "equal points"), at_ms(300));
    assert_eq!(rt.next_change(), NextChange::EveryFrame);
    assert_eq!(answer_after_tick(&mut rt, 301), NextChange::EveryFrame);
    assert!(sample(&rt).expect("applied") > 5.0);

    assert_eq!(answer_after_tick(&mut rt, 650), NextChange::EveryFrame);
    rt.tick(at_ms(750));
    assert_eq!(sample(&rt), Some(15.0));
    assert_eq!(tick_to_the_answer(&mut rt, "flat stretch"), at_ms(900));
    assert_eq!(answer_after_tick(&mut rt, 901), NextChange::EveryFrame);
    assert!(sample(&rt).expect("applied") > 15.0);
}

#[test]
fn direct_and_document_playbacks_keep_the_wake_every_frame() {
    let mut rt = runtime_with(0, linear_storyboard(1, None));
    rt.start_keyframe(fixed_gap(2, 500, 0)).expect("accepted");
    rt.tick(at_ms(1200));
    assert_eq!(rt.next_change(), NextChange::At(at_ms(1500)));
    rt.start_direct(DirectRequest {
        targets: vec![DirectTarget {
            variable: "z".to_string(),
            to: 1.0,
            from: Some(0.0),
        }],
        start_time: at_ms(1200),
        end_time: at_ms(2200),
        easing: None,
        range: None,
        tag: 0,
    })
    .expect("accepted");
    rt.tick(at_ms(1250));
    assert_eq!(rt.next_change(), NextChange::EveryFrame);

    let mut rt = runtime_with(0, linear_storyboard(1, None));
    rt.start_keyframe(fixed_gap(2, 500, 0)).expect("accepted");
    rt.tick(at_ms(1200));
    let doc = rt.start("play", at_ms(1200)).expect("accepted").group_id;
    rt.tick(at_ms(1250));
    assert_eq!(rt.next_change(), NextChange::EveryFrame);

    rt.pause(doc, at_ms(1300)).expect("pause");
    rt.tick(at_ms(1400));
    assert_eq!(rt.next_change(), NextChange::EveryFrame);
}

fn range_gap_loop_start(seed: u64) -> TimePoint {
    let mut rt = DolaRuntime::with_seed(seed);
    let mut request = ramp_on("x", 0);
    request.iterations = count(3);
    request.iteration_delay = IterationDelay::Range {
        min: ms(1000),
        max: ms(9000),
    };
    rt.start_keyframe(request).expect("accepted");
    match answer_after_tick(&mut rt, 1500) {
        NextChange::At(t) => t,
        other => panic!("seed {seed}: expected the end of the gap, got {other:?}"),
    }
}

fn document_loop_start(seed: u64) -> TimePoint {
    let range = LoopOffset::Range(LoopOffsetRange {
        min: ms(1000),
        max: ms(9000),
        easing: EasingFunction::Named(EasingName::Linear),
    });
    let mut rt = runtime_with(seed, linear_storyboard(3, Some(range)));
    let group_id = rt.start("play", at_ms(0)).expect("accepted").group_id;
    rt.tick(at_ms(1500));
    rt.instance_manager
        .get(group_id)
        .expect("still playing")
        .loop_start
}

#[test]
fn seeds_decide_the_range_gap_lengths_of_keyframe_and_document_playbacks() {
    let (a, b) = (range_gap_loop_start(1), range_gap_loop_start(2));
    assert_ne!(a, b);
    assert_eq!(a, range_gap_loop_start(1));
    assert!((at_ms(2000)..=at_ms(10000)).contains(&a), "{a:?}");

    let (a, b) = (document_loop_start(1), document_loop_start(2));
    assert_ne!(a, b);
    assert_eq!(a, document_loop_start(1));
    assert!((at_ms(2000)..=at_ms(10000)).contains(&a), "{a:?}");
}
