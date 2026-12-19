//! 直接の変化の口（文書を通さずに実行時の値から変化を始める）。

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::compile::{
    CompiledSegment, CompiledStoryboard, CompiledVariableTimeline, VariableTypeHint,
};
use crate::storyboard::InterruptionPolicy;
use crate::time::{TimeDelta, TimePoint, TimeScale, TimeSpan};
use crate::transition::TransitionValue;
use crate::variable::AnimationVariableDef;

use super::DolaRuntime;
use super::conflict_resolver;
use crate::runtime::keyframe_types::{KeyframeSample, SampleValue};
use crate::runtime::types::{
    DirectRejection, DirectRequest, EvaluatedValue, RuntimeError, StartResult,
};

impl DolaRuntime {
    /// 実行時の値から直接の変化を始める（文書を読み込んでいなくてよい）。
    ///
    /// 拒むときは何も変えずに `RuntimeError::DirectRejected` を返す。同じ変数を動かしている
    /// 前の直接の変化はその変数だけを、文書の変化はその割り込みの方針どおりに終える。
    pub fn start_direct(&mut self, request: DirectRequest) -> Result<StartResult, RuntimeError> {
        let types = self.check_request(&request)?;

        let variables: Vec<&str> = request
            .targets
            .iter()
            .map(|t| t.variable.as_str())
            .collect();
        let plan = conflict_resolver::plan_conflicts(
            &variables,
            request.start_time,
            &mut self.timeline_manager,
            &self.instance_manager,
            &BTreeSet::new(),
        )
        .map_err(|conflict| {
            rejected(
                Some(&conflict.variable),
                DirectRejection::NeverInterrupt {
                    group_id: conflict.group_id,
                },
            )
        })?;

        // 出発点は始末の後にその変数が持つ値: 見積もりが書く値か、今持つ値
        let mut starts = Vec::with_capacity(request.targets.len());
        for (target, variable_type) in request.targets.iter().zip(types) {
            let from = match target.from {
                Some(from) => from,
                None => plan
                    .written_value(&target.variable)
                    .or_else(|| self.subscription_manager.held_value(&target.variable))
                    .and_then(number)
                    .ok_or_else(|| {
                        rejected(Some(&target.variable), DirectRejection::NoStartValue)
                    })?,
            };
            starts.push((from, variable_type));
        }

        let length = (request.end_time - request.start_time)
            .to_span()
            .unwrap_or(TimeSpan::ZERO);
        let mut compiled = direct_storyboard(&request, length, starts);
        let (group_id, end_time, affected_group_ids) = self.begin_instance(
            "",
            &compiled,
            request.start_time,
            length,
            Some(request.tag),
            plan,
        );
        self.commit_instance(group_id, &mut compiled)?;
        Ok(StartResult {
            group_id,
            end_time,
            affected_group_ids,
        })
    }

    /// 印が合う直接の変化を全部、終わりの時刻に着いたときと同じ値にして終え、終えた数を返す。
    pub fn conclude_tagged(&mut self, tag: u64) -> usize {
        let group_ids: Vec<u64> = self
            .instance_manager
            .instances()
            .iter()
            .filter(|(_, inst)| inst.direct_tag == Some(tag) && inst.loop_count != -1)
            .map(|(&gid, _)| gid)
            .collect();
        for &gid in &group_ids {
            self.conclude_internal(gid);
        }
        group_ids.len()
    }

    /// 変数を動かしている変化を、渡した時刻の値で止める（直接の変化はその変数だけ・文書の変化はストーリーボードごと）。
    pub fn stop_variable(&mut self, variable: &str, at: TimePoint) {
        if !self.timeline_manager.has_live_entry(variable) {
            return;
        }
        let group_ids: Vec<u64> = self
            .timeline_manager
            .get_timeline(variable)
            .map(|tl| tl.entries.iter().map(|e| e.group_id).collect())
            .unwrap_or_default();
        for gid in group_ids {
            let Ok(inst) = self.instance_manager.get(gid) else {
                continue;
            };
            if inst.direct_tag.is_some() {
                let value = if self.timeline_manager.is_keyframe_group(gid) {
                    Some(EvaluatedValue::Keyframe(KeyframeSample::Unapplied))
                } else {
                    self.timeline_manager
                        .evaluate_started_entry(gid, variable, at, inst)
                };
                if let Some(value) = value {
                    self.subscription_manager.record_value(variable, value);
                }
                self.timeline_manager.remove_variable_entry(gid, variable);
                if self.timeline_manager.has_entries(gid) {
                    continue;
                }
            } else {
                let values = self.timeline_manager.evaluate_all_for_group(
                    gid,
                    at,
                    self.instance_manager.instances(),
                );
                self.subscription_manager.record_values(&values);
            }
            let cancelled = self.cancel(gid);
            debug_assert!(
                cancelled.is_ok(),
                "an instance with live entries is not terminal: {cancelled:?}"
            );
        }
    }

    /// 最後に刻んだ（止めた・印で終えた・割り込みで決まった）その変数の値。持っていなければ None。
    pub fn value(&self, variable: &str) -> Option<&EvaluatedValue> {
        self.subscription_manager.held_value(variable)
    }

    /// 頼みの中身と文書の型を検べ、的ごとの値の型を返す。
    fn check_request(
        &self,
        request: &DirectRequest,
    ) -> Result<Vec<VariableTypeHint>, RuntimeError> {
        if request.targets.is_empty() {
            return Err(rejected(None, DirectRejection::NoTargets));
        }
        let mut seen = HashSet::new();
        if let Some(target) = request
            .targets
            .iter()
            .find(|t| !seen.insert(t.variable.as_str()))
        {
            return Err(rejected(
                Some(&target.variable),
                DirectRejection::DuplicateVariable,
            ));
        }
        if let Some(target) = request
            .targets
            .iter()
            .find(|t| !t.to.is_finite() || t.from.is_some_and(|v| !v.is_finite()))
        {
            return Err(rejected(Some(&target.variable), DirectRejection::NotFinite));
        }
        if let Some(range) = &request.range {
            if !range.start().is_finite() || !range.end().is_finite() {
                return Err(rejected(None, DirectRejection::NotFinite));
            }
            if range.start() > range.end() {
                return Err(rejected(None, DirectRejection::RangeInverted));
            }
        }

        let declared = |name: &str| self.document.as_ref()?.variable.get(name);
        request
            .targets
            .iter()
            .map(|target| match declared(&target.variable) {
                Some(AnimationVariableDef::Object { .. }) => Err(rejected(
                    Some(&target.variable),
                    DirectRejection::NotNumericVariable,
                )),
                Some(AnimationVariableDef::Integer { .. }) => Ok(VariableTypeHint::Integer),
                _ => Ok(VariableTypeHint::Float),
            })
            .collect()
    }
}

/// 変数ごとに 1 区間を持つ、1 周・方針 `Trim` のストーリーボードを組む。`starts` は的と同じ順の（出発点, 型）。
fn direct_storyboard(
    request: &DirectRequest,
    length: TimeSpan,
    starts: Vec<(f64, VariableTypeHint)>,
) -> CompiledStoryboard {
    let (min_value, max_value) = request
        .range
        .as_ref()
        .map_or((None, None), |r| (Some(*r.start()), Some(*r.end())));
    let end = TimeDelta::from(length);
    let timelines = request
        .targets
        .iter()
        .zip(starts)
        .map(|(target, (from, variable_type))| {
            let timeline = CompiledVariableTimeline {
                variable_type,
                segments: vec![CompiledSegment {
                    start_time: TimeDelta::ZERO,
                    end_time: end,
                    from_value: TransitionValue::Scalar(from),
                    to_value: TransitionValue::Scalar(target.to),
                    easing: request.easing.clone(),
                }],
                base_duration: end,
                min_value,
                max_value,
            };
            (target.variable.clone(), timeline)
        })
        .collect::<BTreeMap<_, _>>();
    CompiledStoryboard {
        storyboard_name: String::new(),
        timelines,
        time_scale: TimeScale::ONE,
        loop_count: 1,
        interruption_policy: InterruptionPolicy::Trim,
        loop_offset: None,
        total_base_duration: length,
        triggers: Vec::new(),
    }
}

fn number(value: &EvaluatedValue) -> Option<f64> {
    match value {
        EvaluatedValue::Float(v) => Some(*v),
        EvaluatedValue::Integer(v) => Some(*v as f64),
        EvaluatedValue::Keyframe(KeyframeSample::Applied {
            value: SampleValue::Scalar(v),
            weight,
        }) if *weight == 1.0 => Some(*v),
        EvaluatedValue::Object(_) | EvaluatedValue::Keyframe(_) => None,
    }
}

fn rejected(variable: Option<&str>, reason: DirectRejection) -> RuntimeError {
    RuntimeError::DirectRejected {
        variable: variable.map(str::to_string),
        reason,
    }
}

#[cfg(test)]
#[path = "facade_direct_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "facade_direct_stop_tests.rs"]
mod stop_tests;
