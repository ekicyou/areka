//! `DolaAnimator` の直接の変化の口が dola と同じ結果を返し、起床の旗を立てるかの決定論テスト。

use dola::runtime::{
    DirectRejection, DirectRequest, DirectTarget, DolaRuntime, EvaluatedValue, RuntimeError,
};
use dola::time::testing::at_ms;

use super::*;
use crate::ecs::world::tick_wake;

fn request(variable: &str, tag: u64) -> DirectRequest {
    DirectRequest {
        targets: vec![DirectTarget {
            variable: variable.to_string(),
            to: 1.0,
            from: Some(0.0),
        }],
        start_time: at_ms(0),
        end_time: at_ms(1000),
        easing: None,
        range: None,
        tag,
    }
}

// 起床の旗はプロセスで 1 つなので、旗を立てる試験も見る試験と同じ錠を取る。
fn wake_lock() -> std::sync::MutexGuard<'static, ()> {
    crate::ecs::world::TICK_WAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn anim_marked() -> bool {
    tick_wake::take(at_ms(0)).bits & tick_wake::ANIM.bits() != 0
}

#[test]
fn delegated_calls_match_dola() {
    let _guard = wake_lock();
    let mut animator = DolaAnimator::new();
    let mut runtime = DolaRuntime::new();

    assert_eq!(
        animator.start_direct(request("x", 7)),
        runtime.start_direct(request("x", 7))
    );
    assert_eq!(animator.conclude_tagged(7), runtime.conclude_tagged(7));
    assert_eq!(animator.subscribe("x"), runtime.subscribe("x"));
    animator.tick(at_ms(500));
    runtime.tick(at_ms(500));
    assert!(animator.value("x").is_some());
    assert_eq!(animator.value("x"), runtime.value("x"));
    animator.stop_variable("x", at_ms(600));
    runtime.stop_variable("x", at_ms(600));
    assert_eq!(animator.value("x"), runtime.value("x"));
}

#[test]
fn rejection_is_returned_unchanged() {
    let _guard = wake_lock();
    let mut animator = DolaAnimator::new();
    let mut empty = request("x", 0);
    empty.targets.clear();

    let err = animator.start_direct(empty.clone()).unwrap_err();

    assert_eq!(err, DolaRuntime::new().start_direct(empty).unwrap_err());
    assert!(matches!(
        err,
        RuntimeError::DirectRejected {
            reason: DirectRejection::NoTargets,
            ..
        }
    ));
}

#[test]
fn the_three_requests_mark_the_anim_wake() {
    let _guard = wake_lock();
    let mut animator = DolaAnimator::new();
    let mut empty = request("x", 0);
    empty.targets.clear();

    tick_wake::take(at_ms(0));
    assert!(animator.start_direct(request("x", 1)).is_ok());
    assert!(anim_marked(), "start_direct 成功");

    assert!(animator.start_direct(empty).is_err());
    assert!(anim_marked(), "start_direct 拒否でも立つ");

    animator.conclude_tagged(99);
    assert!(anim_marked(), "conclude_tagged");

    animator.stop_variable("x", at_ms(10));
    assert!(anim_marked(), "stop_variable");
}

fn world_at(time_ms: i64) -> (bevy_ecs::world::World, bevy_ecs::entity::Entity) {
    let mut world = bevy_ecs::world::World::new();
    world.insert_resource(FrameTime(at_ms(time_ms)));
    let entity = world.spawn(DolaAnimator::new()).id();
    (world, entity)
}

fn animator(
    world: &mut bevy_ecs::world::World,
    entity: bevy_ecs::entity::Entity,
) -> bevy_ecs::world::Mut<'_, DolaAnimator> {
    world.get_mut::<DolaAnimator>(entity).unwrap()
}

#[test]
fn a_change_started_mid_frame_is_readable_in_the_same_frame() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(500);

    animator(&mut world, entity)
        .start_direct(request("x", 0))
        .unwrap();
    tick_dola_animators_in_world(&mut world);

    assert_eq!(
        animator(&mut world, entity).value("x"),
        Some(&EvaluatedValue::Float(0.5))
    );
}

#[test]
fn a_zero_length_change_reads_its_end_value_in_the_same_frame() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(500);
    let mut zero = request("x", 0);
    zero.start_time = at_ms(500);
    zero.end_time = at_ms(500);

    animator(&mut world, entity).start_direct(zero).unwrap();
    tick_dola_animators_in_world(&mut world);

    assert_eq!(
        animator(&mut world, entity).value("x"),
        Some(&EvaluatedValue::Float(1.0))
    );
}

#[test]
fn each_tick_marks_the_anim_wake_until_nothing_runs() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(500);
    animator(&mut world, entity).subscribe("x");
    animator(&mut world, entity)
        .start_direct(request("x", 0))
        .unwrap();
    tick_wake::take(at_ms(0));

    tick_dola_animators_in_world(&mut world);
    assert!(anim_marked(), "途中の刻み");

    world.insert_resource(FrameTime(at_ms(1000)));
    tick_dola_animators_in_world(&mut world);
    assert!(anim_marked(), "終わりの値を出した刻み");

    world.insert_resource(FrameTime(at_ms(1500)));
    tick_dola_animators_in_world(&mut world);
    assert!(!anim_marked(), "変化が無くなった後の刻み");
}

#[test]
fn an_unsubscribed_final_tick_does_not_mark_the_anim_wake_but_reads_the_end_value() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(500);
    animator(&mut world, entity)
        .start_direct(request("x", 0))
        .unwrap();
    tick_dola_animators_in_world(&mut world);
    tick_wake::take(at_ms(0));

    world.insert_resource(FrameTime(at_ms(1000)));
    tick_dola_animators_in_world(&mut world);

    assert!(!anim_marked(), "購読の無い終わりの刻み");
    assert_eq!(
        animator(&mut world, entity).value("x"),
        Some(&EvaluatedValue::Float(1.0))
    );
}

#[test]
fn without_frame_time_nothing_ticks_and_an_error_is_logged() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(500);
    world.remove_resource::<FrameTime>();
    animator(&mut world, entity)
        .start_direct(request("x", 0))
        .unwrap();

    let ((), events) = log_capture_kit::capture(|| tick_dola_animators_in_world(&mut world));

    let errors = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .count();
    assert_eq!(errors, 1, "{events:?}");
    assert_eq!(animator(&mut world, entity).value("x"), None);
}
