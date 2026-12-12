//! キャラクターの窓が 1 度は表示されたかの印。
//!
//! 鎖の確定・拡大率の後の詰め直し・並べ終えた時点の保存は、印の無いスコープ 2 以降の窓を
//! 待たず、動かさず、記憶にも書かない（窓を作った時の位置は初めての表示までの仮の位置）。
//! スコープ 0 の印は、スコープ 1 の表示を待つ間に既定位置を解き直し終えた印で、鎖の確定は印の付いた
//! スコープ 0 を解き直さない。スコープ 1 は鎖の確定が表示を待つので印を使わない。

use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::Component;
use bevy_ecs::world::World;

/// 1 度は表示されたキャラクターの窓の印（窓と一緒に消える）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShownOnce;

/// 印を見るスコープの下限。
pub const FIRST_UNWAITED_SCOPE: usize = 2;

/// まだ 1 度も表示していないスコープ 2 以降のキャラクターの窓か。
pub fn awaits_first_show(world: &World, scope: usize, char_window: Entity) -> bool {
    scope >= FIRST_UNWAITED_SCOPE && world.get::<ShownOnce>(char_window).is_none()
}
