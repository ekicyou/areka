//! UI スレッドの確保の回数を、描いているフレームの外から 1 秒ごとに読む。

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use alloc_count_kit::{AllocSession, AllocTally};
use tracing::Dispatch;
use tracing::dispatcher::{get_default, with_default};

#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

const REPORT: Duration = Duration::from_secs(1);

/// 回ったフレームの数。
pub(super) static FRAMES: AtomicU32 = AtomicU32::new(0);
/// 動きの値を当てた回数。
pub(super) static DRAWS: AtomicU32 = AtomicU32::new(0);

/// 呼んだスレッドの確保を数え始め、1 秒ごとに記録する。
pub(super) fn start() {
    let log = get_default(Dispatch::clone);
    count_from_another_thread(move |session| {
        loop {
            let ((frames, draws), tally) = session.window(|| {
                FRAMES.store(0, Ordering::Relaxed);
                DRAWS.store(0, Ordering::Relaxed);
                std::thread::sleep(REPORT);
                (
                    FRAMES.load(Ordering::Relaxed),
                    DRAWS.load(Ordering::Relaxed),
                )
            });
            with_default(&log, || {
                tracing::info!(
                    frames,
                    draws,
                    allocs = tally.allocs,
                    reallocs = tally.reallocs,
                    bytes = tally.bytes_allocated,
                    per_frame = per_frame(tally, frames),
                    "overflow-probe: allocs"
                );
            });
        }
    });
}

/// 1 フレームあたりの確保と再確保の回数。
fn per_frame(tally: AllocTally, frames: u32) -> f64 {
    (tally.allocs + tally.reallocs) as f64 / f64::from(frames.max(1))
}

/// 数える区間を別のスレッドに持たせ、数える相手を呼んだスレッドにする。
///
/// 区間の持ち主のスレッドは記録が全部捨てられ、フレームの途中で区間を閉じることもできない。
fn count_from_another_thread(run: impl FnOnce(&AllocSession) + Send + 'static) {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let session = AllocSession::begin();
        let _ = tx.send(get_default(Dispatch::clone));
        run(&session);
    });
    let counting = rx.recv().expect("数えるスレッドが区間を始める");
    // 区間の持ち主の受け手は、区間を作ったスレッドに数える印を付ける。
    with_default(&counting, || drop(tracing::info_span!("counted")));
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};

    use super::*;

    #[test]
    fn the_caller_is_counted_while_another_thread_holds_the_window() {
        let gate = Arc::new(Barrier::new(2));
        let (tx, rx) = mpsc::channel();
        let theirs = Arc::clone(&gate);
        count_from_another_thread(move |session| {
            let ((), tally) = session.window(|| {
                theirs.wait();
                drop(std::hint::black_box(vec![0u8; 64]));
                theirs.wait();
            });
            theirs.wait();
            let _ = tx.send(tally);
        });
        gate.wait();
        for _ in 0..3 {
            drop(std::hint::black_box(Box::new(0u64)));
        }
        gate.wait();
        // 受け取りの確保が区間に入らないよう、閉じるのを待つ。
        gate.wait();
        let tally = rx.recv().expect("数える側が数を返す");
        // 持ち主のスレッドの 1 回も同じ区間に入る。
        assert_eq!((tally.allocs, tally.reallocs), (4, 0));
    }

    #[test]
    fn counts_are_divided_by_the_frames() {
        let tally = AllocTally {
            allocs: 50,
            reallocs: 10,
            ..AllocTally::default()
        };
        assert_eq!(per_frame(tally, 120), 0.5);
        assert_eq!(per_frame(AllocTally::default(), 0), 0.0);
    }
}
