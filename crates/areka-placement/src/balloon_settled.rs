//! バルーンを置いた側の控え（利用者が動かしたバルーンの標準を、同じ側で解くため）。

pub use areka_parsers::balloon::BalloonDirection;
use bevy_ecs::prelude::{Component, Entity};
use bevy_ecs::world::World;

use super::config::{BalloonSide, BalloonXMode, ScopeConfig};
use super::face_windowposition::BalloonUserMoved;
use super::resolver::{RectPx, ScopePlacement, placed_direction};

/// 今のバルーンの位置が、どの側の標準で出来ているか（キャラクターの窓の控え）。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BalloonSettled {
    pub direction: BalloonDirection,
    /// `none`（自動）で決まった側か。
    pub by_auto: bool,
}

impl BalloonSettled {
    /// `work_area` の中で解いた `placement`（記憶を重ねる前）の側を答える。
    pub(crate) fn of(sc: &ScopeConfig, placement: &ScopePlacement, work_area: RectPx) -> Self {
        let char_center_x = placement
            .char_pos
            .x
            .saturating_add(placement.char_size.w / 2);
        let area_center_x = work_area.left.saturating_add(work_area.right) / 2;
        Self {
            direction: placed_direction(sc, char_center_x, area_center_x),
            by_auto: sc.balloon_x_mode == BalloonXMode::Side
                && sc.balloon_alignment == BalloonSide::Auto,
        }
    }
}

/// 置いた側をキャラクターの窓に控える（控えを書くのはここだけ）。
pub(crate) fn record_settled(world: &mut World, char_window: Entity, settled: BalloonSettled) {
    world.entity_mut(char_window).insert(settled);
}

/// 標準を解くときに保つ側。自動で決まり、利用者が動かしたバルーンの窓だけが答えを持つ。
pub(crate) fn kept_side(world: &World, char_window: Entity) -> Option<BalloonDirection> {
    world.get::<BalloonUserMoved>(char_window)?;
    world
        .get::<BalloonSettled>(char_window)
        .filter(|settled| settled.by_auto)
        .map(|settled| settled.direction)
}

#[cfg(test)]
#[path = "balloon_settled_tests.rs"]
mod tests;
