use std::hint::black_box;
use std::sync::{Barrier, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use windows_core::Interface;

use super::super::tests::{events, has_device};
use super::super::{XaFactory, XaOutput};
use super::*;
use crate::bindings::{
    WAVE_FORMAT_IEEE_FLOAT, XAUDIO2_BUFFER, XAUDIO2_COMMIT_NOW, XAUDIO2_SEND_DESCRIPTOR,
    XAUDIO2_VOICE_DETAILS, XAUDIO2_VOICE_SENDS,
};
use crate::dsp::equalizer::solve;
use crate::dsp::sound_chain::{ChainParams, SoundChain, VoiceEffects};
use crate::effects::Muffle;
use crate::output::Output;
use crate::types::Bus;

/// 音の加工が渡す値と同じくらいの大きさ（812 バイト）。
type Params = [u32; 203];

const SILENT: u32 = 0;
const VALID: u32 = 1;

#[derive(Default)]
pub(in super::super) struct Seen {
    prepared: Vec<(u32, usize)>,
    params: Vec<Params>,
    resets: usize,
    passes: usize,
    pub last: Vec<f32>,
    peak: f32,
}

/// 受けた物を記録し、`add` を足す中身。
struct Probe {
    seen: Arc<Mutex<Seen>>,
    add: f32,
}

impl Probe {
    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap()
    }
}

impl Processor for Probe {
    type Params = Params;

    fn prepare(&mut self, sample_rate: u32, channels: usize) {
        self.seen().prepared.push((sample_rate, channels));
    }

    fn set_params(&mut self, params: &Params) {
        self.seen().params.push(*params);
    }

    fn process(&mut self, samples: &mut [f32]) -> Option<f32> {
        let mut seen = self.seen();
        seen.passes += 1;
        seen.last = samples.to_vec();
        seen.peak = samples.iter().fold(seen.peak, |peak, x| peak.max(x.abs()));
        for sample in samples {
            *sample += self.add;
        }
        None
    }

    fn reset(&mut self) {
        self.seen().resets += 1;
    }
}

pub(in super::super) fn probe(add: f32) -> (IUnknown, Arc<Mutex<Seen>>, Arc<AtomicBool>) {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let abnormal = Arc::new(AtomicBool::new(false));
    let probe = Probe {
        seen: Arc::clone(&seen),
        add,
    };
    let (effect, _) = Effect::create(probe, crate::now, Arc::clone(&abnormal));
    (effect, seen, abnormal)
}

fn params() -> Params {
    std::array::from_fn(|index| index as u32 * 0x0101_0101)
}

pub(in super::super) fn format(channels: u16, bits: u16) -> WAVEFORMATEX {
    let align = channels * bits / 8;
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_IEEE_FLOAT as u16,
        nChannels: channels,
        nSamplesPerSec: 48_000,
        nAvgBytesPerSec: 48_000 * u32::from(align),
        nBlockAlign: align,
        wBitsPerSample: bits,
        cbSize: 0,
    }
}

pub(in super::super) fn lock(xapo: &IXAPO, format: &WAVEFORMATEX, frames: u32) -> HRESULT {
    let parameters = XAPO_LOCKFORPROCESS_PARAMETERS {
        pFormat: format,
        MaxFrameCount: frames,
    };
    // SAFETY: どのポインターも、呼び出しの間生きているローカルを指す。
    unsafe { xapo.LockForProcess(1, &parameters, 1, &parameters) }
}

/// `samples` を上書きで処理させ、出口の印とフレーム数を返す。
pub(in super::super) fn process(
    xapo: &IXAPO,
    samples: &mut [f32],
    channels: u32,
    flags: u32,
    enabled: bool,
) -> (u32, u32) {
    let input = XAPO_PROCESS_BUFFER_PARAMETERS {
        pBuffer: samples.as_mut_ptr().cast(),
        BufferFlags: flags,
        ValidFrameCount: samples.len() as u32 / channels,
    };
    let mut output = XAPO_PROCESS_BUFFER_PARAMETERS {
        BufferFlags: 99,
        ValidFrameCount: 99,
        ..input
    };
    // SAFETY: 入口も出口も `samples` を指し、呼び出しの間ほかから触らない。
    unsafe { xapo.Process(1, &input, 1, &mut output, enabled.into()) };
    (output.BufferFlags, output.ValidFrameCount)
}

#[test]
fn values_that_are_not_numbers_or_too_large_become_zero_and_reset_the_processor() {
    for bad in [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e30,
        10_000.001,
        -10_001.0,
    ] {
        let (effect, seen, abnormal) = probe(0.0);
        let xapo = effect.cast::<IXAPO>().unwrap();
        lock(&xapo, &format(2, 32), 4).unwrap();
        let mut samples = [0.5, bad, 10_000.0, -10_000.0, 0.25, bad, 1.0, -1.0];
        assert_eq!(process(&xapo, &mut samples, 2, VALID, true), (VALID, 4));
        assert_eq!(
            samples,
            [0.5, 0.0, 10_000.0, -10_000.0, 0.25, 0.0, 1.0, -1.0]
        );
        assert_eq!(seen.lock().unwrap().resets, 1);
        assert!(abnormal.swap(false, Ordering::Relaxed));

        process(&xapo, &mut samples, 2, VALID, true);
        assert_eq!(seen.lock().unwrap().resets, 1);
        assert!(!abnormal.load(Ordering::Relaxed));
    }
}

#[test]
fn a_silent_buffer_is_processed_as_zeros_whatever_it_holds() {
    let (effect, seen, abnormal) = probe(0.125);
    let xapo = effect.cast::<IXAPO>().unwrap();
    lock(&xapo, &format(1, 32), 3).unwrap();
    let mut samples = [f32::NAN, 7.0, f32::INFINITY];
    assert_eq!(process(&xapo, &mut samples, 1, SILENT, true), (VALID, 3));
    assert_eq!(seen.lock().unwrap().last, [0.0; 3]);
    assert_eq!(samples, [0.125; 3]);
    assert!(!abnormal.load(Ordering::Relaxed));
}

#[test]
fn a_disabled_effect_passes_the_buffer_through() {
    let (effect, seen, _) = probe(1.0);
    let xapo = effect.cast::<IXAPO>().unwrap();
    lock(&xapo, &format(1, 32), 2).unwrap();
    let mut samples = [0.5, 0.25];
    for flags in [SILENT, VALID] {
        assert_eq!(process(&xapo, &mut samples, 1, flags, false), (flags, 2));
    }
    assert_eq!(samples, [0.5, 0.25]);
    assert_eq!(seen.lock().unwrap().passes, 0);
}

#[test]
fn never_more_than_the_locked_frames_are_touched() {
    let (effect, seen, _) = probe(1.0);
    let xapo = effect.cast::<IXAPO>().unwrap();
    let mut samples = [0.5; 4];
    process(&xapo, &mut samples, 2, VALID, true);
    assert_eq!(samples, [0.5; 4]);
    lock(&xapo, &format(2, 32), 1).unwrap();
    process(&xapo, &mut samples, 2, VALID, true);
    assert_eq!(samples, [1.5, 1.5, 0.5, 0.5]);
    assert_eq!(seen.lock().unwrap().prepared, [(48_000, 2)]);
}

#[test]
fn only_32_bit_samples_of_one_buffer_are_accepted() {
    let (effect, seen, _) = probe(0.0);
    let xapo = effect.cast::<IXAPO>().unwrap();
    for refused in [format(2, 16), format(0, 32)] {
        assert_eq!(lock(&xapo, &refused, 480), XAPO_E_FORMAT_UNSUPPORTED);
    }
    // SAFETY: 個数が 0 なので、ポインターは読まれない。
    let none = unsafe { xapo.LockForProcess(0, std::ptr::null(), 0, std::ptr::null()) };
    assert_eq!(none, E_INVALIDARG);
    assert_eq!(seen.lock().unwrap().prepared, []);

    let (good, bad) = (format(2, 32), format(2, 16));
    let other = format(1, 32);
    // SAFETY: どの形式も、呼び出しの間生きているローカル。結果の入れ物は省ける。
    let support = |known: &WAVEFORMATEX, asked: &WAVEFORMATEX| unsafe {
        let input = xapo.IsInputFormatSupported(known, asked, std::ptr::null_mut());
        let output = xapo.IsOutputFormatSupported(known, asked, std::ptr::null_mut());
        assert_eq!(input, output);
        input
    };
    assert_eq!(support(&good, &good), S_OK);
    assert_eq!(support(&good, &bad), E_INVALIDARG);
    assert_eq!(support(&good, &other), E_INVALIDARG);
}

#[test]
fn parameters_of_another_size_are_ignored() {
    let (effect, seen, _) = probe(0.0);
    let parameters = effect.cast::<IXAPOParameters>().unwrap();
    let sent = params();
    // 1 バイトずらして、境界に揃っていない番地からも読めることを確かめる。
    let mut bytes = vec![0_u8; size_of::<Params>() + 1];
    // SAFETY: `sent` は `u32` の並びで、詰め物が無い。
    let raw = unsafe { std::slice::from_raw_parts(sent.as_ptr().cast(), size_of::<Params>()) };
    bytes[1..].copy_from_slice(raw);
    // SAFETY: どちらの大きさも `bytes` に収まる。
    unsafe {
        parameters.SetParameters(bytes.as_ptr().cast(), 4);
        parameters.SetParameters(bytes[1..].as_ptr().cast(), size_of::<Params>() as u32);
    }
    assert_eq!(seen.lock().unwrap().params, [sent]);
}

/// マスターの音量を 0 にした、本物の出力。デバイスの無い機械では `None`。
fn silent_output() -> Option<XaOutput> {
    let assembled = XaFactory::new(crate::now).assemble(events().0);
    if !has_device(&assembled) {
        return None;
    }
    let mut output = assembled.unwrap();
    output.set_master_gain(0.0);
    output.commit();
    Some(output)
}

fn details(voice: &IXAudio2Voice) -> XAUDIO2_VOICE_DETAILS {
    let mut details = XAUDIO2_VOICE_DETAILS::default();
    // SAFETY: `voice` は壊す前の voice で、`details` は書き込める。
    unsafe { voice.GetVoiceDetails(&mut details) };
    details
}

fn wait_until(seen: &Mutex<Seen>, reached: impl Fn(&Seen) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !reached(&seen.lock().unwrap()) {
        assert!(Instant::now() < deadline, "the effect was not reached");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn an_effect_on_a_real_source_voice_gets_samples_and_parameters_and_is_released_with_it() {
    let Some(output) = silent_output() else {
        return;
    };
    let (effect, seen, abnormal) = probe(0.0);
    let format = WAVEFORMATEX {
        nSamplesPerSec: 44_100,
        nAvgBytesPerSec: 44_100 * 8,
        ..format(2, 32)
    };
    let mut send = XAUDIO2_SEND_DESCRIPTOR {
        Flags: 0,
        pOutputVoice: ManuallyDrop::new(Some(IXAudio2Voice::from(
            output.buses[Bus::Voice as usize].0.clone(),
        ))),
    };
    let sends = XAUDIO2_VOICE_SENDS {
        SendCount: 1,
        pSends: &mut send,
    };
    let pcm = vec![0.25_f32; 2 * 4_410];
    let mut voice = None;
    with_chain(effect, 2, |chain| {
        // SAFETY: どのポインターも、呼び出しの間生きているローカルを指す。
        unsafe {
            output.engine.CreateSourceVoice(
                &mut voice,
                &format,
                0,
                1.0,
                None,
                Some(&sends),
                Some(chain),
            )
        }
    })
    .unwrap();
    let voice = voice.unwrap();
    let rate = details(&output.master.0).InputSampleRate;
    assert_eq!(seen.lock().unwrap().prepared, [(rate, 2)]);

    let buffer = XAUDIO2_BUFFER {
        AudioBytes: size_of_val(&*pcm) as u32,
        pAudioData: pcm.as_ptr().cast(),
        ..Default::default()
    };
    let sent = params();
    // SAFETY: `voice` は壊す前の voice で、挿した中身は `Probe`。`pcm` は voice を壊した後まで生きている。
    unsafe {
        voice.SubmitSourceBuffer(&buffer, None).unwrap();
        voice.Start(0, XAUDIO2_COMMIT_NOW as u32).unwrap();
        wait_until(&seen, |seen| seen.peak > 0.2);
        Effect::<Probe>::set_params(&voice, &sent, 7).unwrap();
        let passes = seen.lock().unwrap().passes;
        wait_until(&seen, |seen| seen.passes > passes + 2);
        assert_eq!(seen.lock().unwrap().params, [[0; 203]; 0]);
        output.engine.CommitChanges(7).unwrap();
    }
    wait_until(&seen, |seen| !seen.params.is_empty());
    assert_eq!(seen.lock().unwrap().params, [sent]);
    assert!(!abnormal.load(Ordering::Relaxed));

    assert_eq!(Arc::strong_count(&seen), 2);
    // SAFETY: `voice` を壊すのはここの 1 回だけで、この後は使わない。
    unsafe { voice.DestroyVoice() };
    assert_eq!(Arc::strong_count(&seen), 1);
    assert_eq!(Arc::strong_count(&abnormal), 1);
}

#[test]
fn an_effect_is_inserted_into_a_real_master_that_already_exists() {
    let Some(output) = silent_output() else {
        return;
    };
    let (effect, seen, abnormal) = probe(0.0);
    let details = details(&output.master.0);
    let sent = params();
    // SAFETY: `output` を手放すまで、マスターは壊れない。挿した中身は `Probe`。
    unsafe {
        insert(&output.master.0, effect, details.InputChannels).unwrap();
        Effect::<Probe>::set_params(&output.master.0, &sent, XAUDIO2_COMMIT_NOW as u32).unwrap();
    }
    wait_until(&seen, |seen| !seen.params.is_empty() && seen.passes > 2);
    {
        let seen = seen.lock().unwrap();
        let shape = (details.InputSampleRate, details.InputChannels as usize);
        assert_eq!(seen.prepared, [shape]);
        assert_eq!(seen.params, [sent]);
        assert_eq!(seen.last.len() as u32 % details.InputChannels, 0);
    }
    assert!(!abnormal.load(Ordering::Relaxed));

    assert_eq!(Arc::strong_count(&seen), 2);
    drop(output);
    assert_eq!(Arc::strong_count(&seen), 1);
}

thread_local! {
    static TIME: Cell<i64> = const { Cell::new(0) };
}

/// テストが自分のスレッドで進める時計。
fn hand_clock() -> i64 {
    TIME.get()
}

/// 48,000 Hz・ステレオで、1 回に 480 フレームまで処理する、音の加工。
fn sound(effects: &VoiceEffects) -> (IXAPO, LoudnessReader, Arc<AtomicBool>) {
    let abnormal = Arc::new(AtomicBool::new(false));
    let chain = SoundChain::new(&chain_params(effects));
    let (effect, reader) = Effect::create(chain, hand_clock, Arc::clone(&abnormal));
    let xapo = effect.cast::<IXAPO>().unwrap();
    lock(&xapo, &format(2, 32), 480).unwrap();
    (xapo, reader, abnormal)
}

fn chain_params(effects: &VoiceEffects) -> ChainParams {
    ChainParams::new(effects, &solve(&effects.equalizer, 48_000.0), 48_000.0)
}

fn metered() -> VoiceEffects {
    VoiceEffects {
        metered: true,
        ..VoiceEffects::default()
    }
}

/// 480 フレームのステレオの、決まった乱数の列（-0.5〜0.5）。
fn noise() -> Vec<f32> {
    let mut seed = 1_u32;
    (0..960)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32 - 0.5
        })
        .collect()
}

#[test]
fn the_measured_loudness_comes_with_the_time_of_its_pass() {
    TIME.set(100);
    let (xapo, reader, _) = sound(&metered());
    TIME.set(200);
    let at = |value, time| Loudness { value, time };
    assert_eq!(reader.read(), at(0.0, 100));
    process(&xapo, &mut [0.5; 960], 2, VALID, true);
    TIME.set(300);
    assert_eq!(reader.read(), at(50.0, 200));
    process(&xapo, &mut [0.25; 960], 2, VALID, true);
    assert_eq!(reader.read(), at(25.0, 300));
    process(&xapo, &mut [9.0; 960], 2, SILENT, true);
    assert_eq!(reader.read(), at(0.0, 300));
}

#[test]
fn a_sound_that_is_not_metered_keeps_the_first_loudness() {
    TIME.set(100);
    let (xapo, reader, _) = sound(&VoiceEffects::default());
    TIME.set(200);
    process(&xapo, &mut [0.5; 960], 2, VALID, true);
    let first = Loudness {
        value: 0.0,
        time: 100,
    };
    assert_eq!(reader.read(), first);
}

#[test]
fn a_loudness_being_rewritten_is_not_read() {
    TIME.set(100);
    let (xapo, reader, _) = sound(&metered());
    process(&xapo, &mut [0.5; 960], 2, VALID, true);
    let before = reader.read();
    assert_eq!(before.value, 50.0);
    reader.slot.time.store(REWRITING, Ordering::SeqCst);
    reader.slot.value.store(9.0_f32.to_bits(), Ordering::SeqCst);
    assert_eq!(reader.read(), before);
    process(&xapo, &mut [0.25; 960], 2, VALID, true);
    assert_eq!(reader.read().value, 25.0);
}

#[test]
fn a_reader_never_sees_the_time_of_another_loudness() {
    const WRITES: i64 = 200_000;
    let of = |time: i64| Loudness {
        value: time as f32,
        time,
    };
    TIME.set(0);
    let (_xapo, reader, _) = sound(&metered());
    let slot = Arc::clone(&reader.slot);
    let start = Barrier::new(2);
    thread::scope(|scope| {
        let writer = scope.spawn(|| {
            start.wait();
            (1..=WRITES).for_each(|time| slot.write(of(time)));
        });
        start.wait();
        let mut last = 0;
        while !writer.is_finished() {
            let loudness = reader.read();
            assert_eq!(loudness, of(loudness.time));
            assert!(loudness.time >= last);
            last = loudness.time;
        }
    });
    assert_eq!(reader.read(), of(WRITES));
}

#[test]
fn a_sound_plays_on_after_an_abnormal_value() {
    let effects = VoiceEffects {
        equalizer: vec![6.0; 31],
        preamp: 3.0,
        muffle: Some(Muffle::LowPass { cutoff: 2_000.0 }),
        distance: 4.0,
        metered: true,
    };
    let input = noise();
    let (fresh, fresh_reader, _) = sound(&effects);
    let mut expected = input.clone();
    process(&fresh, &mut expected, 2, VALID, true);
    for bad in [f32::NAN, f32::INFINITY, 1e30] {
        let (xapo, reader, abnormal) = sound(&effects);
        process(&xapo, &mut input.clone(), 2, VALID, true);
        assert!(!abnormal.load(Ordering::Relaxed));

        let mut broken = input.clone();
        broken[500] = bad;
        process(&xapo, &mut broken, 2, VALID, true);
        assert!(abnormal.load(Ordering::Relaxed));
        assert!(broken.iter().all(|sample| sample.abs() <= LIMIT));
        assert!((0.0..=100.0).contains(&reader.read().value));

        let mut samples = input.clone();
        process(&xapo, &mut samples, 2, VALID, true);
        assert_eq!(samples, expected);
        assert_eq!(reader.read().value, fresh_reader.read().value);
        assert!(reader.read().value > 0.0);
    }
}

#[test]
#[ignore = "load: run alone with --release --nocapture"]
fn load_of_eight_stereo_sounds_with_31_bands() {
    const SOUNDS: usize = 8;
    const BLOCKS: usize = 2_000;
    const BLOCK_MS: f64 = 10.0;
    let effects = |distance| VoiceEffects {
        equalizer: (0..31).map(|i| [12.0, -12.0][i % 2]).collect(),
        distance,
        ..metered()
    };
    let params = [2.0, 3.0].map(|distance| chain_params(&effects(distance)));
    let input = noise();
    for (name, moving) in [
        ("eq not moving", false),
        ("distance changed every block", true),
    ] {
        let sounds: [_; SOUNDS] = std::array::from_fn(|_| {
            let (xapo, reader, _) = sound(&effects(2.0));
            let parameters = xapo.cast::<IXAPOParameters>().unwrap();
            (xapo, parameters, reader)
        });
        let mut times: Vec<f64> = (0..BLOCKS)
            .map(|block| {
                let mut buffers: [_; SOUNDS] = std::array::from_fn(|_| input.clone());
                let started = Instant::now();
                for ((xapo, parameters, _), samples) in sounds.iter().zip(&mut buffers) {
                    if moving {
                        let params = &raw const params[(block + 1) % 2];
                        // SAFETY: `params` は呼び出しの間生きていて、大きさも合う。
                        unsafe {
                            parameters.SetParameters(params.cast(), size_of::<ChainParams>() as u32)
                        };
                    }
                    process(xapo, black_box(samples), 2, VALID, true);
                }
                let elapsed = started.elapsed().as_secs_f64() * 1_000.0;
                black_box(&buffers);
                elapsed
            })
            .collect();
        assert!(
            sounds
                .iter()
                .all(|(_, _, reader)| reader.read().value > 0.0)
        );
        times.sort_by(f64::total_cmp);
        let median = times[BLOCKS / 2];
        let percent = median / BLOCK_MS * 100.0;
        println!("load: {name}: median {median:.3} ms = {percent:.2}% of a block");
    }
}
