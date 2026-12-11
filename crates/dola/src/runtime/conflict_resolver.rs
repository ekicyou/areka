//! 競合検出と終了戦略の適用（Tier 3）。
//!
//! 同じ変数に生きた項目を持つインスタンスを競合とする。文書の変化は `InterruptionPolicy` に基づく
//! 終了戦略を group_id 単位で、直接の変化はぶつかった変数の項目だけを始末する。
//! 状態を変えない見積もり（`plan_conflicts`）と、それを行う適用（`apply_plan`）の 2 段。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::compile::CompiledStoryboard;
use crate::storyboard::InterruptionPolicy;
use crate::time::TimePoint;

use super::instance_manager::InstanceManager;
use super::instance_state::InstanceState;
use super::subscription_manager::SubscriptionManager;
use super::timeline_manager::TimelineManager;
use super::types::{EvaluatedValue, RuntimeError};

/// 割り込みの始末の見積もり。`apply_plan` がそのまま行う。
pub(crate) struct ConflictPlan {
    /// group_id の昇順。同じ変数に 2 つが値を書くときは後の物が残る
    steps: Vec<PlannedStep>,
}

struct PlannedStep {
    group_id: u64,
    values: HashMap<String, EvaluatedValue>,
    action: PlannedAction,
}

enum PlannedAction {
    /// 文書の変化: 方針の終わりの状態で、group ごと終える
    End(InstanceState),
    /// 直接の変化: この変数の項目だけを除き、残りが無ければ `Trimmed` で終える
    Cut(Vec<String>),
}

/// 競合解決（`skip_group_ids` は除外）。影響を受けた group_id のリストを返す。
/// Never 競合が検出された場合は新しいインスタンスを除き、Err(RuntimeError::Conflict) を返す。
///
/// トリガー起動時、親インスタンスを除外して子の変数競合を解決するために使用。
pub(crate) fn resolve_conflicts_excluding(
    new_group_id: u64,
    compiled: &CompiledStoryboard,
    start_time: TimePoint,
    timeline_manager: &mut TimelineManager,
    instance_manager: &mut InstanceManager,
    subscription_manager: &mut SubscriptionManager,
    skip_group_ids: &BTreeSet<u64>,
) -> Result<Vec<u64>, RuntimeError> {
    let variables: Vec<&str> = compiled.timelines.keys().map(String::as_str).collect();
    match plan_conflicts(
        &variables,
        start_time,
        timeline_manager,
        instance_manager,
        skip_group_ids,
    ) {
        Ok(plan) => Ok(apply_plan(
            plan,
            timeline_manager,
            instance_manager,
            subscription_manager,
        )),
        Err(e) => {
            instance_manager.remove(new_group_id);
            Err(e)
        }
    }
}

/// `variables` のどれかに生きた（Playing/Paused）項目を持つ group の始末を、状態を変えずに見積もる。
/// 時刻の重なりは見ない。文書の変化に 1 つでも `Never` があれば、全体を拒む。
///
/// `timeline_manager` を可変で借りるのは Object の値を intern するためだけで、項目は変えない。
pub(crate) fn plan_conflicts(
    variables: &[&str],
    start_time: TimePoint,
    timeline_manager: &mut TimelineManager,
    instance_manager: &InstanceManager,
    skip_group_ids: &BTreeSet<u64>,
) -> Result<ConflictPlan, RuntimeError> {
    let instances = instance_manager.instances();
    let mut hits: BTreeMap<u64, Vec<&str>> = BTreeMap::new();
    for &var in variables {
        let Some(timeline) = timeline_manager.get_timeline(var) else {
            continue;
        };
        for entry in &timeline.entries {
            let live = !skip_group_ids.contains(&entry.group_id)
                && instances.get(&entry.group_id).is_some_and(|inst| {
                    matches!(
                        inst.state,
                        InstanceState::Playing | InstanceState::Paused { .. }
                    )
                });
            if live {
                hits.entry(entry.group_id).or_default().push(var);
            }
        }
    }

    let rejects = hits.keys().any(|gid| {
        instances.get(gid).is_some_and(|inst| {
            inst.direct_tag.is_none() && inst.interruption_policy == InterruptionPolicy::Never
        })
    });
    if rejects {
        return Err(RuntimeError::Conflict {
            conflicting_group_ids: hits.into_keys().collect(),
        });
    }

    let mut steps = Vec::with_capacity(hits.len());
    for (group_id, vars) in hits {
        // hits は生きたインスタンスの group_id だけを持つ
        let Some(inst) = instances.get(&group_id) else {
            continue;
        };
        if inst.direct_tag.is_some() {
            let values = vars
                .iter()
                .filter_map(|&var| {
                    timeline_manager
                        .evaluate_started_entry(group_id, var, start_time, inst)
                        .map(|v| (var.to_string(), v))
                })
                .collect();
            steps.push(PlannedStep {
                group_id,
                values,
                action: PlannedAction::Cut(vars.into_iter().map(str::to_string).collect()),
            });
            continue;
        }

        let policy = inst.interruption_policy;
        // Never は上で全体を拒んでいる
        let Some(terminal_state) = InstanceState::from_policy(policy) else {
            continue;
        };
        let values = match policy {
            // Cancel / Trim: start_time 時点の補間値で凍結・確定
            InterruptionPolicy::Cancel | InterruptionPolicy::Trim => {
                timeline_manager.evaluate_all_for_group(group_id, start_time, instances)
            }
            // Conclude: 現在再生中セグメントの最終値にジャンプ
            InterruptionPolicy::Conclude => timeline_manager
                .collect_current_segment_final_values(group_id, start_time, instances),
            // Compress: ストーリーボード全体最終値にジャンプ
            // Never は上の let-else で除かれて来ない。並べるのは方針が増えたら型で気づくため
            InterruptionPolicy::Compress | InterruptionPolicy::Never => {
                timeline_manager.collect_final_values(group_id)
            }
        };
        steps.push(PlannedStep {
            group_id,
            values,
            action: PlannedAction::End(terminal_state),
        });
    }
    Ok(ConflictPlan { steps })
}

/// 見積もりどおりに値を書き、項目を除いて group を終える。影響を受けた group_id を返す。
pub(crate) fn apply_plan(
    plan: ConflictPlan,
    timeline_manager: &mut TimelineManager,
    instance_manager: &mut InstanceManager,
    subscription_manager: &mut SubscriptionManager,
) -> Vec<u64> {
    let mut affected = Vec::with_capacity(plan.steps.len());
    for step in plan.steps {
        subscription_manager.record_values(&step.values);
        match step.action {
            PlannedAction::End(terminal_state) => {
                debug_assert!(
                    terminal_state.is_terminal(),
                    "apply_plan requires a terminal state, got {terminal_state:?}"
                );
                let _ = instance_manager.transition(step.group_id, terminal_state);
                timeline_manager.remove_entries(step.group_id);
            }
            PlannedAction::Cut(variables) => {
                for var in &variables {
                    timeline_manager.remove_variable_entry(step.group_id, var);
                }
                if !timeline_manager.has_entries(step.group_id) {
                    let _ = instance_manager.transition(step.group_id, InstanceState::Trimmed);
                }
            }
        }
        affected.push(step.group_id);
    }
    affected
}

#[cfg(test)]
#[path = "conflict_resolver_tests.rs"]
mod tests;
