//! 時計で進む出力（デバイスを使わない）。

#[cfg(test)]
#[path = "silent_tests.rs"]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;

use windows_core::HRESULT;

#[cfg(test)]
use super::EffectKind;
use super::{Output, OutputError, OutputEvent, OutputFormat, VoiceId, VoiceSpec};
use crate::dsp::sound_chain::VoiceEffects;
use crate::effects::{Loudness, ReverbPreset};
use crate::reader::ChannelLayout;
use crate::stream::Block;
use crate::types::Bus;

const QUANTUM: i64 = 100_000;
const E_INVALIDARG: HRESULT = HRESULT(0x8007_0057_u32 as i32);

/// 速度比 1.0。2 の冪なので、0.0078 以上の `f32` の比を誤差なしで表せる。
const RATIO_ONE: u128 = 1 << 30;
/// 1 フレーム。100ns あたりに進む量が整数（周波数 × 速度比）になる刻み。
const FRAME: u128 = 10_000_000 * RATIO_ONE;

/// 渡されたブロックを、時刻の計算だけで消化する出力。
///
/// 時刻を受けるのは `advance` だけで、ほかの操作は、最後に進めた時刻に効く。
/// 聞く人が居ないので、ブロックが届くのを待たない。動いている voice は、ブロックが無い間も進んだものとし、
/// 遅れて入ったブロックを、本来の時刻に鳴らし終えたものとして消化する。
pub(crate) struct SilentOutput {
    /// 区切りの刻みの起点。
    origin: i64,
    now: i64,
    ticks: bool,
    suspended: bool,
    voices: BTreeMap<VoiceId, Voice>,
    /// 音の加工を省いたことは、出力 1 つに 1 回だけ知らせる。
    #[cfg(test)]
    effect_omitted: bool,
    /// 次の `advance` で返す合図。
    #[cfg(test)]
    pending: Vec<OutputEvent>,
    #[cfg(test)]
    pub(crate) probe: Arc<Mutex<Probe>>,
}

struct Voice {
    sample_rate: u32,
    /// 100ns あたりに進む量（[`FRAME`] の刻み）。
    step: u128,
    playing: bool,
    /// 鳴らし終えた量。
    position: u128,
    /// 入れたブロックの全部を鳴らし終える量。
    submitted: u128,
    /// ブロックの通し番号と、それを鳴らし終える量。
    blocks: VecDeque<(u64, u128)>,
    /// 動いていたのにブロックが無くて進めなかった量。次に入るブロックで取り戻す。
    owed: u128,
}

impl SilentOutput {
    pub(crate) fn new(now: i64) -> Self {
        Self {
            origin: now,
            now,
            ticks: false,
            suspended: false,
            voices: BTreeMap::new(),
            #[cfg(test)]
            effect_omitted: false,
            #[cfg(test)]
            pending: Vec::new(),
            #[cfg(test)]
            probe: Arc::default(),
        }
    }

    fn voice_mut(&mut self, voice: VoiceId) -> Result<&mut Voice, OutputError> {
        self.voices
            .get_mut(&voice)
            .ok_or_else(|| OutputError::new(E_INVALIDARG, "unknown voice"))
    }

    /// `after` より後の、最初の区切りの時刻。
    fn next_tick(&self, after: i64) -> i64 {
        after + QUANTUM - (after - self.origin) % QUANTUM
    }

    #[cfg(test)]
    fn record(&self, op: Op) {
        self.probe.lock().unwrap().ops.push(op);
    }

    #[cfg(test)]
    fn check(&self, operation: Operation) -> Result<(), OutputError> {
        if self.probe.lock().unwrap().fault == Some(operation) {
            return Err(OutputError::new(DEVICE_INVALIDATED, "the device is gone"));
        }
        Ok(())
    }
}

impl Voice {
    /// `waits` なら、ブロックが無い間に進めなかった量を貯めない。
    fn advance(
        &mut self,
        voice: VoiceId,
        from: i64,
        to: i64,
        waits: bool,
        due: &mut Vec<(i64, OutputEvent)>,
    ) {
        if !self.playing {
            return;
        }
        while let Some(time) = self.next_end(from).filter(|&time| time <= to)
            && let Some((seq, _)) = self.blocks.pop_front()
        {
            due.push((time, OutputEvent::BlockEnded { voice, seq, time }));
        }
        let reached = self.position + self.owed + self.step * (to - from) as u128;
        self.position = reached.min(self.submitted);
        self.owed = if waits { 0 } else { reached - self.position };
    }

    /// 先頭のブロックを鳴らし終える時刻。`now` は `position` の時刻。貯めた量で足りるブロックは、
    /// `now` より前に鳴らし終えている。
    ///
    /// 端数は切り上げる。切り捨てると、この時刻に鳴らし終えた数がブロックの終わりに届かない。
    fn next_end(&self, now: i64) -> Option<i64> {
        let &(_, end) = self.blocks.front().filter(|_| self.playing)?;
        let ticks = |amount: u128| i64::try_from(amount).unwrap_or(i64::MAX);
        let reach = self.position + self.owed;
        Some(if end >= reach {
            now.saturating_add(ticks((end - reach).div_ceil(self.step)))
        } else {
            now.saturating_sub(ticks((reach - end) / self.step))
        })
    }
}

fn step(sample_rate: u32, ratio: f32) -> u128 {
    let ratio = (f64::from(ratio) * RATIO_ONE as f64).round() as u128;
    (u128::from(sample_rate) * ratio).max(1)
}

#[cfg_attr(
    not(test),
    expect(unused_variables, reason = "音量と割り振りは、テストの記録だけが使う")
)]
impl Output for SilentOutput {
    fn format(&self) -> OutputFormat {
        #[cfg(not(test))]
        let count = 2;
        #[cfg(test)]
        let count = self.probe.lock().unwrap().channels.unwrap_or(2);
        OutputFormat {
            channels: ChannelLayout { count, mask: None },
            quantum: QUANTUM,
        }
    }

    fn create_voice(&mut self, spec: &VoiceSpec) -> Result<VoiceId, OutputError> {
        #[cfg(test)]
        self.check(Operation::Create)?;
        let voice = VoiceId::next();
        self.voices.insert(
            voice,
            Voice {
                sample_rate: spec.sample_rate,
                step: step(spec.sample_rate, spec.ratio),
                playing: false,
                position: 0,
                submitted: 0,
                blocks: VecDeque::new(),
                owed: 0,
            },
        );
        #[cfg(test)]
        {
            self.record(Op::CreateVoice {
                voice,
                spec: spec.clone(),
            });
            if !self.effect_omitted && self.check(Operation::SoundEffect).is_err() {
                self.effect_omitted = true;
                self.pending.push(OutputEvent::EffectOmitted {
                    effect: EffectKind::Sound,
                    code: DEVICE_INVALIDATED.0,
                    kept: false,
                });
            }
        }
        Ok(voice)
    }

    fn submit(
        &mut self,
        voice: VoiceId,
        block: Arc<Block>,
        skip_frames: u32,
    ) -> Result<(), OutputError> {
        #[cfg(test)]
        self.check(Operation::Submit)?;
        let target = self.voice_mut(voice)?;
        if skip_frames >= block.frames {
            return Err(OutputError::new(E_INVALIDARG, "nothing to play"));
        }
        target.submitted += u128::from(block.frames - skip_frames) * FRAME;
        target.blocks.push_back((block.seq, target.submitted));
        #[cfg(test)]
        {
            self.record(Op::Submit {
                voice,
                seq: block.seq,
                skip_frames,
            });
            let channels = block.pcm.len() / block.frames as usize;
            let played = &block.pcm[skip_frames as usize * channels..];
            let mut probe = self.probe.lock().unwrap();
            probe.samples.entry(voice).or_default().extend(played);
        }
        Ok(())
    }

    fn start(&mut self, voice: VoiceId) -> Result<(), OutputError> {
        #[cfg(test)]
        self.check(Operation::Start)?;
        self.voice_mut(voice)?.playing = true;
        #[cfg(test)]
        self.record(Op::Start(voice));
        Ok(())
    }

    fn stop(&mut self, voice: VoiceId) -> Result<(), OutputError> {
        #[cfg(test)]
        self.check(Operation::Stop)?;
        self.voice_mut(voice)?.playing = false;
        #[cfg(test)]
        self.record(Op::Stop(voice));
        Ok(())
    }

    fn frames_played(&self, voice: VoiceId) -> u64 {
        self.voices
            .get(&voice)
            .map_or(0, |voice| (voice.position / FRAME) as u64)
    }

    fn block_done(&mut self, voice: VoiceId, seq: u64) {
        #[cfg(test)]
        self.record(Op::BlockDone { voice, seq });
    }

    fn set_voice_gain(&mut self, voice: VoiceId, gain: f32) {
        #[cfg(test)]
        self.record(Op::SetVoiceGain { voice, gain });
    }

    fn set_voice_matrix(&mut self, voice: VoiceId, matrix: &[f32]) {
        #[cfg(test)]
        self.record(Op::SetVoiceMatrix {
            voice,
            matrix: matrix.to_vec(),
        });
    }

    fn set_voice_ratio(&mut self, voice: VoiceId, ratio: f32) {
        if let Some(voice) = self.voices.get_mut(&voice) {
            voice.step = step(voice.sample_rate, ratio);
        }
        #[cfg(test)]
        self.record(Op::SetVoiceRatio { voice, ratio });
    }

    fn set_voice_effects(&mut self, voice: VoiceId, effects: &VoiceEffects) {
        #[cfg(test)]
        self.record(Op::SetVoiceEffects {
            voice,
            effects: effects.clone(),
        });
    }

    fn loudness(&self, voice: VoiceId) -> Option<Loudness> {
        #[cfg(test)]
        return self.probe.lock().unwrap().loudness.get(&voice).copied();
        #[cfg(not(test))]
        None
    }

    fn destroy_voice(&mut self, voice: VoiceId) {
        self.voices.remove(&voice);
        #[cfg(test)]
        {
            let mut probe = self.probe.lock().unwrap();
            probe.forget(voice);
            probe.loudness.remove(&voice);
            drop(probe);
            self.record(Op::DestroyVoice(voice));
        }
    }

    fn set_bus_gain(&mut self, bus: Bus, gain: f32) {
        #[cfg(test)]
        self.record(Op::SetBusGain { bus, gain });
    }

    fn set_master_gain(&mut self, gain: f32) {
        #[cfg(test)]
        self.record(Op::SetMasterGain(gain));
    }

    fn set_bus_reverb(
        &mut self,
        bus: Bus,
        preset: Option<ReverbPreset>,
    ) -> Result<(), OutputError> {
        #[cfg(test)]
        {
            self.check(Operation::BusReverb)?;
            self.record(Op::SetBusReverb { bus, preset });
        }
        Ok(())
    }

    fn set_bus_mix(&mut self, bus: Bus, dry: f32, wet: f32) {
        #[cfg(test)]
        self.record(Op::SetBusMix { bus, dry, wet });
    }

    fn set_limiter(&mut self, on: bool) {
        #[cfg(test)]
        self.record(Op::SetLimiter(on));
    }

    fn commit(&mut self) {
        #[cfg(test)]
        self.record(Op::Commit);
    }

    fn request_ticks(&mut self, on: bool) {
        self.ticks = on;
    }

    fn suspend(&mut self) {
        self.suspended = true;
        #[cfg(test)]
        self.record(Op::Suspend);
    }

    fn resume(&mut self) -> Result<(), OutputError> {
        #[cfg(test)]
        self.check(Operation::Resume)?;
        self.suspended = false;
        #[cfg(test)]
        self.record(Op::Resume);
        Ok(())
    }

    fn advance(&mut self, now: i64, events: &mut Vec<OutputEvent>) {
        #[cfg(test)]
        events.append(&mut self.pending);
        let from = self.now;
        let now = now.max(from);
        self.now = now;
        if self.suspended {
            return;
        }
        #[cfg(not(test))]
        let waits = false;
        #[cfg(test)]
        let waits = {
            let probe = self.probe.lock().unwrap();
            if probe.stalled {
                return;
            }
            probe.waits
        };
        let mut due = Vec::new();
        for (&id, voice) in &mut self.voices {
            voice.advance(id, from, now, waits, &mut due);
        }
        if self.ticks {
            let mut time = self.next_tick(from);
            while time <= now {
                due.push((time, OutputEvent::Tick { time }));
                time += QUANTUM;
            }
        }
        due.sort_by_key(|&(time, _)| time);
        let due = due.into_iter().map(|(_, event)| event);
        #[cfg(test)]
        let due = self.probe.lock().unwrap().delay(due.collect());
        events.extend(due);
    }

    fn next_deadline(&self) -> Option<i64> {
        if self.suspended {
            return None;
        }
        #[cfg(test)]
        if self.probe.lock().unwrap().stalled {
            return None;
        }
        let tick = self.ticks.then(|| self.next_tick(self.now));
        self.voices
            .values()
            .filter_map(|voice| voice.next_end(self.now))
            .chain(tick)
            .min()
    }
}

/// テストから見る、受けた操作の記録と切り替え。
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Probe {
    pub ops: Vec<Op>,
    /// voice ごとの、入れられたサンプルの列（飛ばした分は入らない）。
    pub samples: BTreeMap<VoiceId, Vec<f32>>,
    /// ブロックの終わりの合図を、voice ごとに 1 つ遅らせて返す。戻すと、次の `advance` が残りを返す。
    pub delay_ends: bool,
    /// この操作を失敗させる。
    pub fault: Option<Operation>,
    /// 時刻が進んでも、voice も合図も進めない（デバイスが黙って止まった）。
    pub stalled: bool,
    /// ブロックの無い voice は、次のブロックが入るまで進まない（本物のデバイスと同じ）。
    pub waits: bool,
    /// 出力のチャンネルの数（既定は 2）。
    pub channels: Option<u16>,
    /// `loudness` が返す、voice ごとの測った音量。
    pub loudness: BTreeMap<VoiceId, Loudness>,
    held: Vec<OutputEvent>,
}

/// `Probe::fault` で失敗させる操作の誤りの値（`AUDCLNT_E_DEVICE_INVALIDATED`）。
#[cfg(test)]
pub(crate) const DEVICE_INVALIDATED: HRESULT = HRESULT(0x8889_0004_u32 as i32);

/// 失敗させられる操作。
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Operation {
    Create,
    Submit,
    Start,
    Stop,
    Resume,
    BusReverb,
    /// 操作は失敗させず、音の加工を省いた合図を返させる。
    SoundEffect,
}

/// 出力が受けた操作。
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Op {
    CreateVoice {
        voice: VoiceId,
        spec: VoiceSpec,
    },
    Submit {
        voice: VoiceId,
        seq: u64,
        skip_frames: u32,
    },
    Start(VoiceId),
    Stop(VoiceId),
    BlockDone {
        voice: VoiceId,
        seq: u64,
    },
    SetVoiceGain {
        voice: VoiceId,
        gain: f32,
    },
    SetVoiceMatrix {
        voice: VoiceId,
        matrix: Vec<f32>,
    },
    SetVoiceRatio {
        voice: VoiceId,
        ratio: f32,
    },
    SetVoiceEffects {
        voice: VoiceId,
        effects: VoiceEffects,
    },
    DestroyVoice(VoiceId),
    SetBusGain {
        bus: Bus,
        gain: f32,
    },
    SetMasterGain(f32),
    SetBusReverb {
        bus: Bus,
        preset: Option<ReverbPreset>,
    },
    SetBusMix {
        bus: Bus,
        dry: f32,
        wet: f32,
    },
    SetLimiter(bool),
    Commit,
    Suspend,
    Resume,
    DestroyBus(Bus),
    DestroyMaster,
}

#[cfg(test)]
impl Probe {
    fn delay(&mut self, due: Vec<OutputEvent>) -> Vec<OutputEvent> {
        if !self.delay_ends {
            let mut released = std::mem::take(&mut self.held);
            released.extend(due);
            return released;
        }
        let mut released = Vec::new();
        for event in due {
            let OutputEvent::BlockEnded { voice, .. } = event else {
                released.push(event);
                continue;
            };
            released.extend(self.forget(voice));
            self.held.push(event);
        }
        released
    }

    fn forget(&mut self, target: VoiceId) -> Option<OutputEvent> {
        let index = self.held.iter().position(
            |event| matches!(event, OutputEvent::BlockEnded { voice, .. } if *voice == target),
        )?;
        Some(self.held.remove(index))
    }
}

#[cfg(test)]
impl Drop for SilentOutput {
    fn drop(&mut self) {
        for voice in std::mem::take(&mut self.voices).into_keys() {
            self.record(Op::DestroyVoice(voice));
        }
        for bus in [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient] {
            self.record(Op::DestroyBus(bus));
        }
        self.record(Op::DestroyMaster);
    }
}
