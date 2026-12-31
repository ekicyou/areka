//! 通知領域のアイコンの右クリックからメニューを開く入口。
//!
//! 先に届いている知らせを片付けてから判断する。断る順は「表示中か問い合わせ中 → ゴーストが居ない →
//! 結線が無い」。窓の見え方は読まない。
//! 断らなければ席の今の結線・窓の組の世代・スコープ 0 で要求を作り、キャラクターと同じ
//! [`trigger::ask`] へ渡す。

use std::time::Instant;

use areka_input::MouseWiring;
use areka_placement::seat::{GhostSeatId, in_seat_map, seat_ghost_name};
use areka_placement::seat_windows::seat_windows_epoch;
use areka_reactor::ScreenPoint;
use areka_session::ghost_session::GhostSeats;
use bevy_ecs::world::World;

use super::reactor_show::release_foreground;
use super::trigger::{self, MenuOrigin, MenuRequest};
use super::{MenuWiring, desk};

/// アイコンの右クリック 1 回分。断ったら理由を記録し、前面を戻して偽。
pub(crate) fn open_from_tray(
    world: &mut World,
    seat: GhostSeatId,
    at: ScreenPoint,
    now: Instant,
) -> bool {
    super::take_notices(world);
    let reason = match refusal(world, seat) {
        Err(reason) => reason,
        Ok(windows_epoch) => {
            let request = MenuRequest {
                scope: 0,
                seat,
                origin: MenuOrigin::TrayIcon { windows_epoch },
                screen_pos: (at.x, at.y),
            };
            if trigger::ask(world, request, now) {
                return true;
            }
            "not_wired"
        }
    };
    tracing::info!(
        event = "tray_icon_click_ignored",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        action = "menu",
        reason,
        "[menu] tray icon right-click ignored"
    );
    release_foreground(world);
    false
}

/// 断る理由か、開いてよいときの窓の組の世代。
fn refusal(world: &mut World, seat: GhostSeatId) -> Result<u64, &'static str> {
    if desk(world).in_flight.get() {
        return Err("menu_in_flight");
    }
    let has_session = world
        .get_non_send::<GhostSeats>()
        .is_some_and(|seats| seats.get(seat).is_some());
    let epoch = seat_windows_epoch(world, seat).filter(|_| has_session);
    let Some(epoch) = epoch else {
        return Err("no_ghost");
    };
    if in_seat_map::<MouseWiring>(world, seat).is_none()
        || in_seat_map::<MenuWiring>(world, seat).is_none()
    {
        return Err("not_wired");
    }
    Ok(epoch)
}

#[cfg(test)]
#[path = "tray_open_tests.rs"]
mod tests;
