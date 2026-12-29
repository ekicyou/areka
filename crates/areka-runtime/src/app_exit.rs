//! areka の終了の統合操作。
//!
//! 「終了のために全窓を閉じる」と「終了を指示する」を [`quit_app`] 1 つの操作にまとめ、
//! 片方だけを呼べない形にする。全窓を閉じる部品 [`despawn_app_windows`] は私有で、
//! モジュールの外からは単独で呼べない。起こし直しのために閉じるだけの
//! [`close_windows_for_restart`] は同じ部品を使うが、証 [`WindowsClosed`] の消費先が
//! areka-session の `ghost_session::reopen_ghost_windows` だけなので、終了の代わりには使えない。
//!
//! 出所 [`ExitOrigin`] は記録の語彙であり、受け手は出所で分岐しない。

use areka_interface::exit::{ExitOrigin, FirstExit};
use bevy_ecs::prelude::*;
use wintf::AppExit;
use wintf::ecs::window::ZOrderChainPlan;

use areka_placement::balloon_lock::BalloonLockLedger;
use areka_placement::chain_finalize::{ChainFinalizeStall, ChainFinalized};
use areka_placement::chain_realign::ChainRealignPending;
use areka_placement::diag::DESPAWNED_SKIP_TAG;
use areka_placement::follow::CharDragSession;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex};
use areka_placement::seat_windows::{advance_seat_windows_epoch, remove_seat_state};
use areka_placement::spawn::{GhostWindowMarker, GhostWindows};
use areka_placement::sticky_group_ledger::StickyGroupLedger;
use areka_placement::zorder_chain_compose::publish_chain_plan;

use crate::frame::ZOrderAbsentReports;

/// 記録の出所（実機の走りの道具がこの名前で行を引く）。
const LOG_TARGET: &str = "areka_session::app_exit";

/// 全部の席の窓を閉じ、全部の席の閉じた回数を進め、重なりの鎖の受け口を外して、終了を指示する。戻り値は標的として拾った窓の数。
///
/// 閉じた数が 0 でも指示する（分岐を置かない）。出所と閉じた数は `info` で残す。
/// 最初の出所は受け口の有無に依らず [`FirstExit`] に残す（2 度目は `debug` で流すだけ）。
/// 受け口 [`AppExit`] が World に無いとき（本番では `WinApp` が必ず挿すので配線の誤り）は
/// `error!` を残して戻る——窓は閉じたが終了は指示できない。
pub fn quit_app(world: &mut World, origin: ExitOrigin) -> usize {
    for seat in areka_placement::seat::seats_in_map::<crate::frame::RuntimeWiring>(world) {
        crate::frame::log_stay_on_top_discard(world, seat, crate::frame::DiscardReason::Exit);
    }
    let closed = despawn_app_windows(world);
    world.remove_resource::<ZOrderChainPlan>();
    if world.contains_resource::<FirstExit>() {
        tracing::debug!(
            target: LOG_TARGET,
            event = "app_exit_again",
            origin = ?origin,
            "[quit_app] 終了は指示済み——最初の出所を残し、この出所は記録だけ"
        );
    } else {
        world.insert_resource(FirstExit(origin.clone()));
    }
    let Some(exit) = world.get_non_send::<AppExit>() else {
        tracing::error!(
            target: LOG_TARGET,
            event = "app_exit_unwired",
            origin = ?origin,
            closed,
            "[quit_app] 終了の受け口が World に無い——窓は閉じたが終了を指示できない"
        );
        return closed;
    };
    tracing::info!(
        target: LOG_TARGET,
        event = "app_exit",
        origin = ?origin,
        closed,
        "[quit_app] 全窓を閉じ、終了を指示した"
    );
    exit.request_exit();
    closed
}

/// 起こし直しのために席の窓を閉じた証。
///
/// 作れるのは [`close_windows_for_restart`] だけ（欄は私有）。消費先は
/// areka-session の `ghost_session::reopen_ghost_windows` の 1 つに限る（値渡し・`Clone` なし＝1 回しか消費できない）。
/// 呼んで捨てる使い方（`quit_app` の代わりに閉じて終わる）は `#[must_use]` の警告で露わになる。
#[must_use = "閉じた窓は起こし直しへ続けること（reopen_ghost_windows へ渡す）"]
pub struct WindowsClosed {
    pub seat: GhostSeatId,
    closed: usize,
}

impl WindowsClosed {
    /// 閉じた窓の枚数（標的として拾った件数・[`despawn_app_windows`] の戻り値）。
    pub fn closed(&self) -> usize {
        self.closed
    }
}

/// 席の窓を閉じ、席の entity から窓の側の状態を外す（席の結線と席そのものは残す）。終了は指示しない。
///
/// 窓を消す手順は [`quit_app`] と同じ私有部品 [`despawn_windows`]。ほかの席の窓・状態・閉じた回数には触れない。
/// [`AppExit`] には触れない（呼ぶ前後で `is_requested()` は変わらない）。記録は終了の
/// `app_exit` とは別の語彙 `windows_closed_for_restart`。
/// 終了経路（`quit_app`・停止通知からの終了・OS の閉鎖要求・強制退避・smoke）からは呼ばない。
///
/// # 窓の一式に属する資源を外す
///
/// 次の窓の一式が初回の起動と同じ手順で整うよう、窓の一式ごとに立つ状態（席の entity の Component と
/// World の資源）を窓と一緒に外す。窓の一式に属する状態の洗い出しは次のとおり。
///
/// 外すもの（窓の一式に属する・`ZOrderChainPlan` の席の鍵と `CharDragSession` のほかは閉じる席の entity から）:
/// - [`GhostWindows`](areka_placement::spawn::GhostWindows): 窓の束。消した窓の `Entity` を装着の相のゲートに見せない。
/// - `ChainFinalized`（初期配置の確定の印）: 残すと次の一式で確定（連鎖の解き直し）が一度も
///   走らず、2 人目のキャラが初回の位置へ寄らない（実機の欠陥）。
/// - `ChainFinalizeStall`（確定の見送りの回数）: 残すと前の一式の見送りを引き継ぎ、次の一式の
///   待ちの途中で上限の警告が出る。
/// - `ChainRealignPending`（拡大率の遷移後の解き直しの待ち）: 消した窓の遷移の待ちであり、
///   次の一式では確定が済むまで武装しない。
/// - `ZOrderChainPlan`（重なりの鎖の受け口）の閉じる席の鍵: 消した窓の `Entity` を並べた鎖。
///   受け口とほかの席の鍵は残す（受け口を外すのは全部の席を閉じる [`quit_app`] だけ）。
/// - `ZOrderAbsentReports`（窓の無かった宣言要素の報告の控え）: 残すと次の一式で同じ不在が
///   報告されない。
/// - `StickyGroupLedger`（窓の組の帳簿）・`CharDragSession`（ドラッグの控え・閉じる席のドラッグのときだけ）:
///   台本の組と消した窓の `Entity` を次の一式へ持ち越さない。SHIORI だけの読み直しはここを通らないので残る。
/// - `BalloonLockLedger`（バルーンの動かせない指定の帳簿）: descript の段も台本の lock も次の一式へ
///   持ち越さない。SHIORI だけの読み直しはここを通らないので残る。
///
/// 外さないもの（プロセスに属する・または起こすたびに差し替わる）:
/// - 席の閉じた回数（`SeatWindowsEpoch`）: 投函済みの古い窓を作らない照合に使うので、進めて残す。
/// - `FirstExit`・`SessionEnded`: 終了の記録。`BootContext`・`GhostSeats`・`SwitchInFlight`・
///   `GhostBootInputsSource`・`AppExit`・`Schedules`・描画の装置（`GraphicsCore` ほか）・
///   `ZOrderPairStrategy`（系の登録と一緒にプロセスに 1 回）も同じ。
/// - `MonitorSnapshot`・`MonitorDpiTable`: 画面の表（席をまたいで 1 つ）。毎フレーム同期し、窓を開く閉包は無いときだけ据える。
/// - ゴーストごとの結線（`RuntimeWiring`・`ChangeRx`・`MouseWiring`・
///   `BalloonWiring`・メニュー・記憶の結線など）: 起こすたびに `insert_non_send` で差し替わる。
/// - 環境変数の読み取りの控え（`OnceLock`）と系の `Local`: 窓の一式に依らない。
pub fn close_windows_for_restart(world: &mut World, seat: GhostSeatId) -> WindowsClosed {
    let drags_this_seat = world
        .get_resource::<CharDragSession>()
        .is_some_and(|drag| drag.seat() == Some(seat));
    let closed = despawn_seat_windows(world, seat);
    remove_seat_state::<(
        GhostWindows,
        ChainFinalized,
        ChainFinalizeStall,
        ChainRealignPending,
        ZOrderAbsentReports,
        StickyGroupLedger,
        BalloonLockLedger,
    )>(world, seat);
    publish_chain_plan(world, seat, None);
    if drags_this_seat {
        world.remove_resource::<CharDragSession>();
    }
    tracing::info!(
        target: LOG_TARGET,
        event = "windows_closed_for_restart",
        seat = %seat,
        closed,
        "[close_windows_for_restart] 起こし直しのために席の窓を閉じた（終了は指示しない）"
    );
    WindowsClosed { seat, closed }
}

/// 全部の席の窓（`GhostWindowMarker`）を despawn し、全部の席の閉じた回数を進める私有部品。
/// 戻り値は標的として拾った件数（標的なしは 0・no-op 安全）。bare `World` だけで動く。
///
/// # 存在確認
///
/// query で集めた標的は**ループ実行中に**破棄済みへ変わり得る——bevy の連鎖 despawn
/// （`Children` は `LINKED_SPAWN` の関係対象＝親の despawn が子孫へ再帰する）を先行の
/// 1 体が引き起こせば、後続のイテレーションは既に無効な `Entity` を叩き、`World::despawn`
/// は `log` の `warn!`（`Could not despawn entity: …`）を出す。これは終了処理の正常系で
/// あり、警告として残すと良性ノイズが本物の異常を埋める。ゆえに entity 不在の標的は
/// [`DESPAWNED_SKIP_TAG`] の `debug!` で打ち切り、**残りの標的は処理し切る**。
///
/// 戻り値の意味は「標的として拾った件数」——連鎖で消えた標的も掃除後には存在しないため、
/// 「消えた窓の数」と一致する。
fn despawn_app_windows(world: &mut World) -> usize {
    let targets: Vec<Entity> = world
        .query_filtered::<Entity, With<GhostWindowMarker>>()
        .iter(world)
        .collect();
    let seats: Vec<GhostSeatId> = world
        .get_resource::<GhostSeatIndex>()
        .map(|index| index.in_boot_order().collect())
        .unwrap_or_default();
    for seat in seats {
        advance_seat_windows_epoch(world, seat);
    }
    despawn_windows(world, targets)
}

/// 席の窓を despawn し、席の閉じた回数を進める。
fn despawn_seat_windows(world: &mut World, seat: GhostSeatId) -> usize {
    let targets =
        areka_placement::seat_windows::seat_window_entities::<GhostWindowMarker>(world, seat);
    advance_seat_windows_epoch(world, seat);
    despawn_windows(world, targets)
}

fn despawn_windows(world: &mut World, targets: Vec<Entity>) -> usize {
    let count = targets.len();
    for e in targets {
        if world.get_entity(e).is_err() {
            tracing::debug!(
                target: LOG_TARGET,
                entity = ?e,
                "{} [quit_app] 全窓の破棄: 標的 entity は既に破棄済み（despawn・連鎖破棄）→ \
                 正常系として打ち切り（残りの標的は継続）",
                DESPAWNED_SKIP_TAG
            );
            continue;
        }
        world.despawn(e);
    }
    count
}

#[cfg(test)]
#[path = "app_exit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "app_exit_seat_tests.rs"]
mod seat_tests;
