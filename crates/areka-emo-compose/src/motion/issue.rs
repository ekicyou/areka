//! 相手ごとに受けられる値の表と、使えない動きの記録。

use std::sync::Arc;

use areka_emo_atlas::SetId;
use dola::{TimeSpan, runtime::KeyframeRejection};

use crate::keyframe::{Axes, ElementKey, KeyframeTarget};

/// 動きを当てる相手の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetKind {
    Element,
    Animation,
    PlacedSurface,
    ShownSurface,
}

/// 相手がその値を受けられるか。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Acceptance {
    Yes,
    Unsupported,
    NotYet,
}

/// 相手ごとに受けられる値の表を引く。
pub(crate) fn accepts(kind: TargetKind, target: &KeyframeTarget) -> Acceptance {
    use KeyframeTarget as T;
    use TargetKind as K;
    match (target, kind) {
        (T::Translate(_) | T::Scaling(_) | T::Alpha, _) => Acceptance::Yes,
        (T::Rotate | T::Skew(_) | T::Clipping, K::ShownSurface) => Acceptance::Unsupported,
        (T::Rotate | T::Skew(_) | T::Clipping, _) => Acceptance::Yes,
        (T::Image, K::Element | K::PlacedSurface) => Acceptance::NotYet,
        (T::Image, K::Animation | K::ShownSurface) => Acceptance::Unsupported,
    }
}

/// サーフェスの中の、参照が書かれた相手。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Own,
    Element(ElementKey),
    Animation(u32),
}

/// 定義の身元。シェルを 1 度読み込む間だけ通じる。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DefId {
    pub shell: Option<SetId>,
    pub name: Arc<str>,
}

impl DefId {
    /// 借りた相手のシェルが書いた定義か（自前の 0 と、最初から使える `None` は偽）。
    pub fn is_lent(&self) -> bool {
        self.shell.is_some_and(|shell| shell != SetId(0))
    }
}

/// 動きを使わなかった理由。
#[derive(Clone, Debug, PartialEq)]
pub enum MotionFault {
    Unsupported(KeyframeTarget),
    NotYetUsable(KeyframeTarget),
    TooShortLap { lap: TimeSpan },
    Rejected(String),
}

/// 使えない動きの記録 1 件。
#[derive(Clone, Debug, PartialEq)]
pub struct MotionIssue {
    pub surface: u32,
    pub slot: Slot,
    pub keyframe: DefId,
    pub fault: MotionFault,
    /// 借りたサーフェスの、相手のフォルダと相手での番号。自前なら `None`。
    pub lent: Option<(String, u32)>,
}

impl MotionIssue {
    /// 記録の文言。
    pub fn message(&self) -> String {
        let surface = match &self.lent {
            None => format!("サーフェス {}", self.surface),
            Some((folder, number)) => format!("借りた `{folder}` のサーフェス {number}"),
        };
        let slot = match self.slot {
            Slot::Own => "サーフェス自身".into(),
            Slot::Element(ElementKey { number, nth: 0 }) => format!("element{number}"),
            Slot::Element(ElementKey { number, nth }) => format!(
                "element{number}（同じ番号の {} 行目）",
                nth.saturating_add(1)
            ),
            Slot::Animation(id) => format!("animation{id}"),
        };
        let reason = match &self.fault {
            MotionFault::Unsupported(target) => {
                format!("`{}` がこの相手では使えない値な", spelling(target))
            }
            MotionFault::NotYetUsable(target) => format!(
                "`{}` がまだ使えない値（書き方は合っていて、対応していないだけ）な",
                spelling(target)
            ),
            // TimeSpan の 1 は 100ns。
            MotionFault::TooShortLap { lap } => format!(
                "終わらない動きなのに 1 回が {}ms で、100ms より短い",
                lap.as_ticks() as f64 / 10_000.0
            ),
            MotionFault::Rejected(why) => format!("{why}ため再生できない"),
        };
        let name = &self.keyframe.name;
        format!("shell: {surface} の{slot}の動き `{name}` は{reason}ので、この動きを使いません")
    }
}

/// `target` の行に書く綴り。
fn spelling(target: &KeyframeTarget) -> &'static str {
    use KeyframeTarget as T;
    match target {
        T::Translate(Axes::Both) => "translate",
        T::Translate(Axes::X) => "translate-x",
        T::Translate(Axes::Y) => "translate-y",
        T::Scaling(Axes::Both) => "scaling",
        T::Scaling(Axes::X) => "scaling-x",
        T::Scaling(Axes::Y) => "scaling-y",
        T::Alpha => "alpha",
        T::Rotate => "rotate",
        T::Skew(Axes::Both) => "skew",
        T::Skew(Axes::X) => "skew-x",
        T::Skew(Axes::Y) => "skew-y",
        T::Clipping => "clipping",
        T::Image => "image",
    }
}

/// dola が再生を拒んだ理由を、[`MotionFault::Rejected`] に入れる文（「ため」に続く形）にする。
pub(crate) fn rejection_reason(rejection: KeyframeRejection) -> String {
    use KeyframeRejection as R;
    match rejection {
        R::MissingEdgePoint => "最初か最後の点が無い",
        R::OffsetOutOfRange => "点の割合が 0% から 100% の外にある",
        R::NotFinite => "点に有限でない数がある",
        R::IterationDelayInverted => "繰り返しの間の最小が最大より大きい",
        R::RangeInverted => "値の下限が上限より大きい",
        R::MixedValueKinds => "点の値の種類が揃っていない",
        R::NotNumericVariable => "数を入れられない変数が相手になっている",
        R::NotDiscreteVariable => "値の型が変数の型と合わない",
        R::TimeOutOfRange => "始まりか 1 回の時間が扱える範囲を越える",
        R::TooShortInfiniteLap { .. } => "終わらない動きの 1 回が短すぎる",
        R::NeverInterrupt { .. } => "割り込めない変化が再生中である",
    }
    .into()
}

#[cfg(test)]
#[path = "issue_tests.rs"]
mod tests;
