//! 終わる相: 席の kanade の運行の通知を汲む終わる相の本体と system・その登録。

use areka_kanade::{KanadeNotice, KanadeStopped};
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Update;

use crate::app_exit::{ExitOrigin, quit_app};
use crate::ghost_session::{GhostSeats, only_seat};
use crate::ghost_switch::{self, SwitchInFlight};
use areka_runtime::frame::frame_system;

/// 終了相: 席の受信端から kanade の運行の通知を取り出して 1 件ずつ捌く。
///
/// [`ghost_quit_system`] として毎フレームの相（[`frame_system`]）より前に走る。ここで終了が
/// 指示されると全ゴースト窓はもう無く、同じ巡で続けて走る [`frame_system`] は入口の判定で
/// 相を 1 つも回さずに戻る。返り値は「停止の通知を消化したか」。
///
/// # 判断
///
/// - 席かセッションが無い（結線していない構成・切替でゴーストを降ろした間）→ 何もせず `false`。
/// - 届いた分を `try_iter` で**全件**取り出してから（受信端の借用を切ってから）届いた順に捌く:
///   - 停止: 切替の予約（[`SwitchInFlight`]）が在れば [`ghost_switch::on_ghost_stopped`] へ委ねる。
///     無ければ最初の 1 件で `info!(event = "ghost_quit")` の上で統合操作 [`quit_app`]
///     （出所 `KanadeStopped`）を呼ぶ。2 件目以降の停止と、既に窓が無い場合は `debug!` で打ち切る
///     （終了処理の正常系であって失敗ではない）。
///   - 定常到達・切替の中止: [`ghost_switch::on_notice`] へ（予約を下ろす／予約の外なら記録だけ）。
/// - 送出端が全て落ちた（`Disconnected`）→ 溜まっていた通知は上と同じに扱い、無ければ何もしない。
///   ghost boot に失敗した構成でも受信端だけは生き得るので、切断そのものは異常ではない。
///
/// 取り違えない: 受信端は起動ごとに作られ FIFO。止まった kanade は停止の後に通知を出さず、
/// 切替先は新しい受信端を持つので、取り出した列に切替先の通知は混ざらない。切替先の通知は
/// 次の呼び出しで、進んだ段（迎え入れ）の下で捌かれる。
///
/// 統合操作が全窓を閉じて終了を指示すると wintf の `run()` が戻り、`main.rs` の終了統括が走る。
/// そこは冪等である（kanade は停止済みゆえ `ForceQuit` の送出が失敗し `debug!` で流れる）。
///
/// 予約の無い停止で、原因（Fault を含む）によって終わらない分岐は置かない。
pub fn run_ghost_quit_phase(world: &mut World) -> bool {
    let Some(seat) = only_seat(world) else {
        return false;
    };
    let Some(seats) = world.get_non_send::<GhostSeats>() else {
        return false;
    };
    let Some(session) = seats.get(seat) else {
        return false;
    };
    let notices: Vec<KanadeNotice> = session.notices().try_iter().collect();
    let mut consumed = false;
    let mut quit = false;
    let mut extra = 0usize;
    for notice in notices {
        let KanadeNotice::Stopped(stopped) = notice else {
            ghost_switch::on_notice(world, notice);
            continue;
        };
        consumed = true;
        if world.get_non_send::<SwitchInFlight>().is_some() {
            ghost_switch::on_ghost_stopped(world, stopped);
        } else if quit {
            extra += 1;
        } else {
            quit = true;
            quit_without_reservation(world, stopped);
        }
    }
    if extra > 0 {
        tracing::debug!(
            event = "ghost_quit_extra",
            extra,
            "停止通知が 2 件以上届いた——窓を閉じるのは 1 度きりゆえ残りは打ち切る"
        );
    }
    consumed
}

/// 予約の無い停止: 全ゴースト窓を閉じて終了を指示する。
fn quit_without_reservation(world: &mut World, stopped: KanadeStopped) {
    tracing::info!(
        event = "ghost_quit",
        cause = ?stopped.cause,
        "kanade の終了系列が完了した: 全ゴースト窓を閉じる"
    );
    let closed = quit_app(world, ExitOrigin::KanadeStopped(stopped.cause));
    if closed == 0 {
        tracing::debug!(
            event = "ghost_quit_no_windows",
            "閉じる窓が既に無い（強制退避が先に走った等）——正常系として打ち切る"
        );
    }
}

/// 終了相 [`run_ghost_quit_phase`] を呼ぶだけの排他 system（起動の 2 経路で共有する）。
pub fn ghost_quit_system(world: &mut World) {
    run_ghost_quit_phase(world);
}

/// 終了相を `Update` に登録する。
///
/// 呼び手は `ghost_session::register_systems` で、プロセスに 1 回、[`register_frame_system`](areka_runtime::register_frame_system) の
/// 直後に呼ぶ。終了相は毎フレームの相より前に走る。順序の相手（毎フレームの相）が登録されていない
/// World でも登録は通る（`runtime_tests/frame_schedule_tests.rs` がこの形を固定する）。
pub fn register_ghost_quit_phase(world: &mut World) {
    world
        .resource_mut::<Schedules>()
        .add_systems(Update, ghost_quit_system.before(frame_system));
}

#[cfg(test)]
#[path = "ghost_quit_tests.rs"]
mod ghost_quit_tests;

#[cfg(test)]
#[path = "ghost_quit_logsink_tests.rs"]
mod ghost_quit_logsink_tests;

#[cfg(test)]
#[path = "ghost_quit_switch_tests.rs"]
mod ghost_quit_switch_tests;

#[cfg(test)]
#[path = "seat_notices_tests.rs"]
mod seat_notices_tests;
