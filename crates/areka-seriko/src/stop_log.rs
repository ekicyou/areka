//! 再生を止める・捨てる記録を 1 つの型で出す。

use areka_emo_compose::PartKey;
use areka_sakura::ActorKey;

use crate::parts::Label;
use crate::state::Slot;
use crate::table::LoopTrigger;

/// 止めた・捨てた理由（文言を決める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StopCause {
    /// 面の切り替え（`\s[番号]`・`\b[番号]`）。
    #[allow(dead_code)]
    SurfaceChanged,
    /// 面を隠した（`\s[-1]`・`\b[-1]`）。
    #[allow(dead_code)]
    Hidden,
    /// 窓の知らせでバルーンの面の番号が替わった。
    #[allow(dead_code)]
    StageFace,
    /// シェル・バルーンの表の差し替え。
    #[allow(dead_code)]
    TableReplaced,
    /// 表に無い animation の再生を外した（防御）。
    #[allow(dead_code)]
    NotInTable,
    /// 部品が見えなくなった。
    #[allow(dead_code)]
    Unseen,
}

fn is_quiet(trigger: &LoopTrigger) -> bool {
    matches!(
        trigger,
        LoopTrigger::Talk { .. } | LoopTrigger::Always { .. }
    )
}

/// 一番上の再生 1 本を止めた記録（`trigger` が `None` なら種類が分からない＝`info!`）。
#[allow(dead_code)]
pub(crate) fn log_top_stop(
    cause: StopCause,
    scope: &ActorKey,
    slot: Slot,
    animation_id: u32,
    trigger: Option<&LoopTrigger>,
) {
    let (quiet, text) = match cause {
        StopCause::SurfaceChanged => (true, "seriko: loop 停止（面の切り替えで捨てた）"),
        StopCause::Hidden => (true, "seriko: loop 停止（面を隠して捨てた）"),
        StopCause::StageFace => (true, "seriko: loop 停止（窓の知らせで面が替わって捨てた）"),
        StopCause::TableReplaced => (true, "seriko: loop 停止（表の差し替えで捨てた）"),
        StopCause::NotInTable => (
            false,
            "seriko: loop 停止（表に無い animation の再生を外した）",
        ),
        StopCause::Unseen => (true, "seriko: loop 停止（見えなくなって捨てた）"),
    };
    if quiet && trigger.is_some_and(is_quiet) {
        tracing::debug!(scope = scope.as_str(), slot = ?slot, animation_id, "{text}");
    } else {
        tracing::info!(scope = scope.as_str(), slot = ?slot, animation_id, "{text}");
    }
}

/// 部品の再生 1 本を止めた記録。
#[allow(dead_code)]
pub(crate) fn log_part_stop(
    cause: StopCause,
    scope: &ActorKey,
    slot: Slot,
    part: PartKey,
    animation_id: u32,
    trigger: &LoopTrigger,
) {
    let talk = matches!(trigger, LoopTrigger::Talk { .. });
    let (quiet, text) = match cause {
        StopCause::SurfaceChanged => (
            is_quiet(trigger),
            "seriko: part 停止（面の切り替えで捨てた）",
        ),
        StopCause::Hidden => (talk, "seriko: part 停止（面を隠して捨てた）"),
        StopCause::StageFace => (
            is_quiet(trigger),
            "seriko: part 停止（窓の知らせで面が替わって捨てた）",
        ),
        StopCause::TableReplaced => (
            is_quiet(trigger),
            "seriko: part 停止（表の差し替えで捨てた）",
        ),
        StopCause::NotInTable => (
            false,
            "seriko: part 停止（表に無い animation の再生を外した）",
        ),
        StopCause::Unseen => (talk, "seriko: part 停止（見えなくなって捨てた）"),
    };
    if quiet {
        tracing::debug!(scope = scope.as_str(), slot = ?slot, part = %Label(part), animation_id, "{text}");
    } else {
        tracing::info!(scope = scope.as_str(), slot = ?slot, part = %Label(part), animation_id, "{text}");
    }
}

/// 部品の 3 語の再生を、鳴らしたのと同じ評価のうちに絵に出さず捨てた記録（`talk` は `debug!`・ほかは `info!`）。
#[allow(dead_code)]
pub(crate) fn log_part_unshown(
    scope: &ActorKey,
    slot: Slot,
    part: PartKey,
    animation_id: u32,
    trigger: &LoopTrigger,
) {
    let text = "seriko: part 鳴らした再生を絵に出さずに捨てた";
    if matches!(trigger, LoopTrigger::Talk { .. }) {
        tracing::debug!(scope = scope.as_str(), slot = ?slot, part = %Label(part), animation_id, "{text}");
    } else {
        tracing::info!(scope = scope.as_str(), slot = ?slot, part = %Label(part), animation_id, "{text}");
    }
}

#[cfg(test)]
#[path = "stop_log_tests.rs"]
mod tests;
