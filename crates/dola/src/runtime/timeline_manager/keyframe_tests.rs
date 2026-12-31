use super::*;

use crate::easing::EasingName;
use crate::runtime::types::EvaluatedValue;

fn css(s: &str) -> EasingFunction {
    EasingFunction::Css(s.parse().unwrap())
}

fn linear() -> EasingFunction {
    css("linear")
}

fn track(points: Vec<(f64, TrackValue, Option<EasingFunction>)>) -> PointTrack {
    PointTrack::new(points, linear(), FillMode::None, None)
}

fn applied(value: SampleValue, weight: f64) -> KeyframeSample {
    KeyframeSample::Applied { value, weight }
}

fn s(v: f64) -> TrackValue {
    TrackValue::Scalar(v)
}

fn discrete(n: i64) -> Rc<DynamicValue> {
    Rc::new(DynamicValue::Integer(n))
}

#[test]
fn points_are_sorted_and_the_last_of_equal_offsets_wins() {
    let t = track(vec![
        (1.0, s(10.0), None),
        (0.0, s(0.0), None),
        (0.5, s(5.0), None),
        (0.5, s(7.0), None),
    ]);
    assert_eq!(t.sample(0.5), applied(SampleValue::Scalar(7.0), 1.0));
    assert_eq!(t.sample(0.25), applied(SampleValue::Scalar(3.5), 1.0));
    assert_eq!(t.sample(0.75), applied(SampleValue::Scalar(8.5), 1.0));
}

#[test]
fn segment_uses_start_point_easing_then_request_easing_never_offset_one_easing() {
    let ease_in = css("ease-in");
    let t = track(vec![
        (0.0, s(0.0), Some(ease_in.clone())),
        (0.5, s(10.0), None),
        (1.0, s(20.0), Some(css("steps(1)"))),
    ]);
    let e = apply_easing(0.5, Some(&ease_in));
    assert_eq!(t.sample(0.25), applied(SampleValue::Scalar(10.0 * e), 1.0));
    assert_eq!(t.sample(0.75), applied(SampleValue::Scalar(15.0), 1.0));
}

#[test]
fn exactly_on_a_point_returns_its_value_without_easing() {
    let t = track(vec![
        (0.0, s(0.0), Some(css("steps(1)"))),
        (0.5, s(10.0), Some(css("steps(1, jump-start)"))),
        (1.0, s(20.0), None),
    ]);
    assert_eq!(t.sample(0.0), applied(SampleValue::Scalar(0.0), 1.0));
    assert_eq!(t.sample(0.5), applied(SampleValue::Scalar(10.0), 1.0));

    let d = track(vec![
        (0.0, s(0.0), None),
        (0.5, TrackValue::Default, None),
        (1.0, s(20.0), None),
    ]);
    assert_eq!(d.sample(0.5), KeyframeSample::Unapplied);
}

#[test]
fn default_start_weights_by_progress() {
    let t = track(vec![(0.0, TrackValue::Default, None), (1.0, s(10.0), None)]);
    assert_eq!(t.sample(0.25), applied(SampleValue::Scalar(10.0), 0.25));
}

#[test]
fn default_end_weights_by_remaining_progress() {
    let t = track(vec![(0.0, s(10.0), None), (1.0, TrackValue::Default, None)]);
    assert_eq!(t.sample(0.25), applied(SampleValue::Scalar(10.0), 0.75));
}

#[test]
fn default_on_both_ends_is_unapplied() {
    let t = track(vec![
        (0.0, TrackValue::Default, None),
        (0.5, TrackValue::Default, None),
        (1.0, s(1.0), None),
    ]);
    assert_eq!(t.sample(0.25), KeyframeSample::Unapplied);
}

#[test]
fn weight_reaching_zero_becomes_unapplied() {
    let t = track(vec![
        (0.0, s(10.0), Some(css("steps(1, jump-start)"))),
        (1.0, TrackValue::Default, None),
    ]);
    assert_eq!(t.sample(0.5), KeyframeSample::Unapplied);
}

#[test]
fn back_overshoot_reaches_value_and_weight_and_range_only_clamps_numbers() {
    let back = EasingFunction::Named(EasingName::BackIn);
    let e = apply_easing(0.25, Some(&back));
    assert!(e < 0.0);

    let free = track(vec![
        (0.0, s(0.0), Some(back.clone())),
        (1.0, s(10.0), None),
    ]);
    assert_eq!(
        free.sample(0.25),
        applied(SampleValue::Scalar(10.0 * e), 1.0)
    );

    let ranged = PointTrack::new(
        vec![(0.0, s(0.0), Some(back.clone())), (1.0, s(10.0), None)],
        linear(),
        FillMode::None,
        Some(0.0..=10.0),
    );
    assert_eq!(ranged.sample(0.25), applied(SampleValue::Scalar(0.0), 1.0));

    let weighted = PointTrack::new(
        vec![
            (0.0, TrackValue::Default, Some(back.clone())),
            (1.0, s(20.0), None),
        ],
        linear(),
        FillMode::None,
        Some(0.0..=10.0),
    );
    assert_eq!(weighted.sample(0.25), applied(SampleValue::Scalar(10.0), e));
}

#[test]
fn steps_from_default_stay_unapplied_until_the_first_step() {
    let t = track(vec![
        (0.0, TrackValue::Default, Some(css("steps(2)"))),
        (1.0, s(5.0), None),
    ]);
    assert_eq!(t.sample(0.25), KeyframeSample::Unapplied);
    assert_eq!(t.sample(0.75), applied(SampleValue::Scalar(5.0), 0.5));
}

#[test]
fn bundles_share_one_progress() {
    let ease_in = css("ease-in");
    let e = apply_easing(0.5, Some(&ease_in));
    let pair = track(vec![
        (0.0, TrackValue::Pair([0.0, 10.0]), Some(ease_in.clone())),
        (1.0, TrackValue::Pair([10.0, 30.0]), None),
    ]);
    assert_eq!(
        pair.sample(0.5),
        applied(
            SampleValue::Pair([lerp(0.0, 10.0, e), lerp(10.0, 30.0, e)]),
            1.0
        )
    );

    let quad = PointTrack::new(
        vec![
            (0.0, TrackValue::Quad([0.0, 0.0, 0.0, 0.0]), Some(ease_in)),
            (1.0, TrackValue::Quad([10.0, 20.0, 30.0, 40.0]), None),
        ],
        linear(),
        FillMode::None,
        Some(0.0..=5.0),
    );
    assert_eq!(
        quad.sample(0.5),
        applied(SampleValue::Quad([10.0 * e, 5.0, 5.0, 5.0]), 1.0)
    );
}

#[test]
fn bundle_default_is_one_point_for_all_numbers() {
    let t = track(vec![
        (0.0, TrackValue::Default, None),
        (1.0, TrackValue::Pair([3.0, 4.0]), None),
    ]);
    assert_eq!(t.sample(0.25), applied(SampleValue::Pair([3.0, 4.0]), 0.25));
}

#[test]
fn discrete_values_switch_exactly_at_points() {
    let (a, b, c) = (discrete(1), discrete(2), discrete(3));
    let t = track(vec![
        (0.0, TrackValue::Discrete(Rc::clone(&a)), None),
        (0.5, TrackValue::Discrete(Rc::clone(&b)), None),
        (1.0, TrackValue::Discrete(Rc::clone(&c)), None),
    ]);
    assert_eq!(
        t.sample(0.25),
        applied(SampleValue::Discrete(Rc::clone(&a)), 1.0)
    );
    assert_eq!(
        t.sample(0.4999),
        applied(SampleValue::Discrete(Rc::clone(&a)), 1.0)
    );
    assert_eq!(
        t.sample(0.5),
        applied(SampleValue::Discrete(Rc::clone(&b)), 1.0)
    );
    assert_eq!(t.sample(0.75), applied(SampleValue::Discrete(b), 1.0));
}

#[test]
fn discrete_default_is_unapplied_while_shown() {
    let (a, c) = (discrete(1), discrete(3));
    let t = track(vec![
        (0.0, TrackValue::Discrete(Rc::clone(&a)), None),
        (0.5, TrackValue::Default, None),
        (1.0, TrackValue::Discrete(c), None),
    ]);
    assert_eq!(t.sample(0.25), applied(SampleValue::Discrete(a), 1.0));
    assert_eq!(t.sample(0.5), KeyframeSample::Unapplied);
    assert_eq!(t.sample(0.75), KeyframeSample::Unapplied);
}

#[test]
fn keyframe_arm_equality() {
    let one = || EvaluatedValue::Keyframe(applied(SampleValue::Scalar(1.0), 1.0));
    let unapplied = || EvaluatedValue::Keyframe(KeyframeSample::Unapplied);
    assert_eq!(one(), one());
    assert_eq!(unapplied(), unapplied());
    assert_ne!(one(), unapplied());
    assert_ne!(
        one(),
        EvaluatedValue::Keyframe(applied(SampleValue::Scalar(1.0), 0.5))
    );
    assert_ne!(one(), EvaluatedValue::Float(1.0));
    assert_ne!(unapplied(), EvaluatedValue::Float(0.0));
}

#[test]
fn only_discrete_and_default_points() {
    let d = track(vec![
        (0.0, TrackValue::Discrete(discrete(1)), None),
        (1.0, TrackValue::Default, None),
    ]);
    assert!(d.only_discrete_and_default());
    let n = track(vec![(0.0, TrackValue::Default, None), (1.0, s(1.0), None)]);
    assert!(!n.only_discrete_and_default());
}

#[test]
fn next_offset_after_a_fraction() {
    let t = track(vec![
        (0.0, s(0.0), None),
        (0.5, s(1.0), None),
        (1.0, s(2.0), None),
    ]);
    assert_eq!(t.next_offset_after(0.0), Some(0.5));
    assert_eq!(t.next_offset_after(0.25), Some(0.5));
    assert_eq!(t.next_offset_after(0.5), Some(1.0));
    assert_eq!(t.next_offset_after(1.0), None);
}

mod phases {
    use super::*;
    use crate::runtime::instance_state::InstanceState;
    use crate::storyboard::InterruptionPolicy;
    use crate::time::TimeScale;
    use crate::time::testing::{at_ms, delta_ms, ms};

    pub(super) fn instance(
        loop_count: i32,
        loops_completed: u64,
        lap: TimeSpan,
    ) -> StoryboardInstance {
        StoryboardInstance {
            storyboard_name: String::new(),
            state: InstanceState::Playing,
            interruption_policy: InterruptionPolicy::Trim,
            time_scale: TimeScale::ONE,
            pause_accumulated: TimeDelta::ZERO,
            loop_count,
            loops_completed,
            finish_deadline: None,
            loop_start: at_ms(1000),
            lap_length: lap,
            loop_offset_min: None,
            loop_offset_max: TimeSpan::ZERO,
            loop_offset_easing: linear(),
            trigger_states: Vec::new(),
            direct_tag: Some(1),
        }
    }

    #[test]
    fn negative_elapsed_is_delay_before_the_first_iteration() {
        assert_eq!(
            phase(&instance(3, 0, ms(400)), ms(400), at_ms(999)),
            Phase::Delay
        );
        assert_eq!(
            phase(&instance(-1, 0, ms(400)), ms(400), at_ms(0)),
            Phase::Delay
        );
    }

    #[test]
    fn negative_elapsed_is_gap_after_an_iteration() {
        assert_eq!(
            phase(&instance(3, 1, ms(400)), ms(400), at_ms(999)),
            Phase::Gap
        );
        assert_eq!(
            phase(&instance(-1, 5, ms(400)), ms(400), at_ms(500)),
            Phase::Gap
        );
    }

    #[test]
    fn inside_an_iteration_is_active_with_the_fraction() {
        let inst = instance(1, 0, ms(400));
        assert_eq!(phase(&inst, ms(400), at_ms(1000)), Phase::Active(0.0));
        assert_eq!(phase(&inst, ms(400), at_ms(1100)), Phase::Active(0.25));
        assert_eq!(phase(&inst, ms(400), at_ms(1399)), Phase::Active(0.9975));
    }

    #[test]
    fn fraction_follows_time_scale_and_paused_time() {
        let mut inst = instance(1, 0, ms(200));
        inst.time_scale = TimeScale::new(2.0).unwrap();
        assert_eq!(phase(&inst, ms(400), at_ms(1050)), Phase::Active(0.25));

        inst.pause_accumulated = delta_ms(100);
        assert_eq!(phase(&inst, ms(400), at_ms(1150)), Phase::Active(0.25));
        assert_eq!(phase(&inst, ms(400), at_ms(1050)), Phase::Delay);

        inst.state = InstanceState::Paused { since: at_ms(1150) };
        assert_eq!(phase(&inst, ms(400), at_ms(9000)), Phase::Active(0.25));
    }

    #[test]
    fn beyond_the_last_iteration_is_ended() {
        assert_eq!(
            phase(&instance(1, 0, ms(400)), ms(400), at_ms(1400)),
            Phase::Ended
        );
        assert_eq!(
            phase(&instance(3, 2, ms(400)), ms(400), at_ms(5000)),
            Phase::Ended
        );
    }

    #[test]
    fn beyond_a_non_last_iteration_is_gap() {
        assert_eq!(
            phase(&instance(3, 0, ms(400)), ms(400), at_ms(1400)),
            Phase::Gap
        );
        assert_eq!(
            phase(&instance(3, 1, ms(400)), ms(400), at_ms(5000)),
            Phase::Gap
        );
        assert_eq!(
            phase(&instance(-1, 7, ms(400)), ms(400), at_ms(1400)),
            Phase::Gap
        );
    }

    #[test]
    fn zero_length_never_becomes_active() {
        assert_eq!(
            phase(&instance(1, 0, ms(0)), ms(0), at_ms(999)),
            Phase::Delay
        );
        assert_eq!(
            phase(&instance(1, 0, ms(0)), ms(0), at_ms(1000)),
            Phase::Ended
        );
        assert_eq!(
            phase(&instance(3, 0, ms(0)), ms(0), at_ms(1000)),
            Phase::Gap
        );
    }
}

mod idle_values {
    use super::*;
    use crate::time::testing::ms;

    fn body(start: TrackValue, end: TrackValue, fill_mode: FillMode) -> KeyframeBody {
        KeyframeBody {
            duration: ms(400),
            shape: KeyframeShape::Points(PointTrack::new(
                vec![(0.0, start, None), (1.0, end, None)],
                linear(),
                fill_mode,
                None,
            )),
        }
    }

    fn fade(easing: EasingFunction) -> KeyframeBody {
        KeyframeBody {
            duration: ms(400),
            shape: KeyframeShape::Fade(FadeTrack {
                value: SampleValue::Scalar(3.0),
                from_weight: 0.8,
                easing,
            }),
        }
    }

    #[test]
    fn fill_modes_choose_the_edge_point_or_unapplied() {
        let first = applied(SampleValue::Scalar(1.0), 1.0);
        let last = applied(SampleValue::Scalar(9.0), 1.0);
        let none = KeyframeSample::Unapplied;
        let cases = [
            (FillMode::None, [&none, &none, &none]),
            (FillMode::Forwards, [&none, &last, &last]),
            (FillMode::Backwards, [&first, &none, &none]),
            (FillMode::Both, [&first, &last, &last]),
        ];
        let mut checked = 0;
        for (fill_mode, expected) in cases {
            let b = body(s(1.0), s(9.0), fill_mode);
            for (phase, want) in [Phase::Delay, Phase::Gap, Phase::Ended]
                .into_iter()
                .zip(expected)
            {
                assert_eq!(&b.sample(phase), want, "{fill_mode:?} {phase:?}");
                checked += 1;
            }
        }
        assert_eq!(checked, 12);
    }

    #[test]
    fn default_edge_point_is_unapplied_while_idle() {
        let start_default = body(TrackValue::Default, s(9.0), FillMode::Both);
        assert_eq!(
            start_default.sample(Phase::Delay),
            KeyframeSample::Unapplied
        );
        assert_eq!(
            start_default.sample(Phase::Ended),
            applied(SampleValue::Scalar(9.0), 1.0)
        );

        let end_default = body(s(1.0), TrackValue::Default, FillMode::Both);
        assert_eq!(
            end_default.sample(Phase::Delay),
            applied(SampleValue::Scalar(1.0), 1.0)
        );
        assert_eq!(end_default.sample(Phase::Gap), KeyframeSample::Unapplied);
        assert_eq!(end_default.sample(Phase::Ended), KeyframeSample::Unapplied);
    }

    #[test]
    fn active_ignores_fill_mode() {
        let b = body(s(1.0), s(9.0), FillMode::None);
        assert_eq!(
            b.sample(Phase::Active(0.5)),
            applied(SampleValue::Scalar(5.0), 1.0)
        );
    }

    #[test]
    fn fade_keeps_the_value_and_lowers_weight_along_the_easing() {
        let ease_in = css("ease-in");
        let b = fade(ease_in.clone());
        assert_eq!(
            b.sample(Phase::Active(0.0)),
            applied(SampleValue::Scalar(3.0), 0.8)
        );
        let e = apply_easing(0.5, Some(&ease_in));
        assert_eq!(
            b.sample(Phase::Active(0.5)),
            applied(SampleValue::Scalar(3.0), 0.8 * (1.0 - e))
        );
    }

    #[test]
    fn fade_reaching_zero_weight_is_unapplied() {
        let b = fade(css("steps(1, jump-start)"));
        assert_eq!(b.sample(Phase::Active(0.5)), KeyframeSample::Unapplied);
    }

    #[test]
    fn fade_is_unapplied_outside_an_iteration() {
        let b = fade(linear());
        for phase in [Phase::Delay, Phase::Gap, Phase::Ended] {
            assert_eq!(b.sample(phase), KeyframeSample::Unapplied, "{phase:?}");
        }
    }
}

mod manager {
    use std::collections::{BTreeMap, HashMap};
    use std::rc::Weak;

    use super::phases::instance;
    use super::*;
    use crate::compile::VariableTypeHint;
    use crate::compile::{CompiledSegment, CompiledStoryboard, CompiledVariableTimeline};
    use crate::runtime::timeline_manager::TimelineManager;
    use crate::storyboard::InterruptionPolicy;
    use crate::time::TimeScale;
    use crate::time::testing::{at_ms, delta_ms, ms};
    use crate::transition::TransitionValue;

    const KF: u64 = 5;
    const SB: u64 = 3;

    fn body(
        points: Vec<(f64, TrackValue, Option<EasingFunction>)>,
        fill: FillMode,
    ) -> KeyframeBody {
        KeyframeBody {
            duration: ms(400),
            shape: KeyframeShape::Points(PointTrack::new(points, linear(), fill, None)),
        }
    }

    fn ramp(fill: FillMode) -> KeyframeBody {
        body(vec![(0.0, s(0.0), None), (1.0, s(10.0), None)], fill)
    }

    fn storyboard(var: &str) -> CompiledStoryboard {
        let mut timelines = BTreeMap::new();
        timelines.insert(
            var.to_string(),
            CompiledVariableTimeline {
                variable_type: VariableTypeHint::Float,
                segments: vec![CompiledSegment {
                    start_time: delta_ms(0),
                    end_time: delta_ms(100),
                    from_value: TransitionValue::Scalar(100.0),
                    to_value: TransitionValue::Scalar(200.0),
                    easing: None,
                }],
                base_duration: delta_ms(100),
                min_value: None,
                max_value: None,
            },
        );
        CompiledStoryboard {
            storyboard_name: "test".to_string(),
            timelines,
            time_scale: TimeScale::ONE,
            loop_count: 1,
            interruption_policy: InterruptionPolicy::Conclude,
            loop_offset: None,
            total_base_duration: ms(100),
            triggers: Vec::new(),
        }
    }

    fn instances() -> BTreeMap<u64, StoryboardInstance> {
        let mut sb = instance(1, 0, ms(100));
        sb.loop_start = at_ms(0);
        sb.direct_tag = None;
        BTreeMap::from([(SB, sb), (KF, instance(1, 0, ms(400)))])
    }

    fn kf(sample: KeyframeSample) -> Option<EvaluatedValue> {
        Some(EvaluatedValue::Keyframe(sample))
    }

    #[test]
    fn ticking_a_keyframe_entry_yields_the_keyframe_value() {
        let mut tm = TimelineManager::new();
        tm.insert_entries(SB, &storyboard("x"));
        tm.insert_keyframe_entry(KF, "x", ramp(FillMode::None));
        let insts = instances();
        assert_eq!(
            tm.evaluate("x", at_ms(1100), &insts),
            kf(applied(SampleValue::Scalar(2.5), 1.0))
        );
    }

    #[test]
    fn keyframe_entry_counts_as_started_during_its_delay() {
        let insts = instances();
        let mut tm = TimelineManager::new();
        tm.insert_entries(SB, &storyboard("x"));
        tm.insert_keyframe_entry(KF, "x", ramp(FillMode::None));
        assert_eq!(
            tm.evaluate("x", at_ms(999), &insts),
            kf(KeyframeSample::Unapplied)
        );
        assert_eq!(
            tm.evaluate_started_entry(KF, "x", at_ms(999), &insts[&KF]),
            Some(EvaluatedValue::Keyframe(KeyframeSample::Unapplied))
        );

        let mut tm = TimelineManager::new();
        tm.insert_keyframe_entry(KF, "x", ramp(FillMode::Backwards));
        assert_eq!(
            tm.evaluate_started_entry(KF, "x", at_ms(999), &insts[&KF]),
            Some(EvaluatedValue::Keyframe(applied(
                SampleValue::Scalar(0.0),
                1.0
            )))
        );
        assert_eq!(
            tm.evaluate_started_entry(KF, "x", at_ms(1200), &insts[&KF]),
            Some(EvaluatedValue::Keyframe(applied(
                SampleValue::Scalar(5.0),
                1.0
            )))
        );
    }

    #[test]
    fn final_values_follow_the_ended_phase() {
        let mut tm = TimelineManager::new();
        tm.insert_keyframe_entry(KF, "x", ramp(FillMode::Forwards));
        tm.insert_keyframe_entry(KF + 1, "y", ramp(FillMode::Backwards));
        assert_eq!(
            tm.collect_final_values(KF),
            HashMap::from([(
                "x".to_string(),
                EvaluatedValue::Keyframe(applied(SampleValue::Scalar(10.0), 1.0))
            )])
        );
        assert_eq!(
            tm.collect_final_values(KF + 1),
            HashMap::from([(
                "y".to_string(),
                EvaluatedValue::Keyframe(KeyframeSample::Unapplied)
            )])
        );
    }

    #[test]
    fn lookups_answer_only_for_keyframe_entries() {
        let mut tm = TimelineManager::new();
        tm.insert_entries(SB, &storyboard("x"));
        tm.insert_keyframe_entry(KF, "x", ramp(FillMode::None));
        tm.insert_entries(SB + 10, &storyboard("y"));

        assert_eq!(tm.keyframe_group_for("x"), Some(KF));
        assert_eq!(tm.keyframe_group_for("y"), None);
        assert_eq!(tm.keyframe_group_for("z"), None);
        assert!(tm.is_keyframe_group(KF));
        assert!(!tm.is_keyframe_group(SB));
        assert!(!tm.is_keyframe_group(99));
        assert_eq!(tm.keyframe_body(KF).map(|b| b.duration), Some(ms(400)));
        assert!(tm.keyframe_body(SB).is_none());
        assert_eq!(tm.keyframe_group_ids().collect::<Vec<_>>(), vec![KF]);
    }

    fn discrete_body(tm: &mut TimelineManager) -> (KeyframeBody, Weak<DynamicValue>) {
        let rc = tm.intern(&DynamicValue::Integer(42));
        assert!(Rc::ptr_eq(&rc, &tm.intern(&DynamicValue::Integer(42))));
        let weak = Rc::downgrade(&rc);
        let b = body(
            vec![
                (0.0, TrackValue::Discrete(rc), None),
                (1.0, TrackValue::Default, None),
            ],
            FillMode::None,
        );
        assert!(b.holds_discrete());
        assert!(!ramp(FillMode::None).holds_discrete());
        (b, weak)
    }

    #[test]
    fn removing_entries_releases_unused_interned_values() {
        let mut tm = TimelineManager::new();
        let (b, weak) = discrete_body(&mut tm);
        tm.insert_keyframe_entry(KF, "x", b);
        assert!(weak.upgrade().is_some());
        tm.remove_entries(KF);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn removing_a_variable_entry_releases_unused_interned_values() {
        let mut tm = TimelineManager::new();
        let (b, weak) = discrete_body(&mut tm);
        tm.insert_keyframe_entry(KF, "x", b);
        tm.remove_variable_entry(KF, "x");
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn dropping_an_orphan_entry_releases_unused_interned_values() {
        let mut tm = TimelineManager::new();
        let (b, weak) = discrete_body(&mut tm);
        tm.insert_keyframe_entry(KF, "x", b);
        assert_eq!(tm.evaluate("x", at_ms(1100), &BTreeMap::new()), None);
        assert!(weak.upgrade().is_none());
    }
}

fn segment(a: TrackValue, b: TrackValue, shape: &str) -> PointTrack {
    track(vec![(0.0, a, Some(css(shape))), (1.0, b, None)])
}

#[test]
fn segment_with_equal_ends_holds_until_its_end() {
    let t = track(vec![
        (0.0, s(5.0), Some(css("ease"))),
        (0.3, s(5.0), None),
        (0.6, TrackValue::Default, Some(css("step-start"))),
        (0.8, TrackValue::Default, None),
        (1.0, s(1.0), None),
    ]);
    for (p, end) in [
        (0.0, Some(0.3)),
        (0.2, Some(0.3)),
        (0.3, None),
        (0.5, None),
        (0.6, Some(0.8)),
        (0.7, Some(0.8)),
        (0.8, None),
        (0.9, None),
        (1.0, None),
    ] {
        assert_eq!(t.holds_until(p), end, "{p}");
    }

    let pair = |v| TrackValue::Pair([1.0, v]);
    let quad = |v| TrackValue::Quad([1.0, 2.0, 3.0, v]);
    for (a, b, end) in [
        (pair(2.0), pair(2.0), Some(1.0)),
        (pair(2.0), pair(3.0), None),
        (quad(4.0), quad(4.0), Some(1.0)),
        (quad(4.0), quad(5.0), None),
    ] {
        assert_eq!(segment(a, b, "linear").holds_until(0.5), end);
    }
}

#[test]
fn discrete_segment_holds_until_its_end() {
    let d = || TrackValue::Discrete(discrete(1));
    for (a, b) in [
        (d(), d()),
        (d(), TrackValue::Default),
        (TrackValue::Default, d()),
    ] {
        assert_eq!(segment(a, b, "linear").holds_until(0.5), Some(1.0));
    }
}

#[test]
fn stepped_segment_holds_until_the_next_jump() {
    for (shape, on_point, inside) in [
        ("step-end", Some(1.0), Some(1.0)),
        ("step-start", None, Some(1.0)),
        ("steps(4)", Some(0.25), Some(0.5)),
        ("steps(4, jump-start)", None, Some(0.5)),
        ("steps(4, jump-none)", Some(0.25), Some(0.5)),
        ("steps(4, jump-both)", None, Some(0.5)),
        ("linear(0, 0 50%, 1)", Some(0.5), Some(0.5)),
        ("linear(0.5, 0.5 50%, 1)", None, Some(0.5)),
    ] {
        for (a, b) in [
            (s(0.0), s(10.0)),
            (s(10.0), TrackValue::Default),
            (TrackValue::Default, s(10.0)),
        ] {
            let t = segment(a, b, shape);
            assert_eq!(t.holds_until(0.0), on_point, "{shape}");
            assert_eq!(t.holds_until(0.3), inside, "{shape}");
        }
    }
}

#[test]
fn moving_segment_has_no_hold() {
    for easing in [
        css("linear"),
        css("ease-in-out"),
        css("cubic-bezier(0.3, 0, 0.7, 1)"),
        EasingFunction::Named(EasingName::BounceOut),
    ] {
        let t = track(vec![(0.0, s(0.0), Some(easing)), (1.0, s(10.0), None)]);
        for p in [0.0, 0.5, 0.99] {
            assert_eq!(t.holds_until(p), None, "{p}");
        }
    }
}

#[test]
fn held_value_is_constant_up_to_the_end_and_changes_there() {
    let shapes = [
        "step-start",
        "step-end",
        "steps(3)",
        "steps(4)",
        "steps(7, jump-start)",
        "steps(10, jump-none)",
        "steps(49, jump-both)",
        "linear(0, 0 13%, 1 13%, 1 71%, 0 71%, 0)",
    ];
    for i in 0..40 {
        let from = f64::from(i) / 41.0;
        for to in [from + 0.001, from + 0.3 * (1.0 - from), 1.0] {
            for shape in shapes {
                let mut points = vec![(from, s(0.0), Some(css(shape))), (to, s(10.0), None)];
                if from > 0.0 {
                    points.push((0.0, s(0.0), None));
                }
                if to < 1.0 {
                    points.push((1.0, s(0.0), None));
                }
                let t = track(points);
                let mut p = from;
                if t.holds_until(p).is_none() {
                    assert_ne!(t.sample(p), t.sample(p.next_up()), "{shape} at {p}");
                    p = p.next_up();
                }
                while p < to {
                    let Some(end) = t.holds_until(p) else {
                        assert_eq!(p, to.next_down(), "{shape} in {from}..{to}");
                        break;
                    };
                    assert!(
                        p < end && end <= to,
                        "{shape} in {from}..{to}: {p} to {end}"
                    );
                    for held in [p.midpoint(end), end.next_down()] {
                        if held < end {
                            assert_eq!(t.sample(held), t.sample(p), "{shape} at {held}");
                        }
                    }
                    // Just below `to` the progress may already round to 1.
                    if end < to.next_down() {
                        assert_ne!(t.sample(end), t.sample(p), "{shape} at {end}");
                    }
                    p = end;
                }
            }
        }
    }
}
