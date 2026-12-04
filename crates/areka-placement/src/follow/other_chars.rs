//! 起動の並べ直しの後に全スコープのバルーンを判定し直す系。

use bevy_ecs::prelude::*;
use tracing::warn;
use wintf::ecs::{FrameFinalize, Point};

use super::{
    BALLOON_LIMIT_RUNTIME_CONTEXT, BALLOON_LIMIT_UNRESOLVED_TAG, BalloonFollowTrigger,
    BalloonLimit, PlacementRoute, follow_balloon, window_rect_of,
};
use crate::chain_finalize::ChainFinalized;
use crate::seat::{GhostSeat, GhostSeatId, seat_ghost_name};
use crate::seat_windows::seat_windows;

/// 判定し直しの系をプロセスに 1 回だけ載せる（`ghost_session::register_systems` から）。
pub fn register_balloon_rejudge(world: &mut World) {
    world
        .resource_mut::<Schedules>()
        .add_systems(FrameFinalize, rejudge_balloons_after_chain_finalize);
}

/// 起動の並べ直しの後の判定し直しの系（席の entity に `ChainFinalized` が付いた巡に、その席だけ・中身は [`rejudge_all_balloons`]）。
fn rejudge_balloons_after_chain_finalize(
    world: &mut World,
    finalized: &mut QueryState<&GhostSeat, Added<ChainFinalized>>,
) {
    let seats: Vec<GhostSeatId> = finalized.iter(world).map(|seat| seat.id).collect();
    for seat in seats {
        rejudge_all_balloons(world, seat);
    }
}

/// 全スコープの `BalloonLimit(true)` のバルーンを今のキャラ窓の位置で判定し直す。
///
/// 呼び手＝上の系・`reset_window_positions`・`realign_chain_once_with`（窓を書き終えた後）。
/// 随伴の引き金は並べ直しの書き込みと同じ `MoveCue`。
pub(crate) fn rejudge_all_balloons(world: &mut World, seat: GhostSeatId) {
    let Some(gw) = seat_windows(world, seat) else {
        warn!(
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            context = BALLOON_LIMIT_RUNTIME_CONTEXT,
            "{BALLOON_LIMIT_UNRESOLVED_TAG} GhostWindows が無く判定し直すスコープを決められない → 判定し直さない"
        );
        return;
    };
    // `limit,0` のバルーンは対象に入れない（可視性の守りを当てない随伴で守りの寄せを書き戻さないため）。
    let targets: Vec<(usize, Entity)> = gw
        .scopes()
        .filter(|&scope| {
            gw.balloon_window(scope)
                .and_then(|b| world.get::<BalloonLimit>(b))
                .is_some_and(|l| l.0)
        })
        .filter_map(|scope| Some((scope, gw.char_window(scope)?)))
        .collect();
    for (scope, char_window) in targets {
        let Some(rect) = window_rect_of(world, char_window) else {
            warn!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                context = BALLOON_LIMIT_RUNTIME_CONTEXT,
                "{BALLOON_LIMIT_UNRESOLVED_TAG} キャラ窓の位置が未確定のため判定し直せない → このスコープを飛ばす"
            );
            continue;
        };
        let pos = Point {
            x: rect.left,
            y: rect.top,
        };
        follow_balloon(
            world,
            char_window,
            pos,
            BalloonFollowTrigger::Placement(PlacementRoute::MoveCue),
        );
    }
}
