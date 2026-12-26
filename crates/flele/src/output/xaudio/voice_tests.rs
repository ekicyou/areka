use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::offset_of;
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, Weak};
use std::time::{Duration, Instant};

use windows_core::{HRESULT, Interface};

use super::super::effect::REFUSED as REFUSE_EFFECTS;
use super::super::effect::tests::{format, lock, process};
use super::super::tests::{events, has_device};
use super::super::xapo::IXAPO;
use super::super::{XaFactory, XaOutput};
use super::*;
use crate::bindings::{IXAudio2_Vtbl, IXAudio2SourceVoice_Vtbl};
use crate::bindings_uncalled::IXAudio2VoiceCallback;
use crate::dsp::Processor;
use crate::effects::Muffle;
use crate::output::{EffectKind, Output, OutputEvent};
use crate::types::Bus;

const SLOTS: usize = size_of::<IXAudio2SourceVoice_Vtbl>() / size_of::<usize>();
const REFUSED: HRESULT = HRESULT(-7);
const NOW: i64 = 12_345;
/// `spec` のファイルの周波数と違う、出力の周波数。
const OUTPUT_RATE: f32 = 48_000.0;

#[derive(Clone, Debug, PartialEq)]
enum Call {
    Create {
        flags: u32,
        max_ratio: f32,
        tag: u16,
        channels: u16,
        rate: u32,
        bytes_per_second: u32,
        align: u16,
        bits: u16,
        sends: Vec<*mut c_void>,
        /// 挿した加工の、出口のチャンネル数。
        effects: Vec<u32>,
    },
    Gain(f32, u32),
    Matrix(*mut c_void, u32, u32, Vec<f32>, u32),
    Ratio(f32, u32),
    Effects(u32, Vec<u8>, u32),
    Start(u32, u32),
    Stop(u32, u32),
    Submit {
        flags: u32,
        bytes: u32,
        data: *const u8,
        begin: u32,
        length: u32,
        context: usize,
    },
    Destroy {
        blocks: usize,
        callback: bool,
    },
}

/// 呼ばれた操作を記録する、偽の `IXAudio2` と元の voice。使う関数の番号が重ならないので、1 つで兼ねる。
#[repr(C)]
struct Fake {
    table: Box<[*const (); SLOTS]>,
    calls: RefCell<Vec<Call>>,
    refuse: Cell<&'static str>,
    callback: Cell<*mut c_void>,
    effect: RefCell<Option<IUnknown>>,
    blocks: RefCell<Vec<Weak<Block>>>,
    /// 列に残ったブロックの数と、鳴らし終えたフレームの数。
    state: Cell<(u32, u64)>,
    events: Weak<dyn Fn(OutputEvent) + Send + Sync>,
}

impl Fake {
    /// 合図の送り口は、作った voice だけが持つ。
    fn create(
        &self,
        spec: &VoiceSpec,
        events: OutputEventSender,
    ) -> windows_core::Result<SourceVoice> {
        self.create_at(spec, events, Some(OUTPUT_RATE))
    }

    fn create_at(
        &self,
        spec: &VoiceSpec,
        events: OutputEventSender,
        effect_rate: Option<f32>,
    ) -> windows_core::Result<SourceVoice> {
        let raw = self.raw();
        let bus = bus();
        // SAFETY: `raw` は、使う関数の全部を表に持つ `Fake` を指し、`Fake` は voice より後に壊れる。`bus` は番地を比べるだけで、読まれない。
        unsafe {
            let engine = IXAudio2::from_raw_borrowed(&raw).unwrap();
            SourceVoice::new(engine, &bus, VoiceId(3), spec, || NOW, events, effect_rate)
        }
    }

    fn raw(&self) -> *mut c_void {
        (&raw const *self).cast_mut().cast()
    }

    fn take_calls(&self) -> Vec<Call> {
        self.calls.take()
    }

    fn call(&self, name: &str, call: Call) -> HRESULT {
        self.calls.borrow_mut().push(call);
        if self.refuse.get() == name {
            REFUSED
        } else {
            HRESULT(0)
        }
    }

    fn block(&self, seq: u64, frames: u32, last: bool) -> Arc<Block> {
        let block = Arc::new(Block {
            seq,
            frames,
            start_frame: 0,
            last,
            wraps: false,
            pcm: vec![0.5; frames as usize * 2].into(),
        });
        self.blocks.borrow_mut().push(Arc::downgrade(&block));
        block
    }

    fn alive(&self) -> Vec<u64> {
        let blocks = self.blocks.borrow();
        blocks
            .iter()
            .filter_map(|block| Some(block.upgrade()?.seq))
            .collect()
    }
}

fn fake() -> (Box<Fake>, OutputEventSender, Arc<Mutex<Vec<OutputEvent>>>) {
    let mut table = Box::new([std::ptr::null(); SLOTS]);
    for (offset, function) in [
        (
            offset_of!(IXAudio2_Vtbl, CreateSourceVoice),
            create_source_voice as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, base__.SetVolume),
            set_volume as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, base__.SetOutputMatrix),
            set_output_matrix as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, base__.DestroyVoice),
            destroy_voice as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, Start),
            start as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, Stop),
            stop as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, SubmitSourceBuffer),
            submit_source_buffer as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, GetState),
            get_state as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, SetFrequencyRatio),
            set_frequency_ratio as *const (),
        ),
        (
            offset_of!(IXAudio2SourceVoice_Vtbl, base__.SetEffectParameters),
            set_effect_parameters as *const (),
        ),
    ] {
        table[offset / size_of::<usize>()] = function;
    }
    let received = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&received);
    let events: OutputEventSender = Arc::new(move |event| sink.lock().unwrap().push(event));
    let fake = Box::new(Fake {
        table,
        calls: RefCell::default(),
        refuse: Cell::new(""),
        callback: Cell::new(std::ptr::null_mut()),
        effect: RefCell::default(),
        blocks: RefCell::default(),
        state: Cell::default(),
        events: Arc::downgrade(&events),
    });
    (fake, events, received)
}

fn bus() -> IXAudio2SubmixVoice {
    // SAFETY: null でない。包みは参照の数を持たず、手放しても何も呼ばない。
    unsafe { IXAudio2SubmixVoice::from_raw(std::ptr::without_provenance_mut(0x1000)) }
}

fn spec() -> VoiceSpec {
    VoiceSpec {
        bus: Bus::Voice,
        sample_rate: 44_100,
        channels: 2,
        gain: 0.5,
        matrix: vec![1.0, 0.0, 0.0, 0.75, 0.25, 0.25],
        ratio: 1.5,
        effects: Default::default(),
    }
}

// SAFETY（以下の偽の関数の全部）: `this` は `Fake::raw` の値で、ほかのポインターは、包みがこの呼び出しの間だけ貸す。

unsafe extern "system" fn create_source_voice(
    this: *mut c_void,
    voice: *mut *mut c_void,
    format: *const WAVEFORMATEX,
    flags: u32,
    max_ratio: f32,
    callback: *mut c_void,
    sends: *const XAUDIO2_VOICE_SENDS,
    effects: *const XAUDIO2_EFFECT_CHAIN,
) -> HRESULT {
    // SAFETY: 上のとおり。
    let (fake, format, sends) = unsafe {
        let sends = *sends;
        let sends = (0..sends.SendCount as usize)
            .map(|index| {
                let send = sends.pSends.add(index).read();
                let output = send.pOutputVoice;
                output.as_ref().unwrap().as_raw()
            })
            .collect();
        (&*this.cast::<Fake>(), *format, sends)
    };
    fake.callback.set(callback);
    // SAFETY: 上のとおり。加工なしなら null。
    let effects = unsafe { effects.as_ref() }.map_or(Vec::new(), |chain| {
        (0..chain.EffectCount as usize)
            .map(|index| {
                // SAFETY: 上のとおり。
                let descriptor = unsafe { chain.pEffectDescriptors.add(index).read() };
                let effect = descriptor.pEffect;
                fake.effect.replace((*effect).clone());
                descriptor.OutputChannels
            })
            .collect()
    });
    let result = fake.call(
        "create",
        Call::Create {
            flags,
            max_ratio,
            tag: format.wFormatTag,
            channels: format.nChannels,
            rate: format.nSamplesPerSec,
            bytes_per_second: format.nAvgBytesPerSec,
            align: format.nBlockAlign,
            bits: format.wBitsPerSample,
            sends,
            effects,
        },
    );
    if result.is_ok() {
        // SAFETY: 上のとおり。
        unsafe { voice.write(this) };
    }
    result
}

unsafe extern "system" fn set_volume(this: *mut c_void, volume: f32, set: u32) -> HRESULT {
    // SAFETY: 上のとおり。
    unsafe { &*this.cast::<Fake>() }.call("gain", Call::Gain(volume, set))
}

unsafe extern "system" fn set_output_matrix(
    this: *mut c_void,
    destination: *mut c_void,
    sources: u32,
    outputs: u32,
    levels: *const f32,
    set: u32,
) -> HRESULT {
    // SAFETY: 上のとおり。
    let (fake, levels) = unsafe {
        let levels = std::slice::from_raw_parts(levels, (sources * outputs) as usize);
        (&*this.cast::<Fake>(), levels.to_vec())
    };
    fake.call(
        "matrix",
        Call::Matrix(destination, sources, outputs, levels, set),
    )
}

unsafe extern "system" fn destroy_voice(this: *mut c_void) {
    // SAFETY: 上のとおり。
    let fake = unsafe { &*this.cast::<Fake>() };
    let blocks = fake.alive().len();
    let callback = fake.events.strong_count() == 1;
    let call = Call::Destroy { blocks, callback };
    fake.calls.borrow_mut().push(call);
}

unsafe extern "system" fn start(this: *mut c_void, flags: u32, set: u32) -> HRESULT {
    // SAFETY: 上のとおり。
    unsafe { &*this.cast::<Fake>() }.call("start", Call::Start(flags, set))
}

unsafe extern "system" fn stop(this: *mut c_void, flags: u32, set: u32) -> HRESULT {
    // SAFETY: 上のとおり。
    unsafe { &*this.cast::<Fake>() }.call("stop", Call::Stop(flags, set))
}

unsafe extern "system" fn submit_source_buffer(
    this: *mut c_void,
    buffer: *const XAUDIO2_BUFFER,
    _wma: *const c_void,
) -> HRESULT {
    // SAFETY: 上のとおり。
    let (fake, buffer) = unsafe { (&*this.cast::<Fake>(), *buffer) };
    fake.call(
        "submit",
        Call::Submit {
            flags: buffer.Flags,
            bytes: buffer.AudioBytes,
            data: buffer.pAudioData,
            begin: buffer.PlayBegin,
            length: buffer.PlayLength,
            context: buffer.pContext.addr(),
        },
    )
}

unsafe extern "system" fn get_state(
    this: *mut c_void,
    state: *mut XAUDIO2_VOICE_STATE,
    flags: u32,
) {
    // SAFETY: 上のとおり。
    let fake = unsafe { &*this.cast::<Fake>() };
    let (queued, played) = fake.state.get();
    // SAFETY: 上のとおり。
    unsafe {
        (*state).BuffersQueued = queued;
        (*state).SamplesPlayed = if flags == 0 { played } else { 0 };
    }
}

unsafe extern "system" fn set_frequency_ratio(this: *mut c_void, ratio: f32, set: u32) -> HRESULT {
    // SAFETY: 上のとおり。
    unsafe { &*this.cast::<Fake>() }.call("ratio", Call::Ratio(ratio, set))
}

unsafe extern "system" fn set_effect_parameters(
    this: *mut c_void,
    index: u32,
    parameters: *const c_void,
    bytes: u32,
    set: u32,
) -> HRESULT {
    // SAFETY: 上のとおり。
    let (fake, parameters) = unsafe {
        let parameters = std::slice::from_raw_parts(parameters.cast::<u8>(), bytes as usize);
        (&*this.cast::<Fake>(), parameters.to_vec())
    };
    fake.call("effects", Call::Effects(index, parameters, set))
}

#[test]
fn a_voice_is_created_with_the_full_ratio_range_and_the_given_values() {
    let (fake, events, received) = fake();
    let spec = spec();
    let voice = fake.create(&spec, events).unwrap();
    assert_eq!(
        fake.take_calls(),
        [
            Call::Create {
                flags: 0,
                max_ratio: 4.0,
                tag: 3,
                channels: 2,
                rate: 44_100,
                bytes_per_second: 352_800,
                align: 8,
                bits: 32,
                sends: vec![bus().as_raw()],
                effects: vec![2],
            },
            Call::Gain(0.5, 0),
            Call::Matrix(std::ptr::null_mut(), 2, 3, spec.matrix.clone(), 0),
            Call::Ratio(1.5, 0),
        ]
    );
    // SAFETY: コールバックの構造体は `voice` が持っている。
    unsafe {
        IXAudio2VoiceCallback::from_raw(fake.callback.get())
            .OnBufferEnd(std::ptr::without_provenance_mut(9))
    };
    assert_eq!(
        *received.lock().unwrap(),
        [OutputEvent::BlockEnded {
            voice: VoiceId(3),
            seq: 9,
            time: NOW
        }]
    );
    drop(voice);
}

#[test]
fn a_refused_voice_is_not_destroyed() {
    let (fake, events, _) = fake();
    fake.refuse.set("create");
    assert_eq!(fake.create(&spec(), events).err().unwrap().code(), REFUSED);
    assert_eq!(fake.take_calls().len(), 1);
    assert_eq!(fake.events.strong_count(), 0);
}

#[test]
fn a_voice_that_refuses_its_first_values_is_destroyed_once() {
    for refused in ["gain", "matrix", "ratio"] {
        let (fake, events, _) = fake();
        fake.refuse.set(refused);
        assert_eq!(fake.create(&spec(), events).err().unwrap().code(), REFUSED);
        let calls = fake.take_calls();
        let destroyed = Call::Destroy {
            blocks: 0,
            callback: true,
        };
        assert_eq!(calls.iter().filter(|&call| *call == destroyed).count(), 1);
        assert_eq!(calls.last(), Some(&destroyed));
        assert_eq!(fake.events.strong_count(), 0);
    }
}

#[test]
fn a_block_is_submitted_from_the_frame_after_the_skipped_ones() {
    let (fake, events, _) = fake();
    let mut voice = fake.create(&spec(), events).unwrap();
    fake.take_calls();
    let blocks = [fake.block(5, 100, false), fake.block(6, 40, true)];
    voice.submit(Arc::clone(&blocks[0]), 30).unwrap();
    voice.submit(Arc::clone(&blocks[1]), 0).unwrap();
    assert_eq!(
        fake.take_calls(),
        [
            Call::Submit {
                flags: 0,
                bytes: 800,
                data: blocks[0].pcm.as_ptr().cast(),
                begin: 30,
                length: 70,
                context: 5,
            },
            Call::Submit {
                flags: 64,
                bytes: 320,
                data: blocks[1].pcm.as_ptr().cast(),
                begin: 0,
                length: 40,
                context: 6,
            },
        ]
    );
}

#[test]
fn a_block_that_was_not_queued_is_not_kept() {
    let (fake, events, _) = fake();
    let mut voice = fake.create(&spec(), events).unwrap();
    fake.take_calls();
    for (frames, skip) in [(0, 0), (10, 10), (10, 11)] {
        let refused = voice.submit(fake.block(0, frames, false), skip);
        assert_eq!(refused.unwrap_err().code(), E_INVALIDARG);
    }
    assert_eq!(fake.take_calls(), []);
    fake.refuse.set("submit");
    let refused = voice.submit(fake.block(1, 10, false), 0);
    assert_eq!(refused.unwrap_err().code(), REFUSED);
    assert_eq!(fake.alive(), []);
}

#[test]
fn blocks_live_until_they_are_done_or_the_voice_is_destroyed() {
    let (fake, events, _) = fake();
    let mut voice = fake.create(&spec(), events).unwrap();
    for seq in 0..4 {
        voice.submit(fake.block(seq, 10, false), 0).unwrap();
    }
    assert_eq!(fake.alive(), [0, 1, 2, 3]);
    // SAFETY: 偽の voice はブロックを読まない。
    unsafe { voice.block_done(0) };
    assert_eq!(fake.alive(), [1, 2, 3]);
    // SAFETY: 上と同じ。
    unsafe { voice.block_done(0) };
    assert_eq!(fake.alive(), [1, 2, 3]);
    fake.take_calls();
    drop(voice);
    assert_eq!(
        fake.take_calls(),
        [Call::Destroy {
            blocks: 3,
            callback: true
        }]
    );
    assert_eq!(fake.alive(), []);
    assert_eq!(fake.events.strong_count(), 0);
}

#[test]
fn operations_carry_the_operation_set_and_return_failures() {
    let (fake, events, _) = fake();
    let voice = fake.create(&spec(), events).unwrap();
    fake.take_calls();
    voice.start(4).unwrap();
    voice.stop(5).unwrap();
    voice.set_gain(0.25, 6).unwrap();
    voice.set_matrix(&[0.5, 0.25], 7).unwrap();
    voice.set_ratio(4.0, 8).unwrap();
    assert_eq!(
        fake.take_calls(),
        [
            Call::Start(0, 4),
            Call::Stop(0, 5),
            Call::Gain(0.25, 6),
            Call::Matrix(std::ptr::null_mut(), 2, 1, vec![0.5, 0.25], 7),
            Call::Ratio(4.0, 8),
        ]
    );
    fake.refuse.set("start");
    assert_eq!(voice.start(0).unwrap_err().code(), REFUSED);
    fake.refuse.set("stop");
    assert_eq!(voice.stop(0).unwrap_err().code(), REFUSED);
}

#[test]
fn the_played_count_never_goes_back_and_ends_at_all_the_submitted_frames() {
    let (fake, events, _) = fake();
    let mut voice = fake.create(&spec(), events).unwrap();
    let played = |voice: &SourceVoice, queued, raw| {
        fake.state.set((queued, raw));
        voice.frames_played()
    };
    voice.submit(fake.block(0, 100, false), 30).unwrap();
    assert_eq!(played(&voice, 1, 50), 50);
    assert_eq!(played(&voice, 0, 69), 69);
    voice.submit(fake.block(1, 40, true), 0).unwrap();
    assert_eq!(played(&voice, 1, 90), 90);
    assert_eq!(played(&voice, 1, 0), 90);
    assert_eq!(played(&voice, 0, 0), 110);
    assert_eq!(played(&voice, 0, 0), 110);
}

fn effects() -> VoiceEffects {
    VoiceEffects {
        equalizer: vec![6.0, -3.0, 0.0, 9.0, -12.0],
        preamp: 3.0,
        muffle: Some(Muffle::LowPass { cutoff: 2_000.0 }),
        distance: 3.0,
        metered: true,
    }
}

/// 出力の周波数で求めた値。
fn chain_params(effects: &VoiceEffects) -> ChainParams {
    ChainParams::new(
        effects,
        &solve(&effects.equalizer, OUTPUT_RATE),
        OUTPUT_RATE,
    )
}

fn bytes(params: &ChainParams) -> Vec<u8> {
    // SAFETY: `ChainParams` は `f32` と `u32` だけの並びで、詰め物が無い。
    unsafe {
        std::slice::from_raw_parts((&raw const *params).cast(), size_of::<ChainParams>()).to_vec()
    }
}

#[test]
fn the_given_effects_work_from_the_first_sample_at_the_rate_of_the_output() {
    let (fake, events, _) = fake();
    let spec = VoiceSpec {
        effects: effects(),
        ..spec()
    };
    let voice = fake.create(&spec, events).unwrap();
    let mut samples: Vec<f32> = (0..960).map(|i| (i * i % 97) as f32 / 97.0 - 0.5).collect();
    let mut expected = samples.clone();
    let mut chain = SoundChain::new(&chain_params(&effects()));
    chain.prepare(OUTPUT_RATE as u32, 2);
    let level = chain.process(&mut expected).unwrap();

    let xapo: IXAPO = fake.effect.take().unwrap().cast().unwrap();
    lock(&xapo, &format(2, 32), 480).unwrap();
    process(&xapo, &mut samples, 2, 1, true);
    assert_eq!(samples, expected);
    let measured = Loudness {
        value: level,
        time: NOW,
    };
    assert_eq!(voice.loudness(), Some(measured));
}

#[test]
fn a_voice_without_a_rate_has_no_effect_and_ignores_effects() {
    let (fake, events, _) = fake();
    let mut voice = fake.create_at(&spec(), events, None).unwrap();
    let calls = fake.take_calls();
    assert!(matches!(&calls[0], Call::Create { effects, .. } if effects.is_empty()));
    voice.set_effects(&effects(), 3).unwrap();
    assert_eq!(fake.take_calls(), []);
    assert_eq!(voice.loudness(), None);
    assert!(!voice.take_reset());
}

#[test]
fn new_effects_carry_the_operation_set_and_solve_only_a_changed_equalizer() {
    let (fake, events, _) = fake();
    let mut voice = fake.create(&spec(), events).unwrap();
    fake.take_calls();
    assert_eq!(voice.loudness(), None);
    let mut given = effects();
    voice.set_effects(&given, 6).unwrap();
    let sent = |effects: &VoiceEffects, set| Call::Effects(0, bytes(&chain_params(effects)), set);
    assert_eq!(fake.take_calls(), [sent(&given, 6)]);
    assert!(voice.loudness().is_some());

    let solved = |voice: &SourceVoice| voice.effect.as_ref().unwrap().sections.as_ptr();
    let before = solved(&voice);
    given.distance = 5.0;
    given.metered = false;
    voice.set_effects(&given, 7).unwrap();
    assert_eq!(solved(&voice), before);
    assert_eq!(fake.take_calls(), [sent(&given, 7)]);
    assert_eq!(voice.loudness(), None);

    given.equalizer[1] = 4.0;
    voice.set_effects(&given, 8).unwrap();
    assert_ne!(solved(&voice), before);
    assert_eq!(fake.take_calls(), [sent(&given, 8)]);
}

#[test]
fn refused_effects_leave_the_metering_as_it_was() {
    let (fake, events, _) = fake();
    let mut voice = fake.create(&spec(), events).unwrap();
    fake.refuse.set("effects");
    let refused = voice.set_effects(&effects(), 1);
    assert_eq!(refused.unwrap_err().code(), REFUSED);
    assert_eq!(voice.loudness(), None);
}

/// マスターの音量を 0 にした、本物の出力。デバイスの無い機械では `None`。
fn silent_output() -> Option<(XaOutput, Receiver<OutputEvent>)> {
    let (sender, received) = events();
    let assembled = XaFactory::new(crate::now).assemble(sender);
    if !has_device(&assembled) {
        return None;
    }
    let mut output = assembled.unwrap();
    output.set_master_gain(0.0);
    output.commit();
    Some((output, received))
}

fn real_spec(output: &XaOutput, effects: VoiceEffects) -> VoiceSpec {
    let channels = usize::from(output.format().channels.count);
    VoiceSpec {
        matrix: vec![0.5; 2 * channels],
        ratio: 1.0,
        effects,
        ..spec()
    }
}

/// 全部のサンプルが `value` の、0.5 秒のブロック。
fn level(seq: u64, value: f32) -> Arc<Block> {
    Arc::new(Block {
        seq,
        frames: 22_050,
        start_frame: 0,
        last: false,
        wraps: false,
        pcm: vec![value; 44_100].into(),
    })
}

fn wait_until(mut reached: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !reached() {
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn omissions(received: &Receiver<OutputEvent>) -> Vec<OutputEvent> {
    let played = |event: &OutputEvent| matches!(event, OutputEvent::BlockEnded { .. });
    received.try_iter().filter(|event| !played(event)).collect()
}

#[test]
fn a_real_voice_plays_with_its_effects_and_releases_them_when_destroyed() {
    let Some((mut output, received)) = silent_output() else {
        return;
    };
    let amplified = |preamp| VoiceEffects {
        preamp,
        metered: true,
        ..VoiceEffects::default()
    };
    let spec = real_spec(&output, amplified(20.0));
    let voice = output.create_voice(&spec).unwrap();
    for seq in 0..8 {
        output.submit(voice, level(seq, 0.05), 0).unwrap();
    }
    output.start(voice).unwrap();
    let near = |output: &XaOutput, wanted: f32| {
        (output.loudness(voice).unwrap().value - wanted).abs() < 0.5
    };
    wait_until(|| near(&output, 50.0));

    output.set_voice_effects(voice, &amplified(0.0));
    let sent = crate::now();
    wait_until(|| output.loudness(voice).unwrap().time > sent + 500_000);
    assert!(near(&output, 50.0));
    output.commit();
    wait_until(|| near(&output, 5.0));

    // 使えない番号の組なので、XAudio2 が断る。
    let operation_set = std::mem::replace(&mut output.operation_set, u32::MAX);
    output.set_voice_effects(voice, &amplified(20.0));
    output.operation_set = operation_set;
    let refused = omissions(&received);
    assert!(matches!(
        refused[..],
        [OutputEvent::EffectOmitted { effect: EffectKind::Sound, code, kept: true }] if code < 0
    ));
    let sent = crate::now();
    wait_until(|| output.loudness(voice).unwrap().time > sent + 500_000);
    assert!(near(&output, 5.0));

    let abnormal = Arc::clone(&output.voices[&voice].effect.as_ref().unwrap().abnormal);
    assert_eq!(Arc::strong_count(&abnormal), 3);
    output.destroy_voice(voice);
    assert_eq!(Arc::strong_count(&abnormal), 1);
    assert_eq!(output.loudness(voice), None);
    assert_eq!(omissions(&received), []);
}

#[test]
fn a_real_voice_reports_that_its_effects_were_reset() {
    let Some((mut output, received)) = silent_output() else {
        return;
    };
    let spec = real_spec(&output, VoiceEffects::default());
    let [broken, sound] = [f32::NAN, 0.05].map(|value| {
        let voice = output.create_voice(&spec).unwrap();
        output.submit(voice, level(0, value), 0).unwrap();
        output.start(voice).unwrap();
        voice
    });
    let mut events = Vec::new();
    wait_until(|| {
        output.advance(0, &mut events);
        !events.is_empty()
    });
    let reset = OutputEvent::EffectReset {
        voice: Some(broken),
    };
    assert_eq!(events, [reset]);
    output.submit(broken, level(1, 0.05), 0).unwrap();
    wait_until(|| output.frames_played(broken) > 30_000);
    output.advance(0, &mut Vec::new());
    events.clear();
    output.advance(0, &mut events);
    assert_eq!(events, []);
    assert!(output.frames_played(sound) > 0);
    assert_eq!(omissions(&received), []);
}

#[test]
fn a_real_output_that_cannot_make_effects_plays_without_them() {
    let Some((mut output, received)) = silent_output() else {
        return;
    };
    let good = real_spec(&output, effects());
    let bad = VoiceSpec {
        sample_rate: 1,
        ..good.clone()
    };
    // 加工のせいでない失敗では、加工をあきらめない。
    assert!(output.create_voice(&bad).is_err());
    let voice = output.create_voice(&good).unwrap();
    assert!(output.loudness(voice).is_some());
    assert_eq!(omissions(&received), []);

    REFUSE_EFFECTS.set(true);
    let first = output.create_voice(&good);
    REFUSE_EFFECTS.set(false);
    let omitted = omissions(&received);
    assert!(matches!(
        omitted[..],
        [OutputEvent::EffectOmitted { effect: EffectKind::Sound, code, kept: false }] if code < 0
    ));
    for voice in [first, output.create_voice(&good)] {
        let voice = voice.unwrap();
        output.submit(voice, level(0, 0.05), 0).unwrap();
        output.start(voice).unwrap();
        output.set_voice_effects(voice, &effects());
        output.commit();
        assert_eq!(output.loudness(voice), None);
        wait_until(|| output.frames_played(voice) > 2_000);
    }
    assert_eq!(omissions(&received), []);
}
