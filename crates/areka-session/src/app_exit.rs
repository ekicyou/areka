//! areka の窓への閉鎖要求の受け手。
//!
//! 閉鎖要求は終了の指示として席の止まりの判定か [`quit_app`] へ渡す。終了の統合操作は
//! areka-runtime の `app_exit` が持つ。

use areka_interface::exit::ExitOrigin;
use bevy_ecs::prelude::*;
use wintf::ecs::WindowHandle;
use wintf::ecs::window::{OnCloseRequest, OnSessionEnd};

use areka_input::MouseWiring;
use areka_placement::seat::in_seat_map;
use areka_placement::spawn::{BalloonWindowMarker, CharWindowMarker, GhostWindowMarker};
use areka_runtime::app_exit::quit_app;
use areka_runtime::layer_notice_drain::drain_layer_notices;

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
    close_ghost_window(world, entity);
    drain_layer_notices(world);
}

fn close_ghost_window(world: &mut World, entity: Entity) {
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
/// [`request_close_all`](crate::seat_closing::request_close_all) へ渡し、全部の席を閉じる。
/// 席が 1 つも無ければ [`quit_app`] で直ちに閉じる。**窓は消さない**。
pub fn on_taskbar_close(world: &mut World, _entity: Entity) {
    close_all_seats(world);
    drain_layer_notices(world);
}

fn close_all_seats(world: &mut World) {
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
