//! 印で終える・変数の名前で止める・値を読む口のテスト。

use super::*;
use crate::document::DolaDocument;
use crate::runtime::types::DirectTarget;
use crate::storyboard::{InterruptionPolicy, Storyboard, StoryboardEntry};
use crate::time::testing::{at_ms, ms};
use crate::transition::{TransitionDef, TransitionRef, TransitionValue};
use crate::variable::AnimationVariableDef;

fn direct(rt: &mut DolaRuntime, variables: &[&str], start_ms: i64, end_ms: i64, tag: u64) -> u64 {
    rt.start_direct(DirectRequest {
        targets: variables
            .iter()
            .map(|v| DirectTarget {
                variable: v.to_string(),
                to: 100.0,
                from: Some(0.0),
            })
            .collect(),
        start_time: at_ms(start_ms),
        end_time: at_ms(end_ms),
        easing: None,
        range: None,
        tag,
    })
    .unwrap()
    .group_id
}

fn float(rt: &DolaRuntime, variable: &str) -> f64 {
    match rt.value(variable) {
        Some(EvaluatedValue::Float(v)) => *v,
        other => panic!("{variable} は実数を持つはず: {other:?}"),
    }
}

fn alive(rt: &DolaRuntime, group_id: u64) -> bool {
    rt.instance_manager.get(group_id).is_ok()
}

/// x と y を 0→1 で 1 秒かけて動かすストーリーボード `doc` を持つ文書。
fn document() -> DolaDocument {
    let entry = |variable: &str| StoryboardEntry {
        variable: Some(variable.to_string()),
        transition: Some(TransitionRef::Inline(TransitionDef {
            from: Some(TransitionValue::Scalar(0.0)),
            to: Some(TransitionValue::Scalar(1.0)),
            duration: Some(ms(1000)),
            ..Default::default()
        })),
        ..Default::default()
    };
    let float = AnimationVariableDef::Float {
        initial: 0.0,
        min: None,
        max: None,
    };
    DolaDocument {
        schema_version: "1.0".to_string(),
        variable: BTreeMap::from([("x".to_string(), float.clone()), ("y".to_string(), float)]),
        transition: BTreeMap::new(),
        storyboard: BTreeMap::from([(
            "doc".to_string(),
            Storyboard {
                time_scale: 1.0,
                loop_count: 1,
                interruption_policy: InterruptionPolicy::Trim,
                loop_offset: None,
                entry: vec![entry("x"), entry("y")],
            },
        )]),
    }
}

#[test]
fn conclude_tagged_ends_only_the_matching_tag() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document()).unwrap();
    let doc = rt.start("doc", at_ms(0)).unwrap().group_id;
    let tagged = direct(&mut rt, &["a", "b"], 0, 1000, 7);
    let other = direct(&mut rt, &["c"], 0, 1000, 8);
    rt.tick(at_ms(250));

    assert_eq!(rt.conclude_tagged(7), 1);

    assert!(!alive(&rt, tagged));
    assert!(alive(&rt, other));
    assert!(alive(&rt, doc));
    rt.tick(at_ms(500));
    assert_eq!(float(&rt, "a"), 100.0);
    assert_eq!(float(&rt, "b"), 100.0);
    assert_eq!(float(&rt, "c"), 50.0);
    assert_eq!(float(&rt, "x"), 0.5);
}

#[test]
fn conclude_tagged_ends_every_instance_with_the_tag() {
    let mut rt = DolaRuntime::new();
    direct(&mut rt, &["a"], 0, 1000, 7);
    direct(&mut rt, &["b"], 0, 1000, 7);

    assert_eq!(rt.conclude_tagged(7), 2);
    assert!(!rt.has_instances());
}

#[test]
fn the_end_value_is_emitted_on_a_tick_at_the_same_time() {
    let mut rt = DolaRuntime::new();
    let a = rt.subscribe("a");
    direct(&mut rt, &["a"], 0, 1000, 3);
    rt.tick(at_ms(250));

    rt.conclude_tagged(3);
    assert_eq!(float(&rt, "a"), 100.0);
    rt.tick(at_ms(250));

    assert_eq!(
        rt.last_result().changes,
        vec![(a, EvaluatedValue::Float(100.0))]
    );
}

#[test]
fn conclude_tagged_without_a_match_changes_nothing() {
    let mut rt = DolaRuntime::new();
    let group = direct(&mut rt, &["a"], 0, 1000, 1);
    rt.tick(at_ms(250));

    assert_eq!(rt.conclude_tagged(2), 0);

    assert!(alive(&rt, group));
    assert_eq!(float(&rt, "a"), 25.0);
    rt.tick(at_ms(500));
    assert_eq!(float(&rt, "a"), 50.0);
}

#[test]
fn stopping_one_variable_leaves_its_partner_running() {
    let mut rt = DolaRuntime::new();
    let group = direct(&mut rt, &["a", "b"], 0, 1000, 0);
    rt.tick(at_ms(250));

    rt.stop_variable("a", at_ms(500));

    assert_eq!(float(&rt, "a"), 50.0);
    assert!(alive(&rt, group));
    rt.tick(at_ms(750));
    assert_eq!(float(&rt, "a"), 50.0);
    assert_eq!(float(&rt, "b"), 75.0);
}

#[test]
fn a_stopped_variable_keeps_its_value_until_the_next_change() {
    let mut rt = DolaRuntime::new();
    let a = rt.subscribe("a");
    direct(&mut rt, &["a"], 0, 1000, 0);
    rt.tick(at_ms(250));

    rt.stop_variable("a", at_ms(400));

    assert!(!rt.has_instances());
    rt.tick(at_ms(400));
    assert_eq!(
        rt.last_result().changes,
        vec![(a, EvaluatedValue::Float(40.0))]
    );
    rt.tick(at_ms(2000));
    assert!(rt.last_result().changes.is_empty());
    assert_eq!(float(&rt, "a"), 40.0);

    rt.start_direct(DirectRequest {
        targets: vec![DirectTarget {
            variable: "a".to_string(),
            to: 0.0,
            from: None,
        }],
        start_time: at_ms(2000),
        end_time: at_ms(3000),
        easing: None,
        range: None,
        tag: 0,
    })
    .unwrap();
    rt.tick(at_ms(2500));
    assert_eq!(float(&rt, "a"), 20.0);
}

#[test]
fn stopping_a_change_that_has_not_started_writes_no_value() {
    let mut rt = DolaRuntime::new();
    direct(&mut rt, &["a"], 1000, 2000, 0);

    rt.stop_variable("a", at_ms(500));

    assert!(!rt.has_instances());
    assert_eq!(rt.value("a"), None);
}

#[test]
fn stopping_a_variable_that_is_not_running_is_not_an_error() {
    let mut rt = DolaRuntime::new();
    let group = direct(&mut rt, &["a"], 0, 1000, 0);
    rt.tick(at_ms(1000));
    assert!(!alive(&rt, group));

    rt.stop_variable("a", at_ms(1500));
    rt.stop_variable("never", at_ms(1500));

    assert_eq!(float(&rt, "a"), 100.0);
    assert_eq!(rt.value("never"), None);
}

#[test]
fn a_paused_change_stops_at_its_paused_value() {
    let mut rt = DolaRuntime::new();
    let group = direct(&mut rt, &["a"], 0, 1000, 0);
    rt.tick(at_ms(250));
    rt.pause(group, at_ms(300)).unwrap();

    rt.stop_variable("a", at_ms(800));

    assert!(!alive(&rt, group));
    assert!(!rt.has_instances());
    assert_eq!(float(&rt, "a"), 30.0);
    rt.tick(at_ms(900));
    assert_eq!(float(&rt, "a"), 30.0);
}

#[test]
fn a_document_change_stops_as_a_whole_storyboard() {
    let mut rt = DolaRuntime::new();
    rt.load_document(document()).unwrap();
    let doc = rt.start("doc", at_ms(0)).unwrap().group_id;
    rt.tick(at_ms(250));

    rt.stop_variable("x", at_ms(500));

    assert!(!alive(&rt, doc));
    assert_eq!(float(&rt, "x"), 0.5);
    assert_eq!(float(&rt, "y"), 0.5);
    rt.tick(at_ms(750));
    assert_eq!(float(&rt, "x"), 0.5);
    assert_eq!(float(&rt, "y"), 0.5);
}

#[test]
fn values_are_readable_whether_subscribed_or_not() {
    let mut rt = DolaRuntime::new();
    rt.subscribe("a");
    direct(&mut rt, &["a", "b"], 0, 1000, 0);
    assert_eq!(rt.value("a"), None);

    rt.tick(at_ms(300));

    assert_eq!(rt.value("a"), Some(&EvaluatedValue::Float(30.0)));
    assert_eq!(rt.value("b"), Some(&EvaluatedValue::Float(30.0)));
    assert_eq!(rt.value("c"), None);
}
