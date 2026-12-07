//! 除去の記録が tick の繰り返しで伸び続けないことの決定論テスト。
//!
//! トーク 1 回で文字の行の実体を作り直す形（作る → tick → 消す → tick）と、
//! 毎 tick の `resource_scope`（資源を取り出して戻すと除去の記録が 1 件積まれる）を、
//! 本番の駆動 `try_tick_world` の上で繰り返す。

use super::mem_diag::MemCounts;
use super::*;

const TALKS: usize = 200;

#[derive(Component)]
struct TextRow;

#[derive(Resource, Default)]
struct ScopedEveryTick;

fn scope_every_tick(world: &mut World) {
    world.resource_scope::<ScopedEveryTick, _>(|_, _| {});
}

fn one_talk(ecs: &mut EcsWorld) {
    let row = ecs.world_mut().spawn(TextRow).id();
    ecs.try_tick_world();
    ecs.world_mut().despawn(row);
    ecs.try_tick_world();
}

#[test]
fn removed_records_stay_bounded_over_repeated_talks() {
    let mut ecs = EcsWorld::new();
    ecs.world_mut().init_resource::<ScopedEveryTick>();
    ecs.add_systems(Update, scope_every_tick);

    one_talk(&mut ecs);
    one_talk(&mut ecs);
    let after_second = MemCounts::read(ecs.world()).removed_total;
    for _ in 2..TALKS {
        one_talk(&mut ecs);
    }
    let after_last = MemCounts::read(ecs.world()).removed_total;

    let bound = after_second * 2;
    assert!(
        after_last <= bound,
        "removed records after talk 2 = {after_second}, after talk {TALKS} = {after_last}, bound = {bound}"
    );
}
