//! 時間つきの指令の値の変化を dola の変数で始め・止め・刻む中心。World に触れない。

use std::collections::BTreeMap;

use areka_sakura::EasingChoice;
use areka_talk::TalkId;
use dola::runtime::{
    DirectRejection, DirectRequest, DirectTarget, DolaRuntime, EvaluatedValue, RuntimeError,
};
use dola::{EasingFunction, TimePoint};
use tracing::error;

use crate::move_cue::MotionSpec;

/// 1 つのスコープの中で独立に変わる値の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    MoveX,
    MoveY,
    ScaleX,
    ScaleY,
    Alpha,
}

/// スコープと値の種類から dola の変数の名前を作る。
pub fn variable_name(scope: u32, channel: Channel) -> String {
    let channel = match channel {
        Channel::MoveX => "mx",
        Channel::MoveY => "my",
        Channel::ScaleX => "sx",
        Channel::ScaleY => "sy",
        Channel::Alpha => "alpha",
    };
    format!("w{scope}.{channel}")
}

/// 始める変化 1 つ。
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub scope: u32,
    pub channel: Channel,
    pub to: f64,
    pub motion: MotionSpec,
    pub start: TimePoint,
    pub talk: Option<TalkId>,
}

/// dola が変化を始められなかった。
#[derive(Debug, Clone, PartialEq)]
pub enum TimedStartError {
    Rejected {
        variable: String,
        reason: DirectRejection,
    },
    Failed {
        variable: String,
        error: RuntimeError,
    },
}

#[derive(Debug, Clone, Copy)]
struct Live {
    end: TimePoint,
    tag: u64,
    to: f64,
}

/// 席の時間つきの変化を持つ dola の runtime と、変数ごとの終わりの時刻と印。
#[derive(Default)]
pub struct TimedCore {
    rt: DolaRuntime,
    live: BTreeMap<String, Live>,
}

impl TimedCore {
    /// 変化を始める。走っていればその時刻の途中の値から、走っていなければ `current` から。長さ 0 は始めない。
    pub fn start(&mut self, t: Transition, current: f64) -> Result<(), TimedStartError> {
        if t.motion.duration.as_ticks() == 0 {
            return Ok(());
        }
        let variable = variable_name(t.scope, t.channel);
        let running = self.live.get(&variable).is_some_and(|l| t.start < l.end);
        let end = t.start + t.motion.duration;
        let tag = t.talk.map_or(0, |talk| talk.0);
        let request = DirectRequest {
            targets: vec![DirectTarget {
                variable: variable.clone(),
                to: t.to,
                from: (!running).then_some(current),
            }],
            start_time: t.start,
            end_time: end,
            easing: match t.motion.easing {
                EasingChoice::Linear => None,
                EasingChoice::Css(css) => Some(EasingFunction::Css(css)),
            },
            range: (t.channel == Channel::Alpha).then_some(0.0..=100.0),
            tag,
        };
        match self.rt.start_direct(request) {
            Ok(_) => {
                self.live.insert(variable, Live { end, tag, to: t.to });
                Ok(())
            }
            Err(RuntimeError::DirectRejected { reason, .. }) => {
                error!(event = "timed_start_rejected", variable = %variable, ?reason);
                Err(TimedStartError::Rejected { variable, reason })
            }
            Err(other) => {
                error!(event = "timed_start_rejected", variable = %variable, error = ?other);
                Err(TimedStartError::Failed {
                    variable,
                    error: other,
                })
            }
        }
    }

    /// 走っている変化を `at` の値で止め、その値を返す。走っていなければ None。
    pub fn stop(&mut self, scope: u32, channel: Channel, at: TimePoint) -> Option<f64> {
        let variable = variable_name(scope, channel);
        let live = self.live.remove(&variable)?;
        self.rt.stop_variable(&variable, at);
        (at < live.end).then(|| self.number(&variable)).flatten()
    }

    /// そのトークの番号の変化を全部終わりの値へ飛ばし、飛ばした数を返す。飛ばした変化は `at` に
    /// 終わったものとして残り、呼び手は自然に終わった変化と同じに確定する。
    pub fn conclude_talk(&mut self, talk: TalkId, at: TimePoint) -> usize {
        if talk.0 == 0 {
            return 0;
        }
        for live in self.live.values_mut().filter(|l| l.tag == talk.0) {
            live.end = live.end.min(at);
        }
        self.rt.conclude_tagged(talk.0)
    }

    /// 走っている（または終わってまだ確定していない）変化を `at` で止め、その終わりの値を返す。
    /// 変化が無ければ None。
    pub fn conclude(&mut self, scope: u32, channel: Channel, at: TimePoint) -> Option<f64> {
        let variable = variable_name(scope, channel);
        let live = self.live.remove(&variable)?;
        self.rt.stop_variable(&variable, at);
        Some(live.to)
    }

    /// 変化を `now` まで進める。
    pub fn tick(&mut self, now: TimePoint) {
        self.rt.tick(now);
    }

    /// 最後に刻んだ（止めた・飛ばした）値。
    pub fn value(&self, scope: u32, channel: Channel) -> Option<f64> {
        self.number(&variable_name(scope, channel))
    }

    /// その値の変化が `now` に走っていないか。
    pub fn finished(&self, scope: u32, channel: Channel, now: TimePoint) -> bool {
        self.live
            .get(&variable_name(scope, channel))
            .is_none_or(|l| now >= l.end)
    }

    /// その値の最後に始めた変化の終わりの時刻（止めた・飛ばした後は None）。
    pub fn end(&self, scope: u32, channel: Channel) -> Option<TimePoint> {
        self.live.get(&variable_name(scope, channel)).map(|l| l.end)
    }

    /// 終わっていない変化が 1 つでもあるか。
    pub fn running(&self) -> bool {
        self.rt.has_instances()
    }

    fn number(&self, variable: &str) -> Option<f64> {
        match self.rt.value(variable)? {
            EvaluatedValue::Float(v) => Some(*v),
            EvaluatedValue::Integer(v) => Some(*v as f64),
            EvaluatedValue::Object(_) | EvaluatedValue::Keyframe(_) => None,
        }
    }
}

#[cfg(test)]
#[path = "timed_core_tests.rs"]
mod tests;
