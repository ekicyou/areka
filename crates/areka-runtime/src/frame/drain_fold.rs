//! 表示の指令の畳み（受け口から取り出し、画面に載らない途中の面の指定を落とす）。

use areka_actor::RetainedReceiver;
use areka_emo_present::{PresentCommand, TargetId};
use tracing::{trace, warn};
use wintf::ecs::world::TickWaker;

#[cfg(doc)]
use super::drain_resnap::run_drain_phase;

/// [`drain_present_commands`] がフレームをまたいで使い回す入れ物（戻る時に中身を持つのは `reappeared` だけ）。
#[derive(Default)]
pub(super) struct DrainFold {
    pub(super) received: Vec<PresentCommand>,
    pub(super) kept: Vec<PresentCommand>,
    pub(super) shown_later: Vec<TargetId>,
    /// 後ろから見る途中の、対象と最後の `ShowSurface` の番号。
    pub(super) last_shown: Vec<(TargetId, u32)>,
    /// 最後に取り出した列の中で出直した対象（次の取り出しの頭で空にする）。
    pub(super) reappeared: Vec<TargetId>,
}

/// 1 フレームの drain が受信端から取り出す指令の上限（送り手が受け手より速いときもフレームを終わらせる）。
///
/// 普段は届くのが 1 フレームに数件（動く絵で 1 target あたり毎秒十数件）なので当たらない。
pub(super) const MAX_DRAIN_PER_FRAME: usize = 1024;

/// [`run_drain_phase`] の本体（適用を閉包で受ける形・GPU 無しの檻へ入れるためのシーム）。
///
/// 1. 届いている指令を**適用より先に**上限 [`MAX_DRAIN_PER_FRAME`] まで集める。取り出しながら
///    適用すると、送り手（seriko）が送り続けるあいだ尽きず、適用 1 回が送りの間隔より重いと
///    フレームが終わらない（過去に実機で固まった）。上限を超えた分は捨てずにチャネルに残り、
///    次のフレームが到着順に取り出す（当たったら `warn!`）。
/// 2. 同じ target へ続く `reply` の無い `ShowSurface` は、後ろに同じ target の `ShowSurface` が
///    あれば画面に載らないので最後の 1 件だけ適用する（今のコマを出す）。`ShowSurface` 以外の指令は
///    区切りで、それをまたいで畳まない。`reply` 付きの指令は畳まない。
/// 3. 畳む前の列で、最後の `ShowSurface` より前に違う番号の `ShowSurface` か `Hide` が在る target を
///    `fold.reappeared` に控える（畳んだ後の列からは、出直したことが分からない）。
pub(super) fn drain_present_commands(
    rx: &RetainedReceiver<PresentCommand>,
    fold: &mut DrainFold,
    mut apply: impl FnMut(PresentCommand),
) {
    let DrainFold {
        received,
        kept,
        shown_later,
        last_shown,
        reappeared,
    } = fold;
    reappeared.clear();
    last_shown.clear();
    received.extend(std::iter::from_fn(|| rx.try_recv().ok()).take(MAX_DRAIN_PER_FRAME));
    if received.len() == MAX_DRAIN_PER_FRAME {
        warn!(
            cap = MAX_DRAIN_PER_FRAME,
            "drain: 1 フレームに取り出す上限に達した（残りがあれば次のフレームで到着順に適用する）"
        );
        TickWaker::new().wake();
    }
    // 後ろから見て、区切りまでのあいだに後の ShowSurface を持つ target を控える。
    shown_later.clear();
    let mut superseded = 0usize;
    for cmd in received.drain(..).rev() {
        note_reappeared(&cmd, last_shown, reappeared);
        if let PresentCommand::ShowSurface { target, reply, .. } = &cmd {
            if shown_later.contains(target) {
                if reply.is_none() {
                    superseded += 1;
                    continue;
                }
            } else {
                shown_later.push(*target);
            }
        } else {
            shown_later.clear();
        }
        kept.push(cmd);
    }
    if superseded > 0 {
        trace!(
            superseded,
            "drain: 同じ target へ続く ShowSurface を最後の 1 件に畳んだ（途中のコマは画面に載らない）"
        );
    }
    for cmd in kept.drain(..).rev() {
        apply(cmd);
    }
}

/// 列を後ろから見る途中の 1 件で、対象が出直したかを控える。
fn note_reappeared(
    cmd: &PresentCommand,
    last_shown: &mut Vec<(TargetId, u32)>,
    reappeared: &mut Vec<TargetId>,
) {
    let (target, shown) = match cmd {
        PresentCommand::ShowSurface {
            target, surface_id, ..
        } => (*target, Some(*surface_id)),
        PresentCommand::Hide { target, .. } => (*target, None),
        _ => return,
    };
    match (last_shown.iter().find(|(t, _)| *t == target), shown) {
        (Some(&(_, last)), _) if shown != Some(last) && !reappeared.contains(&target) => {
            reappeared.push(target);
        }
        (None, Some(surface_id)) => last_shown.push((target, surface_id)),
        _ => {}
    }
}

#[cfg(test)]
#[path = "drain_fold_tests.rs"]
mod tests;
