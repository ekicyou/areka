//! 使い回すスレッドでアクターの本体を回す [`super::spawn_actor_reused`] の決定論テスト。

use super::*;
use std::sync::mpsc::channel;
use std::thread::ThreadId;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(5);

fn run_to_end(carriers: &ActorCarriers, name: &str) -> ThreadId {
    let (seen_tx, seen_rx) = channel();
    let (tx, handle) = spawn_actor_reused::<(), _>(carriers, name, move |_rx| {
        seen_tx.send(thread::current().id()).expect("観測の受け口");
    });
    drop(tx);
    handle.join().expect("本体は正常に終わる");
    seen_rx.recv_timeout(WAIT).expect("本体が回ったスレッド")
}

#[test]
fn bodies_run_one_after_another_share_one_thread() {
    let carriers = ActorCarriers::new();
    let first = run_to_end(&carriers, "reused-a-1");
    let second = run_to_end(&carriers, "reused-a-2");
    let third = run_to_end(&carriers, "reused-a-3");
    assert_ne!(
        first,
        thread::current().id(),
        "本体は呼んだ側のスレッドでは回らない"
    );
    assert_eq!(
        first, second,
        "前の本体が終わった後の本体は同じスレッドで回る"
    );
    assert_eq!(second, third);
}

#[test]
fn overlapping_bodies_run_on_different_threads_and_both_are_reused_later() {
    let carriers = ActorCarriers::new();
    let (seen_tx, seen_rx) = channel();
    let spawn = |name: &str| {
        let seen_tx = seen_tx.clone();
        spawn_actor_reused::<(), _>(&carriers, name, move |rx| {
            seen_tx.send(thread::current().id()).expect("観測の受け口");
            while rx.recv().is_ok() {}
        })
    };
    let (tx_a, handle_a) = spawn("reused-b-1");
    let (tx_b, handle_b) = spawn("reused-b-2");
    let a = seen_rx.recv_timeout(WAIT).expect("1 本目");
    let b = seen_rx.recv_timeout(WAIT).expect("2 本目");
    assert_ne!(a, b, "重なって回る本体は別のスレッド");
    assert!(!handle_a.is_finished());
    drop(tx_a);
    drop(tx_b);
    handle_a.join().expect("1 本目は正常に終わる");
    handle_b.join().expect("2 本目は正常に終わる");

    let (tx_c, handle_c) = spawn("reused-b-3");
    let (tx_d, handle_d) = spawn("reused-b-4");
    let c = seen_rx.recv_timeout(WAIT).expect("3 本目");
    let d = seen_rx.recv_timeout(WAIT).expect("4 本目");
    let mut before = [a, b];
    let mut after = [c, d];
    before.sort_by_key(|id| format!("{id:?}"));
    after.sort_by_key(|id| format!("{id:?}"));
    assert_eq!(
        before, after,
        "後の 2 本は前の 2 本のスレッドで回り、新しく起こさない"
    );
    drop(tx_c);
    drop(tx_d);
    handle_c.join().expect("3 本目は正常に終わる");
    handle_d.join().expect("4 本目は正常に終わる");
}

#[test]
fn a_panicking_body_is_reported_by_join_and_its_thread_runs_the_next_body() {
    let carriers = ActorCarriers::new();
    let (seen_tx, seen_rx) = channel();
    let (_tx, handle) = spawn_actor_reused::<(), _>(&carriers, "reused-c-1", move |_rx| {
        seen_tx.send(thread::current().id()).expect("観測の受け口");
        panic!("本体の中の panic");
    });
    let panicked_on = seen_rx
        .recv_timeout(WAIT)
        .expect("panic する本体が回ったスレッド");
    match handle.join() {
        Err(ActorError::Panicked { actor, message }) => {
            assert_eq!(actor, "reused-c-1");
            assert_eq!(message, "本体の中の panic");
        }
        Ok(()) => panic!("panic は join で見えるはず"),
    }
    assert_eq!(run_to_end(&carriers, "reused-c-2"), panicked_on);
}

#[test]
fn join_returns_only_after_the_body_and_what_it_owned_are_gone() {
    struct SendsOnDrop(Sender<&'static str>);
    impl Drop for SendsOnDrop {
        fn drop(&mut self) {
            let _ = self.0.send("dropped");
        }
    }
    let carriers = ActorCarriers::new();
    let (dropped_tx, dropped_rx) = channel();
    let owned = SendsOnDrop(dropped_tx);
    let (tx, handle) = spawn_actor_reused::<(), _>(&carriers, "reused-d-1", move |rx| {
        let _owned = owned;
        while rx.recv().is_ok() {}
    });
    assert!(
        !handle.is_finished(),
        "受け口が開いている間は終わっていない"
    );
    assert_eq!(handle.name(), "reused-d-1");
    drop(tx);
    handle.join().expect("本体は正常に終わる");
    assert_eq!(
        dropped_rx.try_recv(),
        Ok("dropped"),
        "join が戻った時には本体が持っていた物は落ちている"
    );
}

#[test]
fn threads_end_when_the_carriers_are_dropped() {
    struct SendsOnDrop(Sender<()>);
    impl Drop for SendsOnDrop {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }
    thread_local! {
        static AT_THREAD_END: std::cell::RefCell<Option<SendsOnDrop>> =
            const { std::cell::RefCell::new(None) };
    }
    let carriers = ActorCarriers::new();
    let (ended_tx, ended_rx) = channel();
    let (tx, handle) = spawn_actor_reused::<(), _>(&carriers, "reused-e-1", move |_rx| {
        AT_THREAD_END.with(|slot| *slot.borrow_mut() = Some(SendsOnDrop(ended_tx)));
    });
    drop(tx);
    handle.join().expect("本体は正常に終わる");
    assert!(
        ended_rx.recv_timeout(Duration::from_millis(100)).is_err(),
        "本体が終わってもスレッドは残る"
    );
    drop(carriers);
    ended_rx
        .recv_timeout(WAIT)
        .expect("持ち主を落とすと待っているスレッドは終わる");
}

#[test]
fn only_the_body_spawned_inside_a_capture_window_logs_into_it() {
    const TARGET: &str = "areka_actor::spawn_reused_tests";
    let carriers = ActorCarriers::new();
    let outside_before = run_to_end(&carriers, "reused-f-1");

    let (inside, events) = log_capture_kit::capture(|| {
        let (seen_tx, seen_rx) = channel();
        let (tx, handle) = spawn_actor_reused::<(), _>(&carriers, "reused-f-2", move |_rx| {
            tracing::warn!(target: TARGET, probe = "inside", "窓の中で起こした本体");
            seen_tx.send(thread::current().id()).expect("観測の受け口");
        });
        drop(tx);
        handle.join().expect("本体は正常に終わる");
        let (tx, handle) = spawn_actor_reused::<(), _>(&carriers, "reused-f-3", |_rx| {});
        drop(tx);
        handle.join().expect("本体は正常に終わる");
        seen_rx
            .recv_timeout(WAIT)
            .expect("窓の中の本体が回ったスレッド")
    });
    assert_eq!(inside, outside_before, "窓の前から在るスレッドで回っている");

    let (tx, handle) = spawn_actor_reused::<(), _>(&carriers, "reused-f-4", |_rx| {
        tracing::warn!(target: TARGET, probe = "after", "窓の後で起こした本体");
    });
    drop(tx);
    handle.join().expect("本体は正常に終わる");

    let probes: Vec<_> = events
        .iter()
        .filter(|e| e.target == TARGET)
        .map(|e| e.field_str("probe"))
        .collect();
    assert_eq!(probes, [Some("inside")]);
}
