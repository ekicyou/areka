use super::*;
use crate::table::{LoopAnimation, LoopFrame, LoopTrigger};
use crate::test_support::draw_frame;
use crate::timeline::seeded_rng;
use dola::time::testing::{at_ms, ms};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

fn range(min_ms: u32, max_ms: u32) -> FrameWait {
    FrameWait { min_ms, max_ms }
}

fn frame(wait: FrameWait) -> LoopFrame {
    LoopFrame {
        wait,
        ..draw_frame(10, TimeSpan::ZERO)
    }
}

fn anim(id: u32, trigger: LoopTrigger, waits: &[FrameWait]) -> LoopAnimation {
    LoopAnimation {
        id,
        gate: id,
        trigger,
        needs_bind: false,
        once_first: false,
        hover: None,
        options: Default::default(),
        frames: waits.iter().copied().map(frame).collect(),
    }
}

const PACED: LoopTrigger = LoopTrigger::Always {
    lap: LapLength::Paced,
    laps: None,
};

fn counting_rng(calls: &Arc<AtomicU32>, value: u32) -> LoopRng {
    let calls = Arc::clone(calls);
    Box::new(move |_| {
        calls.fetch_add(1, Ordering::Relaxed);
        value
    })
}

fn ranged_pace(seed: u64) -> Pace {
    let a = anim(3, PACED, &[range(0, 1000)]);
    Pace::start(&a, at_ms(0), &mut seeded_rng(seed))
}

#[test]
fn pace_is_copy_without_heap() {
    fn assert_copy<T: Copy>() {}
    assert_copy::<Pace>();
    assert!(!std::mem::needs_drop::<Pace>());
}

#[test]
fn same_seed_gives_same_waits() {
    let (a, b) = (ranged_pace(7), ranged_pace(7));
    let w = range(0, 1000);
    for lap in 0..8 {
        for k in 0..8 {
            assert_eq!(a.wait(lap, k, w), b.wait(lap, k, w));
        }
    }
}

#[test]
fn different_seeds_give_different_waits() {
    let (a, b) = (ranged_pace(1), ranged_pace(2));
    let w = range(0, 1000);
    let seq = |p: Pace| (0..16).map(|k| p.wait(0, k, w)).collect::<Vec<_>>();
    assert_ne!(seq(a), seq(b));
}

#[test]
fn same_draw_with_other_animation_id_gives_other_waits() {
    let w = range(0, 1000);
    let pace_of = |id| {
        let mut same_draw: LoopRng = Box::new(|_| 5);
        Pace::start(&anim(id, PACED, &[w]), at_ms(0), &mut same_draw)
    };
    let seq = |p: Pace| (0..16).map(|k| p.wait(0, k, w)).collect::<Vec<_>>();
    assert_ne!(seq(pace_of(1)), seq(pace_of(2)));
}

#[test]
fn equal_min_and_max_is_always_that_value() {
    let p = ranged_pace(9);
    for lap in 0..32 {
        for k in 0..32 {
            assert_eq!(p.wait(lap, k, range(40, 40)), ms(40));
        }
    }
}

#[test]
fn picked_waits_cover_the_range_evenly_and_inclusively() {
    const SEEDS: u64 = 20_000;
    let w = range(100, 109);
    let mut counts = [0u32; 10];
    for seed in 0..SEEDS {
        let pick = ranged_pace(seed).wait(0, 0, w);
        assert!(pick >= ms(100) && pick <= ms(109), "{pick:?}");
        let i = (pick.as_ticks() - ms(100).as_ticks()) / ms(1).as_ticks();
        counts[i as usize] += 1;
    }
    for (i, &c) in counts.iter().enumerate() {
        assert!((1800..=2200).contains(&c), "値 {i} が {c} 回");
    }
}

#[test]
fn picked_waits_stay_in_range_across_laps_and_frames() {
    let p = ranged_pace(11);
    for lap in 0..64 {
        for k in 0..64 {
            let pick = p.wait(lap, k, range(30, 35));
            assert!(pick >= ms(30) && pick <= ms(35), "{pick:?}");
        }
    }
}

#[test]
fn widest_range_does_not_overflow() {
    let p = ranged_pace(13);
    for k in 0..64 {
        let pick = p.wait(0, k, range(u32::MAX - 1, u32::MAX));
        assert!(pick >= ms(u32::MAX - 1) && pick <= ms(u32::MAX));
        let _ = p.wait(0, k, range(0, u32::MAX));
    }
}

#[test]
fn start_without_range_does_not_draw() {
    let calls = Arc::new(AtomicU32::new(0));
    let a = anim(1, LoopTrigger::Runonce, &[FrameWait::fixed(50)]);
    let p = Pace::start(&a, at_ms(0), &mut counting_rng(&calls, 5));
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    assert_eq!(p.wait(0, 0, FrameWait::fixed(50)), ms(50));
}

#[test]
fn start_with_range_draws_exactly_once() {
    let calls = Arc::new(AtomicU32::new(0));
    let a = anim(1, LoopTrigger::Runonce, &[range(10, 20), range(10, 20)]);
    let p = Pace::start(&a, at_ms(0), &mut counting_rng(&calls, 5));
    for k in 0..4 {
        let _ = p.wait(0, k, range(10, 20));
    }
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[test]
fn rest_reads_every_frame_at_its_minimum() {
    assert_eq!(Pace::REST.wait(0, 0, range(20, 900)), ms(20));
    assert_eq!(Pace::REST.wait(5, 3, range(0, 900)), TimeSpan::ZERO);
}

#[test]
fn new_lap_picks_again_and_same_lap_repeats() {
    let p = ranged_pace(17);
    let w = range(0, 1000);
    let laps: Vec<_> = (0..16).map(|lap| p.wait(lap, 0, w)).collect();
    assert!(laps.windows(2).any(|pair| pair[0] != pair[1]));
    assert_eq!(p.wait(4, 0, w), laps[4]);
}

#[test]
fn lap_total_sums_the_picked_waits_of_that_lap() {
    let a = anim(
        3,
        PACED,
        &[range(10, 20), FrameWait::fixed(5), range(0, 100)],
    );
    let p = Pace::start(&a, at_ms(0), &mut seeded_rng(21));
    for lap in 0..8 {
        let sum = (0..3).fold(TimeSpan::ZERO, |s, k| s + p.wait(lap, k, a.frames[k].wait));
        assert_eq!(p.lap_total(&a.frames, lap), sum);
    }
}

#[test]
fn advance_moves_anchor_to_the_lap_containing_now() {
    let a = anim(3, PACED, &[range(10, 20), range(10, 20)]);
    let mut p = Pace::start(&a, at_ms(1000), &mut seeded_rng(23));
    let first = p.lap_total(&a.frames, 0);
    p.advance(&a.frames, at_ms(1000) + first - ms(1));
    assert_eq!((p.lap, p.lap_start), (0, at_ms(1000)));
    p.advance(&a.frames, at_ms(1000) + first);
    assert_eq!((p.lap, p.lap_start), (1, at_ms(1000) + first));

    let mut q = Pace::start(&a, at_ms(1000), &mut seeded_rng(23));
    q.advance(&a.frames, at_ms(1500));
    let mut start = at_ms(1000);
    for lap in 0..q.lap {
        start = start + q.lap_total(&a.frames, lap);
    }
    assert_eq!(q.lap_start, start);
    assert!(q.lap_start <= at_ms(1500));
    assert!(at_ms(1500) < q.lap_start + q.lap_total(&a.frames, q.lap));
    assert_eq!(q.first_lap, 0);
}

#[test]
fn advance_stops_at_the_catch_up_cap_and_re_anchors_beyond_it() {
    let a = anim(3, PACED, &[FrameWait::fixed(10)]);
    let mut p = Pace::start(&a, at_ms(0), &mut seeded_rng(0));
    p.advance(&a.frames, at_ms(10 * PACE_CATCH_UP_LAPS as i64));
    assert_eq!((p.lap, p.first_lap), (PACE_CATCH_UP_LAPS, 0));

    let mut q = Pace::start(&a, at_ms(0), &mut seeded_rng(0));
    let now = at_ms(10 * PACE_CATCH_UP_LAPS as i64 + 10);
    q.advance(&a.frames, now);
    assert_eq!(q.lap_start, now);
    assert_eq!(q.first_lap, q.lap);
    assert!(q.lap > PACE_CATCH_UP_LAPS);
}

#[test]
fn advance_re_anchors_at_now_when_the_lap_total_is_zero() {
    let a = anim(3, PACED, &[range(0, 0), FrameWait::fixed(0)]);
    let mut p = Pace::start(&a, at_ms(100), &mut seeded_rng(0));
    p.advance(&a.frames, at_ms(250));
    assert_eq!(p.lap_start, at_ms(250));
    assert_eq!(p.lap, 1);
    assert_eq!(p.first_lap, 1);
}

#[test]
fn advance_keeps_a_zero_total_lap_for_the_same_now_and_re_anchors_for_a_later_now() {
    let a = anim(3, PACED, &[range(0, 0), FrameWait::fixed(0)]);
    let mut p = Pace::start(&a, at_ms(100), &mut seeded_rng(0));
    p.advance(&a.frames, at_ms(250));
    p.advance(&a.frames, at_ms(250));
    assert_eq!((p.lap, p.lap_start, p.first_lap), (1, at_ms(250), 1));
    p.advance(&a.frames, at_ms(300));
    assert_eq!((p.lap, p.lap_start, p.first_lap), (2, at_ms(300), 2));
}

#[test]
fn locate_divides_a_fixed_always_by_its_period() {
    let a = anim(
        3,
        LoopTrigger::Always {
            lap: LapLength::Fixed(ms(100)),
            laps: None,
        },
        &[FrameWait::fixed(100)],
    );
    let p = Pace::start(&a, at_ms(50), &mut seeded_rng(0));
    assert_eq!(p.locate(&a, at_ms(50), at_ms(380)), (3, ms(30)));
}

#[test]
fn locate_on_a_single_play_is_the_elapsed_time() {
    let a = anim(3, LoopTrigger::Runonce, &[range(10, 90)]);
    let p = Pace::start(&a, at_ms(50), &mut seeded_rng(0));
    assert_eq!(p.locate(&a, at_ms(50), at_ms(170)), (0, ms(120)));
}

#[test]
fn locate_on_a_paced_always_counts_from_the_anchor() {
    let a = anim(3, PACED, &[range(10, 20), range(10, 20)]);
    let mut p = Pace::start(&a, at_ms(0), &mut seeded_rng(29));
    p.advance(&a.frames, at_ms(200));
    let here = p.lap_start + ms(3);
    assert_eq!(p.locate(&a, at_ms(0), here), (p.lap, ms(3)));

    let prev = p.lap_total(&a.frames, p.lap - 1);
    let back = p.lap_start - prev + ms(2);
    assert_eq!(p.locate(&a, at_ms(0), back), (p.lap - 1, ms(2)));

    let next = p.lap_start + p.lap_total(&a.frames, p.lap) + ms(1);
    assert_eq!(p.locate(&a, at_ms(0), next), (p.lap + 1, ms(1)));
}

#[test]
fn locate_does_not_reach_before_the_re_anchored_lap() {
    let a = anim(3, PACED, &[FrameWait::fixed(10)]);
    let mut p = Pace::start(&a, at_ms(0), &mut seeded_rng(0));
    let now = at_ms(10 * PACE_CATCH_UP_LAPS as i64 + 15);
    p.advance(&a.frames, now);
    assert_eq!(
        p.locate(&a, at_ms(0), now - ms(5)),
        (p.first_lap, TimeSpan::ZERO)
    );
}

#[test]
fn locate_with_rest_on_a_paced_always_divides_by_the_shortest_lap() {
    let a = anim(3, PACED, &[range(20, 90), range(30, 90)]);
    assert_eq!(Pace::REST.locate(&a, at_ms(0), at_ms(110)), (2, ms(10)));
    let laps = LoopTrigger::Always {
        lap: LapLength::Paced,
        laps: NonZeroU32::new(2),
    };
    let b = LoopAnimation { trigger: laps, ..a };
    assert_eq!(Pace::REST.locate(&b, at_ms(0), at_ms(60)), (1, ms(10)));
}

#[test]
fn locate_with_rest_on_a_paced_always_without_minimum_divides_by_the_longest_lap() {
    let a = anim(3, PACED, &[range(0, 40), range(0, 60)]);
    assert_eq!(Pace::REST.locate(&a, at_ms(0), at_ms(250)), (2, ms(50)));
}

fn stop_frame_at(waits: &[FrameWait], stop: usize) -> Vec<LoopFrame> {
    let mut frames: Vec<LoopFrame> = waits.iter().copied().map(frame).collect();
    frames[stop].surface_id = -1;
    frames
}

#[test]
fn start_at_frame_shows_the_frame_at_at_and_the_next_after_its_wait() {
    let a = anim(1, LoopTrigger::Runonce, &[FrameWait::fixed(100); 4]);
    let at = at_ms(1000);
    let (started, pace) = Pace::start_at_frame(&a, 1, at, &mut seeded_rng(0)).unwrap();
    assert_eq!(started, at_ms(800));
    let status = |t| crate::timeline::frame_at(&a.frames, &pace, elapsed_since(t, started));
    assert_eq!(status(at - ms(1)), crate::timeline::FrameStatus::Active(0));
    assert_eq!(status(at), crate::timeline::FrameStatus::Active(1));
    assert_eq!(status(at + ms(99)), crate::timeline::FrameStatus::Active(1));
    assert_eq!(
        status(at + ms(100)),
        crate::timeline::FrameStatus::Active(2)
    );
}

#[test]
fn start_at_frame_with_range_waits_counts_the_next_wait_from_at_and_repeats_per_seed() {
    let w = range(10, 500);
    let a = anim(4, PACED, &[w; 5]);
    let at = at_ms(5000);
    let (started, pace) = Pace::start_at_frame(&a, 2, at, &mut seeded_rng(9)).unwrap();
    assert_eq!(
        Pace::start_at_frame(&a, 2, at, &mut seeded_rng(9)),
        Some((started, pace))
    );
    assert_eq!(pace.lap_start, started);
    let next = at + pace.wait(0, 3, w);
    let frame_of = |t| {
        let (lap, in_lap) = pace.locate(&a, started, t);
        crate::timeline::current_frame_index(&a.frames, &pace, lap, in_lap)
    };
    assert_eq!(frame_of(at), Some(2));
    assert_eq!(frame_of(next - ms(1)), Some(2));
    assert_eq!(frame_of(next), Some(3));
}

#[test]
fn start_at_frame_refuses_a_frame_after_a_stop_frame_unless_always() {
    let mut a = anim(1, LoopTrigger::Runonce, &[FrameWait::fixed(100); 4]);
    a.frames = stop_frame_at(&[FrameWait::fixed(100); 4], 1);
    assert_eq!(
        Pace::start_at_frame(&a, 2, at_ms(1000), &mut seeded_rng(0)),
        None
    );
    assert_eq!(
        Pace::start_at_frame(&a, 1, at_ms(1000), &mut seeded_rng(0)),
        None
    );
    assert!(Pace::start_at_frame(&a, 0, at_ms(1000), &mut seeded_rng(0)).is_some());
    a.trigger = PACED;
    assert!(Pace::start_at_frame(&a, 2, at_ms(1000), &mut seeded_rng(0)).is_some());
}

#[test]
fn start_at_frame_refuses_an_uncomputable_start_or_a_missing_frame() {
    let a = anim(1, LoopTrigger::Runonce, &[FrameWait::fixed(100); 2]);
    assert_eq!(
        Pace::start_at_frame(&a, 0, TimePoint::MIN, &mut seeded_rng(0)),
        None
    );
    assert_eq!(
        Pace::start_at_frame(&a, 2, at_ms(1000), &mut seeded_rng(0)),
        None
    );
}
