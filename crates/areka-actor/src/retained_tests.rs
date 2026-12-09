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
    tx.send_burst(Arc::clone(&item)).unwrap();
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
fn the_capacity_grown_by_send_is_kept_after_receiving() {
    let (tx, rx) = retained_channel::<u32>();
    for i in 0..64 {
        tx.send(i).unwrap();
    }
    let grown = rx.capacity();
    assert!(grown >= 64, "{grown}");
    for i in 0..64 {
        assert_eq!(rx.recv(), Ok(i));
    }
    assert_eq!(rx.capacity(), grown, "受けても縮めない");
}

#[test]
fn both_lanes_are_received_in_send_order() {
    let (tx, rx) = retained_channel::<u32>();
    let lanes = [false, true, true, false, true, false, false, true];
    for (i, burst) in lanes.into_iter().enumerate() {
        let i = i as u32;
        if burst {
            tx.send_burst(i).unwrap();
        } else {
            tx.send(i).unwrap();
        }
    }
    drop(tx);
    let got = [
        rx.recv().ok(),
        rx.try_recv().ok(),
        rx.recv_timeout(Duration::ZERO).ok(),
        rx.recv().ok(),
        rx.try_recv().ok(),
        rx.recv_timeout(Duration::ZERO).ok(),
        rx.recv().ok(),
        rx.recv().ok(),
        rx.recv().ok(),
    ];
    assert_eq!(
        got,
        [
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(5),
            Some(6),
            Some(7),
            None
        ]
    );
}

#[test]
fn burst_taken_counts_only_messages_received_from_the_burst_lane() {
    let (tx, rx) = retained_channel::<u32>();
    tx.send(0).unwrap();
    tx.send_burst(1).unwrap();
    tx.send_burst(2).unwrap();
    tx.send(3).unwrap();
    assert_eq!(rx.burst_taken(), 0, "積んだだけでは数えない");
    let mut seen = Vec::new();
    while let Ok(v) = rx.try_recv() {
        seen.push((v, rx.burst_taken()));
    }
    assert_eq!(seen, [(0, 0), (1, 1), (2, 2), (3, 2)]);
}

#[test]
fn capacity_is_the_steady_lane_and_send_burst_does_not_grow_it() {
    let (tx, rx) = retained_channel::<u32>();
    tx.send(0).unwrap();
    let steady = rx.capacity();
    assert_eq!(rx.burst_capacity(), 0);
    for i in 1..=500 {
        tx.send_burst(i).unwrap();
    }
    assert_eq!(
        rx.capacity(),
        steady,
        "トークの列へ積んでも定常の列は伸びない"
    );
    assert!(rx.burst_capacity() >= 500, "{}", rx.burst_capacity());
}

#[test]
fn send_does_not_touch_the_burst_lane() {
    let (tx, rx) = retained_channel::<u32>();
    for i in 0..500 {
        tx.send(i).unwrap();
    }
    assert_eq!(rx.burst_capacity(), 0);
    assert_eq!(rx.burst_taken(), 0);
}

#[test]
fn release_burst_frees_the_burst_lane_only_when_it_is_empty() {
    let (tx, rx) = retained_channel::<u32>();
    tx.send(0).unwrap();
    for i in 1..=64 {
        tx.send_burst(i).unwrap();
    }
    let steady = rx.capacity();
    let grown = rx.burst_capacity();
    for i in 0..=63 {
        assert_eq!(rx.recv(), Ok(i));
    }

    rx.release_burst();
    assert_eq!(rx.burst_capacity(), grown, "積み残しがあるうちは返さない");
    assert_eq!(rx.recv(), Ok(64));

    rx.release_burst();
    assert_eq!(rx.burst_capacity(), 0, "空になったら返す");
    assert_eq!(rx.capacity(), steady, "定常の列の容量は保つ");
    assert_eq!(rx.burst_taken(), 64, "返しても数は戻らない");

    tx.send_burst(65).unwrap();
    tx.send(66).unwrap();
    assert_eq!((rx.recv(), rx.recv()), (Ok(65), Ok(66)));
}

#[test]
fn a_blocked_recv_wakes_on_send_burst() {
    let (tx, rx) = retained_channel::<u32>();
    let sender = thread::spawn(move || {
        thread::sleep(Duration::from_millis(20));
        tx.send_burst(42).unwrap();
    });
    assert_eq!(rx.recv(), Ok(42));
    assert_eq!(rx.recv(), Err(mpsc::RecvError));
    sender.join().unwrap();
}

#[test]
fn send_burst_after_the_receiver_is_dropped_returns_the_value() {
    let (tx, rx) = retained_channel::<u16>();
    drop(rx);
    assert_eq!(tx.send_burst(3), Err(mpsc::SendError(3)));
}

#[test]
fn steady_sends_after_a_released_burst_do_not_allocate() {
    let session = AllocSession::begin();
    let (tx, rx) = retained_channel::<u64>();
    let idle_round = || {
        for i in 0..4 {
            tx.send(i).unwrap();
        }
        for i in 0..4 {
            assert_eq!(rx.try_recv(), Ok(i));
        }
    };
    idle_round();
    for i in 0..500 {
        tx.send_burst(i).unwrap();
    }
    while rx.try_recv().is_ok() {}
    rx.release_burst();
    let (_, tally) = session.window(idle_round);
    assert_eq!((tally.allocs, tally.reallocs), (0, 0), "{tally:?}");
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
    let (gate_tx, gate_rx) = mpsc::channel::<()>();
    let (warmed_tx, warmed_rx) = mpsc::channel::<()>();
    let (tx, actor) = spawn_actor_retained::<u64, _>("retained-echo", move |rx| {
        gate_rx.recv().unwrap();
        for _ in 0..16 {
            echo_tx.send(rx.recv().unwrap()).unwrap();
        }
        warmed_tx.send(()).unwrap();
        while let Ok(v) = rx.recv() {
            echo_tx.send(v).unwrap();
        }
    });
    // 容量は積まれた深さの高水位で決まり、深さはスレッドの走り方で変わる。
    // 温まりの周で両方の列に 16 を積み切って、測る周の深さの上限まで容量を伸ばしておく。
    for i in 0..16 {
        tx.send(i).unwrap();
    }
    gate_tx.send(()).unwrap();
    warmed_rx.recv().unwrap();
    assert!(echo_rx.capacity() >= 16, "{}", echo_rx.capacity());
    for i in 0..16 {
        assert_eq!(echo_rx.recv(), Ok(i));
    }
    let round = || {
        for i in 0..16 {
            tx.send(i).unwrap();
        }
        for i in 0..16 {
            assert_eq!(echo_rx.recv(), Ok(i));
        }
    };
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
