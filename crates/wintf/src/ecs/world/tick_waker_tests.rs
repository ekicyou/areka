use super::*;
use crate::ecs::world::TICK_WAKE_TEST_LOCK;

fn lock() -> std::sync::MutexGuard<'static, ()> {
    TICK_WAKE_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

fn woke_bits() -> u32 {
    tick_wake::take(dola::now()).bits
}

#[test]
fn wake_raises_the_app_flag() {
    let _guard = lock();
    let _ = woke_bits();
    TickWaker::new().clone().wake();
    let flag = tick_wake::APP.bits();
    assert_eq!(woke_bits() & flag, flag);
}

#[test]
fn wake_after_arms_a_deadline_that_comes_due() {
    let _guard = lock();
    let _ = tick_wake::take(dola::TimePoint::MAX);
    let later = dola::now() + dola::TimeSpan::from_millis(10_000);
    TickWaker::new().wake_after(Duration::from_millis(500));
    assert!(
        tick_wake::take(later).deadline_due,
        "期限が預けられていない"
    );
}

#[test]
fn a_delivered_send_raises_the_flag_after_the_value_is_queued() {
    let _guard = lock();
    let (tx, rx) = waking_channel::<u32>();
    let _ = woke_bits();
    tx.clone().send(7).expect("受け手が居る");
    let flag = tick_wake::APP.bits();
    assert_eq!(woke_bits() & flag, flag);
    assert_eq!(rx.try_recv(), Ok(7));
}

#[test]
fn a_send_without_a_receiver_returns_the_value() {
    let (tx, rx) = waking_channel::<u32>();
    drop(rx);
    assert_eq!(tx.send(3).map_err(|e| e.0), Err(3));
}

#[test]
fn wake_at_arms_the_given_time() {
    let _guard = lock();
    testing::clear();
    let at = dola::now() + dola::TimeSpan::from_millis(500);
    TickWaker::new().wake_at(at);
    assert!(testing::due_by(at), "期限が預けられていない");
}

#[test]
fn the_testing_probe_reads_what_the_public_waker_raised() {
    let _guard = lock();
    testing::clear();
    TickWaker::new().wake();
    assert!(testing::woken());
}
