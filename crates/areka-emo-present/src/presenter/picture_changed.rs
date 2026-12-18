//! 表示の絵が替わった知らせ（`ShownPictureChanged`）と、それを出す関数。

use bevy_ecs::event::Event;

use super::{Entity, World};

/// 的の表示の絵が替わった（成立・コマ送り・隠した）ことの知らせ。`window` は的の窓の entity。
///
/// 適用の最中に同期で届くので、受け手は印を立てるだけにし、OS を呼ばず presenter を借りない。
#[derive(Event, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownPictureChanged {
    pub window: Entity,
}

pub(super) fn notify_picture_changed(world: &mut World, window: Entity) {
    world.trigger(ShownPictureChanged { window });
}
