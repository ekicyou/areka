//! seriko の送り手を持つゴーストを、テストの World の席の表へ置く道具。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use areka_actor::ActorHandle;
use areka_interface::seat_ghost::SeatGhost;
use areka_placement::seat::{GhostSeatId, put_in_seat_map};
use areka_seriko::{
    BindResolver, DefaultBinds, DisplayCommand, MockSurfaceOutput, SerikoLoopConfig, SerikoSink,
    SurfaceResolver, spawn_seriko,
};
use bevy_ecs::world::World;

/// 最初の席のゴーストを、呼び手が立てた seriko の送り手だけを持つものにする。
pub(crate) fn seat_sink(world: &mut World, sink: SerikoSink) {
    let ghost = SeatGhost::for_test(None, PathBuf::new()).with_seriko(sink);
    put_in_seat_map(world, GhostSeatId::FIRST, ghost);
}

/// 最初の席に据えた、別名も着せ替えも空の seriko。
pub(crate) struct SeatedSeriko {
    pub sink: SerikoSink,
    actor: ActorHandle,
    records: Arc<Mutex<Vec<DisplayCommand>>>,
}

impl SeatedSeriko {
    /// seriko を立て、その送り手を最初の席へ据える。
    pub(crate) fn seat(world: &mut World, config: SerikoLoopConfig) -> Self {
        let out = MockSurfaceOutput::new();
        let records = out.records();
        let (sink, actor) = spawn_seriko(
            SurfaceResolver::new(BTreeMap::new()),
            DefaultBinds::uniform(crate::shell_carry::test_support::set(&[])),
            BindResolver::default(),
            config,
            out,
        );
        seat_sink(world, sink.clone());
        Self {
            sink,
            actor,
            records,
        }
    }

    /// seriko を閉じて止め、表示層へ出した指令を返す。
    pub(crate) fn finish(self) -> Vec<DisplayCommand> {
        self.sink.close().expect("seriko の受け口が在る");
        self.actor.join().expect("seriko が止まる");
        std::mem::take(&mut *self.records.lock().expect("記録の鍵"))
    }
}

/// 定義の空な seriko を立て、その送り手を最初の席に据えた World。
pub(crate) struct SerikoWorld {
    pub world: World,
    seriko: SeatedSeriko,
}

impl SerikoWorld {
    pub(crate) fn new() -> Self {
        let mut world = World::new();
        areka_placement::test_support::ensure_first_seat(&mut world);
        let seriko = SeatedSeriko::seat(&mut world, SerikoLoopConfig::disabled());
        Self { world, seriko }
    }

    /// seriko を閉じて止め、表示層へ出した指令を返す。
    pub(crate) fn finish(self) -> Vec<DisplayCommand> {
        drop(self.world);
        self.seriko.finish()
    }
}
