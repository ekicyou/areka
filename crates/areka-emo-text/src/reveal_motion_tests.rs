//! 字の動きの姿の関数のテスト。

use dola::time::testing::ms;

use super::{Motion, MotionKind, Pose, pose};

const LEN: u32 = 800;

fn at(kind: MotionKind, elapsed_ms: u32) -> Pose {
    pose(
        Motion {
            kind,
            length: ms(LEN),
        },
        ms(elapsed_ms),
    )
}

fn at_p(kind: MotionKind, eighths: u32) -> Pose {
    at(kind, LEN * eighths / 8)
}

#[test]
fn ends_are_zero_for_every_kind() {
    for kind in [MotionKind::Hop, MotionKind::Swing, MotionKind::Probe] {
        for e in [0, LEN, LEN + 1, LEN * 10] {
            assert_eq!(at(kind, e), Pose::default(), "{kind:?} at {e}");
        }
    }
}

#[test]
fn zero_length_is_zero_pose() {
    let m = Motion {
        kind: MotionKind::Hop,
        length: ms(0),
    };
    assert_eq!(pose(m, ms(0)), Pose::default());
    assert_eq!(pose(m, ms(10)), Pose::default());
}

#[test]
fn hop_peaks_at_fifteen_hundredths_and_is_monotone_on_each_half() {
    assert!((at_p(MotionKind::Hop, 4).dy + 0.15).abs() < 1e-6);
    let dys: Vec<f32> = (1..LEN)
        .step_by(20)
        .map(|e| at(MotionKind::Hop, e).dy)
        .collect();
    let mid = dys.len() / 2;
    assert!(
        dys[..mid].windows(2).all(|w| w[1] < w[0]),
        "rising (dy falls)"
    );
    assert!(
        dys[mid..].windows(2).all(|w| w[1] > w[0]),
        "falling (dy rises)"
    );
    assert!(dys.iter().all(|&d| d < 0.0));
    let p = at_p(MotionKind::Hop, 4);
    assert_eq!((p.dx, p.tilt), (0.0, 0.0));
}

#[test]
fn swing_first_peak_is_clockwise_and_four_peaks_shrink() {
    let peaks: Vec<f32> = [1, 3, 5, 7]
        .map(|k| at_p(MotionKind::Swing, k).tilt)
        .to_vec();
    assert!((12.0..=15.0).contains(&peaks[0]), "{peaks:?}");
    assert!(peaks[0] > 0.0 && peaks[1] < 0.0 && peaks[2] > 0.0 && peaks[3] < 0.0);
    assert!(
        peaks.windows(2).all(|w| w[1].abs() < w[0].abs()),
        "{peaks:?}"
    );
    let p = at_p(MotionKind::Swing, 1);
    assert_eq!((p.dx, p.dy), (0.0, 0.0));
}

#[test]
fn probe_moves_all_three_and_swings_at_least_twice_hop() {
    let p = at_p(MotionKind::Probe, 2);
    assert!(p.dx != 0.0 && p.dy != 0.0 && p.tilt != 0.0, "{p:?}");
    let hop_peak = at_p(MotionKind::Hop, 4).dy.abs();
    let probe_peak = (1..LEN)
        .map(|e| at(MotionKind::Probe, e).dy.abs())
        .fold(0.0, f32::max);
    assert!(probe_peak >= 2.0 * hop_peak, "{probe_peak} vs {hop_peak}");
}

#[test]
fn same_input_same_pose() {
    for kind in [MotionKind::Hop, MotionKind::Swing, MotionKind::Probe] {
        assert_eq!(at(kind, 123), at(kind, 123));
    }
}
