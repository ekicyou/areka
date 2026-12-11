//! `DolaAnimator` の直接の変化の口が dola と同じ結果を返し、起床の旗を立てるかの決定論テスト。

use dola::runtime::{DirectRejection, DirectRequest, DirectTarget, DolaRuntime, RuntimeError};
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

fn anim_marked() -> bool {
    tick_wake::take(at_ms(0)).bits & tick_wake::ANIM.bits() != 0
}

#[test]
fn delegated_calls_match_dola() {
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
    let _guard = crate::ecs::world::TICK_WAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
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
