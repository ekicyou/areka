use std::array;
use std::f32::consts::TAU;

use super::{ChainParams, GROUPS, SoundChain, VoiceEffects};
use crate::dsp::Processor;
use crate::dsp::equalizer::solve;
use crate::dsp::section::{GROUP, GroupState, Section, process, process_moving};
use crate::effects::Muffle;

const RATE: u32 = 48_000;
const CHANNELS: usize = 2;
/// 10 ミリ秒のフレーム数。
const MOVE: usize = 480;

const LOW_PASS: Option<Muffle> = Some(Muffle::LowPass { cutoff: 500.0 });
const PHONE: Option<Muffle> = Some(Muffle::BandPass {
    low: 300.0,
    high: 3_400.0,
});

fn params(effects: &VoiceEffects) -> ChainParams {
    let rate = RATE as f32;
    ChainParams::new(effects, &solve(&effects.equalizer, rate), rate)
}

fn chain_of(params: &ChainParams) -> SoundChain {
    let mut chain = SoundChain::new(params);
    chain.prepare(RATE, CHANNELS);
    chain
}

fn chain(effects: &VoiceEffects) -> SoundChain {
    chain_of(&params(effects))
}

fn equalizer(gains: &[f32]) -> VoiceEffects {
    VoiceEffects {
        equalizer: gains.to_vec(),
        ..VoiceEffects::default()
    }
}

fn preamp(preamp: f32) -> VoiceEffects {
    VoiceEffects {
        preamp,
        ..VoiceEffects::default()
    }
}

fn muffle(muffle: Option<Muffle>) -> VoiceEffects {
    VoiceEffects {
        muffle,
        ..VoiceEffects::default()
    }
}

fn distance(distance: f32) -> VoiceEffects {
    VoiceEffects {
        distance,
        ..VoiceEffects::default()
    }
}

/// 符号を 1 つおきに変えた 31 帯域の列。
fn alternating(gain: f32) -> Vec<f32> {
    (0..31)
        .map(|i| if i % 2 == 0 { gain } else { -gain })
        .collect()
}

fn everything() -> VoiceEffects {
    VoiceEffects {
        equalizer: alternating(12.0),
        preamp: 6.0,
        muffle: PHONE,
        ..VoiceEffects::default()
    }
}

fn next_random(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

/// 決まった乱数の列（-1〜1）。
fn noise(frames: usize) -> Vec<f32> {
    let mut seed = 0x2545_F491;
    (0..frames * CHANNELS)
        .map(|_| next_random(&mut seed) as f32 / u32::MAX as f32 * 2.0 - 1.0)
        .collect()
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

fn run(chain: &mut SoundChain, input: &[f32]) -> Vec<f32> {
    let mut samples = input.to_vec();
    chain.process(&mut samples);
    samples
}

fn group(sections: &[Section]) -> [Section; GROUP] {
    array::from_fn(|i| sections.get(i).copied().unwrap_or(Section::PASS_THROUGH))
}

#[test]
fn nothing_requested_keeps_every_bit() {
    let mut input = noise(1_000);
    input[..4].copy_from_slice(&[-0.0, 0.0, 1e-40, -1e-20]);
    let quiet = [
        VoiceEffects::default(),
        equalizer(&[0.0; 31]),
        VoiceEffects {
            distance: 1.0,
            metered: true,
            ..equalizer(&[0.0; 5])
        },
    ];
    for effects in &quiet {
        let mut chain = chain(effects);
        assert_eq!(bits(&run(&mut chain, &input)), bits(&input));
        for next in &quiet {
            chain.set_params(&params(next));
            assert_eq!(bits(&run(&mut chain, &input)), bits(&input));
        }
    }
}

#[test]
fn values_given_at_creation_work_from_the_first_sample() {
    let input = noise(2_000);
    let rate = RATE as f32;
    let mut expected: Vec<f32> = input
        .iter()
        .map(|sample| sample * 10_f32.powf(6.0 / 20.0))
        .collect();
    let phone = [
        Section::low_pass(3_400.0, rate),
        Section::high_pass(300.0, rate),
    ];
    let equalizer = solve(&alternating(12.0), rate);
    for sections in equalizer.chunks(GROUP).chain([&phone[..]]) {
        let states = &mut [GroupState::default(); CHANNELS];
        process(&group(sections), states, &mut expected);
    }
    assert_eq!(
        bits(&run(&mut chain(&everything()), &input)),
        bits(&expected)
    );
}

#[test]
fn preamp_moves_straight_for_ten_milliseconds() {
    let ones = vec![1.0; 600 * CHANNELS];
    let mut chain = chain(&preamp(0.0));
    chain.set_params(&params(&preamp(20.0)));
    let output = run(&mut chain, &ones);
    for (i, frame) in output.chunks(CHANNELS).enumerate() {
        let expected = 1.0 + 9.0 * ((i + 1) as f32 / MOVE as f32).min(1.0);
        assert_eq!(frame[0], frame[1]);
        assert!((frame[0] - expected).abs() < 1e-3, "{i}: {}", frame[0]);
    }
    assert!(output[(MOVE - 2) * CHANNELS] < 9.99);
    let settled = &output[(MOVE - 1) * CHANNELS..];
    assert!(settled.iter().all(|&sample| sample == 10.0));

    // 途中で来た値へは、途中の大きさから 10 ミリ秒で移す。
    chain.set_params(&params(&preamp(0.0)));
    let output = run(&mut chain, &ones[..MOVE / 2 * CHANNELS]);
    assert!((output[output.len() - 1] - 5.5).abs() < 1e-3);
    chain.set_params(&params(&preamp(20.0)));
    let output = run(&mut chain, &ones);
    assert!((output[0] - 5.5).abs() < 0.02);
    assert!((output[MOVE / 2 * CHANNELS] - 7.75).abs() < 0.02);
    assert!(output[(MOVE - 2) * CHANNELS] < 9.995);
    assert_eq!(output[(MOVE - 1) * CHANNELS], 10.0);
}

#[test]
fn a_filter_enters_by_moving_only_its_mix() {
    let input = noise(1_000);
    let mut chain = chain(&VoiceEffects::default());
    chain.set_params(&params(&muffle(LOW_PASS)));

    let to = Section::low_pass(500.0, RATE as f32);
    let states = &mut [GroupState::default(); CHANNELS];
    let mut expected = input.clone();
    let (head, rest) = expected.split_at_mut(MOVE * CHANNELS);
    let opened = group(&[to.opened()]);
    process_moving(&opened, &group(&[to]), 0, MOVE, states, head);
    process(&group(&[to]), states, rest);
    assert_eq!(bits(&run(&mut chain, &input)), bits(&expected));
}

#[test]
fn a_filter_leaves_by_moving_only_its_mix_and_restores_the_sound() {
    let input = noise(1_000);
    let mut chain = chain(&muffle(LOW_PASS));
    let from = Section::low_pass(500.0, RATE as f32);
    let states = &mut [GroupState::default(); CHANNELS];
    let mut expected = input.clone();
    process(&group(&[from]), states, &mut expected);
    assert_eq!(bits(&run(&mut chain, &input)), bits(&expected));

    chain.set_params(&params(&VoiceEffects::default()));
    let mut expected = input.clone();
    let (head, _) = expected.split_at_mut(MOVE * CHANNELS);
    let opened = group(&[from.opened()]);
    process_moving(&group(&[from]), &opened, 0, MOVE, states, head);
    assert_ne!(head[(MOVE - 2) * CHANNELS], input[(MOVE - 2) * CHANNELS]);
    assert_eq!(bits(&run(&mut chain, &input)), bits(&expected));
}

#[test]
fn a_midway_change_starts_from_the_midway_values() {
    let input = noise(1_000);
    let mut chain = chain(&muffle(LOW_PASS));
    let section = |cutoff| group(&[Section::low_pass(cutoff, RATE as f32)]);
    let (first, second, third) = (section(500.0), section(8_000.0), section(2_000.0));
    let states = &mut [GroupState::default(); CHANNELS];

    let cutoff = |cutoff| params(&muffle(Some(Muffle::LowPass { cutoff })));
    chain.set_params(&cutoff(8_000.0));
    let mut expected = input[..123 * CHANNELS].to_vec();
    process_moving(&first, &second, 0, MOVE, states, &mut expected);
    let output = run(&mut chain, &input[..123 * CHANNELS]);
    assert_eq!(bits(&output), bits(&expected));

    chain.set_params(&cutoff(2_000.0));
    let midway = group(&[first[0].toward(&second[0], 123.0 / MOVE as f32)]);
    let mut expected = input.clone();
    process_moving(&midway, &third, 0, MOVE, states, &mut expected);
    assert_eq!(bits(&run(&mut chain, &input)), bits(&expected));
}

#[test]
fn a_new_band_count_moves_through_the_original_sound() {
    let input = noise(1_000);
    let rate = RATE as f32;
    let (fifteen, ten) = ([12.0; 15], [-6.0; 10]);
    let mut chain = chain(&equalizer(&fifteen));
    let half = MOVE / 2 * CHANNELS;
    let mut expected = input.clone();
    let (from, to) = (solve(&fifteen, rate), solve(&ten, rate));
    for (from, to) in from.chunks(GROUP).zip(to.chunks(GROUP)) {
        let opened = |sections: &[Section]| group(sections).map(|section| section.opened());
        let (leaving, rest) = expected.split_at_mut(half);
        let (entering, settled) = rest.split_at_mut(half);
        let states = &mut [GroupState::default(); CHANNELS];
        process_moving(&group(from), &opened(from), 0, MOVE / 2, states, leaving);
        // 混ぜる割合が素通しなので、ここで状態を消しても音は途切れない。
        let states = &mut [GroupState::default(); CHANNELS];
        process_moving(&opened(to), &group(to), 0, MOVE / 2, states, entering);
        process(&group(to), states, settled);
    }
    chain.set_params(&params(&equalizer(&ten)));
    assert_eq!(bits(&run(&mut chain, &input)), bits(&expected));
}

#[test]
fn a_cancelled_band_count_is_forgotten() {
    let input = noise(1_000);
    let start = equalizer(&[12.0; 31]);
    for last in [VoiceEffects::default(), start.clone()] {
        // 1 つ目は素通しへ戻る前半、2 つ目は新しい帯域へ移る後半で取り消す。
        for frames in [100, 300] {
            let mut chain = chain(&start);
            chain.set_params(&params(&equalizer(&[-6.0; 5])));
            run(&mut chain, &input[..frames * CHANNELS]);
            chain.set_params(&params(&last));
            run(&mut chain, &input[..MOVE * CHANNELS]);
            chain.reset();
            let expected = run(&mut self::chain(&last), &input);
            assert_eq!(
                bits(&run(&mut chain, &input)),
                bits(&expected),
                "{last:?} after {frames} frames"
            );
        }
    }
}

#[test]
fn everything_returns_to_the_original_sound() {
    let input = noise(1_000);
    let mut chain = chain(&everything());
    run(&mut chain, &input);
    chain.set_params(&params(&equalizer(&[0.0; 31])));
    let output = run(&mut chain, &input);
    let (moving, settled) = output.split_at(MOVE * CHANNELS);
    assert_ne!(moving[0], input[0]);
    assert_eq!(bits(settled), bits(&input[MOVE * CHANNELS..]));
}

#[test]
fn a_new_muffle_replaces_the_previous_one() {
    let input = noise(RATE as usize / 2);
    let tail = input.len() / 2;
    let higher = Some(Muffle::LowPass { cutoff: 8_000.0 });
    for (before, after) in [(LOW_PASS, PHONE), (PHONE, LOW_PASS), (LOW_PASS, higher)] {
        let mut changed = chain(&muffle(before));
        run(&mut changed, &input);
        changed.set_params(&params(&muffle(after)));
        let output = run(&mut changed, &input);
        let expected = run(&mut chain(&muffle(after)), &input);
        for (actual, expected) in output[tail..].iter().zip(&expected[tail..]) {
            assert!((actual - expected).abs() < 1e-4, "{before:?} to {after:?}");
        }
    }
}

/// 振幅 0.5・100 Hz の正弦波を鳴らしながら `interval` フレームごとに値を替え、隣のサンプルとの差の最大を返す。
fn largest_step(sequence: &[VoiceEffects], interval: usize) -> f32 {
    let mut chain = chain(&sequence[0]);
    let input: Vec<f32> = (0..RATE as usize)
        .map(|i| 0.5 * (TAU * 100.0 * (i % 480) as f32 / RATE as f32).sin())
        .flat_map(|sample| [sample; CHANNELS])
        .collect();
    // 一気に替えると段が最も大きくなる、波の山で替え始める。
    let (settling, rest) = input.split_at((RATE as usize / 4 + 120) * CHANNELS);
    let settled = run(&mut chain, settling);
    let mut output = settled[settled.len() - CHANNELS..].to_vec();
    let mut rest = rest.chunks(interval * CHANNELS);
    for effects in &sequence[1..] {
        chain.set_params(&params(effects));
        output.extend(run(&mut chain, rest.next().unwrap()));
    }
    for remaining in rest {
        output.extend(run(&mut chain, remaining));
    }
    output
        .iter()
        .zip(output.iter().skip(CHANNELS))
        .map(|(before, after)| (after - before).abs())
        .fold(0.0, f32::max)
}

#[test]
fn changes_make_no_large_step() {
    let none = VoiceEffects::default;
    let bands = |count: usize, gain: f32| equalizer(&vec![gain; count]);
    let gains = |gain| equalizer(&alternating(gain));
    let low_pass = |cutoff| muffle(Some(Muffle::LowPass { cutoff }));
    let sequences = [
        vec![none(), preamp(12.0), preamp(-24.0), none()],
        vec![none(), bands(31, 12.0), none(), bands(31, -12.0), none()],
        vec![gains(12.0), gains(-12.0), gains(6.0)],
        vec![
            bands(31, 12.0),
            bands(5, 12.0),
            bands(15, 12.0),
            bands(10, 12.0),
            bands(31, -12.0),
            bands(5, 12.0),
        ],
        vec![gains(12.0), bands(5, -12.0), gains(-12.0), bands(10, 12.0)],
        vec![none(), muffle(LOW_PASS), muffle(PHONE), none()],
        vec![muffle(PHONE), none(), muffle(PHONE), muffle(LOW_PASS)],
        vec![low_pass(20_000.0), low_pass(20.0), low_pass(20_000.0)],
        vec![none(), everything(), none()],
    ];
    for (i, sequence) in sequences.iter().enumerate() {
        for interval in [1, 100, 240, 479, 480, 1_000] {
            let step = largest_step(sequence, interval);
            // 移さずに替えると、どの並びでも 0.26 を超える。
            assert!(step < 0.05, "sequence {i} every {interval}: {step}");
        }
    }
}

#[test]
fn only_changed_groups_move() {
    let input = noise(1_500);
    let mut low_pass = everything();
    low_pass.muffle = LOW_PASS;
    // 真ん中の組だけを替える。
    let (from, other) = (params(&low_pass), params(&equalizer(&[6.0; 31])));
    let mut to = from;
    to.sections[2] = other.sections[2];

    let mut whole = chain_of(&from);
    whole.set_params(&to);
    let mut expected: Vec<f32> = input.iter().map(|sample| sample * from.preamp).collect();
    for (i, (from, to)) in from.sections.iter().zip(&to.sections).enumerate() {
        let states = &mut [GroupState::default(); CHANNELS];
        if i == 2 {
            let (head, rest) = expected.split_at_mut(MOVE * CHANNELS);
            process_moving(from, to, 0, MOVE, states, head);
            process(to, states, rest);
        } else {
            process(from, states, &mut expected);
        }
    }
    assert_eq!(bits(&run(&mut whole, &input)), bits(&expected));
    let moving = |chain: &SoundChain| array::from_fn(|i| chain.groups[i].moving.is_some());

    whole.set_params(&from);
    assert_eq!(moving(&whole), [false, false, true, false, false]);
    run(&mut whole, &input);
    assert_eq!(moving(&whole), [false; GROUPS]);
    let mut others = low_pass;
    others.preamp = -6.0;
    others.distance = 3.0;
    others.metered = true;
    whole.set_params(&params(&others));
    assert_eq!(moving(&whole), [false; GROUPS]);
    others.muffle = PHONE;
    whole.set_params(&params(&others));
    assert_eq!(moving(&whole), [false, false, false, false, true]);
}

#[test]
fn other_changes_do_not_prolong_a_move() {
    let input = noise(100);
    let mut to = equalizer(&alternating(-6.0));
    let mut still = chain(&everything());
    let mut disturbed = chain(&everything());
    still.set_params(&params(&to));
    for i in 0..10 {
        to.distance = 1.0 - i as f32 / 100.0;
        to.metered = i % 2 == 0;
        disturbed.set_params(&params(&to));
        assert_eq!(
            bits(&run(&mut disturbed, &input)),
            bits(&run(&mut still, &input))
        );
    }
}

#[test]
fn the_length_of_a_run_does_not_matter() {
    let input = noise(1_200);
    let none = VoiceEffects::default();
    for (from, to) in [(&none, &everything()), (&everything(), &none)] {
        let mut whole = chain(from);
        whole.set_params(&params(to));
        let expected = run(&mut whole, &input);
        for frames in [1, 7, 100, 479, 480, 481] {
            let mut split = chain(from);
            split.set_params(&params(to));
            let mut output = Vec::new();
            for part in input.chunks(frames * CHANNELS) {
                output.extend(run(&mut split, part));
                split.process(&mut []);
            }
            assert_eq!(bits(&output), bits(&expected), "{frames} frames");
        }
    }
}

#[test]
fn a_filter_that_comes_back_does_not_play_the_past() {
    let loud = noise(1_000);
    let silence = vec![0.0; 1_000 * CHANNELS];
    // 1 つ目は組が丸ごと、2 つ目は組の中の 1 段だけが、いったん外れる。
    for rest in [None, LOW_PASS] {
        let mut chain = chain(&muffle(PHONE));
        run(&mut chain, &loud);
        chain.set_params(&params(&muffle(rest)));
        run(&mut chain, &loud);
        run(&mut chain, &vec![0.0; RATE as usize * CHANNELS]);
        chain.set_params(&params(&muffle(PHONE)));
        assert_eq!(run(&mut chain, &silence), silence);
    }
}

#[test]
fn reset_forgets_only_the_past_samples() {
    let loud = noise(300);
    let silence = vec![0.0; 100 * CHANNELS];
    let mut steady = chain(&everything());
    run(&mut steady, &loud);
    steady.reset();
    assert_eq!(run(&mut steady, &silence), silence);
    steady.reset();
    let fresh = run(&mut chain(&everything()), &loud);
    assert_eq!(bits(&run(&mut steady, &loud)), bits(&fresh));

    let mut moving = chain(&VoiceEffects::default());
    moving.set_params(&params(&everything()));
    run(&mut moving, &loud);
    moving.reset();
    assert_eq!(run(&mut moving, &silence), silence);
    run(&mut moving, &loud[..80 * CHANNELS]);
    moving.reset();
    assert_eq!(bits(&run(&mut moving, &loud)), bits(&fresh));
}

#[test]
fn preparing_again_keeps_the_values() {
    let input = noise(500);
    let mut chain = chain(&everything());
    let expected = run(&mut chain, &input);
    chain.prepare(RATE, CHANNELS);
    assert_eq!(bits(&run(&mut chain, &input)), bits(&expected));

    // 移っている途中で周波数が変わっても、移り終える。
    chain.set_params(&params(&VoiceEffects::default()));
    run(&mut chain, &input[..400 * CHANNELS]);
    chain.prepare(8_000, 1);
    run(&mut chain, &input[..100]);
    assert_eq!(bits(&run(&mut chain, &input)), bits(&input));
}

#[test]
fn any_bits_as_values_are_harmless() {
    let input = noise(600);
    let mut seed = 0x1234_5678;
    let mut chain = chain(&everything());
    for _ in 0..50 {
        let words: [u32; size_of::<ChainParams>() / 4] = array::from_fn(|_| next_random(&mut seed));
        // SAFETY: `ChainParams` は `f32` と `u32` だけの `repr(C)` で、隙間が無く、どのビットも有効。
        let odd = unsafe { std::mem::transmute::<[u32; _], ChainParams>(words) };
        chain.set_params(&odd);
        run(&mut chain, &input);
    }
    chain.set_params(&params(&VoiceEffects::default()));
    for _ in 0..3 {
        run(&mut chain, &input);
    }
    assert_eq!(bits(&run(&mut chain, &input)), bits(&input));
}

/// 480 フレームの、左右の波形の違うステレオ。
fn stereo(wave: impl Fn(usize) -> [f32; CHANNELS]) -> Vec<f32> {
    (0..480).flat_map(wave).collect()
}

fn metered(effects: VoiceEffects) -> VoiceEffects {
    VoiceEffects {
        metered: true,
        ..effects
    }
}

#[test]
fn loudness_is_the_rms_of_the_loudest_channel() {
    let sine = |i| 0.5 * (TAU * i as f32 / 480.0).sin();
    let square = |i| if i % 2 == 0 { 1.0 } else { -1.0 };
    let half = 100.0 * 0.5 / 2_f32.sqrt();
    let cases = [
        (stereo(|i| [sine(i), 0.25]), half),
        (stereo(|i| [-0.25, sine(i)]), half),
        (stereo(|i| [square(i), 0.0]), 100.0),
        (stereo(|_| [0.0, 4.0]), 100.0),
        (stereo(|_| [0.0, 0.0]), 0.0),
        (stereo(|_| [0.01, 0.0]), 1.0),
    ];
    // 1 つの中身で続けて測り、前の区切りの音が残らないことも確かめる。
    let mut chain = chain(&metered(VoiceEffects::default()));
    for (mut samples, expected) in cases {
        let level = chain.process(&mut samples).unwrap();
        assert!((level - expected).abs() < 1e-3, "{level} for {expected}");
        assert!((0.0..=100.0).contains(&level));
    }
}

#[test]
fn only_a_metered_sound_is_measured() {
    let mut input = noise(480);
    let (off, on) = (params(&everything()), params(&metered(everything())));
    let mut chain = chain_of(&off);
    assert_eq!(chain.process(&mut input), None);
    chain.set_params(&on);
    assert!(chain.process(&mut input).unwrap() > 0.0);
    chain.set_params(&off);
    assert_eq!(chain.process(&mut input), None);
}

#[test]
fn loudness_is_measured_between_the_muffle_and_the_distance() {
    let input = noise(480);
    let output = run(&mut chain(&everything()), &input);
    let expected = (0..CHANNELS)
        .map(|channel| rms(&output, channel) * 100.0)
        .fold(0.0, f64::max);
    for distance in [1.0, 50.0] {
        let effects = VoiceEffects {
            distance,
            ..metered(everything())
        };
        let level = chain(&effects).process(&mut input.clone()).unwrap();
        assert!((f64::from(level) - expected).abs() < 1e-3, "{distance}");
    }
}

fn rms(samples: &[f32], channel: usize) -> f64 {
    let picked = samples.iter().skip(channel).step_by(CHANNELS);
    let squares: f64 = picked.clone().map(|&x| f64::from(x).powi(2)).sum();
    (squares / picked.count() as f64).sqrt()
}

/// 振幅 0.5 の正弦波に `distance` のこもりを掛けた後の、大きさの倍率。
fn distant_gain(distance: f32, frequency: f64, rate: u32) -> f64 {
    let effects = self::distance(distance);
    let mut chain = SoundChain::new(&ChainParams::new(&effects, &[], rate as f32));
    chain.prepare(rate, CHANNELS);
    let input: Vec<f32> = (0..rate)
        .map(|i| f64::from(i) * frequency / f64::from(rate))
        .map(|turns| 0.5 * (turns * std::f64::consts::TAU).sin())
        .flat_map(|sample| [sample as f32; CHANNELS])
        .collect();
    let output = run(&mut chain, &input);
    let settled = rate as usize / 2 * CHANNELS;
    rms(&output[settled..], 1) / rms(&input[settled..], 1)
}

#[test]
fn farther_sounds_lose_more_of_the_high_tones() {
    for rate in [22_050, 48_000] {
        let gains = [0.0, 1.0, 1.01, 1.5, 2.0, 4.0]
            .map(|distance| (distance, distant_gain(distance, 10_000.0, rate)));
        for (distance, gain) in gains {
            let a = if distance > 1.0 {
                let cutoff = 20_000.0 / (f64::from(distance) - 1.0);
                1.0 - (-std::f64::consts::TAU * cutoff / f64::from(rate)).exp()
            } else {
                1.0
            };
            let b = 1.0 - a;
            let turn = std::f64::consts::TAU * 10_000.0 / f64::from(rate);
            let expected = a / (1.0 + b * b - 2.0 * b * turn.cos()).sqrt();
            assert!(
                (gain - expected).abs() < 1e-5,
                "{distance} at {rate}: {gain}"
            );
        }
        assert_eq!([gains[0].1, gains[1].1], [1.0; 2]);
        // 距離 1.01 で減る量は、`f32` で表せる差より小さい。
        assert!(gains[2].1 <= gains[1].1);
        for pair in gains[2..].windows(2) {
            assert!(pair[1].1 < pair[0].1, "{pair:?} at {rate}");
        }
        assert!(distant_gain(4.0, 100.0, rate) > 0.99);
    }
}

#[test]
fn distance_moves_straight_for_thirty_milliseconds() {
    const DISTANCE_MOVE: usize = 3 * MOVE;
    let input = noise(2_000);
    let a = |distance: f32| {
        let cutoff = 20_000.0 / (distance - 1.0);
        1.0 - (-TAU * cutoff / RATE as f32).exp()
    };
    let mut chain = chain(&distance(1.0));
    assert_eq!(bits(&run(&mut chain, &input)), bits(&input));
    let mut last = [0, 1].map(|channel| input[input.len() - CHANNELS + channel]);
    for (from, to) in [(1.0, 9.0), (a(9.0), 3.0)] {
        chain.set_params(&params(&distance(to)));
        let output = run(&mut chain, &input);
        for (i, (frame, actual)) in input.chunks(2).zip(output.chunks(2)).enumerate() {
            let t = ((i + 1) as f32 / DISTANCE_MOVE as f32).min(1.0);
            let a = from + (a(to) - from) * t;
            for channel in 0..CHANNELS {
                last[channel] += a * (frame[channel] - last[channel]);
                assert!((actual[channel] - last[channel]).abs() < 1e-3, "{i}");
            }
        }
    }
    chain.set_params(&params(&distance(1.0)));
    let output = run(&mut chain, &input);
    let (moving, settled) = output.split_at((DISTANCE_MOVE - 1) * CHANNELS);
    assert_ne!(moving[moving.len() - 1], input[moving.len() - 1]);
    assert_eq!(bits(settled), bits(&input[moving.len()..]));
}

#[test]
fn a_distant_sound_falls_silent() {
    let mut chain = chain(&distance(100.0));
    run(&mut chain, &noise(1_000));
    let silence = vec![0.0; 480 * CHANNELS];
    for _ in 0..100 {
        run(&mut chain, &silence);
    }
    assert_eq!(run(&mut chain, &silence), silence);
}
