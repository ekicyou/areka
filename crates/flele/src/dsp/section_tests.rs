use std::array;
use std::f32::consts::SQRT_2;
use std::f64::consts::TAU;

use super::{Coefficients, GROUP, GroupState, Section, plain, process, process_moving, usable};

const RATE: f32 = 48_000.0;

fn group(sections: &[Section]) -> [Section; GROUP] {
    array::from_fn(|i| sections.get(i).copied().unwrap_or(Section::PASS_THROUGH))
}

/// 正弦波を通し、落ち着いた後の 1 秒の大きさを、入れた大きさとの比で返す。
fn magnitude(sections: &[Section], frequency: f32, sample_rate: f32) -> f64 {
    let second = sample_rate as usize;
    let phase = |i: usize| TAU * f64::from(frequency) * i as f64 / f64::from(sample_rate);
    let mut samples: Vec<f32> = (0..second * 2).map(|i| phase(i).sin() as f32).collect();
    process(&group(sections), &mut [GroupState::default()], &mut samples);
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &sample) in samples.iter().enumerate().skip(second) {
        re += f64::from(sample) * phase(i).cos();
        im += f64::from(sample) * phase(i).sin();
    }
    re.hypot(im) * 2.0 / second as f64
}

#[track_caller]
fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual / expected - 1.0).abs() < 0.01,
        "{actual} is not near {expected}"
    );
}

/// 決まった乱数の列（-1〜1）。
fn noise(len: usize) -> Vec<f32> {
    let mut seed = 0x2545_F491_u32;
    (0..len)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32 * 2.0 - 1.0
        })
        .collect()
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

fn mixed() -> [Section; GROUP] {
    group(&[
        Section::bell(63.0, 1.4, 12.0, RATE),
        Section::bell(1_000.0, 1.4, -24.0, RATE),
        Section::high_pass(300.0, RATE),
        Section::low_pass(3_400.0, RATE),
    ])
}

#[test]
fn bell_response_matches_the_processed_sound() {
    for gain in [-24.0, 6.0, 40.0] {
        let bell = |gain| Section::bell(1_000.0, 1.4, gain, RATE);
        for frequency in [250.0, 1_000.0, 1_300.0, 9_000.0] {
            let (level, slope) = bell(gain).bell_response(frequency, RATE);
            let expected = magnitude(&[bell(gain)], frequency, RATE);
            assert_near(10_f64.powf(level / 20.0), expected);
            let raised = bell(gain + 0.1).bell_response(frequency, RATE).0;
            assert!((raised - level - slope * 0.1).abs() < 0.001);
        }
    }
}

#[test]
fn low_pass_keeps_below_the_cutoff_and_reduces_above_it() {
    let sections = [Section::low_pass(1_000.0, RATE)];
    assert_near(magnitude(&sections, 100.0, RATE), 1.0);
    assert_near(magnitude(&sections, 1_000.0, RATE), 0.5_f64.sqrt());
    assert!(magnitude(&sections, 4_000.0, RATE) < 0.07);
    assert!(magnitude(&sections, 16_000.0, RATE) < 0.004);
}

#[test]
fn band_pass_keeps_only_between_its_edges() {
    for (low, high) in [(300.0, 3_400.0), (20.0, 15_000.0), (1_000.0, 2_000.0)] {
        let sections = [Section::high_pass(low, RATE), Section::low_pass(high, RATE)];
        let center = magnitude(&sections, (low * high).sqrt().round(), RATE);
        assert!(center > 0.75, "{low}-{high}: {center}");
        for outside in [low / 4.0, (high * 4.0).min(23_000.0)] {
            let reduced = magnitude(&sections, outside, RATE);
            assert!(reduced < 0.07, "{low}-{high} at {outside}: {reduced}");
        }
    }

    let phone = [
        Section::high_pass(300.0, RATE),
        Section::low_pass(3_400.0, RATE),
    ];
    assert_near(magnitude(&phone, 1_000.0, RATE), 1.0);
    assert_near(magnitude(&phone, 300.0, RATE), 0.5_f64.sqrt());
    assert_near(magnitude(&phone, 3_400.0, RATE), 0.5_f64.sqrt());
}

#[test]
fn frequencies_above_the_limit_use_the_limit() {
    let rate = 22_050.0;
    assert_eq!(usable(rate), 9_922.5);
    for make in [Section::low_pass, Section::high_pass] {
        for frequency in [9_923.0, 11_025.0, 20_000.0] {
            assert_eq!(make(frequency, rate), make(9_922.5, rate));
        }
        assert_ne!(make(9_900.0, rate), make(9_922.5, rate));
        assert_near(
            magnitude(&[make(20_000.0, rate)], 9_922.0, rate),
            0.5_f64.sqrt(),
        );
    }
    assert_near(
        magnitude(&[Section::low_pass(20_000.0, rate)], 1_000.0, rate),
        1.0,
    );
    assert!(magnitude(&[Section::high_pass(20_000.0, rate)], 1_000.0, rate) < 0.01);
}

#[test]
fn bell_changes_only_around_its_center() {
    for gain in [-24.0, -6.0, 6.0, 24.0] {
        let sections = [Section::bell(1_000.0, SQRT_2, gain, RATE)];
        let expected = 10_f64.powf(f64::from(gain) / 20.0);
        assert_near(magnitude(&sections, 1_000.0, RATE), expected);
        assert_near(magnitude(&sections, 20.0, RATE), 1.0);
        assert_near(magnitude(&sections, 23_000.0, RATE), 1.0);
    }
    // 振幅の比が半分の dB になる幅は、上げても下げても `Q` で決まる。
    let edge = 1_000.0 * (1.0 + 1.0 / (4.0 * 2.0_f32)).sqrt() + 1_000.0 / (2.0 * SQRT_2);
    for gain in [-12.0, 12.0] {
        let half = 10_f64.powf(f64::from(gain) / 40.0);
        let sections = [Section::bell(1_000.0, SQRT_2, gain, RATE)];
        assert_near(magnitude(&sections, edge.round(), RATE), half);
    }
}

#[test]
fn pass_through_keeps_every_bit() {
    let input = noise(1_000);
    for section in [Section::PASS_THROUGH, mixed()[0].opened()] {
        let mut samples = input.clone();
        process(
            &[section; GROUP],
            &mut [GroupState::default(); 2],
            &mut samples,
        );
        assert_eq!(bits(&samples), bits(&input));
    }
}

#[test]
fn channels_do_not_mix() {
    let frames = 500;
    let from = [Section::PASS_THROUGH; GROUP];
    for channels in 1..=8 {
        let input = noise(frames * channels);
        let mut plain = input.clone();
        let mut moving = input.clone();
        process(
            &mixed(),
            &mut vec![GroupState::default(); channels],
            &mut plain,
        );
        process_moving(
            &from,
            &mixed(),
            0,
            frames,
            &mut vec![GroupState::default(); channels],
            &mut moving,
        );
        for channel in 0..channels {
            let pick = |samples: &[f32]| -> Vec<f32> {
                samples
                    .iter()
                    .skip(channel)
                    .step_by(channels)
                    .copied()
                    .collect()
            };
            let mut alone = pick(&input);
            process(&mixed(), &mut [GroupState::default()], &mut alone);
            assert_eq!(bits(&pick(&plain)), bits(&alone));
            let mut alone = pick(&input);
            process_moving(
                &from,
                &mixed(),
                0,
                frames,
                &mut [GroupState::default()],
                &mut alone,
            );
            assert_eq!(bits(&pick(&moving)), bits(&alone));
        }
    }
}

fn state_bits(states: &[GroupState]) -> Vec<[[u32; GROUP]; 2]> {
    states
        .iter()
        .map(|state| [state.ic1, state.ic2].map(|values| values.map(f32::to_bits)))
        .collect()
}

#[test]
fn every_run_length_matches_the_plain_form() {
    let distinct = [
        Section::bell(31.5, 4.3, 24.0, RATE),
        Section::bell(63.0, 1.4, -24.0, RATE),
        Section::low_pass(15_000.0, RATE),
        Section::bell(500.0, 0.7, 6.0, RATE),
        Section::high_pass(40.0, RATE),
        Section::bell(4_000.0, 2.0, -3.0, RATE),
        Section::bell(8_000.0, 1.4, 12.0, RATE),
        Section::bell(16_000.0, 4.3, -12.0, RATE),
    ];
    let lengths = || (0..=40).chain([479, 480, 481]);
    for sections in [distinct, mixed(), [distinct[2]; GROUP]] {
        for channels in 1..=8 {
            let mut states = [
                vec![GroupState::default(); channels],
                vec![GroupState::default(); channels],
            ];
            // 後ろの無音では、小さくなった状態が 0 に替わる。
            let mut input = noise(lengths().sum::<usize>() * channels);
            input.resize(input.len() * 4, 0.0);
            let mut rest = input.as_slice();
            for frames in lengths().cycle().take(4 * lengths().count()) {
                let run;
                (run, rest) = rest.split_at(frames * channels);
                let mut actual = run.to_vec();
                // 1 フレームに満たない余りは、どちらの形も触らない。
                actual.resize(run.len() + channels - 1, 0.5);
                let mut expected = actual.clone();
                process(&sections, &mut states[0], &mut actual);
                plain(
                    &sections.map(Coefficients::new),
                    &mut states[1],
                    &mut expected,
                );
                states[1].iter_mut().for_each(GroupState::drop_negligible);
                let place = format!("{channels} channels, {frames} frames");
                assert_eq!(bits(&actual), bits(&expected), "{place}");
                assert_eq!(state_bits(&states[0]), state_bits(&states[1]), "{place}");
            }
            assert!(rest.is_empty());
        }
    }
}

#[test]
fn moving_between_equal_values_matches_the_plain_form() {
    let mut plain = noise(960);
    let mut moving = plain.clone();
    let mut states = [[GroupState::default(); 2]; 2];
    process(&mixed(), &mut states[0], &mut plain);
    process_moving(&mixed(), &mixed(), 0, 480, &mut states[1], &mut moving);
    assert_eq!(bits(&moving), bits(&plain));
    assert_eq!(states[0], states[1]);
}

#[test]
fn moving_values_follow_a_straight_line_and_reach_the_target() {
    let silence = [Section {
        m0: 0.0,
        ..Section::PASS_THROUGH
    }; GROUP];
    let from = [Section::PASS_THROUGH; GROUP];
    let mut to = from;
    to[3] = silence[3];
    let mut samples = [1.0; 12];
    let state = &mut [GroupState::default()];
    process_moving(&from, &to, 0, 8, state, &mut samples);
    assert_eq!(
        samples,
        [
            0.875, 0.75, 0.625, 0.5, 0.375, 0.25, 0.125, 0.0, 0.0, 0.0, 0.0, 0.0
        ]
    );

    let (low, high) = (Section::low_pass(500.0, RATE), mixed()[1]);
    assert_eq!(low.toward(&high, 0.0), low);
    let half = low.toward(&high, 0.5);
    let pairs = [
        (half.g, low.g, high.g),
        (half.k, low.k, high.k),
        (half.m0, low.m0, high.m0),
        (half.m1, low.m1, high.m1),
        (half.m2, low.m2, high.m2),
    ];
    for (half, low, high) in pairs {
        assert!((half - (low + high) / 2.0).abs() < 1e-6);
    }
}

#[test]
fn every_value_moves_a_step_with_each_frame() {
    let from = group(&[Section::low_pass(500.0, RATE)]);
    let to = group(&[mixed()[1]]);
    let length = 480;
    let mut moving = noise(600);
    let mut expected = moving.clone();
    process_moving(
        &from,
        &to,
        0,
        length,
        &mut [GroupState::default()],
        &mut moving,
    );
    let mut state = [GroupState::default()];
    for (i, sample) in expected.chunks_mut(1).enumerate() {
        let t = ((i + 1) as f32 / length as f32).min(1.0);
        let sections = array::from_fn(|section| from[section].toward(&to[section], t));
        process(&sections, &mut state, sample);
    }
    assert_eq!(bits(&moving), bits(&expected));
}

#[test]
fn a_finished_move_matches_the_plain_form_of_the_target() {
    for start in [
        Section::PASS_THROUGH,
        Section::low_pass(500.0, RATE),
        Section::bell(4_000.0, 0.7, 24.0, RATE),
    ] {
        let from = [start; GROUP];
        let mut plain = noise(960);
        let mut moving = plain.clone();
        let mut states = [[GroupState::default(); 2]; 2];
        process(&mixed(), &mut states[0], &mut plain);
        process_moving(&from, &mixed(), 479, 480, &mut states[1], &mut moving);
        assert_eq!(bits(&moving), bits(&plain));
        assert_eq!(states[0], states[1]);
    }
}

#[test]
fn a_run_can_be_split_anywhere() {
    let from = [Section::PASS_THROUGH; GROUP];
    let mut whole = noise(960);
    let mut split = whole.clone();
    let mut states = [[GroupState::default(); 2]; 2];
    process_moving(&from, &mixed(), 0, 400, &mut states[0], &mut whole);
    let (head, tail) = split.split_at_mut(2 * 123);
    process_moving(&from, &mixed(), 0, 400, &mut states[1], head);
    process_moving(&from, &mixed(), 123, 400, &mut states[1], tail);
    assert_eq!(bits(&split), bits(&whole));

    let mut whole = noise(960);
    let mut split = whole.clone();
    process(&mixed(), &mut states[0], &mut whole);
    let (head, tail) = split.split_at_mut(2 * 7);
    process(&mixed(), &mut states[1], head);
    process(&mixed(), &mut states[1], tail);
    assert_eq!(bits(&split), bits(&whole));
}

#[test]
fn tiny_states_become_zero_at_the_end_of_a_run() {
    let still = [Section::PASS_THROUGH; GROUP];
    let mut state = GroupState::default();
    state.ic1 = [9e-16, -9e-16, 2e-15, -2e-15, 1e-40, -1e-40, 1.0, -1.0];
    state.ic2 = state.ic1;
    let kept = [0.0, 0.0, 2e-15, -2e-15, 0.0, 0.0, 1.0, -1.0];

    for frames in [1, GROUP] {
        let mut states = [state];
        process(&still, &mut states, &mut vec![0.0; frames]);
        assert_eq!((states[0].ic1, states[0].ic2), (kept, kept));
    }

    let mut states = [state];
    process_moving(&still, &still, 0, 480, &mut states, &mut [0.0]);
    assert_eq!((states[0].ic1, states[0].ic2), (kept, kept));
}
