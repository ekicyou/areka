//! areka の終了の統合操作。
//!
//! 「終了のために全窓を閉じる」と「終了を指示する」を [`quit_app`] 1 つの操作にまとめ、
//! 片方だけを呼べない形にする。全窓を閉じる部品 [`despawn_app_windows`] は私有で、
//! クレート内のどこからも単独では呼べない。起こし直しのために閉じるだけの
//! [`close_windows_for_restart`] は同じ部品を使うが、証 [`WindowsClosed`] の消費先が
//! `ghost_session::reopen_ghost_windows` だけなので、終了の代わりには使えない。
//!
//! 出所 [`ExitOrigin`] は記録の語彙であり、受け手は出所で分岐しない。

use areka_kanade::{KanadeStopCause, ShioriFault};
use areka_sylphya::PersistFailure;
use bevy_ecs::prelude::*;
use wintf::AppExit;
use wintf::ecs::WindowHandle;
use wintf::ecs::window::{OnCloseRequest, OnSessionEnd, ZOrderChainPlan};

use areka_input::MouseWiring;
use areka_placement::balloon_lock::BalloonLockLedger;
use areka_placement::chain_finalize::{ChainFinalizeStall, ChainFinalized};
use areka_placement::chain_realign::ChainRealignPending;
use areka_placement::diag::DESPAWNED_SKIP_TAG;
use areka_placement::follow::CharDragSession;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, in_seat_map};
use areka_placement::seat_windows::{advance_seat_windows_epoch, remove_seat_state};
use areka_placement::spawn::{
    BalloonWindowMarker, CharWindowMarker, GhostWindowMarker, GhostWindows,
};
use areka_placement::sticky_group_ledger::StickyGroupLedger;
use areka_placement::zorder_chain_compose::publish_chain_plan;
use areka_runtime::frame::ZOrderAbsentReports;

/// どの終了操作から来たか（記録の語彙・受け手は分岐しない）。
///
/// `Debug` 出力がそのまま実機ログの検索語になる（`origin=KanadeStopped(Quit)` のように
/// `ghost_quit` の `cause` と同じ語に揃う）。Fault は種類と理由（`String`）を運ぶので `Copy` ではない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitOrigin {
    /// kanade の終了系列の完了（メニューの終了・別れの台詞のあと・中断のあと）。
    KanadeStopped(KanadeStopCause),
    /// 強制退避（Ctrl+Shift+左ダブルクリック）。
    Escape,
    /// smoke の自動終了（`AREKA_APP_SMOKE_EXIT_MS`）。
    Smoke,
    /// kanade 未結線の起動でのゴースト窓への OS の閉鎖要求
    /// （結線済みならゴースト窓の閉鎖要求は `KanadeStopped` 経由で来る）。
    /// 生きた kanade の無い席を閉じて終えたときもこの出所を使う。
    OsClose,
    /// ゴーストの切替の途中で既定ゴーストへ戻せなかった（失敗の中身つき）。
    /// 告知の場面は kanade の停止の Fault と同じ（新しい場面は作らない）。
    GhostFallbackFailed(ShioriFault),
    /// OS のセッションの終了（シャットダウン・再起動・ログオフ＝`WM_ENDSESSION` の wParam が真）。
    /// 窓の手続きの中で後始末まで済ませる（`session_end::on_os_session_end`）。失敗の中身は無い。
    SessionEnd,
    /// 記憶を書けなかった（最初の失敗の中身つき）。
    /// 降ろす手順は正規の道を通るので、印の判定では「きれいな終わり」の群に入る。
    MemoryWriteFailed(PersistFailure),
}

/// 最初に終了を指示した出所（World に 1 つ・書き込みは 1 度）。
///
/// [`quit_app`] が無ければ挿し、2 度目以降は上書きせず `debug!(event="app_exit_again")` で流す
/// （[`AppExit::request_exit`] の「最初が勝つ」と同じ規則）。`run()` の後で `main` が読み、
/// [`fault_of`]・[`write_failure_of`] で告知と終了コードを決める。
#[derive(Resource)]
pub struct FirstExit(pub ExitOrigin);

/// SHIORI の失敗の告知を出すか・その失敗の中身。
///
/// 失敗の中身を返すのは「kanade の停止で原因が Fault」と「既定ゴーストへ戻せなかった」だけ
/// （告知の場面はどちらも SHIORI の失敗）。他の停止原因・強制退避・smoke の
/// 自動終了・OS の閉鎖要求・OS のセッションの終了は `None`（告知なし・終了コード 0）。
/// 記憶を書けなかった出所もここでは `None` で、告知と終了コードは [`write_failure_of`] が決める。
pub fn fault_of(origin: &ExitOrigin) -> Option<&ShioriFault> {
    match origin {
        ExitOrigin::KanadeStopped(KanadeStopCause::Fault(f))
        | ExitOrigin::GhostFallbackFailed(f) => Some(f),
        ExitOrigin::KanadeStopped(
            KanadeStopCause::Quit
            | KanadeStopCause::Forced
            | KanadeStopCause::CloseSilent
            | KanadeStopCause::DeadlineExceeded,
        )
        | ExitOrigin::Escape
        | ExitOrigin::Smoke
        | ExitOrigin::OsClose
        | ExitOrigin::SessionEnd
        | ExitOrigin::MemoryWriteFailed(_) => None,
    }
}

/// 出所が記憶の書き込みの失敗なら中身（網羅の match）。
/// `main` は [`fault_of`] が無くこれが在れば「記憶を書けない」の告知を組み、終了コードを 1 にする。
pub fn write_failure_of(origin: &ExitOrigin) -> Option<&PersistFailure> {
    match origin {
        ExitOrigin::MemoryWriteFailed(f) => Some(f),
        ExitOrigin::KanadeStopped(_)
        | ExitOrigin::Escape
        | ExitOrigin::Smoke
        | ExitOrigin::OsClose
        | ExitOrigin::GhostFallbackFailed(_)
        | ExitOrigin::SessionEnd => None,
    }
}

/// 全部の席の窓を閉じ、全部の席の閉じた回数を進め、重なりの鎖の受け口を外して、終了を指示する。戻り値は標的として拾った窓の数。
///
/// 閉じた数が 0 でも指示する（分岐を置かない）。出所と閉じた数は `info` で残す。
/// 最初の出所は受け口の有無に依らず [`FirstExit`] に残す（2 度目は `debug` で流すだけ）。
/// 受け口 [`AppExit`] が World に無いとき（本番では `WinApp` が必ず挿すので配線の誤り）は
/// `error!` を残して戻る——窓は閉じたが終了は指示できない。
pub fn quit_app(world: &mut World, origin: ExitOrigin) -> usize {
    for seat in areka_placement::seat::seats_in_map::<areka_runtime::frame::RuntimeWiring>(world) {
        areka_runtime::frame::log_stay_on_top_discard(
            world,
            seat,
            areka_runtime::frame::DiscardReason::Exit,
        );
    }
    let closed = despawn_app_windows(world);
    world.remove_resource::<ZOrderChainPlan>();
    if world.contains_resource::<FirstExit>() {
        tracing::debug!(
            event = "app_exit_again",
            origin = ?origin,
            "[quit_app] 終了は指示済み——最初の出所を残し、この出所は記録だけ"
        );
    } else {
        world.insert_resource(FirstExit(origin.clone()));
    }
    let Some(exit) = world.get_non_send::<AppExit>() else {
        tracing::error!(
            event = "app_exit_unwired",
            origin = ?origin,
            closed,
            "[quit_app] 終了の受け口が World に無い——窓は閉じたが終了を指示できない"
        );
        return closed;
    };
    tracing::info!(
        event = "app_exit",
        origin = ?origin,
        closed,
        "[quit_app] 全窓を閉じ、終了を指示した"
    );
    exit.request_exit();
    closed
}

/// 入力の強制退避の口を据える（`register_systems` から窓を開く前に 1 回）。
pub(crate) fn install_input_hooks(world: &mut World) {
    world.insert_resource(areka_input::hooks::InputHooks {
        escape: |w| {
            quit_app(w, ExitOrigin::Escape);
        },
    });
}

/// 起こし直しのために席の窓を閉じた証。
///
/// 作れるのは [`close_windows_for_restart`] だけ（欄は私有）。消費先は
/// `ghost_session::reopen_ghost_windows` の 1 つに限る（値渡し・`Clone` なし＝1 回しか消費できない）。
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

/// ゴースト窓への OS の閉鎖要求（Alt＋F4・`taskkill`・「タスクの終了」）の受け手。
///
/// 窓のキャラ／バルーンの印からスコープを読み、メニューの「終了」と同じ席の止まりの判定
/// [`request_close`](crate::seat_closing::request_close) へ渡す——終了系列は増やさない。
/// **窓は消さない**: 閉じるのは終了の握手の完了を受けた判定。
/// 送り口（[`MouseWiring`]）が無い（窓は出たが kanade との結線に失敗した起動）なら、
/// 別れの台詞を流す相手がいないので `warn!` を残して結線の無い席の口
/// [`on_unwired_close`](crate::seat_closing::on_unwired_close) へ渡す（ほかに席が無ければ直ちに閉じる・
/// 標準の道具で閉じられないアプリにしない）。席の印も無い窓なら [`quit_app`] で直ちに閉じる。
pub(crate) fn on_ghost_os_close(world: &mut World, entity: Entity) {
    let scope = if let Some(m) = world.get::<CharWindowMarker>(entity) {
        m.scope
    } else if let Some(m) = world.get::<BalloonWindowMarker>(entity) {
        m.scope
    } else {
        tracing::warn!(
            event = "os_close_unknown_window",
            entity = ?entity,
            "[os_close] キャラ／バルーンの印が無い窓への閉鎖要求: 終了要求は送らない"
        );
        return;
    };
    let seat = world.get::<GhostWindowMarker>(entity).map(|m| m.seat);
    let wired = seat.is_some_and(|seat| in_seat_map::<MouseWiring>(world, seat).is_some());
    let (Some(seat), true) = (seat, wired) else {
        tracing::warn!(
            event = "os_close_no_mouse_wiring",
            scope,
            seat = ?seat,
            entity = ?entity,
            "[os_close] MouseWiring が無い（kanade 未結線）: 別れの台詞なしでその席を閉じる"
        );
        match seat {
            Some(seat) => crate::seat_closing::on_unwired_close(world, seat, scope as u32),
            None => {
                quit_app(world, ExitOrigin::OsClose);
            }
        }
        return;
    };
    tracing::info!(
        event = "os_close_request",
        scope,
        kind = "ghost",
        seat = %seat,
        "[os_close] OS の閉鎖要求をメニューの「終了」と同じ終了の指示として判定へ渡す"
    );
    crate::seat_closing::request_close(world, seat, scope as u32);
}

/// タスクバー用の窓への OS の閉鎖要求（「ウィンドウを閉じる」・`taskkill`・「タスクの終了」）の受け手。
///
/// 席の表の先頭（[`lead_seat`](crate::ghost_seats_shutdown::lead_seat)）をスコープ 0 で
/// [`request_close_all`](crate::seat_closing::request_close_all) へ渡し、全部の席を別れの台詞つきで閉じる。
/// 席が 1 つも無ければ [`quit_app`] で直ちに閉じる。**窓は消さない**。
pub fn on_taskbar_close(world: &mut World, _entity: Entity) {
    let Some(seat) = crate::ghost_seats_shutdown::lead_seat(world) else {
        tracing::info!(
            event = "os_close_request",
            kind = "taskbar",
            "[os_close] タスクバーからの閉鎖要求: 席が無いので直ちに閉じる"
        );
        quit_app(world, ExitOrigin::OsClose);
        return;
    };
    tracing::info!(
        event = "os_close_request",
        kind = "taskbar",
        seat = %seat,
        "[os_close] タスクバーからの閉鎖要求を「すべて終了」として判定へ渡す"
    );
    crate::seat_closing::request_close_all(world, seat, 0);
}

/// HWND が付いた瞬間のゴースト窓へ [`on_ghost_os_close`] と、OS のセッションの終了の受け手
/// `session_end::on_os_session_end` を差す system。
///
/// `register_ghost_windows_click_through` と同じ `Added<WindowHandle>` の捉え方で、同じ
/// `FrameFinalize` 段に登録する。`placement` は `areka-session` に依存できない（依存の向きは
/// `areka-session` → `areka-placement`）ため、差し込みは `placement` の外のここで行う。
pub(crate) fn attach_os_close_request(
    mut commands: Commands,
    new_windows: Query<Entity, (With<GhostWindowMarker>, Added<WindowHandle>)>,
) {
    for e in &new_windows {
        commands.entity(e).insert((
            OnCloseRequest(on_ghost_os_close),
            OnSessionEnd(crate::session_end::on_os_session_end),
        ));
    }
}

#[cfg(test)]
#[path = "app_exit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "app_exit_escape_tests.rs"]
mod escape_tests;

#[cfg(test)]
#[path = "app_exit_seat_tests.rs"]
mod seat_tests;
