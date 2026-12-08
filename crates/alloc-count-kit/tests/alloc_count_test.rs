//! 確保を数える仕掛けの自己較正（割り当て器を宣言した専用のバイナリ）。

use std::hint::black_box;
use std::sync::{Arc, Barrier};
use std::thread::{self, JoinHandle};

use alloc_count_kit::{AllocSession, CountSessionMarker, CountingAlloc};
use log_capture_kit::CaptureWindowMarker;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc::new();

/// `areka-actor` の `spawn_actor` と同じ順（受け手を引き継いでから `actor` の区間を作る）で起こす。
fn spawn_like_actor(work: impl FnOnce() + Send + 'static) -> JoinHandle<()> {
    let inherited =
        tracing::dispatcher::get_default(|d| d.is::<CaptureWindowMarker>().then(|| d.clone()));
    thread::Builder::new()
        .name("count-actor".to_owned())
        .spawn(move || {
            let _window = inherited.map(|d| tracing::dispatcher::set_default(&d));
            let span = tracing::info_span!("actor");
            let _enter = span.enter();
            work();
        })
        .expect("アクターのスレッドを起こせる")
}

/// 2 つの柵の間で 8 バイトを 1 つ確保して捨てる。
fn alloc_between(gate: &Barrier) {
    gate.wait();
    drop(black_box(Box::new(0u64)));
    gate.wait();
}

#[test]
fn one_allocation_inside_the_window_counts_as_one() {
    let session = AllocSession::begin();
    let (_, tally) = session.window(|| drop(black_box(Box::new(0u64))));
    assert_eq!(tally.allocs, 1);
    assert_eq!(tally.frees, 1);
    assert_eq!(tally.bytes_allocated, 8);
    assert_eq!(tally.live_delta(), 0);
}

#[test]
fn allocations_outside_the_window_are_not_counted() {
    let session = AllocSession::begin();
    let before = black_box(vec![0u8; 64]);
    let (_, tally) = session.window(|| ());
    drop(before);
    let after = black_box(String::from("outside"));
    drop(after);
    assert_eq!(tally, Default::default());
}

#[test]
fn a_thread_without_the_mark_is_not_counted() {
    let session = AllocSession::begin();
    let gate = Arc::new(Barrier::new(2));
    let plain = {
        let gate = Arc::clone(&gate);
        thread::spawn(move || alloc_between(&gate))
    };
    let (_, tally) = session.window(|| {
        gate.wait();
        gate.wait();
    });
    plain.join().expect("印の無いスレッドは panic しない");
    assert_eq!(tally, Default::default());
}

#[test]
fn an_actor_started_under_the_session_counts_its_allocation() {
    let session = AllocSession::begin();
    let gate = Arc::new(Barrier::new(2));
    let actor = {
        let gate = Arc::clone(&gate);
        spawn_like_actor(move || alloc_between(&gate))
    };
    let (_, tally) = session.window(|| {
        gate.wait();
        gate.wait();
    });
    actor.join().expect("アクターは panic しない");
    assert_eq!(tally.allocs, 1);
    assert_eq!(tally.bytes_allocated, 8);
}

#[test]
fn an_actor_left_from_a_previous_session_is_not_counted() {
    let gate = Arc::new(Barrier::new(2));
    let actor = {
        let _old = AllocSession::begin();
        let gate = Arc::clone(&gate);
        spawn_like_actor(move || alloc_between(&gate))
    };
    let session = AllocSession::begin();
    let (_, tally) = session.window(|| {
        gate.wait();
        gate.wait();
    });
    actor.join().expect("アクターは panic しない");
    assert_eq!(tally, Default::default());
}

#[test]
fn the_same_body_twice_gives_the_same_count() {
    let session = AllocSession::begin();
    let body = || {
        black_box(vec![0u8; 32]);
        black_box(String::from("abc"));
    };
    let (_, first) = session.window(body);
    let (_, second) = session.window(body);
    assert_eq!(first.allocs, 2);
    assert_eq!(first, second);
}

#[test]
fn a_box_freed_after_the_window_shows_as_live_delta() {
    let session = AllocSession::begin();
    let (kept, tally) = session.window(|| black_box(Box::new([0u8; 48])));
    drop(kept);
    assert_eq!(tally.allocs, 1);
    assert_eq!(tally.frees, 0);
    assert_eq!(tally.live_delta(), 48);
}

#[test]
fn a_realloc_counts_once_and_adds_the_growth() {
    let session = AllocSession::begin();
    let mut grown: Vec<u8> = Vec::with_capacity(8);
    let (_, tally) = session.window(|| grown.reserve_exact(64));
    assert_eq!(grown.capacity(), 64);
    assert_eq!(tally.reallocs, 1);
    assert_eq!(tally.allocs, 0);
    assert_eq!(tally.bytes_allocated, 56);
    assert_eq!(tally.live_delta(), 56);
}

#[test]
fn sites_are_taken_for_the_first_allocations_only() {
    let session = AllocSession::begin();
    let (_, tally, sites) = session.window_with_sites(1, || {
        drop(black_box(Box::new(0u64)));
        drop(black_box(Box::new([0u8; 24])));
    });
    assert_eq!(tally.allocs, 2, "場所の採取の確保は数に入らない");
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].size, 8);
    assert_eq!(Some(sites[0].thread.as_str()), thread::current().name());
    assert!(!sites[0].backtrace.is_empty());

    let (_, _, none) = session.window_with_sites(4, || ());
    assert!(none.is_empty());
}

#[test]
fn the_session_receiver_answers_both_markers_only_while_it_lives() {
    let answers = || {
        tracing::dispatcher::get_default(|d| {
            (d.is::<CaptureWindowMarker>(), d.is::<CountSessionMarker>())
        })
    };
    {
        let _session = AllocSession::begin();
        assert_eq!(answers(), (true, true));
    }
    assert_eq!(answers(), (false, false));
}
