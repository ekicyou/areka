//! キーフレームの口（点の並びで 1 つの変数を動かす）。

use std::collections::{BTreeMap, BTreeSet};
use std::mem::discriminant;

use crate::compile::CompiledStoryboard;
use crate::easing::{EasingFunction, EasingName};
use crate::storyboard::{InterruptionPolicy, LoopOffset, LoopOffsetRange};
use crate::time::{TimeDelta, TimePoint, TimeScale, TimeSpan};
use crate::variable::AnimationVariableDef;

use super::DolaRuntime;
use super::conflict_resolver;
use crate::runtime::instance_state::InstanceState;
use crate::runtime::keyframe_types::{
    IterationCount, IterationDelay, KeyframeRejection, KeyframeRequest, KeyframeSample, NextChange,
    PointValue, default_easing,
};
use crate::runtime::timeline_manager::keyframe::{
    FadeTrack, KeyframeBody, KeyframeShape, Phase, PointTrack, TrackValue, phase,
};
use crate::runtime::types::{EvaluatedValue, MIN_LOOP_DURATION, RuntimeError, StartResult};

impl DolaRuntime {
    /// キーフレームの再生を始める（文書を読み込んでいなくてよい）。拒むときは何も変えずに Err。
    ///
    /// 同じ変数を動かしている前の再生と直接の変化はその変数だけを、文書の変化はその割り込みの
    /// 方針どおりに終える。
    pub fn start_keyframe(
        &mut self,
        request: KeyframeRequest,
    ) -> Result<StartResult, RuntimeError> {
        let reject = |reason| RuntimeError::KeyframeRejected {
            variable: request.variable.clone(),
            reason,
        };
        self.check_keyframe(&request).map_err(reject)?;
        let (first_start, lap) = keyframe_times(&request).map_err(reject)?;

        let plan = conflict_resolver::plan_conflicts(
            &[request.variable.as_str()],
            request.start_time,
            &mut self.timeline_manager,
            &self.instance_manager,
            &BTreeSet::new(),
        )
        .map_err(|conflict| {
            reject(KeyframeRejection::NeverInterrupt {
                group_id: conflict.group_id,
            })
        })?;

        let mut compiled = keyframe_storyboard(&request, lap);
        let (group_id, end_time, affected_group_ids) =
            self.begin_instance("", &compiled, first_start, lap, Some(request.tag), plan);
        let points = request
            .points
            .into_iter()
            .map(|point| {
                let value = match point.value {
                    PointValue::Scalar(v) => TrackValue::Scalar(v),
                    PointValue::Pair(v) => TrackValue::Pair(v),
                    PointValue::Quad(v) => TrackValue::Quad(v),
                    PointValue::Discrete(v) => {
                        TrackValue::Discrete(self.timeline_manager.intern(&v))
                    }
                    PointValue::Default => TrackValue::Default,
                };
                (point.offset, value, point.easing)
            })
            .collect();
        let body = KeyframeBody {
            duration: request.duration,
            shape: KeyframeShape::Points(PointTrack::new(
                points,
                request.easing,
                request.fill_mode,
                request.range,
            )),
        };
        self.timeline_manager
            .insert_keyframe_entry(group_id, &request.variable, body);
        self.commit_instance(group_id, &mut compiled)?;
        Ok(StartResult {
            group_id,
            end_time,
            affected_group_ids,
        })
    }

    /// 変数のキーフレームの再生（戻す止め方を含む）を終え、変数を当てていないにする。
    pub fn stop_keyframe(&mut self, variable: &str) {
        let entry = self.timeline_manager.keyframe_group_for(variable);
        if let Some(gid) = entry {
            let cancelled = self.cancel(gid);
            debug_assert!(
                cancelled.is_ok(),
                "an instance with live entries is not terminal: {cancelled:?}"
            );
        }
        let held_keyframe = matches!(
            self.subscription_manager.held_value(variable),
            Some(EvaluatedValue::Keyframe(_))
        );
        if entry.is_some() || (held_keyframe && !self.timeline_manager.has_live_entry(variable)) {
            self.subscription_manager.record_value(
                variable,
                EvaluatedValue::Keyframe(KeyframeSample::Unapplied),
            );
        }
    }

    /// 時刻 at の値を持ったまま、当て具合を length と形（None は ease）で 0 へ下げてから当てていないにする。
    ///
    /// tag は戻しに付ける印（印で飛ばす頼みで終わりの姿へ飛ばせる）。
    pub fn fade_keyframe(
        &mut self,
        variable: &str,
        at: TimePoint,
        length: TimeSpan,
        easing: Option<EasingFunction>,
        tag: u64,
    ) {
        let origin = match self.timeline_manager.keyframe_group_for(variable) {
            Some(gid) => self.instance_manager.get(gid).ok().and_then(|instance| {
                self.timeline_manager
                    .evaluate_started_entry(gid, variable, at, instance)
            }),
            None if self.timeline_manager.has_live_entry(variable) => return,
            None => self.subscription_manager.held_value(variable).cloned(),
        };
        let Some(EvaluatedValue::Keyframe(sample)) = origin else {
            return;
        };
        let KeyframeSample::Applied { value, weight } = sample else {
            return self.stop_keyframe(variable);
        };
        if length == TimeSpan::ZERO {
            return self.stop_keyframe(variable);
        }
        let Ok(plan) = conflict_resolver::plan_conflicts(
            &[variable],
            at,
            &mut self.timeline_manager,
            &self.instance_manager,
            &BTreeSet::new(),
        ) else {
            return;
        };

        let mut compiled = CompiledStoryboard {
            storyboard_name: String::new(),
            timelines: BTreeMap::new(),
            time_scale: TimeScale::ONE,
            loop_count: 1,
            interruption_policy: InterruptionPolicy::Trim,
            loop_offset: None,
            total_base_duration: length,
            triggers: Vec::new(),
        };
        let (group_id, _, _) = self.begin_instance("", &compiled, at, length, Some(tag), plan);
        let easing = easing.unwrap_or_else(default_easing);
        let body = KeyframeBody {
            duration: length,
            shape: KeyframeShape::Fade(FadeTrack {
                value,
                from_weight: weight,
                easing,
            }),
        };
        self.timeline_manager
            .insert_keyframe_entry(group_id, variable, body);
        let committed = self.commit_instance(group_id, &mut compiled);
        debug_assert!(
            committed.is_ok(),
            "a just-begun instance moves to Playing: {committed:?}"
        );
    }

    /// 最後に刻んだ時刻の後で、次に値か状態が変わる時刻。
    pub fn next_change(&self) -> NextChange {
        let instances = self.instance_manager.instances();
        let Some(now) = self.last_tick else {
            return if instances.is_empty() {
                NextChange::Never
            } else {
                NextChange::EveryFrame
            };
        };
        let keyframe_ids: BTreeSet<u64> = self.timeline_manager.keyframe_group_ids().collect();
        let mut earliest: Option<TimePoint> = None;
        for (&group_id, instance) in instances {
            let body = Some(group_id)
                .filter(|id| keyframe_ids.contains(id) && instance.state == InstanceState::Playing)
                .and_then(|id| self.timeline_manager.keyframe_body(id));
            let Some(body) = body else {
                return NextChange::EveryFrame;
            };
            let wait_end = || {
                instance
                    .loop_start
                    .checked_add_delta(instance.pause_accumulated)
            };
            let candidate = match phase(instance, body.duration, now) {
                Phase::Delay | Phase::Gap => wait_end(),
                Phase::Active(p) => {
                    let held_until = match &body.shape {
                        KeyframeShape::Points(track) if track.only_discrete_and_default() => {
                            track.next_offset_after(p)
                        }
                        KeyframeShape::Points(track) => track.holds_until(p),
                        KeyframeShape::Fade(_) => None,
                    };
                    let Some(q) = held_until else {
                        return NextChange::EveryFrame;
                    };
                    point_reached(instance.time_scale, body.duration, q)
                        .and_then(|reach| wait_end()?.checked_add_delta(reach))
                }
                Phase::Ended => None,
            };
            earliest = [earliest, candidate, instance.finish_deadline]
                .into_iter()
                .flatten()
                .min();
        }
        earliest.map_or(NextChange::Never, NextChange::At)
    }

    /// 点・値の種類・文書の型・間と値の範囲を検べる（時刻と割り込みの前の検査）。
    fn check_keyframe(&self, request: &KeyframeRequest) -> Result<(), KeyframeRejection> {
        let points = &request.points;
        if !points.iter().any(|p| p.offset == 0.0) || !points.iter().any(|p| p.offset == 1.0) {
            return Err(KeyframeRejection::MissingEdgePoint);
        }
        if points.iter().any(|p| !(0.0..=1.0).contains(&p.offset)) {
            return Err(KeyframeRejection::OffsetOutOfRange);
        }
        let numbers_finite = points.iter().all(|p| match &p.value {
            PointValue::Scalar(v) => v.is_finite(),
            PointValue::Pair(v) => v.iter().all(|v| v.is_finite()),
            PointValue::Quad(v) => v.iter().all(|v| v.is_finite()),
            PointValue::Discrete(_) | PointValue::Default => true,
        });
        let range_finite = request
            .range
            .as_ref()
            .is_none_or(|r| r.start().is_finite() && r.end().is_finite());
        if !numbers_finite || !range_finite {
            return Err(KeyframeRejection::NotFinite);
        }

        let mut kinds = points
            .iter()
            .map(|p| &p.value)
            .filter(|v| !matches!(v, PointValue::Default));
        let first = kinds.next();
        if let Some(first) = first
            && kinds.any(|v| discriminant(v) != discriminant(first))
        {
            return Err(KeyframeRejection::MixedValueKinds);
        }

        let declared = self
            .document
            .as_ref()
            .and_then(|doc| doc.variable.get(&request.variable));
        match (declared, first) {
            (
                Some(AnimationVariableDef::Object { .. }),
                Some(PointValue::Scalar(_) | PointValue::Pair(_) | PointValue::Quad(_)),
            ) => return Err(KeyframeRejection::NotNumericVariable),
            (
                Some(AnimationVariableDef::Float { .. } | AnimationVariableDef::Integer { .. }),
                Some(PointValue::Discrete(_)),
            ) => return Err(KeyframeRejection::NotDiscreteVariable),
            _ => {}
        }

        if let IterationDelay::Range { min, max } = request.iteration_delay
            && min > max
        {
            return Err(KeyframeRejection::IterationDelayInverted);
        }
        if request.range.as_ref().is_some_and(|r| r.start() > r.end()) {
            return Err(KeyframeRejection::RangeInverted);
        }
        Ok(())
    }
}

/// （1 回目の始まり, 1 回の時間）。型に収まらないか、無限で 1 回の時間が下限より短ければ拒む。
fn keyframe_times(request: &KeyframeRequest) -> Result<(TimePoint, TimeSpan), KeyframeRejection> {
    let first_start = request.start_time.checked_add_delta(request.delay);
    let lap = request
        .time_scale
        .first_reaching(TimeDelta::from(request.duration))
        .and_then(TimeDelta::to_span);
    let (Some(first_start), Some(lap)) = (first_start, lap) else {
        return Err(KeyframeRejection::TimeOutOfRange);
    };
    if request.iterations == IterationCount::Infinite && lap < MIN_LOOP_DURATION {
        return Err(KeyframeRejection::TooShortInfiniteLap { lap });
    }
    Ok((first_start, lap))
}

/// 1 回の始まりから割合 `offset` の点に着くまでの経った長さ（刻みが段階を求めるのと同じ比べ方で、最初に着く時刻）。
fn point_reached(scale: TimeScale, duration: TimeSpan, offset: f64) -> Option<TimeDelta> {
    let whole = TimeDelta::from(duration);
    let reaches = |script: i64| Some(TimeDelta::from_ticks(script).ratio_of(whole)? >= offset);
    // The f64 product can land a tick to either side of where `phase` switches.
    let mut script = (duration.as_ticks() as f64 * offset).ceil() as i64;
    while reaches(script - 1)? {
        script -= 1;
    }
    while !reaches(script)? {
        script += 1;
    }
    scale.first_reaching(TimeDelta::from_ticks(script))
}

/// 項目を持たない、方針 `Trim` のストーリーボード（インスタンスの時刻の欄の元）。
fn keyframe_storyboard(request: &KeyframeRequest, lap: TimeSpan) -> CompiledStoryboard {
    let loop_count = match request.iterations {
        IterationCount::Finite(n) => i32::try_from(n.get()).unwrap_or(i32::MAX),
        IterationCount::Infinite => -1,
    };
    // 時間 0 の回に間を足すと、全部の回が 1 回目の始まりで終わらなくなる
    let gap = if loop_count != -1 && lap == TimeSpan::ZERO {
        None
    } else {
        match request.iteration_delay {
            IterationDelay::None => None,
            IterationDelay::Fixed(g) => Some((g, g)),
            IterationDelay::Range { min, max } => Some((min, max)),
        }
    };
    // LoopOffset::Scalar は 0〜max の無作為なので使わない
    let loop_offset = gap.map(|(min, max)| {
        LoopOffset::Range(LoopOffsetRange {
            min,
            max,
            easing: EasingFunction::Named(EasingName::Linear),
        })
    });
    CompiledStoryboard {
        storyboard_name: String::new(),
        timelines: BTreeMap::new(),
        time_scale: request.time_scale,
        loop_count,
        interruption_policy: InterruptionPolicy::Trim,
        loop_offset,
        total_base_duration: request.duration,
        triggers: Vec::new(),
    }
}

#[cfg(test)]
#[path = "facade_keyframe_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "facade_keyframe_stop_tests.rs"]
mod stop_tests;

#[cfg(test)]
#[path = "facade_keyframe_reject_tests.rs"]
mod reject_tests;

#[cfg(test)]
#[path = "facade_keyframe_wake_tests.rs"]
mod wake_tests;
