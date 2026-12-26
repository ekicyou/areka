use std::f64::consts::TAU;

use super::{centers, solve};
use crate::dsp::section::{GROUP, GroupState, Section, process, usable};

const COUNTS: [usize; 4] = [5, 10, 15, 31];

/// 決まった乱数のゲインの列（-24〜24）。
fn random_gains(count: usize, seed: &mut u32) -> Vec<f32> {
    (0..count)
        .map(|_| {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 17;
            *seed ^= *seed << 5;
            *seed as f32 / u32::MAX as f32 * 48.0 - 24.0
        })
        .collect()
}

fn gain_sets(count: usize) -> Vec<Vec<f32>> {
    let alternating = |first: f32| {
        (0..count)
            .map(|i| if i % 2 == 0 { first } else { -first })
            .collect()
    };
    let mut single = vec![0.0; count];
    single[count / 2] = 24.0;
    let mut seed = 0x2545_F491;
    vec![
        vec![24.0; count],
        vec![-24.0; count],
        alternating(24.0),
        alternating(-24.0),
        single,
        random_gains(count, &mut seed),
        random_gains(count, &mut seed),
    ]
}

/// 1 サンプルだけの音を通した結果から、`frequencies` での大きさ（dB）を求める。
fn measured(sections: &[Section], frequencies: &[f32], rate: u32, seconds: usize) -> Vec<f64> {
    let mut samples = vec![0.0; rate as usize * seconds];
    samples[0] = 1.0;
    for chunk in sections.chunks(GROUP) {
        let mut group = [Section::PASS_THROUGH; GROUP];
        group[..chunk.len()].copy_from_slice(chunk);
        process(&group, &mut [GroupState::default()], &mut samples);
    }
    // 中心の周波数は 0.5 Hz の倍数なので、2 秒ごとに重ねて足しても和は変わらない。
    let mut folded = vec![0.0; rate as usize * 2];
    for part in samples.chunks(folded.len()) {
        for (sum, &sample) in folded.iter_mut().zip(part) {
            *sum += f64::from(sample);
        }
    }
    let decibels = |&frequency: &f32| {
        let turn = TAU * f64::from(frequency) / f64::from(rate);
        let (re, im) = folded
            .iter()
            .enumerate()
            .fold((0.0, 0.0), |(re, im), (i, x)| {
                let (sin, cos) = (turn * i as f64).sin_cos();
                (re + x * cos, im + x * sin)
            });
        20.0 * f64::hypot(re, im).log10()
    };
    frequencies.iter().map(decibels).collect()
}

#[track_caller]
fn assert_levels(count: usize, rate: u32, seconds: usize) {
    let limit = usable(rate as f32);
    let made: Vec<f32> = centers(count)
        .unwrap()
        .iter()
        .copied()
        .filter(|&center| center <= limit)
        .collect();
    for gains in gain_sets(count) {
        let sections = solve(&gains, rate as f32);
        assert_eq!(sections.len(), made.len(), "{count} bands at {rate} Hz");
        let levels = measured(&sections, &made, rate, seconds);
        for ((level, &gain), center) in levels.iter().zip(&gains).zip(&made) {
            assert!(
                (level - f64::from(gain)).abs() < 0.5,
                "{count} bands at {rate} Hz: {level} dB instead of {gain} dB at {center} Hz"
            );
        }
    }
}

#[test]
fn centers_match_the_ukadoc_table() {
    assert_eq!(
        centers(5).unwrap(),
        [63.0, 250.0, 1_000.0, 4_000.0, 16_000.0]
    );
    assert_eq!(
        centers(10).unwrap(),
        [
            32.0, 64.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0
        ]
    );
    assert_eq!(
        centers(15).unwrap(),
        [
            25.0, 40.0, 63.0, 100.0, 160.0, 250.0, 400.0, 630.0, 1_000.0, 1_600.0, 2_500.0,
            4_000.0, 6_300.0, 10_000.0, 16_000.0
        ]
    );
    assert_eq!(
        centers(31).unwrap(),
        [
            20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0,
            400.0, 500.0, 630.0, 800.0, 1_000.0, 1_250.0, 1_600.0, 2_000.0, 2_500.0, 3_150.0,
            4_000.0, 5_000.0, 6_300.0, 8_000.0, 10_000.0, 12_500.0, 16_000.0, 20_000.0
        ]
    );
    for count in [0, 1, 6, 30, 32] {
        assert_eq!(centers(count), None);
    }
}

#[test]
fn few_bands_have_the_requested_levels_at_their_centers() {
    for rate in [8_000, 22_050, 44_100, 48_000] {
        for count in [5, 10, 15] {
            assert_levels(count, rate, 2);
        }
    }
}

#[test]
fn thirty_one_bands_have_the_requested_levels_at_44100_hz() {
    assert_levels(31, 44_100, 4);
}

#[test]
fn thirty_one_bands_have_the_requested_levels_at_48000_hz() {
    assert_levels(31, 48_000, 4);
}

#[test]
fn thirty_one_bands_have_the_requested_levels_at_low_rates() {
    for rate in [8_000, 22_050] {
        assert_levels(31, rate, 4);
    }
}

#[test]
fn bands_too_high_for_the_rate_are_not_made() {
    for (rate, made) in [
        (48_000.0, 31),
        (44_100.0, 30),
        (22_050.0, 27),
        (8_000.0, 23),
    ] {
        assert_eq!(solve(&[6.0; 31], rate).len(), made);
    }
    let mut gains = [0.0; 31];
    gains[30] = 24.0;
    assert!(solve(&gains, 44_100.0).is_empty());
    assert!(solve(&[24.0; 5], 100.0).is_empty());
}

#[test]
fn no_section_is_made_without_gain() {
    assert!(solve(&[], 48_000.0).is_empty());
    for count in COUNTS {
        assert!(solve(&vec![0.0; count], 48_000.0).is_empty());
    }
}

#[test]
fn every_rate_converges_for_random_gains() {
    let mut seed = 0x9E37_79B9;
    for rate in [
        8_000.0, 11_025.0, 16_000.0, 22_050.0, 35_600.0, 96_000.0, 192_000.0,
    ] {
        for count in COUNTS {
            for _ in 0..3 {
                let gains = random_gains(count, &mut seed);
                let sections = solve(&gains, rate);
                assert!(!sections.is_empty());
                for (&center, &gain) in centers(count)
                    .unwrap()
                    .iter()
                    .zip(&gains)
                    .take(sections.len())
                {
                    let total: f64 = sections
                        .iter()
                        .map(|section| section.bell_response(center, rate).0)
                        .sum();
                    assert!(
                        (total - f64::from(gain)).abs() < 0.01,
                        "{count} bands at {rate} Hz: {total} dB instead of {gain} dB at {center} Hz"
                    );
                }
            }
        }
    }
}
