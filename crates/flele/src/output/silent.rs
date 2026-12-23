//! 時計で進む出力（デバイスを使わない）。

#[cfg(test)]
#[path = "silent_tests.rs"]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;

use windows_core::HRESULT;

use super::{Output, OutputError, OutputEvent, OutputFormat, VoiceId, VoiceSpec};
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
pub(crate) struct SilentOutput {
    /// 区切りの刻みの起点。
    origin: i64,
    now: i64,
    ticks: bool,
    suspended: bool,
    voices: BTreeMap<VoiceId, Voice>,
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
}

impl Voice {
    fn advance(&mut self, voice: VoiceId, from: i64, to: i64, due: &mut Vec<(i64, OutputEvent)>) {
        let reached = self.position + self.step * (to - from) as u128;
        while let Some(time) = self.next_end(from).filter(|&time| time <= to)
            && let Some((seq, _)) = self.blocks.pop_front()
        {
            due.push((time, OutputEvent::BlockEnded { voice, seq, time }));
        }
        if self.playing {
            self.position = reached.min(self.submitted);
        }
    }

    /// 先頭のブロックを鳴らし終える時刻。`now` は `position` の時刻。
    ///
    /// 端数は切り上げる。切り捨てると、この時刻に鳴らし終えた数がブロックの終わりに届かない。
    fn next_end(&self, now: i64) -> Option<i64> {
        let &(_, end) = self.blocks.front().filter(|_| self.playing)?;
        let ticks = (end - self.position).div_ceil(self.step);
        Some(now.saturating_add(i64::try_from(ticks).unwrap_or(i64::MAX)))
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
        OutputFormat {
            channels: ChannelLayout {
                count: 2,
                mask: None,
            },
            quantum: QUANTUM,
        }
    }

    fn create_voice(&mut self, spec: &VoiceSpec) -> Result<VoiceId, OutputError> {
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
            },
        );
        #[cfg(test)]
        self.record(Op::CreateVoice {
            voice,
            spec: spec.clone(),
        });
        Ok(voice)
    }

    fn submit(
        &mut self,
        voice: VoiceId,
        block: Arc<Block>,
        skip_frames: u32,
    ) -> Result<(), OutputError> {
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
        self.voice_mut(voice)?.playing = true;
        #[cfg(test)]
        self.record(Op::Start(voice));
        Ok(())
    }

    fn stop(&mut self, voice: VoiceId) -> Result<(), OutputError> {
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

    fn destroy_voice(&mut self, voice: VoiceId) {
        self.voices.remove(&voice);
        #[cfg(test)]
        {
            self.probe.lock().unwrap().forget(voice);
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
        if self.probe.lock().unwrap().resume_fails {
            return Err(OutputError::new(E_INVALIDARG, "could not resume"));
        }
        self.suspended = false;
        #[cfg(test)]
        self.record(Op::Resume);
        Ok(())
    }

    fn advance(&mut self, now: i64, events: &mut Vec<OutputEvent>) {
        let from = self.now;
        let now = now.max(from);
        self.now = now;
        if self.suspended {
            return;
        }
        let mut due = Vec::new();
        for (&id, voice) in &mut self.voices {
            voice.advance(id, from, now, &mut due);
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
    /// `resume` を失敗させる。
    pub resume_fails: bool,
    held: Vec<OutputEvent>,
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
    DestroyVoice(VoiceId),
    SetBusGain {
        bus: Bus,
        gain: f32,
    },
    SetMasterGain(f32),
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
