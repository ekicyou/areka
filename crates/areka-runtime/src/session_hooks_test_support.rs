//! テストの World へ置き場のゴーストの seriko を据える道具（写しを作らない）。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use areka_actor::ActorHandle;
use areka_placement::seat::GhostSeatId;
use areka_seriko::{
    BindResolver, DefaultBinds, DisplayCommand, MockSurfaceOutput, SerikoLoopConfig, SerikoSink,
    SurfaceResolver, spawn_seriko,
};
use bevy_ecs::prelude::Resource;
use bevy_ecs::world::World;

use super::{NO_BODY, SessionHooks};

#[derive(Resource)]
struct TestSeriko(SerikoSink);

/// 本体の口の `seriko_sink` に入れる中身（[`SeatedSeriko::seat`] が据えた受け口を返す）。
pub(crate) fn seated_sink(world: &World, _: GhostSeatId) -> Option<&SerikoSink> {
    world.get_resource::<TestSeriko>().map(|t| &t.0)
}

/// 呼び手が立てた seriko の受け口を、[`seated_sink`] が返すように World へ据える。
pub(crate) fn seat_sink(world: &mut World, sink: SerikoSink) {
    world.insert_resource(TestSeriko(sink));
}

/// World に据えた、別名も着せ替えも空の seriko。
pub(crate) struct SeatedSeriko {
    pub sink: SerikoSink,
    actor: ActorHandle,
    records: Arc<Mutex<Vec<DisplayCommand>>>,
}

impl SeatedSeriko {
    /// seriko を立て、[`seated_sink`] がその受け口を返すように World へ据える。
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

/// 定義の空な seriko を立て、本体の口の `seriko_sink` がその受け口を返す World。
pub(crate) struct SerikoWorld {
    pub world: World,
    seriko: SeatedSeriko,
}

impl SerikoWorld {
    pub(crate) fn new() -> Self {
        let mut world = World::new();
        areka_placement::test_support::ensure_first_seat(&mut world);
        let seriko = SeatedSeriko::seat(&mut world, SerikoLoopConfig::disabled());
        world.insert_resource(SessionHooks {
            seriko_sink: seated_sink,
            ..NO_BODY
        });
        Self { world, seriko }
    }

    /// seriko を閉じて止め、表示層へ出した指令を返す。
    pub(crate) fn finish(self) -> Vec<DisplayCommand> {
        drop(self.world);
        self.seriko.finish()
    }
}
