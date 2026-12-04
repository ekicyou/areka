//! `balloon.syncscale` の指定を席の entity に持つ。
//!
//! 配置の基準（[`DefaultPlacementBasis`]）が入れ直された巡でだけ、ゴーストとシェルの descript から
//! 読み直して丸ごと置き換える。起動・シェルの差し替え・ゴーストの切り替えはどれも基準を入れ直すので、
//! 1 つの印で覆える。面の `windowposition` の差し替えも基準を入れ直すが、descript は同じなので
//! 読み直しても同じ値になる。値を使う下流はまだ無い（持つだけ）。

use bevy_ecs::prelude::*;
use wintf::ecs::Update;

use super::descript_window_keys::{BalloonSyncScale, read_balloon_syncscale};
use super::reset_pos::DefaultPlacementBasis;

/// 走っているゴーストとシェルの `balloon.syncscale` の指定（保存しない）。
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BalloonSyncScaleState(pub(crate) BalloonSyncScale);

/// 基準が入れ直された席でだけ読み直し、前の指定を残さず置き換える。
fn reload_balloon_syncscale(
    changed: Query<(Entity, &DefaultPlacementBasis), Changed<DefaultPlacementBasis>>,
    mut commands: Commands,
) {
    for (seat, basis) in &changed {
        let read = read_balloon_syncscale(&basis.source.ghost_kv, &basis.source.shell_kv);
        commands.entity(seat).insert(BalloonSyncScaleState(read));
    }
}

/// 系をプロセスに 1 回だけ載せる（`ghost_session::register_systems` から）。
pub fn register(world: &mut World) {
    world
        .resource_mut::<Schedules>()
        .add_systems(Update, reload_balloon_syncscale);
}

#[cfg(test)]
#[path = "balloon_syncscale_tests.rs"]
mod tests;
