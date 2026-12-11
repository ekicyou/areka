use std::collections::BTreeMap;

use super::*;
use crate::document::DolaDocument;
use crate::easing::{EasingFunction, EasingName};
use crate::runtime::instance_state::InstanceState;
use crate::runtime::types::DirectTarget;
use crate::storyboard::{InterruptionPolicy, Storyboard, StoryboardEntry};
use crate::time::TimePoint;
use crate::time::testing::{at_ms, ms};
use crate::transition::{TransitionDef, TransitionRef, TransitionValue};
use crate::value::DynamicValue;
use crate::variable::AnimationVariableDef;

fn target(variable: &str, to: f64, from: Option<f64>) -> DirectTarget {
    DirectTarget {
        variable: variable.to_string(),
        to,
        from,
    }
}

fn request(targets: Vec<DirectTarget>, start_ms: i64, end_ms: i64) -> DirectRequest {
    DirectRequest {
        targets,
        start_time: at_ms(start_ms),
        end_time: at_ms(end_ms),
        easing: None,
        range: None,
        tag: 0,
    }
}

fn held(rt: &DolaRuntime, variable: &str) -> Option<EvaluatedValue> {
    rt.subscription_manager.held_value(variable).cloned()
}

fn float(rt: &DolaRuntime, variable: &str) -> f64 {
    match held(rt, variable) {
        Some(EvaluatedValue::Float(v)) => v,
        other => panic!("{variable} は実数を持つはず: {other:?}"),
    }
}

fn rejection(result: Result<StartResult, RuntimeError>) -> (Option<String>, DirectRejection) {
    match result {
        Err(RuntimeError::DirectRejected { variable, reason }) => (variable, reason),
        other => panic!("拒むはず: {other:?}"),
    }
}

/// x を 0→1 で 1 秒かけて動かす、方針だけ違うストーリーボード `doc` と、Object の `obj`・Integer の `n` を持つ文書。
fn document(policy: InterruptionPolicy) -> DolaDocument {
    let storyboard = BTreeMap::from([(
        "doc".to_string(),
        Storyboard {
            time_scale: 1.0,
            loop_count: 1,
            interruption_policy: policy,
            loop_offset: None,
            entry: vec![StoryboardEntry {
                variable: Some("x".to_string()),
                transition: Some(TransitionRef::Inline(TransitionDef {
                    from: Some(TransitionValue::Scalar(0.0)),
                    to: Some(TransitionValue::Scalar(1.0)),
                    duration: Some(ms(1000)),
                    ..Default::default()
                })),
                ..Default::default()
            }],
        },
    )]);
    DolaDocument {
        schema_version: "1.0".to_string(),
        variable: BTreeMap::from([
            (
                "x".to_string(),
                AnimationVariableDef::Float {
                    initial: 0.0,
                    min: None,
                    max: None,
                },
            ),
            (
                "obj".to_string(),
                AnimationVariableDef::Object {
                    initial: DynamicValue::Null,
                },
            ),
            (
                "n".to_string(),
                AnimationVariableDef::Integer {
                    initial: 0,
                    min: None,
                    max: None,
                },
            ),
        ]),
        transition: BTreeMap::new(),
        storyboard,
    }
}

#[allow(clippy::type_complexity)]
fn snapshot(
    rt: &DolaRuntime,
) -> (
    u64,
    Vec<(u64, InstanceState)>,
    Vec<String>,
    Vec<Option<EvaluatedValue>>,
) {
    let mut names: Vec<String> = rt
        .timeline_manager
        .variable_names()
        .map(str::to_string)
        .collect();
    names.sort();
    (
        rt.next_group_id,
        rt.instance_manager
            .instances()
            .iter()
            .map(|(gid, inst)| (*gid, inst.state))
            .collect(),
        names,
        ["x", "y", "z"].map(|v| held(rt, v)).to_vec(),
    )
}

#[test]
fn starts_without_a_document() {
    let mut rt = DolaRuntime::new();

    rt.start_direct(request(vec![target("x", 100.0, Some(0.0))], 0, 1000))
        .expect("文書なしで始まる");
    rt.tick(at_ms(500));

    assert_eq!(float(&rt, "x"), 50.0);
}

#[test]
fn two_variables_move_with_the_same_time_and_shape() {
    let mut rt = DolaRuntime::new();
    let mut req = request(
        vec![target("x", 100.0, Some(0.0)), target("y", 20.0, Some(10.0))],
        0,
        1000,
    );
    req.easing = Some(EasingFunction::Css("ease-in".parse().unwrap()));

    rt.start_direct(req).unwrap();

    for t in [0, 250, 600, 1000] {
        rt.tick(at_ms(t));
        let x = float(&rt, "x") / 100.0;
        let y = (float(&rt, "y") - 10.0) / 10.0;
        assert!((x - y).abs() < 1e-12, "{t}ms: x {x} y {y}");
    }
    assert_eq!(float(&rt, "x"), 100.0);
    assert_eq!(float(&rt, "y"), 20.0);
}

#[test]
fn returns_the_group_and_the_end_time() {
    let mut rt = DolaRuntime::new();

    let first = rt
        .start_direct(request(vec![target("x", 1.0, Some(0.0))], 500, 1500))
        .unwrap();
    let second = rt
        .start_direct(request(vec![target("y", 1.0, Some(0.0))], 0, 300))
        .unwrap();

    assert_eq!(first.end_time, Some(at_ms(1500)));
    assert!(first.affected_group_ids.is_empty());
    assert_ne!(first.group_id, second.group_id);
    assert_eq!(second.end_time, Some(at_ms(300)));
    assert!(rt.instance_manager.get(first.group_id).is_ok());
}

#[test]
fn starts_even_when_the_end_value_is_the_same() {
    let mut rt = DolaRuntime::new();
    rt.start_direct(request(vec![target("x", 5.0, Some(5.0))], 0, 0))
        .unwrap();
    rt.tick(at_ms(0));
    assert!(!rt.has_instances());

    let result = rt
        .start_direct(request(vec![target("x", 5.0, None)], 0, 1000))
        .expect("同じ終わりの値でも始まる");

    assert!(rt.instance_manager.get(result.group_id).is_ok());
    assert!(rt.has_instances());
}

#[test]
fn omitted_easing_is_linear() {
    let mut omitted = DolaRuntime::new();
    let mut linear = DolaRuntime::new();
    omitted
        .start_direct(request(vec![target("x", 100.0, Some(0.0))], 0, 1000))
        .unwrap();
    let mut req = request(vec![target("x", 100.0, Some(0.0))], 0, 1000);
    req.easing = Some(EasingFunction::Named(EasingName::Linear));
    linear.start_direct(req).unwrap();

    for t in [100, 300, 777] {
        omitted.tick(at_ms(t));
        linear.tick(at_ms(t));
        assert_eq!(float(&omitted, "x"), float(&linear, "x"));
    }
    assert!((float(&omitted, "x") - 77.7).abs() < 1e-9);
}

#[test]
fn the_tag_is_remembered_with_the_instance() {
    let mut rt = DolaRuntime::new();
    let mut req = request(vec![target("x", 1.0, Some(0.0))], 0, 1000);
    req.tag = 42;

    let result = rt.start_direct(req).unwrap();

    let instance = rt.instance_manager.get(result.group_id).unwrap();
    assert_eq!(instance.direct_tag, Some(42));
}

#[test]
fn integer_variables_of_the_document_are_rounded() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document(InterruptionPolicy::Trim))
        .unwrap();

    rt.start_direct(request(vec![target("n", 10.0, Some(0.0))], 0, 1000))
        .unwrap();
    rt.tick(at_ms(330));

    assert_eq!(held(&rt, "n"), Some(EvaluatedValue::Integer(3)));
}

#[test]
fn the_built_lap_length_equals_the_length() {
    for ticks in [0, 1, 3_333_333, 10_000_000, 123_456_789] {
        let length = TimeSpan::try_from_ticks(ticks).unwrap();
        let req = DirectRequest {
            end_time: TimePoint::from_ticks(ticks),
            ..request(vec![target("x", 1.0, Some(0.0))], 0, 0)
        };
        let compiled = direct_storyboard(&req, length, vec![(0.0, VariableTypeHint::Float)]);
        assert_eq!(compiled.lap_length(), Some(length));
    }
}

#[test]
fn each_rejection_names_its_reason_and_variable() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document(InterruptionPolicy::Never))
        .unwrap();
    let never = rt.start("doc", at_ms(0)).unwrap().group_id;

    let mut inverted = request(vec![target("y", 1.0, Some(0.0))], 0, 1000);
    inverted.range = Some(1.0..=0.0);
    let mut infinite_range = request(vec![target("y", 1.0, Some(0.0))], 0, 1000);
    infinite_range.range = Some(0.0..=f64::INFINITY);
    let cases = [
        (request(vec![], 0, 1000), None, DirectRejection::NoTargets),
        (
            request(
                vec![target("y", 1.0, Some(0.0)), target("y", 2.0, Some(0.0))],
                0,
                1000,
            ),
            Some("y"),
            DirectRejection::DuplicateVariable,
        ),
        (
            request(vec![target("y", f64::NAN, Some(0.0))], 0, 1000),
            Some("y"),
            DirectRejection::NotFinite,
        ),
        (
            request(vec![target("y", 1.0, Some(f64::NEG_INFINITY))], 0, 1000),
            Some("y"),
            DirectRejection::NotFinite,
        ),
        (infinite_range, None, DirectRejection::NotFinite),
        (inverted, None, DirectRejection::RangeInverted),
        (
            request(vec![target("obj", 1.0, Some(0.0))], 0, 1000),
            Some("obj"),
            DirectRejection::NotNumericVariable,
        ),
        (
            request(vec![target("x", 1.0, Some(0.0))], 0, 1000),
            Some("x"),
            DirectRejection::NeverInterrupt { group_id: never },
        ),
        (
            request(vec![target("z", 1.0, None)], 0, 1000),
            Some("z"),
            DirectRejection::NoStartValue,
        ),
    ];

    for (req, variable, reason) in cases {
        assert_eq!(
            rejection(rt.start_direct(req)),
            (variable.map(str::to_string), reason)
        );
    }
}

#[test]
fn a_rejected_request_changes_nothing() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document(InterruptionPolicy::Never))
        .unwrap();
    let running = rt
        .start_direct(request(
            vec![target("y", 100.0, Some(0.0)), target("z", 100.0, Some(0.0))],
            0,
            1000,
        ))
        .unwrap()
        .group_id;
    rt.tick(at_ms(100));
    let before = snapshot(&rt);

    // y は走っている直接の変化と重なるが、w の出発点が無いので拒む（y を切らない）
    let no_start = rejection(rt.start_direct(request(
        vec![target("y", 1.0, Some(0.0)), target("w", 1.0, None)],
        500,
        1000,
    )));
    assert_eq!(
        no_start,
        (Some("w".to_string()), DirectRejection::NoStartValue)
    );
    assert_eq!(snapshot(&rt), before);

    rt.start("doc", at_ms(100)).unwrap();
    let before = snapshot(&rt);
    // y の直接の変化と x の Never の文書の変化の両方とぶつかる
    let never = rejection(rt.start_direct(request(
        vec![target("y", 1.0, None), target("x", 1.0, None)],
        500,
        1000,
    )));
    assert_eq!(never.0, Some("x".to_string()));
    assert!(matches!(never.1, DirectRejection::NeverInterrupt { .. }));
    assert_eq!(snapshot(&rt), before);

    for req in [
        request(vec![target("y", f64::NAN, None)], 500, 1000),
        request(vec![target("obj", 1.0, Some(0.0))], 500, 1000),
    ] {
        rejection(rt.start_direct(req));
        assert_eq!(snapshot(&rt), before);
    }
    assert!(rt.instance_manager.get(running).is_ok());
}

fn css(text: &str) -> Option<EasingFunction> {
    Some(EasingFunction::Css(text.parse().unwrap()))
}

fn run_x(req: DirectRequest, ticks: &[i64]) -> f64 {
    let mut rt = DolaRuntime::new();
    rt.start_direct(req).unwrap();
    for t in ticks {
        rt.tick(at_ms(*t));
    }
    float(&rt, "x")
}

#[test]
fn the_value_depends_only_on_the_ticked_time() {
    let mut req = request(vec![target("x", 100.0, Some(0.0))], 0, 1000);
    req.easing = css("ease-in-out");

    let coarse = run_x(req.clone(), &[600]);
    let fine = run_x(req.clone(), &[50, 130, 400, 599, 600]);
    let jumpy = run_x(req, &[900, 10, 600]);

    let shape: crate::css_easing::CssEasing = "ease-in-out".parse().unwrap();
    assert_eq!(coarse, 100.0 * shape.evaluate(0.6));
    assert_eq!(coarse, fine);
    assert_eq!(coarse, jumpy);
}

#[test]
fn a_late_tick_gives_the_value_of_the_ticked_time() {
    let req = request(vec![target("x", 100.0, Some(0.0))], 0, 1000);
    assert_eq!(run_x(req, &[700]), 70.0);
}

#[test]
fn the_end_shape_value_is_kept_at_and_after_the_end_time() {
    let mut req = request(vec![target("x", 100.0, Some(0.0))], 0, 1000);
    req.easing = css("linear(0, 0.5)");

    assert_eq!(run_x(req.clone(), &[500]), 25.0);
    assert_eq!(run_x(req.clone(), &[1000]), 50.0);
    assert_eq!(run_x(req.clone(), &[5000]), 50.0);
    assert_eq!(run_x(req, &[500, 1000, 3000]), 50.0);
}

#[test]
fn a_positive_length_change_ends_at_its_end_time() {
    let mut rt = DolaRuntime::new();
    rt.start_direct(request(vec![target("x", 100.0, Some(0.0))], 0, 1000))
        .unwrap();

    rt.tick(at_ms(999));
    assert!(rt.has_instances());

    rt.tick(at_ms(1000));
    assert!(!rt.has_instances());
    assert_eq!(float(&rt, "x"), 100.0);
}

#[test]
fn zero_and_negative_lengths_end_on_the_first_tick_at_or_after_the_start() {
    for end_ms in [500, 400] {
        let mut rt = DolaRuntime::new();
        rt.start_direct(request(vec![target("x", 9.0, Some(1.0))], 500, end_ms))
            .unwrap();

        rt.tick(at_ms(499));
        assert_eq!(held(&rt, "x"), None, "end {end_ms}: 始まりより前");
        assert!(rt.has_instances());

        rt.tick(at_ms(500));
        assert_eq!(float(&rt, "x"), 9.0, "end {end_ms}");
        assert!(!rt.has_instances());
    }

    let mut late = DolaRuntime::new();
    late.start_direct(request(vec![target("x", 9.0, Some(1.0))], 500, 100))
        .unwrap();
    late.tick(at_ms(2000));
    assert_eq!(float(&late, "x"), 9.0);
}

#[test]
fn a_tick_before_the_start_time_changes_no_value() {
    let mut rt = DolaRuntime::new();
    rt.subscribe("x");
    rt.start_direct(request(vec![target("x", 100.0, Some(0.0))], 500, 1500))
        .unwrap();

    rt.tick(at_ms(100));

    assert_eq!(held(&rt, "x"), None);
    assert!(rt.last_result().changes.is_empty());
}

#[test]
fn the_range_clamps_an_overshooting_shape_and_no_range_does_not() {
    let mut req = request(vec![target("x", 100.0, Some(0.0))], 0, 1000);
    req.easing = css("cubic-bezier(0.3, 1.8, 0.7, 1)");
    let peak = |req: &DirectRequest| {
        (1..1000)
            .step_by(10)
            .map(|t| run_x(req.clone(), &[t]))
            .fold(f64::MIN, f64::max)
    };

    assert!(peak(&req) > 100.0);

    req.range = Some(0.0..=100.0);
    assert_eq!(peak(&req), 100.0);

    req.range = Some(0.0..=50.0);
    assert_eq!(run_x(req, &[1000]), 50.0);
}

#[test]
fn a_second_tick_at_the_same_time_emits_no_diff() {
    let mut rt = DolaRuntime::new();
    rt.start_direct(request(vec![target("x", 100.0, Some(0.0))], 0, 1000))
        .unwrap();
    rt.subscribe("x");

    rt.tick(at_ms(500));
    assert_eq!(rt.last_result().changes.len(), 1);
    rt.tick(at_ms(500));
    assert!(rt.last_result().changes.is_empty());
    assert_eq!(float(&rt, "x"), 50.0);
}

#[test]
fn subscribed_variables_get_the_same_diff_as_document_driven_ones() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document(InterruptionPolicy::Trim))
        .unwrap();
    let x = rt.subscribe("x");
    let y = rt.subscribe("y");
    rt.start("doc", at_ms(0)).unwrap();
    rt.tick(at_ms(500));
    assert_eq!(
        rt.last_result().changes,
        vec![(x, EvaluatedValue::Float(0.5))]
    );

    rt.start_direct(request(
        vec![target("y", 10.0, Some(0.0)), target("n", 10.0, Some(0.0))],
        500,
        1500,
    ))
    .unwrap();
    rt.tick(at_ms(1000));

    let mut changes = rt.last_result().changes.clone();
    changes.sort_by_key(|(id, _)| *id);
    assert_eq!(
        changes,
        vec![
            (x, EvaluatedValue::Float(1.0)),
            (y, EvaluatedValue::Float(5.0))
        ]
    );
    assert_eq!(held(&rt, "n"), Some(EvaluatedValue::Integer(5)));
}

/// `document` の `doc` の x に、1→3 を 1 秒かける 2 つ目の区間を足す。
fn two_segment_document(policy: InterruptionPolicy) -> DolaDocument {
    let mut doc = document(policy);
    doc.storyboard
        .get_mut("doc")
        .unwrap()
        .entry
        .push(StoryboardEntry {
            variable: Some("x".to_string()),
            transition: Some(TransitionRef::Inline(TransitionDef {
                to: Some(TransitionValue::Scalar(3.0)),
                duration: Some(ms(1000)),
                ..Default::default()
            })),
            ..Default::default()
        });
    doc
}

#[test]
fn a_given_start_value_wins_over_the_running_and_the_last_value() {
    for subscribed in [false, true] {
        let mut rt = DolaRuntime::new();
        if subscribed {
            rt.subscribe("x");
        }
        rt.start_direct(request(vec![target("x", 100.0, Some(0.0))], 0, 1000))
            .unwrap();
        rt.tick(at_ms(200));

        rt.start_direct(request(vec![target("x", 17.0, Some(7.0))], 500, 1500))
            .unwrap();
        rt.tick(at_ms(500));
        assert_eq!(float(&rt, "x"), 7.0, "subscribed {subscribed}");
        rt.tick(at_ms(1000));
        assert_eq!(float(&rt, "x"), 12.0, "subscribed {subscribed}");
    }
}

#[test]
fn an_omitted_start_is_the_mid_value_of_the_running_change_at_the_new_start() {
    for subscribed in [false, true] {
        let mut rt = DolaRuntime::new();
        if subscribed {
            rt.subscribe("x");
        }
        rt.start_direct(request(vec![target("x", 100.0, Some(0.0))], 0, 1000))
            .unwrap();
        rt.tick(at_ms(200));

        // 最後に出した 20 でも、前の変化の終わりの 100 でもなく、500ms の途中の値 50
        rt.start_direct(request(vec![target("x", 0.0, None)], 500, 1500))
            .unwrap();
        assert_eq!(float(&rt, "x"), 50.0, "subscribed {subscribed}");
        rt.tick(at_ms(1000));
        assert_eq!(float(&rt, "x"), 25.0, "subscribed {subscribed}");
    }
}

#[test]
fn an_omitted_start_is_the_last_emitted_value_when_nothing_runs() {
    for subscribed in [false, true] {
        let mut rt = DolaRuntime::new();
        if subscribed {
            rt.subscribe("x");
        }
        rt.start_direct(request(vec![target("x", 100.0, Some(0.0))], 0, 100))
            .unwrap();
        rt.tick(at_ms(100));
        assert!(!rt.has_instances());

        rt.start_direct(request(vec![target("x", 0.0, None)], 500, 1500))
            .unwrap();
        rt.tick(at_ms(1000));
        assert_eq!(float(&rt, "x"), 50.0, "subscribed {subscribed}");
    }
}

#[test]
fn a_variable_that_never_had_a_value_has_no_start() {
    let mut rt = DolaRuntime::new();
    rt.subscribe("x");
    rt.load_document(document(InterruptionPolicy::Trim))
        .unwrap();

    assert_eq!(
        rejection(rt.start_direct(request(vec![target("x", 1.0, None)], 0, 1000))),
        (Some("x".to_string()), DirectRejection::NoStartValue)
    );
}

#[test]
fn direct_over_direct_cuts_only_the_overlapping_variable() {
    let mut rt = DolaRuntime::new();
    let first = rt
        .start_direct(request(
            vec![target("x", 100.0, Some(0.0)), target("y", 100.0, Some(0.0))],
            0,
            1000,
        ))
        .unwrap()
        .group_id;
    rt.tick(at_ms(300));

    let second = rt
        .start_direct(request(vec![target("x", 0.0, None)], 500, 1500))
        .unwrap();
    assert_eq!(second.affected_group_ids, vec![first]);
    assert_eq!(
        rt.instance_manager.get(first).unwrap().state,
        InstanceState::Playing
    );

    rt.tick(at_ms(1000));
    assert_eq!(float(&rt, "y"), 100.0);
    assert_eq!(float(&rt, "x"), 25.0);
    assert!(rt.instance_manager.get(first).is_err());

    rt.tick(at_ms(1500));
    assert_eq!(float(&rt, "x"), 0.0);
    assert!(!rt.has_instances());
}

#[test]
fn cutting_every_variable_of_a_direct_change_ends_it() {
    let mut rt = DolaRuntime::new();
    let first = rt
        .start_direct(request(vec![target("x", 100.0, Some(0.0))], 0, 1000))
        .unwrap()
        .group_id;

    rt.start_direct(request(vec![target("x", 0.0, None)], 400, 1400))
        .unwrap();

    assert!(rt.instance_manager.get(first).is_err());
    assert_eq!(float(&rt, "x"), 40.0);
}

#[test]
fn a_document_change_over_a_direct_change_cuts_only_the_overlapping_variable() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document(InterruptionPolicy::Trim))
        .unwrap();
    rt.start_direct(request(
        vec![target("x", 100.0, Some(0.0)), target("y", 100.0, Some(0.0))],
        0,
        1000,
    ))
    .unwrap();

    rt.start("doc", at_ms(500)).unwrap();
    assert_eq!(float(&rt, "x"), 50.0);

    rt.tick(at_ms(700));
    assert_eq!(float(&rt, "y"), 70.0);
    rt.tick(at_ms(1000));
    assert_eq!(float(&rt, "y"), 100.0);
    assert_eq!(float(&rt, "x"), 0.5);
}

#[test]
fn the_value_after_each_document_policy_is_the_start() {
    let cases = [
        (InterruptionPolicy::Cancel, 0.4),
        (InterruptionPolicy::Trim, 0.4),
        (InterruptionPolicy::Conclude, 1.0),
        (InterruptionPolicy::Compress, 3.0),
    ];
    for (policy, start) in cases {
        let mut rt = DolaRuntime::new();
        rt.load_document(two_segment_document(policy)).unwrap();
        let doc = rt.start("doc", at_ms(0)).unwrap().group_id;
        rt.tick(at_ms(100));

        let result = rt
            .start_direct(request(vec![target("x", 10.0, None)], 400, 1400))
            .unwrap();

        assert_eq!(result.affected_group_ids, vec![doc], "{policy:?}");
        assert!(rt.instance_manager.get(doc).is_err(), "{policy:?}");
        assert_eq!(float(&rt, "x"), start, "{policy:?}");
        rt.tick(at_ms(900));
        assert_eq!(float(&rt, "x"), start + (10.0 - start) * 0.5, "{policy:?}");
    }
}

#[test]
fn a_never_document_change_rejects_with_the_variable() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document(InterruptionPolicy::Never))
        .unwrap();
    let doc = rt.start("doc", at_ms(0)).unwrap().group_id;
    rt.tick(at_ms(100));
    let before = snapshot(&rt);

    assert_eq!(
        rejection(rt.start_direct(request(vec![target("x", 10.0, Some(0.0))], 400, 1400))),
        (
            Some("x".to_string()),
            DirectRejection::NeverInterrupt { group_id: doc }
        )
    );
    assert_eq!(snapshot(&rt), before);
}

#[test]
fn a_not_started_conclude_document_change_gives_no_start_and_is_not_cut() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document(InterruptionPolicy::Conclude))
        .unwrap();
    let doc = rt.start("doc", at_ms(1000)).unwrap().group_id;
    let before = snapshot(&rt);

    assert_eq!(
        rejection(rt.start_direct(request(vec![target("x", 10.0, None)], 500, 1500))),
        (Some("x".to_string()), DirectRejection::NoStartValue)
    );
    assert_eq!(snapshot(&rt), before);
    assert_eq!(
        rt.instance_manager.get(doc).unwrap().state,
        InstanceState::Playing
    );

    rt.tick(at_ms(1500));
    assert_eq!(float(&rt, "x"), 0.5);
}

#[test]
fn a_not_started_direct_change_gives_no_start_and_is_not_cut() {
    let mut rt = DolaRuntime::new();
    let first = rt
        .start_direct(request(vec![target("x", 100.0, Some(0.0))], 1000, 2000))
        .unwrap()
        .group_id;
    let before = snapshot(&rt);

    assert_eq!(
        rejection(rt.start_direct(request(vec![target("x", 10.0, None)], 500, 1500))),
        (Some("x".to_string()), DirectRejection::NoStartValue)
    );
    assert_eq!(snapshot(&rt), before);
    assert_eq!(
        rt.instance_manager.get(first).unwrap().state,
        InstanceState::Playing
    );

    rt.tick(at_ms(1500));
    assert_eq!(float(&rt, "x"), 50.0);
}
