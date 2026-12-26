//! XAudio2 の出力の組み立てと、エンジンから頼まれる操作。

mod callback;
mod effect;
mod reverb;
#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
mod voice;
mod xapo;

use std::collections::BTreeMap;
use std::ops::Deref;
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, ThreadId};

use windows_core::{Error, HRESULT, IUnknown, Interface, PCWSTR, Result};

use self::callback::EngineCallback;
use self::effect::{Effect, insert};
use self::reverb::{ReverbPath, detach};
use self::voice::SourceVoice;
use super::{
    EffectKind, Output, OutputError, OutputEvent, OutputEventSender, OutputFactory, OutputFormat,
    VoiceId, VoiceSpec,
};
use crate::bindings::{
    AudioCategory_GameEffects, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, E_INVALIDARG,
    E_POINTER, IXAudio2, IXAudio2Extension, IXAudio2MasteringVoice, IXAudio2SubmixVoice,
    IXAudio2Voice, RPC_E_CHANGED_MODE, XAUDIO2_COMMIT_NOW, XAUDIO2_USE_DEFAULT_PROCESSOR,
    XAUDIO2_VOICE_DETAILS,
};
use crate::dsp::limiter::Limiter;
use crate::dsp::sound_chain::VoiceEffects;
use crate::dynlib::Library;
use crate::effects::{Loudness, ReverbPreset};
use crate::reader::ChannelLayout;
use crate::stream::Block;
use crate::types::Bus;

/// `XAudio2CreateWithVersionInfo` に渡す、前提にする SDK の版（`NTDDI_WIN11_GE`）。
const SDK_VERSION: u32 = 0x0A00_0010;

type CreateXAudio2 = unsafe extern "system" fn(*mut Option<IXAudio2>, u32, u32, u32) -> HRESULT;

/// 既定のデバイスで鳴らす XAudio2 の出力を組み立てる。
///
/// `attach` と、作った出力と、これ自身の後片付けは、1 つのスレッドで行う（COM の初期化がスレッドごとのため）。
pub(crate) struct XaFactory {
    clock: fn() -> i64,
    com: Option<Arc<ComGuard>>,
}

impl XaFactory {
    pub(crate) fn new(clock: fn() -> i64) -> Self {
        Self { clock, com: None }
    }

    fn assemble(&mut self, events: OutputEventSender) -> Result<XaOutput> {
        if self.com.is_none() {
            self.com = ComGuard::enter()?;
        }
        XaOutput::new(self.com.clone(), self.clock, events)
    }
}

impl OutputFactory for XaFactory {
    fn attach(
        &mut self,
        events: OutputEventSender,
        _now: i64,
    ) -> (std::result::Result<Box<dyn Output>, OutputError>, i64) {
        let output = self.assemble(events);
        (
            output.map(|output| Box::new(output) as Box<dyn Output>),
            (self.clock)(),
        )
    }
}

/// スレッドを COM に入れたことの印。最後の持ち主が手放すと、COM から出る。
struct ComGuard(ThreadId);

impl ComGuard {
    /// 別の形（STA）で入っているスレッドは、そのまま使えて、こちらが出てもいけないので `None`。
    fn enter() -> Result<Option<Arc<Self>>> {
        // SAFETY: 第 1 引数は null と決まっている。成功した分は `drop` が 1 回だけ戻す。
        match unsafe { CoInitializeEx(null_mut(), COINIT_MULTITHREADED as u32) } {
            RPC_E_CHANGED_MODE => Ok(None),
            result => result
                .ok()
                .map(|()| Some(Arc::new(Self(thread::current().id())))),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 != thread::current().id() {
            tracing::error!("[output] COM was entered on another thread and stays initialized");
            return;
        }
        // SAFETY: `enter` がこのスレッドで成功した 1 回分を戻す。XAudio2 の物は持ち主の `XaOutput` が
        // この印より先に壊すので、もう残っていない。
        unsafe { CoUninitialize() };
    }
}

/// サブミックスかマスターの voice。手放すと壊す。
struct MixVoice<V: Deref<Target = IXAudio2Voice>>(V);

impl<V: Deref<Target = IXAudio2Voice>> MixVoice<V> {
    fn set_gain(&self, gain: f32, operation_set: u32) -> Result<()> {
        // SAFETY: `self.0` は壊す前の voice。
        unsafe { self.0.SetVolume(gain, operation_set) }.ok()
    }

    /// `channels` はこの voice のチャンネル数で、`matrix` の並びは `VoiceSpec::matrix` と同じ。
    ///
    /// # Safety
    ///
    /// `target` は、まだ壊していない voice であること。
    unsafe fn set_matrix(
        &self,
        target: &IXAudio2Voice,
        channels: u32,
        matrix: &[f32],
        operation_set: u32,
    ) -> Result<()> {
        let outputs = matrix.len() as u32 / channels;
        // SAFETY: `self.0` は壊す前の voice で、`target` は呼び手が守る。XAudio2 が呼び出しの中で写す
        // `channels * outputs` 個は、`matrix` の長さを超えない。
        unsafe {
            self.0
                .SetOutputMatrix(target, channels, outputs, matrix.as_ptr(), operation_set)
        }
        .ok()
    }
}

impl<V: Deref<Target = IXAudio2Voice>> Drop for MixVoice<V> {
    fn drop(&mut self) {
        // SAFETY: `self.0` は壊す前の voice で、壊すのはここの 1 回だけ。コールバックの中からは呼ばれない。
        unsafe { self.0.DestroyVoice() };
    }
}

/// マスターへ送る、加工なしのサブミックスを作る。`stage` の小さい voice から先に処理される。
fn submix(
    engine: &IXAudio2,
    channels: u32,
    rate: u32,
    stage: u32,
) -> Result<MixVoice<IXAudio2SubmixVoice>> {
    let mut voice = None;
    // SAFETY: `voice` は書き込める。送り先を省くと、マスターへつながる。
    unsafe { engine.CreateSubmixVoice(&mut voice, channels, rate, 0, stage, None, None) }.ok()?;
    Ok(MixVoice(voice.ok_or(E_POINTER)?))
}

/// 切った状態のリミッターを入れた、マスターの加工の部品と、異常な値を捨てた印。
fn master_unit(clock: fn() -> i64) -> (IUnknown, Arc<AtomicBool>) {
    let abnormal = Arc::new(AtomicBool::new(false));
    let (unit, _) = Effect::create(Limiter::new(false), clock, Arc::clone(&abnormal));
    (unit, abnormal)
}

/// XAudio2 の出力。`voices` から下の欄は、壊す順に並べてある。
struct XaOutput {
    format: OutputFormat,
    clock: fn() -> i64,
    events: OutputEventSender,
    /// `commit` を待つ操作に付ける番号。
    operation_set: u32,
    /// 音の加工に渡す、出力の周波数。加工を 1 度でも用意できなければ `None` にし、この出力の間は加工なしで作る。
    effect_rate: Option<f32>,
    voices: BTreeMap<VoiceId, SourceVoice>,
    /// `Bus` の順。
    buses: [MixVoice<IXAudio2SubmixVoice>; 4],
    /// `Bus` の順。響きを頼まれた系統にだけ在る。
    reverbs: [Option<ReverbPath>; 4],
    master: MixVoice<IXAudio2MasteringVoice>,
    /// マスターに挿したリミッターが異常な値を捨てた印。挿せなかった出力では `None`。
    limiter: Option<Arc<AtomicBool>>,
    engine: IXAudio2,
    callback: Arc<EngineCallback>,
    library: Library,
    _com: Option<Arc<ComGuard>>,
}

impl XaOutput {
    fn new(
        com: Option<Arc<ComGuard>>,
        clock: fn() -> i64,
        events: OutputEventSender,
    ) -> Result<Self> {
        // 途中で失敗したときも、作った物は宣言の逆の順（完成した後と同じ順）で壊れる。
        let library = Library::open("xaudio2_9.dll")?;
        // SAFETY: 型は SDK の `xaudio2.h` の宣言と同じ。`library` は、これで作る `engine` より後に手放す。
        let create: CreateXAudio2 = unsafe { library.get(c"XAudio2CreateWithVersionInfo") }?;
        let callback = EngineCallback::new(clock, Arc::clone(&events));
        let mut engine = None;
        // SAFETY: `engine` は書き込める。
        unsafe {
            create(
                &mut engine,
                0,
                XAUDIO2_USE_DEFAULT_PROCESSOR as u32,
                SDK_VERSION,
            )
        }
        .ok()?;
        let engine = engine.ok_or(E_POINTER)?;

        let mut master = None;
        // SAFETY: `master` は書き込める。デバイスの ID と効果の列は省ける。
        unsafe {
            engine.CreateMasteringVoice(
                &mut master,
                0,
                0,
                0,
                PCWSTR::null(),
                None,
                AudioCategory_GameEffects,
            )
        }
        .ok()?;
        let master = MixVoice(master.ok_or(E_POINTER)?);

        let mut details = XAUDIO2_VOICE_DETAILS::default();
        let mut mask = 0;
        let (mut numerator, mut denominator) = (0, 1);
        let extension: IXAudio2Extension = engine.cast()?;
        // SAFETY: `master` と `extension` は生きていて、渡す先はどれも書き込めるローカル。
        unsafe {
            master.0.GetVoiceDetails(&mut details);
            master.0.GetChannelMask(&mut mask).ok()?;
            extension.GetProcessingQuantum(&mut numerator, &mut denominator);
        }

        let (unit, abnormal) = master_unit(clock);
        // SAFETY: `master` は作ったばかりで、まだ壊していない。
        let limiter = match unsafe { insert(&master.0, unit, details.InputChannels) } {
            Ok(()) => Some(abnormal),
            Err(error) => {
                omit_effect(&events, EffectKind::Master, &error, false);
                None
            }
        };

        let bus = || submix(&engine, details.InputChannels, details.InputSampleRate, 0);
        let buses = [bus()?, bus()?, bus()?, bus()?];

        // SAFETY: `callback` は、`engine` を手放すまで生きている。
        unsafe { engine.RegisterForCallbacks(&callback.interface()) }.ok()?;
        Ok(Self {
            format: OutputFormat {
                channels: ChannelLayout {
                    count: details.InputChannels as u16,
                    mask: (mask != 0).then_some(mask),
                },
                quantum: 10_000_000 * i64::from(numerator) / i64::from(denominator.max(1)),
            },
            clock,
            events,
            operation_set: 1,
            effect_rate: Some(details.InputSampleRate as f32),
            voices: BTreeMap::new(),
            buses,
            reverbs: Default::default(),
            master,
            limiter,
            engine,
            callback,
            library,
            _com: com,
        })
    }

    fn voice(&self, voice: VoiceId) -> Result<&SourceVoice> {
        self.voices
            .get(&voice)
            .ok_or_else(|| Error::new(E_INVALIDARG, "unknown voice"))
    }

    /// 戻り値で伝えられない失敗を、エンジンへ知らせる。
    fn report(&self, result: Result<()>, operation: &'static str) {
        let Err(error) = result else { return };
        let hresult = error.code();
        // 目立つ記録は、これを受けて無音の続行に入るエンジンが、1 行だけ出す。喪失の合図と重なっても増えない。
        tracing::debug!(?hresult, %error, "[output] failed to {operation}");
        (self.events)(OutputEvent::Failed {
            code: hresult.0,
            operation,
        });
    }
}

/// 加工に失敗し、それを省いて（`kept` なら前の値のまま）続けることを、エンジンへ知らせる。
fn omit_effect(events: &OutputEventSender, effect: EffectKind, error: &Error, kept: bool) {
    let hresult = error.code();
    tracing::debug!(?effect, ?hresult, %error, "[output] failed to apply an effect");
    events(OutputEvent::EffectOmitted {
        effect,
        code: hresult.0,
        kept,
    });
}

/// 次の操作の組の番号。0 は「すぐに効かせる」、`u32::MAX` は使えない番号なので飛ばす。
fn next_operation_set(operation_set: u32) -> u32 {
    operation_set % (u32::MAX - 1) + 1
}

impl Output for XaOutput {
    fn format(&self) -> OutputFormat {
        self.format
    }

    fn create_voice(&mut self, spec: &VoiceSpec) -> Result<VoiceId> {
        let id = VoiceId::next();
        let bus = &self.buses[spec.bus as usize].0;
        let create = |effect_rate| {
            let events = Arc::clone(&self.events);
            // SAFETY: `bus` は `engine` が作り、`XaOutput` を手放すまで壊さない。voice は `voices` に入り、
            // 欄の順でどちらよりも先に壊れる。
            unsafe {
                SourceVoice::new(&self.engine, bus, id, spec, self.clock, events, effect_rate)
            }
        };
        let voice = match create(self.effect_rate) {
            Err(error) if self.effect_rate.is_some() => {
                let voice = create(None)?;
                self.effect_rate = None;
                omit_effect(&self.events, EffectKind::Sound, &error, false);
                voice
            }
            created => created?,
        };
        self.voices.insert(id, voice);
        Ok(id)
    }

    fn submit(&mut self, voice: VoiceId, block: Arc<Block>, skip_frames: u32) -> Result<()> {
        self.voices
            .get_mut(&voice)
            .ok_or_else(|| Error::new(E_INVALIDARG, "unknown voice"))?
            .submit(block, skip_frames)
    }

    fn start(&mut self, voice: VoiceId) -> Result<()> {
        // 組に入れると、失敗が `commit` で起きて、呼び手に返せない。`stop` も同じ。
        self.voice(voice)?.start(XAUDIO2_COMMIT_NOW as u32)
    }

    fn stop(&mut self, voice: VoiceId) -> Result<()> {
        self.voice(voice)?.stop(XAUDIO2_COMMIT_NOW as u32)
    }

    fn frames_played(&self, voice: VoiceId) -> u64 {
        self.voices
            .get(&voice)
            .map_or(0, SourceVoice::frames_played)
    }

    fn block_done(&mut self, voice: VoiceId, seq: u64) {
        if let Some(voice) = self.voices.get_mut(&voice) {
            // SAFETY: `Output::block_done` は、エンジンがこのブロックの終わりの合図を処理した後にだけ呼ばれる約束。
            unsafe { voice.block_done(seq) };
        }
    }

    fn set_voice_gain(&mut self, voice: VoiceId, gain: f32) {
        if let Some(voice) = self.voices.get(&voice) {
            let result = voice.set_gain(gain, self.operation_set);
            self.report(result, "set the gain of a voice");
        }
    }

    fn set_voice_matrix(&mut self, voice: VoiceId, matrix: &[f32]) {
        if let Some(voice) = self.voices.get(&voice) {
            let result = voice.set_matrix(matrix, self.operation_set);
            self.report(result, "set the matrix of a voice");
        }
    }

    fn set_voice_ratio(&mut self, voice: VoiceId, ratio: f32) {
        if let Some(voice) = self.voices.get(&voice) {
            let result = voice.set_ratio(ratio, self.operation_set);
            self.report(result, "set the ratio of a voice");
        }
    }

    fn set_voice_effects(&mut self, voice: VoiceId, effects: &VoiceEffects) {
        if let Some(voice) = self.voices.get_mut(&voice)
            && let Err(error) = voice.set_effects(effects, self.operation_set)
        {
            omit_effect(&self.events, EffectKind::Sound, &error, true);
        }
    }

    fn loudness(&self, voice: VoiceId) -> Option<Loudness> {
        self.voices.get(&voice)?.loudness()
    }

    fn destroy_voice(&mut self, voice: VoiceId) {
        self.voices.remove(&voice);
    }

    fn set_bus_gain(&mut self, bus: Bus, gain: f32) {
        let result = self.buses[bus as usize].set_gain(gain, self.operation_set);
        self.report(result, "set the gain of a bus");
    }

    fn set_master_gain(&mut self, gain: f32) {
        let result = self.master.set_gain(gain, self.operation_set);
        self.report(result, "set the gain of the master");
    }

    fn set_bus_reverb(&mut self, bus: Bus, preset: Option<ReverbPreset>) -> Result<()> {
        let path = &mut self.reverbs[bus as usize];
        let bus = &self.buses[bus as usize];
        match (preset, &path) {
            (Some(preset), Some(path)) => path.replace(&self.library, preset)?,
            (Some(preset), None) => {
                // SAFETY: `bus` と `master` は `engine` が作り、欄の順で、道は `master` と `library` より先に壊れる。
                let made = unsafe {
                    ReverbPath::attach(&self.engine, &self.library, bus, &self.master.0, preset)
                };
                *path = Some(made?);
            }
            (None, Some(_)) => {
                // SAFETY: `bus` と `master` は壊す前の voice。
                unsafe { detach(bus, &self.master.0) }?;
                *path = None;
            }
            (None, None) => {}
        }
        Ok(())
    }

    fn set_bus_mix(&mut self, bus: Bus, dry: f32, wet: f32) {
        let master = &self.master.0;
        let channels = u32::from(self.format.channels.count);
        let outputs = channels as usize;
        let mut matrix = vec![0.0; outputs * outputs];
        matrix
            .iter_mut()
            .step_by(outputs + 1)
            .for_each(|x| *x = dry);
        // SAFETY: `master` は壊す前の voice。
        let result = unsafe {
            self.buses[bus as usize].set_matrix(master, channels, &matrix, self.operation_set)
        };
        self.report(result, "set the dry level of a bus");
        if let Some(path) = &self.reverbs[bus as usize] {
            // SAFETY: `master` は、道を作ったときのマスターで、壊す前の voice。
            let result = unsafe { path.set_wet(master, channels, wet, self.operation_set) };
            self.report(result, "set the wet level of a bus");
        }
    }

    fn set_limiter(&mut self, on: bool) {
        if self.limiter.is_none() {
            return;
        }
        // SAFETY: `master` は壊す前の voice で、`limiter` が在れば、`new` が `Effect<Limiter>` を 1 つだけ挿した。
        let result = unsafe {
            Effect::<Limiter>::set_params(&self.master.0, &u32::from(on), self.operation_set)
        };
        if let Err(error) = result {
            omit_effect(&self.events, EffectKind::Master, &error, true);
        }
    }

    fn commit(&mut self) {
        // SAFETY: `engine` は `self` が持っている。
        let result = unsafe { self.engine.CommitChanges(self.operation_set) }.ok();
        self.report(result, "commit the changes");
        self.operation_set = next_operation_set(self.operation_set);
    }

    fn request_ticks(&mut self, on: bool) {
        self.callback.ticks.store(on, Ordering::Relaxed);
    }

    fn suspend(&mut self) {
        // SAFETY: `engine` は `self` が持っている。
        unsafe { self.engine.StopEngine() };
    }

    fn resume(&mut self) -> Result<()> {
        // SAFETY: `engine` は `self` が持っている。
        unsafe { self.engine.StartEngine() }.ok()
    }

    fn advance(&mut self, _now: i64, events: &mut Vec<OutputEvent>) {
        let reset = self.voices.iter().filter(|(_, voice)| voice.take_reset());
        events.extend(reset.map(|(&id, _)| OutputEvent::EffectReset { voice: Some(id) }));
        if let Some(abnormal) = &self.limiter
            && abnormal.swap(false, Ordering::Relaxed)
        {
            events.push(OutputEvent::EffectReset { voice: None });
        }
    }

    fn next_deadline(&self) -> Option<i64> {
        None
    }
}
