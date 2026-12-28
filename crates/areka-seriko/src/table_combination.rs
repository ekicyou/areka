//! 再生表の interval の組み合わせ: 動かさない組み合わせの `warn!` と、採った組み合わせの印の問い合わせ。

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use areka_emo_compose::{BindSet, EmoWorld};
use areka_parsers::shell::{CombinationFault, Interval, RefusedCombination};
use dola::TimeSpan;

use super::{AnimationTable, LoopAnimation, LoopTrigger};
use crate::pace::Pace;
use crate::timeline::{AlwaysView, always_visible};

/// 1 つのスコープの門の材料（借りるだけ）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct SlotGates<'a> {
    pub(crate) binds: &'a BindSet,
    pub(crate) hover: Option<&'a str>,
}

impl LoopAnimation {
    /// `runonce`・`periodic`・`talk` の判定を通るか（先の 1 回を含む）。
    pub(crate) fn has_word(&self) -> bool {
        self.once_first || self.trigger.is_word()
    }

    /// 始めてよいか: 着せ替えの門と、hover の animation なら名前が一致すること。
    pub(crate) fn may_start(&self, gates: &SlotGates<'_>) -> bool {
        self.wears(gates.binds) && self.hover_open(gates)
    }

    /// hover の animation でなければ真、hover の animation なら乗っている名前が一致すること。
    pub(crate) fn hover_open(&self, gates: &SlotGates<'_>) -> bool {
        (self.hover.as_deref()).is_none_or(|region| gates.hover == Some(region))
    }

    /// 止まった再生が、台本の着せ替えで外れたものか。乗っている名前が外れただけなら偽（`lent` は離れた名前が
    /// 見た目の組へ貸していた組の鍵）。
    pub(crate) fn stopped_by_script(&self, gates: &SlotGates<'_>, lent: &[u32]) -> bool {
        !lent.contains(&self.gate) && (self.hover_open(gates) || !self.wears(gates.binds))
    }

    /// 続けてよいか: 着せ替えの門と、ループの形の hover なら名前が一致すること。1 回の形の hover は
    /// 名前を見ない（途中で離れても最後まで進む）。
    pub(crate) fn may_continue(&self, gates: &SlotGates<'_>) -> bool {
        if self.trigger == LoopTrigger::Runonce {
            self.wears(gates.binds)
        } else {
            self.may_start(gates)
        }
    }

    /// `always` の経過 0 の答え（欄が無くても合成が描く絵）。合成は hover の animation を描かないので、
    /// hover では描くコマが無い。
    pub(crate) fn always_rest(&self, laps: Option<NonZeroU32>) -> Option<AlwaysView> {
        if self.hover.is_some() {
            return None;
        }
        always_visible(&self.frames, &Pace::REST, laps, (0, TimeSpan::ZERO))
    }

    /// 着せ替えの条件を満たすか（要らなければ常に真。`BindRandom` は引き金が自分で見るので真）。
    fn wears(&self, binds: &BindSet) -> bool {
        !self.needs_bind || binds.contains(self.gate)
    }
}

impl AnimationTable {
    /// 着せ替えが要る（`needs_bind`）animation を 1 本でも採ったか。
    pub(crate) fn has_bound(&self) -> bool {
        self.has_bound
    }

    /// サーフェス `surface_id` の animation `id` が純 `bind` か。
    pub(crate) fn is_pure_bind(&self, surface_id: u32, id: u32) -> bool {
        self.pure_binds.contains(&(surface_id, id))
    }

    /// 先の 1 回を持つ animation を、単独の `runonce` と同じ 1 回だけの再生に替えた写し（一番上でも部品でも）。
    ///
    /// 書き出しの最後の刻みは 1 回の終わりの時刻ちょうどなので、つないだ語を残すと、長さが周期のちょうど倍数の
    /// ときに次の周が始まって最後のコマが失われる。
    pub(crate) fn once_only(&self) -> AnimationTable {
        let mut copy = self.clone();
        for anim in copy.animations.values_mut().flatten() {
            if anim.once_first {
                anim.trigger = LoopTrigger::Runonce;
            }
        }
        copy
    }
}

fn reason(fault: CombinationFault) -> &'static str {
    match fault {
        CombinationFault::EmptyWord => "`+` の前か後ろに語が無い",
        CombinationFault::UnknownWord => "組み合わせに使えない語か、知らない語を含む",
        CombinationFault::DuplicateWord => "同じ語を 2 度書いている",
        CombinationFault::AlwaysWithOther => "`always` につなげるのは `bind` だけ",
        CombinationFault::NumberedWordsTwice => "数値を取る語が 2 つ以上在る",
        CombinationFault::StartWordsTwice => "`runonce` のほかの始める語が 2 つ以上在る",
        CombinationFault::WordAfterNumber => "数値は組み合わせの末尾に書く",
        CombinationFault::BadNumber => "数値が無いか、1 以上の整数でない",
        CombinationFault::HoverWithoutName => "`hover` の後ろに当たり判定の名前が無い",
        CombinationFault::HoverExtraField => "`hover` の後ろに書けるのは当たり判定の名前 1 つだけ",
        CombinationFault::HoverWithOther => "`hover` につなげるのは `runonce` だけ",
    }
}

/// 動かさない組み合わせを採らない記録。
pub(super) fn warn_refused(surface_id: u32, animation_id: u32, refused: &RefusedCombination) {
    let event = match refused.fault {
        CombinationFault::HoverWithoutName
        | CombinationFault::HoverExtraField
        | CombinationFault::HoverWithOther => "hover_interval_refused",
        _ => "interval_combination_refused",
    };
    tracing::warn!(
        event,
        surface_id,
        animation_id,
        vocab = refused.spelling.as_str(),
        reason = reason(refused.fault),
        "seriko table: 動かさない interval の組み合わせゆえ非採録"
    );
}

/// 採った組み合わせを 1 本 1 行で残す。`import` の行を広げた後に採らなくなるものが在るので、表が
/// 決まってから呼ぶ。
pub(super) fn log_adopted(world: &EmoWorld, table: &BTreeMap<u32, Vec<LoopAnimation>>) {
    for (&surface_id, adopted) in table {
        let Some(master) = world.surface(surface_id) else {
            continue;
        };
        for anim in &master.animations {
            if let Interval::Combined(combined) = &anim.interval
                && let Some(l) = adopted.iter().find(|l| l.id == anim.id)
            {
                tracing::debug!(
                    surface_id,
                    animation_id = anim.id,
                    interval = ?combined,
                    trigger = ?l.trigger,
                    "seriko table: interval の組み合わせを採録"
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "table_combination_tests.rs"]
mod tests;
