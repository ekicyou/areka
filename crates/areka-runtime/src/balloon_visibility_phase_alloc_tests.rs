//! 温まりの後、トークの無い待機のフレームでバルーンの見え方の相が確保しないこと。

use std::sync::mpsc;

use alloc_count_kit::{AllocSession, AllocTally};
use areka_placement::seat::SeatMapForTest;
use dola::time::testing::at_ms;
use wintf::ecs::FrameTime;

use super::test_support::{attach_headless, runtime, world_at};
use super::*;
use crate::frame::shared_test_support::wiring_with;
use crate::frame::test_support::synth_assets;

/// 装着済みの 2 つのバルーンで、16ms ごとのフレームを `frames` 個数える。`extra_at` 番目のフレームで確保を 1 つ足す。
fn counted_idle_frames(frames: usize, extra_at: Option<usize>) -> Vec<AllocTally> {
    let _ = super::super::configured_timeout();
    let (_lifecycle_tx, lifecycle_rx) = mpsc::channel::<TalkLifecycleSignal>();
    let mut wiring = wiring_with(synth_assets(&[]), runtime(), EmoPresenter::new());
    wiring.lifecycle_rx = lifecycle_rx;
    let mut world = world_at(at_ms(0));
    world.put_first_seat_map(BalloonHover::default());
    for scope in [0, 1] {
        wiring
            .balloon_models
            .insert(scope, areka_parsers::balloon::parse_str("", None));
        attach_headless(&mut wiring.presenter, &mut world, scope);
    }

    let session = AllocSession::begin();
    let mut t = 0;
    let mut frame = |world: &mut World, extra: bool| {
        world.resource_mut::<FrameTime>().0 = at_ms(t);
        t += 16;
        run_balloon_visibility_phase(&mut wiring, GhostSeatId::FIRST, world);
        if extra {
            drop(std::hint::black_box(Box::new(0u64)));
        }
    };
    for _ in 0..3 {
        frame(&mut world, false);
    }
    (0..frames)
        .map(|n| session.window(|| frame(&mut world, extra_at == Some(n))).1)
        .collect()
}

#[test]
fn idle_balloon_visibility_frames_allocate_nothing_after_warm_up() {
    for (n, tally) in counted_idle_frames(60, None).iter().enumerate() {
        assert_eq!(tally.allocs, 0, "{n} 番目のフレーム: {tally:?}");
        assert_eq!(tally.reallocs, 0, "{n} 番目のフレーム: {tally:?}");
    }
}

#[test]
fn one_added_allocation_in_an_idle_frame_turns_the_cage_red() {
    let counts = counted_idle_frames(60, Some(20));
    let bad: Vec<usize> = (0..counts.len())
        .filter(|&n| counts[n].allocs != 0 || counts[n].reallocs != 0)
        .collect();
    assert_eq!(bad, [20]);
    assert_eq!(counts[20].allocs, 1);
}
