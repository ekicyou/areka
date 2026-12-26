use std::f32::consts::TAU;

use super::Limiter;
use crate::dsp::Processor;

const RATE: u32 = 48_000;
/// 先読みの 5 ミリ秒。
const DELAY: usize = 240;
/// 重ねる 10 ミリ秒。
const FADE: usize = 480;

const OFF: u32 = 0;
const ON: u32 = 1;

fn limiter(on: bool, channels: usize) -> Limiter {
    let mut limiter = Limiter::new(on);
    limiter.prepare(RATE, channels);
    limiter
}

/// 決まった乱数の列（-`peak`〜`peak`）。
fn noise(samples: usize, peak: f32) -> Vec<f32> {
    let mut seed = 0x2545_F491_u32;
    (0..samples)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed as f32 / u32::MAX as f32 * 2.0 - 1.0) * peak
        })
        .collect()
}

fn sine(frames: usize, frequency: f32, peak: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| (i as f32 * frequency / RATE as f32 * TAU).sin() * peak)
        .collect()
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

fn run(limiter: &mut Limiter, input: &[f32]) -> Vec<f32> {
    let mut samples = input.to_vec();
    assert_eq!(limiter.process(&mut samples), None);
    samples
}

fn assert_within_full_scale(samples: &[f32]) {
    assert!(samples.iter().all(|sample| sample.abs() <= 1.0));
}

#[test]
fn loud_noise_never_exceeds_full_scale() {
    for rate in [8_000, 44_100, 192_000] {
        for channels in [1, 2, 8] {
            for peak in [1.01, 4.0, 1e30] {
                let mut limiter = Limiter::new(true);
                limiter.prepare(rate, channels);
                let output = run(&mut limiter, &noise(12_000 * channels, peak));
                assert_within_full_scale(&output);
                assert!(peak > 1e20 || output.iter().any(|sample| sample.abs() > 0.5));
            }
        }
    }
}

#[test]
fn sound_within_full_scale_is_only_delayed() {
    for channels in [1, 2, 8] {
        let mut input = noise(5_000 * channels, 1.0);
        input[..6].copy_from_slice(&[1.0, -1.0, -0.0, 0.0, 1e-40, -1e-20]);
        let mut limiter = limiter(true, channels);
        let mut output = Vec::new();
        for block in input.chunks(37 * channels) {
            output.extend(run(&mut limiter, block));
        }
        let delay = DELAY * channels;
        assert_eq!(bits(&output[..delay]), vec![0; delay]);
        assert_eq!(bits(&output[delay..]), bits(&input[..input.len() - delay]));
    }
}

#[test]
fn off_touches_nothing() {
    let mut input = noise(1_000, 3.0);
    input[..4].copy_from_slice(&[-0.0, 1e-40, f32::INFINITY, f32::NAN]);
    let mut limiter = limiter(false, 2);
    assert_eq!(bits(&run(&mut limiter, &input)), bits(&input));
    limiter.set_params(&OFF);
    assert_eq!(bits(&run(&mut limiter, &input)), bits(&input));
}

#[test]
fn value_received_before_any_sound_applies_at_once() {
    let input = noise(2_000, 4.0);
    let expected = run(&mut limiter(true, 2), &input);
    let mut late = limiter(false, 2);
    late.set_params(&ON);
    assert_eq!(bits(&run(&mut late, &input)), bits(&expected));

    late.set_params(&OFF);
    late.prepare(RATE, 2);
    assert_eq!(bits(&run(&mut late, &input)), bits(&input));
}

/// 1 フレームだけの大きな音を、もう片方のチャンネルと前後の小さい音で見る。
#[test]
fn a_peak_lowers_every_channel_smoothly_and_the_level_returns() {
    const PEAK: usize = 1_000;
    let mut input = vec![0.5; 2 * 15_000];
    input[2 * PEAK] = 1_000.0;
    let output = run(&mut limiter(true, 2), &input);
    assert_within_full_scale(&output);

    let peak = PEAK + DELAY;
    assert!((output[2 * peak] - 1.0).abs() < 1e-3);
    let right: Vec<f32> = output[2 * DELAY..]
        .iter()
        .skip(1)
        .step_by(2)
        .copied()
        .collect();
    assert!((right[PEAK] - 0.5 / 1_000.0).abs() < 1e-8);
    for (frame, pair) in output.as_chunks::<2>().0.iter().enumerate().skip(DELAY) {
        assert!(frame == peak || pair[0].to_bits() == pair[1].to_bits());
    }
    let largest = 0.5 / DELAY as f32 + 1e-6;
    assert!(right.windows(2).all(|w| (w[1] - w[0]).abs() <= largest));

    let first = right.iter().position(|&sample| sample != 0.5).unwrap();
    let last = right.iter().rposition(|&sample| sample != 0.5).unwrap();
    assert!((PEAK - DELAY..PEAK).contains(&first), "{first}");
    let milliseconds = (last - PEAK) * 1_000 / RATE as usize;
    assert!((195..=210).contains(&milliseconds), "{milliseconds}");
}

#[test]
fn long_loud_sound_leaves_no_rounding_behind() {
    let mut limiter = Limiter::new(true);
    limiter.prepare(1_000, 1);
    // 1,000 Hz で動かし、少ないサンプルで 5 分の抑えと戻りを通す。
    for (index, block) in noise(300_000, 4.0).chunks_mut(300).enumerate() {
        if index % 2 == 0 {
            block.fill(0.25);
        }
        limiter.process(block);
        assert_within_full_scale(block);
    }
    run(&mut limiter, &[0.0; 300]);
    let quiet = noise(1_000, 1.0);
    let output = run(&mut limiter, &quiet);
    assert_eq!(bits(&output[5..]), bits(&quiet[..995]));
}

/// `switches` のフレームの前で入り切りを変える。初めは切ってある。
fn switched(input: &[f32], switches: &[usize]) -> Vec<f32> {
    let mut limiter = limiter(false, 1);
    let mut output = Vec::new();
    let mut from = 0;
    let mut value = OFF;
    for &at in switches.iter().chain([&input.len()]) {
        output.extend(run(&mut limiter, &input[from..at]));
        value = if value == OFF { ON } else { OFF };
        limiter.set_params(&value);
        from = at;
    }
    output
}

#[test]
fn switching_makes_no_step() {
    for frequency in [100.0, 440.0, 1_000.0, 3_000.0] {
        let input = sine(6_000, frequency, 0.5);
        let own = largest_step(&input);
        // 重ねる 2 つの音の差は 1.0 までなので、重ねで増える段は 1 フレームに 1/FADE まで。
        let allowed = own + 1.0 / FADE as f32 + 1e-5;
        for switches in [
            vec![1_000, 3_000],
            vec![1_000, 1_100, 1_150],
            vec![1_000, 1_500, 1_600, 3_000, 3_200, 3_300],
        ] {
            let step = largest_step(&switched(&input, &switches));
            assert!(
                step <= allowed,
                "{frequency} {switches:?}: {step} > {allowed}"
            );
        }
    }
}

fn largest_step(samples: &[f32]) -> f32 {
    let steps = samples.windows(2).map(|w| (w[1] - w[0]).abs());
    steps.fold(0.0, f32::max)
}

#[test]
fn switching_takes_the_look_ahead_and_the_fade() {
    let input = noise(6_000, 1.0);
    let output = switched(&input, &[1_000, 3_000]);
    let filled = 1_000 + DELAY;
    assert_eq!(bits(&output[..filled]), bits(&input[..filled]));
    assert_ne!(output[filled + 1], input[filled + 1]);
    let settled = filled + FADE;
    assert_ne!(output[settled - 2], input[settled - 2 - DELAY]);
    assert_eq!(
        bits(&output[settled..3_000]),
        bits(&input[settled - DELAY..3_000 - DELAY])
    );
    assert_ne!(output[3_000 + FADE - 2], input[3_000 + FADE - 2]);
    assert_eq!(bits(&output[3_000 + FADE..]), bits(&input[3_000 + FADE..]));
}

#[test]
fn loud_sound_is_clipped_from_switching_on_until_fully_off() {
    let input = noise(6_000, 4.0);
    let output = switched(&input, &[1_000, 3_000]);
    assert_eq!(bits(&output[..1_000]), bits(&input[..1_000]));
    assert_within_full_scale(&output[1_000..3_000 + FADE - 1]);
    assert_eq!(bits(&output[3_000 + FADE..]), bits(&input[3_000 + FADE..]));
}

/// 切る前に抑えていた分が、入れ直した後の小さい音に残らない。
#[test]
fn switching_on_again_starts_from_the_full_level() {
    let mut input = noise(6_000, 0.5);
    input[2_990] = 1_000.0;
    let output = switched(&input, &[1_000, 3_000, 3_500]);
    let settled = 3_500 + DELAY + FADE;
    assert_eq!(
        bits(&output[settled..]),
        bits(&input[settled - DELAY..6_000 - DELAY])
    );
}

#[test]
fn abnormal_values_reach_the_output() {
    for abnormal in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        // 入れた後、重ねている間、効いている間。
        for at in [1_010, 1_400, 1_720, 2_500] {
            let mut input = noise(4_000, 0.5);
            input[at] = abnormal;
            let output = switched(&input, &[1_000]);
            let end = at + DELAY + 1;
            assert!(output[at..end].iter().any(|sample| !sample.is_finite()));
            // 遅れの前の音が混ざる間は、無限大そのものが切られずに出る。
            assert!(at > 1_500 || !output[at].is_finite());
        }
    }
}

#[test]
fn reset_forgets_the_sound_and_keeps_the_switch() {
    let quiet = noise(2_000, 1.0);
    let fresh = run(&mut limiter(true, 1), &quiet);

    let mut limiter = limiter(true, 1);
    run(&mut limiter, &[f32::INFINITY, 50.0, f32::NAN]);
    limiter.reset();
    assert_eq!(bits(&run(&mut limiter, &quiet)), bits(&fresh));

    let mut off = self::limiter(false, 1);
    run(&mut off, &quiet);
    off.set_params(&ON);
    run(&mut off, &quiet[..100]);
    off.reset();
    // 満たし直すので、消した後の無音は混ざらない。
    let output = run(&mut off, &quiet);
    assert_eq!(bits(&output[..DELAY]), bits(&quiet[..DELAY]));
    let settled = DELAY + FADE;
    assert_eq!(
        bits(&output[settled..]),
        bits(&quiet[settled - DELAY..2_000 - DELAY])
    );
}

/// 小さくなり続ける大きな音は、先読みの間の候補を最も多くためる。
#[test]
fn look_ahead_fits_in_the_memory_taken_at_first() {
    let mut limiter = limiter(true, 1);
    let taken = limiter.gain.lowest.capacity();
    let mut fading: Vec<f32> = (0..3_000).map(|i| 4.0 - i as f32 * 1e-3).collect();
    limiter.process(&mut fading);
    assert_eq!(limiter.gain.lowest.len(), DELAY + 1);
    assert_eq!(limiter.gain.lowest.capacity(), taken);
}
