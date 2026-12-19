//! `DolaAnimator` のキーフレームの口と、キーフレームの刻みの起床の決定論テスト。

use std::num::NonZeroU32;

use dola::runtime::{
    DirectRequest, DirectTarget, DolaRuntime, EvaluatedValue, IterationCount, IterationDelay,
    KeyframePoint, KeyframeRejection, KeyframeRequest, KeyframeSample, PointValue, RuntimeError,
    SampleValue,
};
use dola::time::testing::{at_ms, ms};

use super::*;
use crate::ecs::world::tick_wake;

fn wake_lock() -> std::sync::MutexGuard<'static, ()> {
    crate::ecs::world::TICK_WAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn anim_marked() -> bool {
    tick_wake::take(at_ms(0)).bits & tick_wake::ANIM.bits() != 0
}

fn drain_wake() {
    tick_wake::take(at_ms(1_000_000_000));
}

fn scalar(offset: f64, value: f64) -> KeyframePoint {
    KeyframePoint {
        offset,
        value: PointValue::Scalar(value),
        easing: None,
    }
}

fn ramp() -> KeyframeRequest {
    let mut request = KeyframeRequest::new(
        "x",
        vec![scalar(0.0, 0.0), scalar(1.0, 1.0)],
        ms(1000),
        at_ms(0),
    );
    request.easing = dola::EasingFunction::Named(dola::EasingName::Linear);
    request
}

fn two_laps_with_gap() -> KeyframeRequest {
    let mut request = ramp();
    request.iterations = IterationCount::Finite(NonZeroU32::new(2).unwrap());
    request.iteration_delay = IterationDelay::Fixed(ms(500));
    request
}

fn world_at(time_ms: i64) -> (World, bevy_ecs::entity::Entity) {
    let mut world = World::new();
    world.insert_resource(FrameTime(at_ms(time_ms)));
    let entity = world.spawn(DolaAnimator::new()).id();
    (world, entity)
}

fn animator(world: &mut World, entity: bevy_ecs::entity::Entity) -> Mut<'_, DolaAnimator> {
    world.get_mut::<DolaAnimator>(entity).unwrap()
}

fn tick_at(world: &mut World, time_ms: i64) {
    world.insert_resource(FrameTime(at_ms(time_ms)));
    tick_dola_animators_in_world(world);
}

#[test]
fn delegated_calls_match_dola() {
    let _guard = wake_lock();
    let mut animator = DolaAnimator::new();
    let mut runtime = DolaRuntime::new();

    assert_eq!(
        animator.start_keyframe(ramp()),
        runtime.start_keyframe(ramp())
    );
    animator.tick(at_ms(400));
    runtime.tick(at_ms(400));
    assert_eq!(animator.value("x"), runtime.value("x"));

    animator.fade_keyframe("x", at_ms(400), ms(200), None, 3);
    runtime.fade_keyframe("x", at_ms(400), ms(200), None, 3);
    animator.tick(at_ms(500));
    runtime.tick(at_ms(500));
    assert_eq!(animator.value("x"), runtime.value("x"));

    animator.stop_keyframe("x");
    runtime.stop_keyframe("x");
    assert_eq!(
        animator.value("x"),
        Some(&EvaluatedValue::Keyframe(KeyframeSample::Unapplied))
    );
    assert_eq!(animator.value("x"), runtime.value("x"));
}

#[test]
fn rejection_is_returned_unchanged() {
    let _guard = wake_lock();
    let mut animator = DolaAnimator::new();
    let mut bad = ramp();
    bad.points.clear();

    let err = animator.start_keyframe(bad.clone()).unwrap_err();

    assert_eq!(err, DolaRuntime::new().start_keyframe(bad).unwrap_err());
    assert!(matches!(
        err,
        RuntimeError::KeyframeRejected {
            reason: KeyframeRejection::MissingEdgePoint,
            ..
        }
    ));
}

#[test]
fn the_three_calls_mark_the_anim_wake() {
    let _guard = wake_lock();
    let mut animator = DolaAnimator::new();
    let mut bad = ramp();
    bad.points.clear();

    drain_wake();
    assert!(animator.start_keyframe(ramp()).is_ok());
    assert!(anim_marked(), "start_keyframe 成功");

    assert!(animator.start_keyframe(bad).is_err());
    assert!(anim_marked(), "start_keyframe 拒否でも立つ");

    animator.fade_keyframe("x", at_ms(10), ms(100), None, 0);
    assert!(anim_marked(), "fade_keyframe");

    animator.stop_keyframe("x");
    assert!(anim_marked(), "stop_keyframe");

    animator.stop_keyframe("never-started");
    assert!(anim_marked(), "再生が無い変数の stop_keyframe でも立つ");
}

#[test]
fn a_gap_wait_does_not_mark_every_frame_and_deposits_the_deadline() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(0);
    animator(&mut world, entity).subscribe("x");
    animator(&mut world, entity)
        .start_keyframe(two_laps_with_gap())
        .unwrap();
    tick_at(&mut world, 500);
    tick_at(&mut world, 1200);
    drain_wake();

    tick_at(&mut world, 1300);

    let snapshot = tick_wake::take(at_ms(1499));
    assert_eq!(snapshot.bits & tick_wake::ANIM.bits(), 0, "待つだけの刻み");
    assert!(!snapshot.deadline_due, "締め切りの前");
    assert!(
        tick_wake::take(at_ms(1500)).deadline_due,
        "回の始まりが締め切り"
    );
}

#[test]
fn a_delay_wait_deposits_the_end_of_the_delay() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(0);
    let mut request = ramp();
    request.delay = dola::time::testing::delta_ms(300);
    animator(&mut world, entity)
        .start_keyframe(request)
        .unwrap();
    drain_wake();

    tick_at(&mut world, 100);

    let snapshot = tick_wake::take(at_ms(299));
    assert_eq!(snapshot.bits & tick_wake::ANIM.bits(), 0);
    assert!(!snapshot.deadline_due);
    assert!(tick_wake::take(at_ms(300)).deadline_due);
}

#[test]
fn the_tick_entering_the_wait_marks_once() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(0);
    animator(&mut world, entity).subscribe("x");
    animator(&mut world, entity)
        .start_keyframe(two_laps_with_gap())
        .unwrap();
    tick_at(&mut world, 500);
    drain_wake();

    tick_at(&mut world, 1200);
    assert!(anim_marked(), "待ちに入った刻み");

    tick_at(&mut world, 1300);
    assert!(!anim_marked(), "待ちの 2 回目");
    tick_at(&mut world, 1400);
    assert!(!anim_marked(), "待ちの 3 回目");
}

#[test]
fn a_playback_started_mid_frame_reads_that_frames_value_and_weight() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(500);

    animator(&mut world, entity).start_keyframe(ramp()).unwrap();
    tick_dola_animators_in_world(&mut world);

    assert_eq!(
        animator(&mut world, entity).value("x"),
        Some(&EvaluatedValue::Keyframe(KeyframeSample::Applied {
            value: SampleValue::Scalar(0.5),
            weight: 1.0,
        }))
    );
}

#[test]
fn a_direct_change_keeps_waking_every_frame_beside_a_keyframe_wait() {
    let _guard = wake_lock();
    let (mut world, entity) = world_at(0);
    animator(&mut world, entity)
        .start_keyframe(two_laps_with_gap())
        .unwrap();
    tick_at(&mut world, 1200);
    animator(&mut world, entity)
        .start_direct(DirectRequest {
            targets: vec![DirectTarget {
                variable: "z".to_string(),
                to: 1.0,
                from: Some(0.0),
            }],
            start_time: at_ms(1200),
            end_time: at_ms(2200),
            easing: None,
            range: None,
            tag: 0,
        })
        .unwrap();
    drain_wake();

    tick_at(&mut world, 1250);
    assert!(anim_marked(), "直接の変化の途中");
    tick_at(&mut world, 1300);
    assert!(anim_marked(), "直接の変化の途中 2");
}
