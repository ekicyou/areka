//! XAudio2 の voice に挿す加工の殻。COM の口と異常な値の始末を受け持ち、計算は差した中身に任せる。
//!
//! `Process`・`SetParameters`・`Reset` は XAudio2 の音声のスレッドで動くので、確保・ロック・待ち・記録をしない。
//! 中身が panic しても XAudio2 へは巻き戻らない（`extern "system"` の境でプロセスが止まる）。

#[cfg(test)]
#[path = "effect_tests.rs"]
pub(super) mod tests;

use std::cell::{Cell, UnsafeCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};

use windows_core::{BOOL, GUID, HRESULT, IUnknown, Result, implement};

use super::xapo::{
    IXAPO, IXAPO_Impl, IXAPOParameters, IXAPOParameters_Impl, XAPO_LOCKFORPROCESS_PARAMETERS,
    XAPO_PROCESS_BUFFER_PARAMETERS, XAPO_REGISTRATION_PROPERTIES,
};
use crate::bindings::{
    CoTaskMemAlloc, E_INVALIDARG, E_OUTOFMEMORY, IXAudio2Voice, WAVEFORMATEX, XAUDIO2_EFFECT_CHAIN,
    XAUDIO2_EFFECT_DESCRIPTOR,
};
use crate::dsp::Processor;
use crate::effects::Loudness;

const S_OK: HRESULT = HRESULT(0);
const XAPO_E_FORMAT_UNSUPPORTED: HRESULT = HRESULT(0x8897_0001_u32 as i32);
/// `XAPO_FLAG_*` の全部。入口と出口が同じ形で、同じ場所へ上書きする。
const IN_PLACE_ONLY: u32 = 0x3F;
const BUFFER_SILENT: u32 = 0;
const BUFFER_VALID: u32 = 1;

/// これより大きい値は、有限でも OS のリバーブを無限大にして戻らなくする。
/// プリアンプと EQ を最大にして急に動かしたときの山（約 5,500 倍）は超えない。
const LIMIT: f32 = 10_000.0;

#[cfg(test)]
thread_local! {
    /// このスレッドで作る加工を、XAudio2 に断らせる。
    pub(super) static REFUSED: Cell<bool> = const { Cell::new(false) };
}

/// 中身 `P` を XAudio2 に挿すための COM の部品。
#[implement(IXAPO, IXAPOParameters)]
pub(super) struct Effect<P: Processor> {
    state: AudioCell<State<P>>,
    clock: fn() -> i64,
    loudness: Arc<LoudnessSlot>,
    abnormal: Arc<AtomicBool>,
}

struct State<P> {
    processor: P,
    channels: usize,
    max_frames: usize,
}

struct AudioCell<T>(UnsafeCell<T>);

// SAFETY: 中を触るのは XAPO の口だけで、XAudio2 は `SetParameters`・`Reset`・`Process` を 1 本の音声のスレッドで
// 順に呼び、`LockForProcess` と解放をそれらに重ねない（`xapo.h` の約束）。このクレートはどれも自分では呼ばない。
unsafe impl<T: Send> Sync for AudioCell<T> {}

/// 音声のスレッドが 1 本だけで書く、最も新しい測った音量。
struct LoudnessSlot {
    /// 書き換え中は [`REWRITING`]。
    time: AtomicI64,
    /// `f32` のビット。
    value: AtomicU32,
}

const REWRITING: i64 = i64::MIN;
const READ_RETRIES: usize = 4;

impl LoudnessSlot {
    fn write(&self, loudness: Loudness) {
        // 3 つの書き込みがこの順に見えないと、読む側が違う回の組を読む。
        self.time.store(REWRITING, Ordering::SeqCst);
        self.value.store(loudness.value.to_bits(), Ordering::SeqCst);
        self.time.store(loudness.time, Ordering::SeqCst);
    }

    /// 書き換え中か、読む間に書き換わったなら `None`。
    fn read(&self) -> Option<Loudness> {
        let time = self.time.load(Ordering::SeqCst);
        let value = f32::from_bits(self.value.load(Ordering::SeqCst));
        let settled = time != REWRITING && self.time.load(Ordering::SeqCst) == time;
        settled.then_some(Loudness { value, time })
    }
}

/// 測った音量を、音声のスレッドを待たせずに読む口。
pub(super) struct LoudnessReader {
    slot: Arc<LoudnessSlot>,
    /// 前に読めた値。
    last: Cell<Loudness>,
}

impl LoudnessReader {
    /// 最も新しい値。まだ 1 度も測っていなければ、大きさ 0 と加工を作った時刻。
    pub(super) fn read(&self) -> Loudness {
        if let Some(newest) = (0..=READ_RETRIES).find_map(|_| self.slot.read()) {
            self.last.set(newest);
        }
        self.last.get()
    }
}

impl<P: Processor> Effect<P> {
    /// `abnormal` は、出してはいけない値を 0 に替えたときに立つ。下ろすのは読む側。
    ///
    /// `clock` は音声のスレッドから呼ぶので、確保・ロック・待ち・記録をしないこと。
    pub(super) fn create(
        processor: P,
        clock: fn() -> i64,
        abnormal: Arc<AtomicBool>,
    ) -> (IUnknown, LoudnessReader) {
        let silence = Loudness {
            value: 0.0,
            time: clock(),
        };
        let loudness = Arc::new(LoudnessSlot {
            time: AtomicI64::new(silence.time),
            value: AtomicU32::new(silence.value.to_bits()),
        });
        let reader = LoudnessReader {
            slot: Arc::clone(&loudness),
            last: Cell::new(silence),
        };
        let effect = Self {
            state: AudioCell(UnsafeCell::new(State {
                processor,
                channels: 0,
                max_frames: 0,
            })),
            clock,
            loudness,
            abnormal,
        };
        (effect.into(), reader)
    }

    /// `voice` に挿してある中身へ値を渡す。音声のスレッドが、次の区切りの前に受け取る。
    ///
    /// # Safety
    ///
    /// `voice` はまだ壊しておらず、挿してある加工が `Effect<P>` 1 つであること。
    pub(super) unsafe fn set_params(
        voice: &IXAudio2Voice,
        params: &P::Params,
        operation_set: u32,
    ) -> Result<()> {
        // SAFETY: `voice` が有効なことは呼び手が守る。XAudio2 は `params` を呼び出しの中で写す。
        unsafe {
            voice.SetEffectParameters(
                0,
                (&raw const *params).cast(),
                size_of::<P::Params>() as u32,
                operation_set,
            )
        }
        .ok()
    }
}

/// `effect` 1 つだけの列を `attach` に貸す。`channels` は voice の出口のチャンネル数。
///
/// 挿せたら、`effect` は voice か次の列の差し替えと一緒に解放される。挿せなければ、ここで解放される。
pub(super) fn with_chain(
    effect: IUnknown,
    channels: u32,
    attach: impl FnOnce(&XAUDIO2_EFFECT_CHAIN) -> HRESULT,
) -> Result<()> {
    let mut descriptor = XAUDIO2_EFFECT_DESCRIPTOR {
        pEffect: ManuallyDrop::new(Some(effect)),
        InitialState: true.into(),
        OutputChannels: channels,
    };
    let result = attach(&XAUDIO2_EFFECT_CHAIN {
        EffectCount: 1,
        pEffectDescriptors: &mut descriptor,
    });
    drop(ManuallyDrop::into_inner(descriptor.pEffect));
    result.ok()
}

/// 在る voice の加工を `effect` 1 つに替える。
///
/// # Safety
///
/// `voice` はまだ壊していないこと。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "マスターに挿すまで使い手が無い")
)]
pub(super) unsafe fn insert(voice: &IXAudio2Voice, effect: IUnknown, channels: u32) -> Result<()> {
    with_chain(effect, channels, |chain| {
        // SAFETY: `voice` が有効なことは呼び手が守る。`chain` は呼び出しの間だけ読まれる。
        unsafe { voice.SetEffectChain(Some(chain)) }
    })
}

fn is_float(format: &WAVEFORMATEX) -> bool {
    // XAudio2 が加工に渡す 32 ビットの形は `f32` だけ。
    format.wBitsPerSample == 32
        && format.nChannels > 0
        && u32::from(format.nBlockAlign) == u32::from(format.nChannels) * 4
}

/// # Safety
///
/// どちらも、読める `WAVEFORMATEX` を指すこと。
unsafe fn support(known: *const WAVEFORMATEX, requested: *const WAVEFORMATEX) -> HRESULT {
    // SAFETY: 呼び手が守る。
    let (known, requested) = unsafe { (known.read_unaligned(), requested.read_unaligned()) };
    let same = known.nChannels == requested.nChannels
        && known.nSamplesPerSec == requested.nSamplesPerSec
        && is_float(&known)
        && is_float(&requested);
    // `XAPO_E_FORMAT_UNSUPPORTED` は近い形式を返す約束なので、返さなくてよい方の誤りを使う。
    if same { S_OK } else { E_INVALIDARG }
}

/// 出してはいけない値を 0 に替える。1 つでも替えたら `true`。
fn remove_abnormal(samples: &mut [f32]) -> bool {
    let mut found = false;
    for sample in samples {
        if !(-LIMIT..=LIMIT).contains(sample) {
            *sample = 0.0;
            found = true;
        }
    }
    found
}

impl<P: Processor> IXAPO_Impl for Effect_Impl<P> {
    unsafe fn GetRegistrationProperties(
        &self,
        properties: *mut *mut XAPO_REGISTRATION_PROPERTIES,
    ) -> HRESULT {
        // SAFETY: 前提は無い。
        let copy = unsafe { CoTaskMemAlloc(size_of::<XAPO_REGISTRATION_PROPERTIES>()) }
            .cast::<XAPO_REGISTRATION_PROPERTIES>();
        if copy.is_null() {
            return E_OUTOFMEMORY;
        }
        // SAFETY: `copy` は 1 つ分の大きさで確保したばかりのメモリ。`properties` は XAudio2 が渡す書き込み先。
        unsafe {
            copy.write(XAPO_REGISTRATION_PROPERTIES {
                clsid: GUID::zeroed(),
                FriendlyName: [0; 256],
                CopyrightInfo: [0; 256],
                MajorVersion: 1,
                MinorVersion: 0,
                Flags: IN_PLACE_ONLY,
                MinInputBufferCount: 1,
                MaxInputBufferCount: 1,
                MinOutputBufferCount: 1,
                MaxOutputBufferCount: 1,
            });
            properties.write(copy);
        }
        S_OK
    }

    unsafe fn IsInputFormatSupported(
        &self,
        output_format: *const WAVEFORMATEX,
        requested_input_format: *const WAVEFORMATEX,
        _supported_input_format: *mut *mut WAVEFORMATEX,
    ) -> HRESULT {
        // SAFETY: XAudio2 が、呼び出しの間読める形式を渡す。
        unsafe { support(output_format, requested_input_format) }
    }

    unsafe fn IsOutputFormatSupported(
        &self,
        input_format: *const WAVEFORMATEX,
        requested_output_format: *const WAVEFORMATEX,
        _supported_output_format: *mut *mut WAVEFORMATEX,
    ) -> HRESULT {
        // SAFETY: XAudio2 が、呼び出しの間読める形式を渡す。
        unsafe { support(input_format, requested_output_format) }
    }

    unsafe fn Initialize(&self, _data: *const c_void, _data_byte_size: u32) -> HRESULT {
        S_OK
    }

    unsafe fn Reset(&self) {
        // SAFETY: `AudioCell` の約束のとおり、ほかの口と重ならない。
        unsafe { &mut *self.state.0.get() }.processor.reset();
    }

    unsafe fn LockForProcess(
        &self,
        input_count: u32,
        input_parameters: *const XAPO_LOCKFORPROCESS_PARAMETERS,
        output_count: u32,
        _output_parameters: *const XAPO_LOCKFORPROCESS_PARAMETERS,
    ) -> HRESULT {
        if (input_count, output_count) != (1, 1) {
            return E_INVALIDARG;
        }
        // SAFETY: XAudio2 が、個数の分の読める値と形式を渡す。
        let (format, max_frames) = unsafe {
            let input = input_parameters.read();
            (input.pFormat.read_unaligned(), input.MaxFrameCount)
        };
        if !is_float(&format) {
            return XAPO_E_FORMAT_UNSUPPORTED;
        }
        #[cfg(test)]
        if REFUSED.get() {
            return XAPO_E_FORMAT_UNSUPPORTED;
        }
        // SAFETY: `AudioCell` の約束のとおり、ほかの口と重ならない。
        let state = unsafe { &mut *self.state.0.get() };
        state.channels = format.nChannels.into();
        state.max_frames = max_frames as usize;
        state
            .processor
            .prepare(format.nSamplesPerSec, state.channels);
        S_OK
    }

    unsafe fn UnlockForProcess(&self) {}

    unsafe fn Process(
        &self,
        _input_count: u32,
        input_parameters: *const XAPO_PROCESS_BUFFER_PARAMETERS,
        _output_count: u32,
        output_parameters: *mut XAPO_PROCESS_BUFFER_PARAMETERS,
        is_enabled: BOOL,
    ) {
        // SAFETY: `LockForProcess` で 1 つずつと決めたので、どちらも 1 つ分を読める。
        let input = unsafe { input_parameters.read() };
        let mut flags = input.BufferFlags;
        if is_enabled.as_bool() {
            // SAFETY: `AudioCell` の約束のとおり、ほかの口と重ならない。
            let state = unsafe { &mut *self.state.0.get() };
            let frames = (input.ValidFrameCount as usize).min(state.max_frames);
            let length = frames * state.channels;
            let buffer = input.pBuffer.cast::<f32>();
            if flags == BUFFER_SILENT {
                // 無音の印のメモリは、初期化されていないことがある。
                // SAFETY: XAudio2 のバッファは、固定したフレーム数とチャンネル数の `f32` を書ける。
                unsafe { buffer.write_bytes(0, length) };
            }
            // SAFETY: 大きさは上と同じで、初期化も済んでいる。上書きの形だけを受けるので出口も同じ場所を指し、
            // `Process` の間は、ほかの誰も触らない。
            let samples = unsafe { std::slice::from_raw_parts_mut(buffer, length) };
            if let Some(value) = state.processor.process(samples) {
                let time = (self.clock)();
                self.loudness.write(Loudness { value, time });
            }
            if remove_abnormal(samples) {
                state.processor.reset();
                self.abnormal.store(true, Ordering::Relaxed);
            }
            flags = BUFFER_VALID;
        }
        // SAFETY: 上と同じ。
        unsafe {
            (*output_parameters).BufferFlags = flags;
            (*output_parameters).ValidFrameCount = input.ValidFrameCount;
        }
    }

    unsafe fn CalcInputFrames(&self, output_frame_count: u32) -> u32 {
        output_frame_count
    }

    unsafe fn CalcOutputFrames(&self, input_frame_count: u32) -> u32 {
        input_frame_count
    }
}

impl<P: Processor> IXAPOParameters_Impl for Effect_Impl<P> {
    unsafe fn SetParameters(&self, parameters: *const c_void, parameter_byte_size: u32) {
        if parameter_byte_size as usize != size_of::<P::Params>() {
            return;
        }
        // SAFETY: 渡すのは `Effect::<P>::set_params` だけなので、中身は `P::Params` を写したバイトの並び。
        let params = unsafe { parameters.cast::<P::Params>().read_unaligned() };
        // SAFETY: `AudioCell` の約束のとおり、ほかの口と重ならない。
        unsafe { &mut *self.state.0.get() }
            .processor
            .set_params(&params);
    }

    /// 値を読み戻す使い手が無いので、何も書かない。
    unsafe fn GetParameters(&self, _parameters: *mut c_void, _parameter_byte_size: u32) {}
}
