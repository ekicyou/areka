//! 音 1 つの持ち物と、鳴らし始めからブロックの終わりまで。

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use super::core::Core;
use super::finish::Taper;
use super::gain::{Ramp, Written, voice_gain};
use super::limits::MAX_OPEN_SOUNDS;
use super::routing::output_matrix;
use crate::output::{Output, OutputError, OutputFormat, VoiceId, VoiceSpec};
use crate::reader::SourceInfo;
use crate::stream::{Block, OpenRequest, ReaderLink};
use crate::types::{Bus, EndReason, Error, Fade, FailureKind, Notice, PlayRequest, SoundId};

/// 先に作っておくブロックの数（約 400 ミリ秒）。
const PREFETCH_BLOCKS: u32 = 8;

/// 開いている音 1 つの持ち物。
pub(super) struct SoundEntry {
    pub(super) bus: Bus,
    pub(super) path: PathBuf,
    /// 鳴らす命令（一時停止で始めた音は、最初の再開）を処理した時刻。
    pub(super) requested_at: i64,
    pub(super) volume: Ramp,
    /// `volume` の動きが終わったら止める。
    pub(super) stop_at_end: bool,
    /// voice に書いた大きさ。voice が無い間は意味を持たない。
    pub(super) written: Written,
    pub(super) rate: f32,
    pub(super) balance: f32,
    pub(super) paused: bool,
    /// 一時停止を頼まれて、voice を止める前に絞っている。
    pub(super) taper: Option<Taper>,
    /// voice を始めたことがある。
    pub(super) started: bool,
    pub(super) link: Box<dyn ReaderLink>,
    /// ファイルを開くまでは `None`。ブロックは、開いた後にだけ届く。
    pub(super) source: Option<SourceInfo>,
    /// 最初のブロックが届くまで（読み込み中）は `None`。
    pub(super) voice: Option<VoiceId>,
    /// voice に入れて、まだ終わりの合図を受けていないブロック。
    pub(super) queue: VecDeque<Arc<Block>>,
    /// 音が途切れたことを記録した。
    pub(super) underrun_logged: bool,
}

impl SoundEntry {
    fn new(request: PlayRequest, link: Box<dyn ReaderLink>, requested_at: i64) -> Self {
        Self {
            bus: request.bus,
            path: request.path,
            requested_at,
            volume: match request.fade_in {
                Some(fade) => Ramp {
                    from: 0.0,
                    to: request.volume,
                    start: fade.at,
                    duration: fade.duration,
                },
                None => Ramp::fixed(request.volume),
            },
            stop_at_end: false,
            written: Written::new(0.0),
            rate: request.rate,
            balance: request.balance,
            paused: request.paused,
            taper: None,
            started: false,
            link,
            source: None,
            voice: None,
            queue: VecDeque::new(),
            underrun_logged: false,
        }
    }

    /// 動いている voice。一時停止を頼まれた音も、絞り終えるまでは動いている。
    pub(super) fn playing(&self) -> Option<VoiceId> {
        self.voice.filter(|_| !self.paused || self.taper.is_some())
    }

    pub(super) fn pause(&mut self) {
        // もう絞っているなら、始めからやり直さない。
        if !self.paused {
            self.taper = self.playing().map(|_| Taper::default());
            self.paused = true;
        }
    }

    pub(super) fn fade(&mut self, fade: Fade, now: i64) {
        self.volume = self
            .volume
            .fade_to(fade.target, fade.at, fade.duration, now);
        self.stop_at_end = fade.stop_at_end;
    }

    /// 絞らずに始める大きさ。書いた値は次の区切りで効くので、その時刻の値にする。
    fn first_gain(&self, format: &OutputFormat, now: i64) -> f32 {
        voice_gain(self.volume.value(now + format.quantum), false)
    }

    /// 今の値で voice を作るときの値。
    fn voice_spec(&self, source: &SourceInfo, format: &OutputFormat, now: i64) -> VoiceSpec {
        VoiceSpec {
            bus: self.bus,
            sample_rate: source.sample_rate,
            channels: source.channels.count,
            gain: self.first_gain(format, now),
            matrix: output_matrix(&source.channels, format, self.balance),
            ratio: self.rate / 100.0,
        }
    }

    fn submit(
        &mut self,
        voice: VoiceId,
        block: Arc<Block>,
        output: &mut dyn Output,
    ) -> Result<(), OutputError> {
        output.submit(voice, Arc::clone(&block), 0)?;
        self.queue.push_back(block);
        Ok(())
    }

    /// 最初のブロックで voice を作り、一時停止でなければ始める。
    fn begin(
        &mut self,
        id: SoundId,
        block: Arc<Block>,
        output: &mut dyn Output,
        now: i64,
    ) -> Result<(), OutputError> {
        let Some(source) = &self.source else {
            tracing::error!(
                sound = id.0,
                path = %self.path.display(),
                "[mixer] a block arrived before the audio was opened"
            );
            return Ok(());
        };
        let spec = self.voice_spec(source, &output.format(), now);
        let voice = output.create_voice(&spec)?;
        self.voice = Some(voice);
        self.written = Written::new(spec.gain);
        self.submit(voice, block, output)?;
        if !self.paused {
            self.start(id, voice, output, now)?;
        }
        Ok(())
    }

    fn start(
        &mut self,
        id: SoundId,
        voice: VoiceId,
        output: &mut dyn Output,
        now: i64,
    ) -> Result<(), OutputError> {
        output.start(voice)?;
        if !std::mem::replace(&mut self.started, true) {
            tracing::debug!(
                sound = id.0,
                path = %self.path.display(),
                elapsed_ms = (now - self.requested_at) as f64 / 10_000.0,
                "[mixer] started a sound"
            );
        }
        Ok(())
    }

    /// 割り振りの行列を出力へ書く。効かせるのは呼び手。
    fn apply_routing(&self, voice: VoiceId, output: &mut dyn Output) {
        if let Some(source) = &self.source {
            let matrix = output_matrix(&source.channels, &output.format(), self.balance);
            output.set_voice_matrix(voice, &matrix);
        }
    }

    /// 入れてあるブロックが無くなって音が途切れたことを、1 回だけ記録する。
    fn log_underrun(&mut self, id: SoundId) {
        if !std::mem::replace(&mut self.underrun_logged, true) {
            tracing::warn!(
                sound = id.0,
                path = %self.path.display(),
                "[mixer] the audio could not be read in time and was interrupted"
            );
        }
    }
}

impl Core {
    pub(super) fn play(&mut self, id: SoundId, request: PlayRequest) {
        if self.sounds.len() >= MAX_OPEN_SOUNDS {
            let message = format!("{MAX_OPEN_SOUNDS} sounds are already open");
            self.refuse(id, &request.path, FailureKind::Limit, message);
            return;
        }
        let open = OpenRequest {
            path: request.path.clone(),
            start: request.start,
            looping: request.looping,
        };
        match self
            .readers
            .spawn(id, open, Arc::clone(&self.reader_events))
        {
            Ok(link) => {
                link.credit(PREFETCH_BLOCKS);
                self.sounds
                    .insert(id, SoundEntry::new(request, link, self.now));
                self.ensure_output();
            }
            Err(error) => {
                let message = format!("could not start the reader thread: {error}");
                self.refuse(id, &request.path, FailureKind::Open, message);
            }
        }
    }

    /// 止めた所から続ける。まだ鳴らしていない音は、本来の大きさで始める。
    pub(super) fn resume(&mut self, id: SoundId) -> Result<(), Error> {
        if !self.sound_mut(id)?.paused {
            return Ok(());
        }
        // voice を始めるとすぐに鳴るので、系統とマスターの大きさは、その前に効かせておく。
        self.write_idle_levels();
        let (Some(sound), Some(output)) = (self.sounds.get_mut(&id), &mut self.output) else {
            return Ok(());
        };
        sound.paused = false;
        if !sound.started {
            sound.requested_at = self.now;
        }
        let tapering = sound.taper.take().is_some();
        let Some(voice) = sound.voice else {
            return Ok(());
        };
        if sound.queue.is_empty() {
            sound.log_underrun(id);
        }
        if tapering {
            return Ok(());
        }
        let gain = if sound.started {
            0.0
        } else {
            sound.first_gain(&output.format(), self.now)
        };
        output.set_voice_gain(voice, gain);
        sound.written = Written::new(gain);
        output.commit();
        self.uncommitted = false;
        if let Err(error) = sound.start(id, voice, &mut **output, self.now) {
            self.output_failed(id, &error);
        }
        Ok(())
    }

    pub(super) fn set_rate(&mut self, id: SoundId, rate: f32) -> Result<(), Error> {
        let sound = self.sound_mut(id)?;
        sound.rate = rate;
        if let (Some(voice), Some(output)) = (sound.voice, &mut self.output) {
            output.set_voice_ratio(voice, rate / 100.0);
            self.uncommitted = true;
        }
        Ok(())
    }

    pub(super) fn set_balance(&mut self, id: SoundId, balance: f32) -> Result<(), Error> {
        self.sound_mut(id)?.balance = balance;
        if let (Some(sound), Some(output)) = (self.sounds.get(&id), &mut self.output)
            && let Some(voice) = sound.voice
        {
            sound.apply_routing(voice, &mut **output);
            self.uncommitted = true;
        }
        Ok(())
    }

    pub(super) fn receive_block(&mut self, id: SoundId, block: Arc<Block>) {
        // voice を始めるとすぐに鳴るので、系統とマスターの大きさは、その前に効かせておく。
        self.write_idle_levels();
        self.commit();
        let (Some(sound), Some(output)) = (self.sounds.get_mut(&id), &mut self.output) else {
            return;
        };
        // 中身の無い音声。出力は空のブロックを断る。
        if block.frames == 0 && block.last {
            self.finish(id, self.now, EndReason::Completed);
            return;
        }
        let result = match sound.voice {
            Some(voice) => sound.submit(voice, block, &mut **output),
            None => sound.begin(id, block, &mut **output, self.now),
        };
        if let Err(error) = result {
            self.output_failed(id, &error);
        }
    }

    /// voice の持ち主。壊した voice には居ない。
    pub(super) fn owner(&self, voice: VoiceId) -> Option<SoundId> {
        self.sounds
            .iter()
            .find(|(_, sound)| sound.voice == Some(voice))
            .map(|(&id, _)| id)
    }

    pub(super) fn block_ended(&mut self, voice: VoiceId, seq: u64, time: i64) {
        let Some(id) = self.owner(voice) else {
            // 絞っている voice は、音が終わった後もブロックを鳴らす。
            if let Some(output) = &mut self.output
                && self.tapering.iter().any(|tapering| tapering.voice == voice)
            {
                output.block_done(voice, seq);
            }
            return;
        };
        let (Some(sound), Some(output)) = (self.sounds.get_mut(&id), &mut self.output) else {
            return;
        };
        let Some(block) = sound.queue.pop_front() else {
            return;
        };
        debug_assert_eq!(block.seq, seq, "blocks end in the order of submission");
        output.block_done(voice, seq);
        sound.link.credit(1);
        if block.wraps {
            self.notices.push(Notice::Looped { id, time });
        }
        if block.last {
            self.finish(id, time, EndReason::Completed);
        } else if sound.queue.is_empty() && !sound.paused {
            sound.log_underrun(id);
        }
    }
}
