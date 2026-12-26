use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::offset_of;
use std::sync::{Mutex, Weak};

use windows_core::{HRESULT, Interface};

use super::*;
use crate::bindings::{IXAudio2_Vtbl, IXAudio2SourceVoice_Vtbl};
use crate::bindings_uncalled::IXAudio2VoiceCallback;
use crate::output::OutputEvent;
use crate::types::Bus;

const SLOTS: usize = size_of::<IXAudio2SourceVoice_Vtbl>() / size_of::<usize>();
const REFUSED: HRESULT = HRESULT(-7);
const NOW: i64 = 12_345;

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
    },
    Gain(f32, u32),
    Matrix(*mut c_void, u32, u32, Vec<f32>, u32),
    Ratio(f32, u32),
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
        let raw = self.raw();
        let bus = bus();
        // SAFETY: `raw` は、使う関数の全部を表に持つ `Fake` を指し、`Fake` は voice より後に壊れる。`bus` は番地を比べるだけで、読まれない。
        unsafe {
            let engine = IXAudio2::from_raw_borrowed(&raw).unwrap();
            SourceVoice::new(engine, &bus, VoiceId(3), spec, || NOW, events)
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
    _effects: *const c_void,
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
