//! 起動時の連鎖の確定の見送りを席ごとに数え、有界の待ちを超えたら一度だけ診断を出す。

use areka_placement::chain_finalize::{ChainDeferReason, ChainFinalizeStall, note_chain_deferral};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_state_or_default;
use bevy_ecs::world::World;
use tracing::warn;
use wintf::ecs::world::TickWaker;

/// 見送りを 1 フレームぶん記録し、有界の待ちを超えていれば**一度だけ**診断を出す。
///
/// 呼び手（[`super::finalize_chain_once_with`]）は **areka 自身の理由**だけを渡す。ゴースト待ち
/// （窓が無い・スコープが無い・まだ一度も表示されていない）はここへ来ないので、数は「areka 自身の理由で
/// 見送った巡の数」になる。
///
/// 正常な起動ではログを 1 行も増やさない（確定は閾値の遥か手前で起きる）。報告後は数えも報せも
/// しないため、停滞し続けても出力は 1 行のまま。
pub(super) fn defer_chain_finalize(world: &mut World, seat: GhostSeatId, reason: ChainDeferReason) {
    let ghost = seat_ghost_name(world, seat).to_owned();
    let Some(mut stall) = seat_state_or_default::<ChainFinalizeStall>(world, seat) else {
        return;
    };
    let report = note_chain_deferral(&mut stall);
    // 解ける契機（tick の中で作った窓・ほかの席の窓）には旗が無いことがあるので、報告までの
    // 有界の間だけ毎フレーム見直す。報告の後はほかの旗と心拍に任せる。
    if !stall.reported {
        TickWaker::new().wake();
    }
    if !report {
        return;
    }
    let deferrals = stall.deferrals;
    warn!(
        seat = %seat,
        ghost,
        deferrals,
        // 構造化フィールドの `scope` は grep 用（本文の Display は人が読む側）。
        scope = ?reason.scope(),
        reason = %reason,
        "chain_finalize: 初期配置の確定が続けて見送られている（隣接が崩れたままの可能性・areka-P0-scope-chain-gap 7.1/6.5）"
    );
}
