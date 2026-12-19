//! 2 体の World の席ごとに、説明書の偽の結線を据えるテストの支え。

use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};

use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;

use crate::readme::{ReadmeRequest, bind_pending_readme, wire_readme};

/// 本番と同じ結線の口で席の説明書の持ち物を作って席の表へ移し、台本の要求の送り口を返す。
pub fn put_fake_readme_for_test(
    world: &mut World,
    seat: GhostSeatId,
    path: PathBuf,
) -> Sender<ReadmeRequest> {
    let (tx, rx) = mpsc::channel();
    wire_readme(world, vec![path], rx);
    bind_pending_readme(world, seat);
    tx
}
