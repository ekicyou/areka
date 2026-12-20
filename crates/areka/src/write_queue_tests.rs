//! 共有の書きの列の決定論テスト（積んだ順・panic の後・記録の行き先・外した後・起こせないときの記録）。

use std::sync::mpsc;

use areka_runtime::spine::SPIN_WAIT;
use log_capture_kit::capture;

use super::*;
use crate::session_tests::events_named;

fn signal(tx: &mpsc::Sender<u32>, n: u32) -> Job {
    let tx = tx.clone();
    Box::new(move || {
        let _ = tx.send(n);
    })
}

#[test]
fn the_queue_runs_jobs_in_the_pushed_order_and_keeps_going_after_a_panic() {
    let mut world = World::new();
    let (tx, rx) = mpsc::channel();

    push(&mut world, signal(&tx, 1)).expect("積める");
    push(&mut world, Box::new(|| panic!("a write panicked"))).expect("積める");
    push(&mut world, signal(&tx, 3)).expect("積める");

    let got: Vec<u32> = (0..2)
        .map(|_| rx.recv_timeout(SPIN_WAIT).expect("仕事が走る"))
        .collect();
    assert_eq!(got, [1, 3]);
}

#[test]
fn the_queue_runs_every_job_on_one_thread_named_after_the_queue() {
    let mut world = World::new();
    let (tx, rx) = mpsc::channel();
    for _ in 0..3 {
        let tx = tx.clone();
        push(
            &mut world,
            Box::new(move || {
                let t = std::thread::current();
                let _ = tx.send((t.id(), t.name().map(str::to_owned)));
            }),
        )
        .expect("積める");
    }

    let got: Vec<_> = (0..3)
        .map(|_| rx.recv_timeout(SPIN_WAIT).expect("仕事が走る"))
        .collect();
    assert!(got.iter().all(|g| g.0 == got[0].0));
    assert_eq!(got[0].1.as_deref(), Some("areka-write-queue"));
}

#[test]
fn records_from_the_queue_thread_reach_the_pushers_log() {
    let mut world = World::new();
    let (tx, rx) = mpsc::channel();

    let ((), events) = capture(|| {
        push(
            &mut world,
            Box::new(move || {
                tracing::warn!(event = "in_the_queue");
                let _ = tx.send(());
            }),
        )
        .expect("積める");
        rx.recv_timeout(SPIN_WAIT).expect("仕事が走る");
    });

    assert_eq!(events_named(&events, "in_the_queue").len(), 1);
}

#[test]
fn close_empties_the_slot_without_waiting_and_the_running_job_finishes() {
    let mut world = World::new();
    let (gate_tx, gate_rx) = mpsc::channel::<()>();
    let (tx, rx) = mpsc::channel();
    let done = tx.clone();
    push(
        &mut world,
        Box::new(move || {
            let _ = gate_rx.recv();
            let _ = done.send(1);
        }),
    )
    .expect("積める");

    close(&mut world);

    assert!(world.get_non_send::<WriteQueue>().is_none());
    gate_tx.send(()).expect("塞いだ仕事が待っている");
    assert_eq!(rx.recv_timeout(SPIN_WAIT), Ok(1));
}

#[test]
fn a_dead_queue_is_dropped_with_one_error_and_the_next_push_starts_a_new_one() {
    let mut world = World::new();
    let (dead, _) = mpsc::channel();
    world.insert_non_send(WriteQueue(dead));
    let (tx, rx) = mpsc::channel();

    let (pushed, events) = capture(|| push(&mut world, signal(&tx, 1)));

    assert_eq!(pushed, Err(()));
    assert_eq!(events_named(&events, "write_queue_failed").len(), 1);
    assert!(world.get_non_send::<WriteQueue>().is_none());
    push(&mut world, signal(&tx, 2)).expect("起こし直して積める");
    assert_eq!(rx.recv_timeout(SPIN_WAIT), Ok(2));
}
