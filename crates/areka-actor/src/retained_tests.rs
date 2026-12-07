//! 容量を保つ受け口が std の `mpsc` と同じに振る舞うことと、温まりの後に確保しないこと。

use super::*;
use crate::spawn_actor_retained;
use alloc_count_kit::AllocSession;
use std::hint::black_box;
use std::sync::mpsc;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

/// 同じ手順を std の `mpsc::channel` と `retained_channel` で回し、結果の表示が同じかを見る。
macro_rules! same_as_std {
    (|$tx:ident, $rx:ident| $body:block) => {{
        let std_out = {
            let ($tx, $rx) = mpsc::channel();
            format!("{:?}", $body)
        };
        let retained_out = {
            let ($tx, $rx) = retained_channel();
            format!("{:?}", $body)
        };
        assert_eq!(retained_out, std_out);
    }};
}

#[test]
fn messages_arrive_in_send_order_then_disconnect() {
    same_as_std!(|tx, rx| {
        for i in 1..=5u32 {
            tx.send(i).unwrap();
        }
        drop(tx);
        (0..6).map(|_| rx.recv()).collect::<Vec<_>>()
    });
}

#[test]
fn try_recv_reports_empty_then_value_then_disconnected() {
    same_as_std!(|tx, rx| {
        let empty = rx.try_recv();
        tx.send(7u8).unwrap();
        let value = rx.try_recv();
        drop(tx);
        (empty, value, rx.try_recv())
    });
}

#[test]
fn recv_timeout_reports_timeout_then_value_then_disconnected() {
    same_as_std!(|tx, rx| {
        let timeout = rx.recv_timeout(Duration::from_millis(10));
        tx.send("a").unwrap();
        let value = rx.recv_timeout(Duration::from_millis(10));
        drop(tx);
        let disconnected = rx.recv_timeout(Duration::from_secs(5));
        let huge = rx.recv_timeout(Duration::MAX);
        (timeout, value, disconnected, huge)
    });
}

#[test]
fn queued_messages_are_received_before_disconnection() {
    same_as_std!(|tx, rx| {
        tx.send(1u8).unwrap();
        drop(tx);
        (rx.try_recv(), rx.recv_timeout(Duration::ZERO), rx.recv())
    });
}

#[test]
fn send_after_the_receiver_is_dropped_returns_the_value() {
    same_as_std!(|tx, rx| {
        drop(rx);
        tx.send(3u16)
    });
}

#[test]
fn disconnection_waits_for_every_cloned_sender() {
    same_as_std!(|tx, rx| {
        let tx2 = tx.clone();
        drop(tx);
        let still_open = rx.try_recv();
        tx2.send(9i32).unwrap();
        let value = rx.recv();
        drop(tx2);
        (still_open, value, rx.recv())
    });
}

#[test]
fn the_receiver_drops_queued_messages_when_dropped() {
    let item = Arc::new(());
    let (tx, rx) = retained_channel();
    tx.send(Arc::clone(&item)).unwrap();
    drop(rx);
    assert_eq!(Arc::strong_count(&item), 1);
    assert!(tx.send(Arc::clone(&item)).is_err());
}

#[test]
fn a_blocked_recv_wakes_on_send_and_on_the_last_sender_drop() {
    let (tx, rx) = retained_channel::<u32>();
    let sender = thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        tx.send(42).unwrap();
        thread::sleep(Duration::from_millis(20));
    });
    assert_eq!(rx.recv(), Ok(42));
    assert_eq!(rx.recv(), Err(mpsc::RecvError));
    sender.join().unwrap();
}

#[test]
fn the_capacity_grown_by_a_burst_is_kept_until_shrunk() {
    let (tx, rx) = retained_channel::<u32>();
    for i in 0..64 {
        tx.send(i).unwrap();
    }
    for _ in 0..62 {
        rx.recv().unwrap();
    }
    let grown = rx.capacity();
    assert!(grown >= 64, "{grown}");
    assert_eq!(rx.capacity(), grown, "受けても縮めない");

    rx.shrink_to(4);
    let shrunk = rx.capacity();
    assert!((4..grown).contains(&shrunk), "{shrunk}");
    assert_eq!((rx.recv(), rx.recv()), (Ok(62), Ok(63)));
}

#[test]
fn send_and_recv_after_warm_up_do_not_allocate() {
    let session = AllocSession::begin();
    let (tx, rx) = retained_channel::<u64>();
    let round = || {
        for i in 0..16 {
            tx.send(i).unwrap();
        }
        for i in 0..8 {
            assert_eq!(rx.recv(), Ok(i));
        }
        for i in 8..16 {
            assert_eq!(rx.try_recv(), Ok(i));
        }
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(1)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
    };
    round();
    let (_, tally) = session.window(round);
    assert_eq!((tally.allocs, tally.reallocs), (0, 0), "{tally:?}");
}

#[test]
fn a_round_trip_through_a_retained_actor_does_not_allocate_after_warm_up() {
    let session = AllocSession::begin();
    let (echo_tx, echo_rx) = retained_channel::<u64>();
    let (tx, actor) = spawn_actor_retained::<u64, _>("retained-echo", move |rx| {
        while let Ok(v) = rx.recv() {
            echo_tx.send(v).unwrap();
        }
    });
    let round = || {
        for i in 0..16 {
            tx.send(i).unwrap();
        }
        for i in 0..16 {
            assert_eq!(echo_rx.recv(), Ok(i));
        }
    };
    round();
    let (_, tally) = session.window(round);
    drop(tx);
    actor.join().unwrap();
    assert_eq!((tally.allocs, tally.reallocs), (0, 0), "{tally:?}");
}

#[test]
fn an_actor_started_under_the_session_counts_its_one_allocation() {
    let session = AllocSession::begin();
    let gate = Arc::new(Barrier::new(2));
    let (_tx, actor) = {
        let gate = Arc::clone(&gate);
        spawn_actor_retained::<(), _>("retained-marked", move |_rx| {
            gate.wait();
            gate.wait();
            drop(black_box(Box::new(0u64)));
            gate.wait();
        })
    };
    gate.wait();
    let (_, tally) = session.window(|| {
        gate.wait();
        gate.wait();
    });
    actor.join().unwrap();
    assert_eq!((tally.allocs, tally.bytes_allocated), (1, 8), "{tally:?}");
}
