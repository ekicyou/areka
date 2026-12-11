use super::*;
use std::collections::BTreeMap;

use crate::compile::{
    CompiledSegment, CompiledStoryboard, CompiledVariableTimeline, VariableTypeHint,
};
use crate::easing::{EasingFunction, EasingName};
use crate::runtime::instance_manager::StoryboardInstance;
use crate::time::testing::{at_ms, delta_ms, ms};
use crate::time::{TimeDelta, TimeScale, TimeSpan};
use crate::transition::TransitionValue;

struct World {
    timelines: TimelineManager,
    instances: InstanceManager,
    subscriptions: SubscriptionManager,
}

impl World {
    fn new() -> Self {
        Self {
            timelines: TimelineManager::new(),
            instances: InstanceManager::new(),
            subscriptions: SubscriptionManager::new(),
        }
    }

    /// x と y を 0..1000ms で 0→100 に動かすインスタンスを入れる。
    fn add(&mut self, group_id: u64, start_ms: i64, policy: InterruptionPolicy, tag: Option<u64>) {
        let mut timelines = BTreeMap::new();
        for var in ["x", "y"] {
            timelines.insert(
                var.to_string(),
                CompiledVariableTimeline {
                    variable_type: VariableTypeHint::Float,
                    segments: vec![CompiledSegment {
                        start_time: delta_ms(0),
                        end_time: delta_ms(1000),
                        from_value: TransitionValue::Scalar(0.0),
                        to_value: TransitionValue::Scalar(100.0),
                        easing: None,
                    }],
                    base_duration: delta_ms(1000),
                    min_value: None,
                    max_value: None,
                },
            );
        }
        let compiled = CompiledStoryboard {
            storyboard_name: "test".to_string(),
            timelines,
            time_scale: TimeScale::ONE,
            loop_count: 1,
            interruption_policy: policy,
            loop_offset: None,
            total_base_duration: ms(1000),
            triggers: Vec::new(),
        };
        self.timelines.insert_entries(group_id, &compiled);
        self.instances.instances_mut().insert(
            group_id,
            StoryboardInstance {
                storyboard_name: "test".to_string(),
                state: InstanceState::Playing,
                interruption_policy: policy,
                time_scale: TimeScale::ONE,
                pause_accumulated: TimeDelta::ZERO,
                loop_count: 1,
                loops_completed: 0,
                finish_deadline: None,
                loop_start: at_ms(start_ms),
                lap_length: ms(1000),
                loop_offset_min: None,
                loop_offset_max: TimeSpan::ZERO,
                loop_offset_easing: EasingFunction::Named(EasingName::Linear),
                trigger_states: Vec::new(),
                direct_tag: tag,
            },
        );
    }

    fn plan(&mut self, variables: &[&str], at: i64) -> Result<ConflictPlan, NeverConflict> {
        plan_conflicts(
            variables,
            at_ms(at),
            &mut self.timelines,
            &self.instances,
            &BTreeSet::new(),
        )
    }

    fn apply(&mut self, plan: ConflictPlan) -> Vec<u64> {
        apply_plan(
            plan,
            &mut self.timelines,
            &mut self.instances,
            &mut self.subscriptions,
        )
    }

    fn items(&self, var: &str) -> Vec<u64> {
        self.timelines
            .get_timeline(var)
            .map(|tl| tl.entries.iter().map(|e| e.group_id).collect())
            .unwrap_or_default()
    }

    #[allow(clippy::type_complexity)]
    fn snapshot(
        &self,
    ) -> (
        Vec<(u64, InstanceState)>,
        Vec<Vec<u64>>,
        Vec<Option<EvaluatedValue>>,
    ) {
        (
            self.instances
                .instances()
                .iter()
                .map(|(gid, inst)| (*gid, inst.state))
                .collect(),
            vec![self.items("x"), self.items("y")],
            vec![
                self.subscriptions.held_value("x").cloned(),
                self.subscriptions.held_value("y").cloned(),
            ],
        )
    }
}

fn group_ids(plan: &ConflictPlan) -> Vec<u64> {
    plan.steps.iter().map(|step| step.group_id).collect()
}

#[test]
fn plan_alone_changes_nothing_for_a_document_change() {
    let mut w = World::new();
    w.subscriptions.subscribe("x");
    w.add(1, 0, InterruptionPolicy::Cancel, None);
    let before = w.snapshot();

    let plan = w.plan(&["x"], 500).expect("Cancel は拒まない");

    assert_eq!(w.snapshot(), before);
    assert_eq!(group_ids(&plan), vec![1]);
}

#[test]
fn plan_alone_changes_nothing_for_a_direct_change() {
    let mut w = World::new();
    w.add(1, 0, InterruptionPolicy::Trim, Some(7));
    w.add(2, 1000, InterruptionPolicy::Trim, Some(8));
    let before = w.snapshot();

    let plan = w.plan(&["x"], 500).expect("直接の変化は拒まない");

    assert_eq!(w.snapshot(), before);
    assert_eq!(group_ids(&plan), vec![1, 2]);
}

#[test]
fn plan_rejects_never_before_ending_anything() {
    let mut w = World::new();
    w.add(1, 0, InterruptionPolicy::Trim, Some(7));
    w.add(2, 0, InterruptionPolicy::Never, None);
    let before = w.snapshot();

    let Err(err) = w.plan(&["x"], 500) else {
        panic!("Never の文書の変化は拒む");
    };

    assert_eq!((err.group_id, err.variable.as_str()), (2, "x"));
    assert_eq!(
        RuntimeError::from(err),
        RuntimeError::Conflict {
            conflicting_group_ids: vec![1, 2]
        }
    );
    assert_eq!(w.snapshot(), before);
}

#[test]
fn apply_cuts_only_the_touched_variable_of_a_direct_change() {
    let mut w = World::new();
    w.add(1, 0, InterruptionPolicy::Trim, Some(7));

    let plan = w.plan(&["x"], 500).unwrap();
    let affected = w.apply(plan);

    assert_eq!(affected, vec![1]);
    assert!(w.items("x").is_empty());
    assert_eq!(w.items("y"), vec![1]);
    assert_eq!(w.instances.get(1).unwrap().state, InstanceState::Playing);
    assert_eq!(
        w.subscriptions.held_value("x"),
        Some(&EvaluatedValue::Float(50.0))
    );
    assert_eq!(w.subscriptions.held_value("y"), None);
}

#[test]
fn apply_ends_a_direct_change_with_no_items_left() {
    let mut w = World::new();
    w.add(1, 0, InterruptionPolicy::Trim, Some(7));

    let plan = w.plan(&["x", "y"], 250).unwrap();
    w.apply(plan);

    assert!(w.instances.get(1).is_err());
    assert!(w.items("x").is_empty() && w.items("y").is_empty());
    assert_eq!(
        w.subscriptions.held_value("y"),
        Some(&EvaluatedValue::Float(25.0))
    );
}

#[test]
fn apply_removes_an_unstarted_direct_item_without_writing() {
    let mut w = World::new();
    w.add(1, 1000, InterruptionPolicy::Trim, Some(7));

    let plan = w.plan(&["x"], 500).unwrap();
    w.apply(plan);

    assert!(w.items("x").is_empty());
    assert_eq!(w.items("y"), vec![1]);
    assert_eq!(w.subscriptions.held_value("x"), None);
}

#[test]
fn apply_ends_a_document_change_as_a_whole() {
    let mut w = World::new();
    let x = w.subscriptions.subscribe("x");
    w.add(1, 0, InterruptionPolicy::Compress, None);

    let plan = w.plan(&["x"], 500).unwrap();
    w.apply(plan);

    assert!(w.instances.get(1).is_err());
    assert!(w.items("x").is_empty() && w.items("y").is_empty());
    assert_eq!(
        w.subscriptions.held_value("y"),
        Some(&EvaluatedValue::Float(100.0))
    );
    let changes = w.subscriptions.diff_and_update(|_| None);
    assert_eq!(changes, vec![(x, EvaluatedValue::Float(100.0))]);
}
