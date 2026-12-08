//! vblank のスレッドの 1 周（実の `DwmFlush`・待つ側の起こし）が、温まりの後に確保しないこと。
//!
//! 数えるのは Rust の確保だけで、`DwmFlush` の中の `dwmapi.dll` の確保は数の外。

use super::*;
use alloc_count_kit::{AllocSession, AllocTally};

const WARM_UP: usize = 4;
const COUNTED: usize = 8;

/// 本番の `vsync_loop` の 1 周と同じ部品で回す。待つ側は区間の外で据える。
fn one_vblank(session: &AllocSession, event: &Event, extra: bool) -> AllocTally {
    let listener = event.listen();
    let ((), tally) = session.window(|| {
        vsync_once(
            &mut Instant::now,
            // SAFETY: Win32 境界。`DwmFlush` は引数を取らず、次の vblank まで呼んだスレッドを止めるだけ。
            || unsafe { DwmFlush() }.ok(),
            thread::sleep,
            event,
        );
        if extra {
            drop(std::hint::black_box(Box::new(0u64)));
        }
    });
    assert!(
        event_listener::Listener::wait_timeout(listener, Duration::ZERO).is_some(),
        "1 周で待つ側が起きる"
    );
    tally
}

fn count_laps(extra_at: Option<usize>) -> Vec<AllocTally> {
    let session = AllocSession::begin();
    let event = Event::new();
    for _ in 0..WARM_UP {
        one_vblank(&session, &event, false);
    }
    (0..COUNTED)
        .map(|i| one_vblank(&session, &event, extra_at == Some(i)))
        .collect()
}

#[test]
fn one_vblank_lap_does_not_allocate_after_warm_up() {
    for (i, tally) in count_laps(None).iter().enumerate() {
        assert_eq!(tally.allocs, 0, "{i} 周目の確保: {tally:?}");
        assert_eq!(tally.reallocs, 0, "{i} 周目の再確保: {tally:?}");
    }
}

#[test]
fn one_added_allocation_in_a_vblank_lap_turns_the_cage_red() {
    let tallies = count_laps(Some(3));
    let bad: Vec<(usize, u64)> = tallies
        .iter()
        .enumerate()
        .filter(|(_, t)| t.allocs != 0 || t.reallocs != 0)
        .map(|(i, t)| (i, t.allocs))
        .collect();
    assert_eq!(bad, [(3, 1)]);
}
