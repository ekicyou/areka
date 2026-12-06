//! 動いているアニメータが次の画面更新を予約するかの決定論テスト。
//!
//! 刻みを省く門は旗の無い画面更新を省く。動いている間に旗が立たないと、アニメは心拍の
//! 回（30 回に 1 回）でしか進まない。共有の旗は他の検査も立てうるので、「含まれる」側
//! だけを見る。

use bevy_ecs::schedule::Schedule;
use bevy_ecs::world::World;
use dola::time::testing::at_ms;

use super::tests::started_animator;
use super::*;
use crate::ecs::world::tick_wake;

#[test]
fn a_running_animator_marks_the_anim_wake() {
    let _guard = crate::ecs::world::TICK_WAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());

    let mut world = World::new();
    world.insert_resource(FrameTime(at_ms(500)));
    world.spawn(started_animator());
    let mut schedule = Schedule::default();
    schedule.add_systems(tick_dola_animators);

    tick_wake::take(at_ms(0));
    schedule.run(&mut world);

    assert_eq!(
        tick_wake::take(at_ms(0)).bits & tick_wake::ANIM.bits(),
        tick_wake::ANIM.bits(),
        "途中のフェードがある tick は ANIM を立てるべき"
    );
}
