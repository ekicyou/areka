//! parts の子: 着せ替えの番人・一時的な時計を捨てる処理。

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use areka_emo_compose::PartKey;
use dola::TimePoint;
use dola::cue::ActorKey;

use super::part_walk::WalkScratch;
use super::{ClockKey, Container, Label, PartAnim, PartClocks, push_part};
use crate::origin::CellHistory;
use crate::state::Slot;
use crate::stop_log::{StopCause, log_part_stop, log_part_unshown};
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger, SlotGates};
use crate::timeline::{FrameStatus, elapsed_since, frame_at};
use crate::trigger::Armed;

/// 着せ替えの番人の答え。
pub(super) enum Gate {
    /// 抽選する（頻度 K）。
    Lottery(u32),
    /// `always`（抽選しない・乱数を引かない）。
    Always { laps: Option<NonZeroU32> },
    /// `runonce`・`periodic`・`talk`（抽選しない・乱数を引かない）。始めるかは引き金の判定（構えてあれば 1 段目・
    /// 新しく見えたなら 2 段目）が決める。呼ばれるだけ（`CallOnly`）もここ: 判定は選ばないので自分では
    /// 始めず、呼ばれて在る時計だけを進める。
    Trigger,
    /// 対象外（着せ替えが要る組み合わせか `bind+random` で、`binds` に無い）。
    Off,
}

pub(super) fn gate(anim: &LoopAnimation, gates: &SlotGates<'_>) -> Gate {
    if !anim.may_start(gates) {
        return Gate::Off;
    }
    match anim.trigger {
        LoopTrigger::Random { k } => Gate::Lottery(k),
        LoopTrigger::BindRandom { k } if gates.binds.contains(anim.gate) => Gate::Lottery(k),
        LoopTrigger::BindRandom { .. } => Gate::Off,
        LoopTrigger::Always { laps, .. } => Gate::Always { laps },
        LoopTrigger::Runonce
        | LoopTrigger::Periodic { .. }
        | LoopTrigger::Talk { .. }
        | LoopTrigger::CallOnly => Gate::Trigger,
    }
}

/// 絵を置き続けてよいか（1 回の形の hover は名前を見ない。`bind+random` は `binds` に在るときだけ）。
pub(super) fn kept(anim: &LoopAnimation, gates: &SlotGates<'_>) -> bool {
    anim.may_continue(gates)
        && !matches!(anim.trigger, LoopTrigger::BindRandom { .. } if !gates.binds.contains(anim.gate))
}

/// 部品 `part` の animation のうち `undressed` が真のものの時計を時刻 `at` で捨てる（`history` に足し、
/// `logged` が真の animation は記録を残す）。
pub(super) fn drop_undressed(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    anims: &[LoopAnimation],
    (scope, part): (&ActorKey, PartKey),
    (at, logged): (TimePoint, &dyn Fn(&LoopAnimation) -> bool),
    history: &mut CellHistory,
    undressed: impl Fn(&LoopAnimation) -> bool,
) {
    for anim in anims.iter().filter(|a| undressed(a)) {
        if let Some(prior) = clocks.remove(&(part, anim.id)) {
            let always = matches!(anim.trigger, LoopTrigger::Always { .. });
            push_part(history, (part, anim.id), always, Some(prior), at);
            if logged(anim) {
                log_undressed(scope, part, anim.id);
            }
        }
    }
}

/// 着せ替えから外れた再生の時計を捨てた記録。
fn log_undressed(scope: &ActorKey, part: PartKey, animation_id: u32) {
    tracing::info!(
        scope = scope.as_str(),
        part = %Label(part),
        animation_id,
        "seriko: part bind から外れた ID の再生を停止（保持コマ除去・要件 5.12）"
    );
}

impl PartClocks {
    /// 新しく有効になった着せ替えの鍵 `fresh` の、着せ替えが要る animation の時計・止めた `always` の印・
    /// 引き金の印と周を、見えていない部品の分も捨てる（次に見えた評価が頭から始める）。
    pub(crate) fn forget_dressed(
        &mut self,
        (scope, slot): &(ActorKey, Slot),
        table: &AnimationTable,
        fresh: &[u32],
    ) {
        let Some(container) = self.clocks.get_mut(scope).and_then(|c| c.get_mut(slot)) else {
            return;
        };
        let renewed = |(part, id): ClockKey| {
            table
                .part_animations(part)
                .iter()
                .any(|a| a.id == id && a.needs_bind && fresh.contains(&a.gate))
        };
        container.clocks.retain(|&key, clock| {
            let renewed = renewed(key);
            if renewed && matches!(clock, PartAnim::Playing { .. }) {
                log_undressed(scope, key.0, key.1);
            }
            !renewed
        });
        container.stopped.retain(|&key| !renewed(key));
        for (&part, state) in &mut container.armed {
            for anim in table.part_animations(part) {
                if renewed((part, anim.id)) {
                    state.forget(anim.id);
                }
            }
        }
    }

    /// 窓が新しく乗った名前 `region` に結び付いた animation の引き金の印と止めた `always` の印を、見えていない
    /// 部品の分も捨てる。時刻 `at` に再生中の 1 回の形は捨てない。
    pub(crate) fn forget_hovered(
        &mut self,
        (scope, slot): &(ActorKey, Slot),
        table: &AnimationTable,
        region: &str,
        at: TimePoint,
    ) {
        let Some(Container {
            clocks,
            armed,
            stopped,
            ..
        }) = self.clocks.get_mut(scope).and_then(|c| c.get_mut(slot))
        else {
            return;
        };
        let renewed = |(part, id): ClockKey| {
            let Some(anim) = (table.part_animations(part).iter())
                .find(|a| a.id == id && a.hover.as_deref() == Some(region))
            else {
                return false;
            };
            let playing = anim.trigger == LoopTrigger::Runonce
                && matches!(clocks.get(&(part, id)), Some(&PartAnim::Playing { started_at, pace, .. })
                if matches!(
                    frame_at(&anim.frames, &pace, elapsed_since(at, started_at)),
                    FrameStatus::Pending | FrameStatus::Active(_)
                ));
            !playing
        };
        stopped.retain(|&key| !renewed(key));
        for (&part, state) in armed.iter_mut() {
            for anim in table.part_animations(part) {
                if renewed((part, anim.id)) {
                    state.forget(anim.id);
                }
            }
        }
    }
}

/// 一時的な時計のうち 3 語の時計も捨てるか。
#[derive(Clone, Copy)]
pub(super) enum Transient {
    /// 3 語も捨てる（再生中の 3 語は理由つきで停止を記録する）。
    All(StopCause),
    /// 3 語は残す（窓の閉じ・新しい出番）。
    KeepWords,
}

/// 再生中の時計を animation ごとに「表の差し替えで捨てた」と記録する。
pub(super) fn log_replaced(
    container: &Container,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
) {
    for (&(part, id), clock) in &container.clocks {
        if let PartAnim::Playing { .. } = clock
            && let Some(anim) = table.part_animations(part).iter().find(|a| a.id == id)
        {
            log_part_stop(
                StopCause::TableReplaced,
                scope,
                slot,
                part,
                id,
                &anim.trigger,
            );
        }
    }
}

/// 入れ物 1 つの「見えなくなったら捨てる時計」（回数つきの `always`・3 語・取り込んだ絵の子）のうち、
/// `drop(部品)` が真のものを捨てる（`which` が `KeepWords` なら 3 語は残す）。抽選の時計と、取り込んだ
/// 絵の子でない終わりなしの `always` の時計は残す。`record` が在れば捨てた時計をその時刻で控えに足す。
pub(super) fn drop_transient_where(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
    which: Transient,
    drop: impl Fn(PartKey) -> bool,
    mut record: Option<(&mut CellHistory, TimePoint)>,
) {
    let keep = |(part, id): ClockKey, clock: &PartAnim| {
        if !drop(part) {
            return true;
        }
        // 子は終わりなしの `always` でも捨てる種類なので、回数の有無の分岐より前で決める。
        if let PartKey::Import(_) = part {
            tracing::debug!(
                scope = scope.as_str(),
                slot = ?slot,
                part = %Label(part),
                animation_id = id,
                "seriko: part 着せ替えの取り込んだ絵の時計を捨てた"
            );
            return false;
        }
        let Some(anim) = table.part_animations(part).iter().find(|a| a.id == id) else {
            return true;
        };
        if matches!(anim.trigger, LoopTrigger::Always { laps: Some(_), .. }) {
            tracing::debug!(
                scope = scope.as_str(),
                slot = ?slot,
                part = %Label(part),
                animation_id = id,
                "seriko: part 回数つきの時計を捨てた"
            );
        } else if anim.has_word() {
            let Transient::All(cause) = which else {
                return true;
            };
            if let PartAnim::Playing { .. } = clock {
                log_part_stop(cause, scope, slot, part, id, &anim.trigger);
                return false;
            }
            tracing::debug!(
                scope = scope.as_str(),
                slot = ?slot,
                part = %Label(part),
                animation_id = id,
                "seriko: part 引き金の時計を捨てた"
            );
        } else {
            return true;
        }
        false
    };
    clocks.retain(|&key, clock| {
        let kept = keep(key, clock);
        if !kept && let Some((history, at)) = record.as_mut() {
            let anim = table.part_animations(key.0).iter().find(|a| a.id == key.1);
            let always = anim.is_none_or(|a| matches!(a.trigger, LoopTrigger::Always { .. }));
            push_part(history, key, always, Some(*clock), *at);
        }
        kept
    });
}

/// 回数つきの時計・3 語の時計・取り込んだ絵の子の時計のうち、今の絵（走査の答えの見える部品・見える子）に
/// 見えていないものを捨てる（次に見えたら頭から）。見えなくなった部品の引き金の状態も捨てる
/// （再び見せたコマが始まった時刻が新しい起点）。
pub(super) fn drop_unseen_transient(
    container: &mut Container,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
    walk: &WalkScratch,
    fired: &BTreeSet<ClockKey>,
) {
    let seen = |part: PartKey| match part {
        PartKey::Surface(id) => walk.visible.binary_search(&id).is_ok(),
        PartKey::Film(film) => walk.films.binary_search(&film).is_ok(),
        PartKey::Import(key) => walk.imports.binary_search(&key).is_ok(),
    };
    // 走査では評価した部品が見える部品なので、ここを通るのは走査の形が崩れたときだけ。
    // 記録はこの 1 行だけ（下の捨て方の停止の記録を重ねない）。
    for &(part, id) in fired {
        if !seen(part)
            && container.clocks.contains_key(&(part, id))
            && let Some(anim) = table.part_animations(part).iter().find(|a| a.id == id)
        {
            log_part_unshown(scope, slot, part, id, &anim.trigger);
            container.clocks.remove(&(part, id));
        }
    }
    drop_transient_where(
        &mut container.clocks,
        table,
        scope,
        slot,
        Transient::All(StopCause::Unseen),
        |part| !seen(part),
        None,
    );
    container.armed.retain(|&part, _| seen(part));
}

/// 窓が閉じた: 回数つきの時計と取り込んだ絵の子の時計を全部捨て、引き金の状態を隠す（閉じている間は
/// 回数つきの時計が無く、欄は経過 0 へ戻る）。3 語の時計は残して開始からの経過で進める（一番上と同じ）。
/// 3 語は閉じている間は鳴らず、開いた時刻が `periodic` の新しい起点になる。`runonce` の 1 回は使い済みのまま。
/// `record` が在れば捨てた時計をその時刻で控えに足す。
pub(super) fn close(
    container: &mut Container,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
    record: Option<(&mut CellHistory, TimePoint)>,
) {
    drop_transient_where(
        &mut container.clocks,
        table,
        scope,
        slot,
        Transient::KeepWords,
        |_| true,
        record,
    );
    container.armed.values_mut().for_each(Armed::hide);
}
