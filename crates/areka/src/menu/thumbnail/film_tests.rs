use std::num::NonZeroU32;
use std::time::Duration;

use areka_emo_atlas::LoopCount;

use super::Film;

const FOREVER: LoopCount = LoopCount::Infinite;

fn times(n: u32) -> LoopCount {
    LoopCount::Finite(NonZeroU32::new(n).unwrap())
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// `(経過, 出すコマ, 次に替わる時刻)` の表を確かめる（時間はミリ秒）。
#[track_caller]
fn check(delays: &[u32], loop_count: LoopCount, table: &[(u64, usize, Option<u64>)]) {
    let film = Film::new(delays, loop_count).expect("動く絵");
    for &(elapsed, frame, next) in table {
        assert_eq!(
            film.frame_at(ms(elapsed)),
            (frame, next.map(ms)),
            "elapsed {elapsed} ms"
        );
    }
}

#[test]
fn a_frame_changes_exactly_at_its_end() {
    check(
        &[100, 30, 7],
        FOREVER,
        &[
            (0, 0, Some(100)),
            (99, 0, Some(100)),
            (100, 1, Some(130)),
            (129, 1, Some(130)),
            (130, 2, Some(137)),
            (137, 0, Some(237)),
        ],
    );
    let film = Film::new(&[100, 30], FOREVER).unwrap();
    assert_eq!(
        film.frame_at(Duration::from_nanos(99_999_999)),
        (0, Some(ms(100)))
    );
}

#[test]
fn a_late_call_skips_to_the_frame_of_the_elapsed_time() {
    check(
        &[10, 10, 10],
        FOREVER,
        &[(25, 2, Some(30)), (1_000_015, 2, Some(1_000_020))],
    );
}

#[test]
fn a_counted_loop_stops_on_the_last_frame() {
    check(
        &[10, 20],
        times(2),
        &[
            (30, 0, Some(40)),
            (40, 1, Some(60)),
            (59, 1, Some(60)),
            (60, 1, None),
            (u64::MAX, 1, None),
        ],
    );
}

#[test]
fn zero_delay_frames_are_skipped() {
    check(
        &[0, 10, 0, 0, 5, 0],
        times(2),
        &[
            (0, 1, Some(10)),
            (10, 4, Some(15)),
            (15, 1, Some(25)),
            (25, 4, Some(30)),
            (30, 5, None),
        ],
    );
}

#[test]
fn one_frame_or_a_zero_total_is_not_a_film() {
    assert!(Film::new(&[], FOREVER).is_none());
    assert!(Film::new(&[0], FOREVER).is_none());
    assert!(Film::new(&[100], FOREVER).is_none());
    assert!(Film::new(&[0, 0, 0], times(3)).is_none());
}

#[test]
fn huge_delays_and_elapsed_times_do_not_overflow() {
    let max = u64::from(u32::MAX);
    let end = 2 * max * (1 << 30);
    check(
        &[u32::MAX, u32::MAX],
        times(1 << 30),
        &[
            (max, 1, Some(2 * max)),
            (end - 1, 1, Some(end)),
            (end, 1, None),
        ],
    );
    // 次の時刻が `Duration` に収まらないときは、止まった扱いにする。
    let film = Film::new(&[u32::MAX, u32::MAX], FOREVER).unwrap();
    assert_eq!(film.frame_at(Duration::MAX).1, None);
}
