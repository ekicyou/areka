//! 他のゴーストへの宛先: 名前の欄から起きている席を引く。

use areka_placement::seat::{GhostSeatId, GhostSeatIndex, seat_ghost_name};
use bevy_ecs::world::World;

use crate::ghost_swap::displayed_seat;
use crate::other_ghost_notice::recipients;

/// 送り手を除く起きているゴースト全員を指す名前。
const ALL_GHOSTS: &str = "__SYSTEM_ALL_GHOST__";

/// 名前の欄の 1 つの名前から引いた宛先。
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Seat(GhostSeatId),
    /// 一致する起きているゴーストが無い（UUID の形を含む）。
    Missing {
        written: String,
    },
    /// 一致したが受け付けられない席（止まりかけ・切り替え中・呼ばれて起動中）。
    Unacceptable {
        written: String,
        seat: GhostSeatId,
    },
}

/// 名前の欄をバイト値 1 で割り、書いた順に宛先を引く（`event` は記録にだけ使う）。
pub(crate) fn resolve(world: &World, sender: GhostSeatId, field: &str, event: &str) -> Vec<Target> {
    let acceptable = recipients(world, &[sender]);
    let own = seat_ghost_name(world, sender);
    let mut out = Vec::new();
    for written in field.split('\u{1}') {
        if written == ALL_GHOSTS {
            out.extend(acceptable.iter().copied().map(Target::Seat));
        } else if written == own {
            tracing::debug!(
                event = "other_ghost_self_skipped",
                seat = %sender,
                ghost = own,
                "[other_ghost_target] 送り手自身の名前なので送らない"
            );
        } else {
            out.push(by_name(world, sender, written, event, &acceptable));
        }
    }
    out
}

fn by_name(
    world: &World,
    sender: GhostSeatId,
    written: &str,
    event: &str,
    acceptable: &[GhostSeatId],
) -> Target {
    let matches: Vec<GhostSeatId> = world
        .get_resource::<GhostSeatIndex>()
        .into_iter()
        .flat_map(|index| index.in_boot_order())
        .filter(|&seat| seat_ghost_name(world, seat) == written)
        .collect();
    let shown = displayed_seat(world).filter(|seat| matches.contains(seat));
    let Some(seat) = shown.or_else(|| matches.first().copied()) else {
        tracing::warn!(
            event = "other_ghost_target_missing",
            seat = %sender,
            ghost = %seat_ghost_name(world, sender),
            written,
            other_event = event,
            "[other_ghost_target] 名前に一致する起きているゴーストが無い——notfound にする"
        );
        return Target::Missing {
            written: written.to_owned(),
        };
    };
    if acceptable.contains(&seat) {
        return Target::Seat(seat);
    }
    tracing::warn!(
        event = "other_ghost_target_unacceptable",
        seat = %sender,
        ghost = %seat_ghost_name(world, sender),
        receiver = %seat,
        other_event = event,
        "[other_ghost_target] 一致した席が受け付けられない——notfound にする"
    );
    Target::Unacceptable {
        written: written.to_owned(),
        seat,
    }
}

#[cfg(test)]
#[path = "other_ghost_target_tests.rs"]
mod tests;
