//! 音 1 つの持ち物と、鳴らし始めからブロックの終わりまで。

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use super::ReplySender;
use super::core::Core;
use super::effects::{Blend, voice_effects};
use super::finish::{Taper, Tapering};
use super::gain::{Ramp, Written, voice_gain};
use super::limits::MAX_OPEN_SOUNDS;
use super::routing::output_matrix;
use crate::effects::Effects;
use crate::output::{Output, OutputError, OutputFormat, VoiceId, VoiceSpec};
use crate::reader::SourceInfo;
use crate::status::{FadeStatus, SoundStatus};
use crate::stream::{Block, OpenRequest, ReaderLink};
use crate::types::{
    Bus, EndReason, Error, Fade, FailureKind, Looping, Notice, PlayRequest, Position, SeekTo,
    SoundId, time_to_frame,
};

/// 先に作っておくブロックの数（約 400 ミリ秒）。
const PREFETCH_BLOCKS: u32 = 8;

/// 音声のファイル。
pub(super) enum Source {
    /// まだ開いていない。頼まれた始まりとループを、そのまま持つ。
    Unopened {
        start: Position,
        looping: Looping,
    },
    Opened(SourceInfo),
}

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
    /// voice に書いた行列。voice が無い間は意味を持たない。
    pub(super) blend: Blend,
    pub(super) rate: f32,
    pub(super) balance: f32,
    pub(super) effects: Effects,
    pub(super) paused: bool,
    /// 一時停止を頼まれて、voice を止める前に絞っている。
    pub(super) taper: Option<Taper>,
    /// voice を始めたことがある。
    pub(super) started: bool,
    pub(super) link: Box<dyn ReaderLink>,
    /// ブロックは、開いた後にだけ届く。
    pub(super) source: Source,
    /// ループの区間（終わりの番号は含まない）。ファイルを開くまでは意味を持たない。
    pub(super) looping: Option<(u64, u64)>,
    /// 最初のブロックが届くまで（読み込み中）と、シークの先で前の voice の絞りとブロックを待つ間は `None`。
    pub(super) voice: Option<VoiceId>,
    /// voice に入れて、まだ終わりの合図を受けていないブロック。voice が無い間は、作ったら入れるブロック。
    pub(super) queue: VecDeque<Arc<Block>>,
    /// `queue` の先頭のブロックが始まったときの、voice が鳴らし終えたフレームの数。途中から入れたら負。
    /// voice が無い間は、voice を作って入れるときに飛ばす数の負の値か 0。
    head: i64,
    /// `queue` が空のときの位置。ファイルを開くまでは意味を持たない。
    next_frame: u64,
    /// 今鳴らすブロックの世代。読み手が移れたシークの世代になる。
    generation: u32,
    /// 読み手の答えを待つシークの世代と返事の口。答えは、頼んだ順に届く。
    seeks: VecDeque<(u32, ReplySender<()>)>,
    /// ファイルを開く前に頼まれたシーク。
    unopened_seeks: Vec<(SeekTo, ReplySender<()>)>,
    /// 音が途切れたことを記録した。
    pub(super) underrun_logged: bool,
    /// 加工が初めの状態に戻ったことを記録した。
    pub(super) effect_reset_logged: bool,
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
            blend: Blend::new(Vec::new()),
            rate: request.rate,
            balance: request.balance,
            effects: request.effects,
            paused: request.paused,
            taper: None,
            started: false,
            link,
            source: Source::Unopened {
                start: request.start,
                looping: request.looping,
            },
            looping: None,
            voice: None,
            queue: VecDeque::new(),
            head: 0,
            next_frame: 0,
            generation: 0,
            seeks: VecDeque::new(),
            unopened_seeks: Vec::new(),
            underrun_logged: false,
            effect_reset_logged: false,
        }
    }

    /// 動いている voice。一時停止を頼まれた音も、絞り終えるまでは動いている。
    pub(super) fn playing(&self) -> Option<VoiceId> {
        self.voice.filter(|_| !self.paused || self.taper.is_some())
    }

    /// 最初のブロックを待っている。
    pub(super) fn is_loading(&self) -> bool {
        // シークで移る間も列は空で voice が無いので、世代で読み込み中と分ける。
        !self.started && self.generation == 0 && self.queue.is_empty()
    }

    /// 時刻 `now` の状態。
    pub(super) fn status(&self, id: SoundId, output: Option<&dyn Output>, now: i64) -> SoundStatus {
        let loading = self.is_loading();
        let (source, position, looping) = match &self.source {
            Source::Unopened { start, looping } => (None, *start, *looping),
            Source::Opened(source) => (
                (!loading).then_some(source),
                Position::Frame(self.position(output)),
                self.looping
                    .map_or(Looping::Off, |(start, end)| Looping::Range { start, end }),
            ),
        };
        let end = self.volume.end();
        SoundStatus {
            id,
            bus: self.bus,
            path: self.path.clone(),
            loading,
            paused: self.paused,
            sample_rate: source.map(|source| source.sample_rate),
            position,
            length: source.and_then(|source| source.length),
            volume: self.volume.value(now),
            rate: self.rate,
            balance: self.balance,
            effects: self.effects.clone(),
            looping,
            fade: (end > now).then_some(FadeStatus {
                target: self.volume.to,
                end,
                stop_at_end: self.stop_at_end,
            }),
        }
    }

    /// 答えの出ていないシークの返事の口を、全部取り出す。
    pub(super) fn take_seeks(&mut self) -> impl Iterator<Item = ReplySender<()>> + use<> {
        let asked = std::mem::take(&mut self.seeks).into_iter();
        let unopened = std::mem::take(&mut self.unopened_seeks).into_iter();
        asked
            .map(|(_, reply)| reply)
            .chain(unopened.map(|(_, reply)| reply))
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

    /// voice を始める大きさ。鳴らしたことのある音は、0 から上げる。
    fn first_gain(&self, format: &OutputFormat, now: i64) -> f32 {
        // 書いた値は次の区切りで効くので、その時刻の値にする。
        voice_gain(self.volume.value(now + format.quantum), self.started)
    }

    /// 次に鳴らすフレームの、列の中のブロックの番号と、その頭からの数。
    /// 列の全部を鳴らし終えていれば、番号は列の長さ。
    fn cursor(&self, output: Option<&dyn Output>) -> (usize, u32) {
        let played = output
            .zip(self.voice)
            .map_or(0, |(output, voice)| output.frames_played(voice));
        let mut rest = u64::try_from(played as i64 - self.head).unwrap_or(0);
        for (index, block) in self.queue.iter().enumerate() {
            let frames = u64::from(block.frames);
            if rest < frames {
                return (index, rest as u32);
            }
            rest -= frames;
        }
        (self.queue.len(), 0)
    }

    /// 今の位置（ファイルの上のサンプルの番号）。ループする音では、いつも区間の終わりより前。
    pub(super) fn position(&self, output: Option<&dyn Output>) -> u64 {
        let (index, offset) = self.cursor(output);
        match (self.queue.get(index), self.queue.back()) {
            (Some(block), _) => block.start_frame + u64::from(offset),
            (None, Some(last)) => self.after(last),
            (None, None) => self.next_frame,
        }
    }

    /// `block` の次に鳴らす位置。
    fn after(&self, block: &Block) -> u64 {
        match self.looping {
            Some((start, _)) if block.wraps => start,
            _ => block.start_frame + u64::from(block.frames),
        }
    }

    /// シークの行き先のサンプルの番号。
    fn seek_target(
        &self,
        to: SeekTo,
        source: &SourceInfo,
        output: Option<&dyn Output>,
    ) -> Result<u64, Error> {
        if !source.seekable {
            return Err(Error::NotSeekable);
        }
        let frames = |time| i128::from(time_to_frame(time, source.sample_rate));
        let frame = match to {
            SeekTo::Frame(frame) => frame.into(),
            SeekTo::Time(time) => frames(time),
            SeekTo::TimeDelta(delta) => i128::from(self.position(output)) + frames(delta),
        };
        let region_end = self.looping.map(|(_, end)| end);
        u64::try_from(frame)
            .ok()
            .filter(|frame| {
                [source.length, region_end]
                    .iter()
                    .flatten()
                    .all(|end| frame < end)
            })
            .ok_or(Error::OutOfRange)
    }

    /// voice を手放す。動いていれば、絞ってから壊す物として返し、動いていなければ、すぐに壊す。
    pub(super) fn retire_voice(
        &mut self,
        id: SoundId,
        output: &mut dyn Output,
    ) -> Option<Tapering> {
        let playing = self.playing().is_some();
        self.head = 0;
        let voice = self.voice.take()?;
        let taper = self.taper.take().unwrap_or_default();
        if !playing {
            output.destroy_voice(voice);
            return None;
        }
        let written = std::mem::replace(&mut self.written, Written::new(0.0));
        Some(Tapering {
            id,
            voice,
            bus: self.bus,
            written,
            taper,
        })
    }

    /// 割り振りの行列。voice を作るときと、後から書くときの両方が使う。
    fn matrix(&self, source: &SourceInfo, format: &OutputFormat) -> Vec<f32> {
        output_matrix(
            &source.channels,
            format,
            self.balance,
            self.effects.placement,
        )
    }

    /// 今の値で voice を作るときの値。
    fn voice_spec(&self, source: &SourceInfo, format: &OutputFormat, now: i64) -> VoiceSpec {
        VoiceSpec {
            bus: self.bus,
            sample_rate: source.sample_rate,
            channels: source.channels.count,
            gain: self.first_gain(format, now),
            matrix: self.matrix(source, format),
            ratio: self.rate / 100.0,
            effects: voice_effects(&self.effects),
        }
    }

    /// 今の値で voice を作り、列のブロックを今の位置から入れ、一時停止でなければ始める。
    fn build_voice(
        &mut self,
        id: SoundId,
        output: &mut dyn Output,
        now: i64,
    ) -> Result<(), OutputError> {
        let Source::Opened(source) = &self.source else {
            tracing::error!(
                sound = id.0,
                path = %self.path.display(),
                "[mixer] a block arrived before the audio was opened"
            );
            return Ok(());
        };
        let (_, mut skip) = self.cursor(None);
        let spec = self.voice_spec(source, &output.format(), now);
        let voice = output.create_voice(&spec)?;
        self.voice = Some(voice);
        self.written = Written::new(spec.gain);
        self.blend = Blend::new(spec.matrix);
        for block in &self.queue {
            output.submit(voice, Arc::clone(block), std::mem::take(&mut skip))?;
        }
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

    /// 今の値での割り振りの行列。ファイルを開くまでは `None`。
    pub(super) fn destination(&self, format: &OutputFormat) -> Option<Vec<f32>> {
        match &self.source {
            Source::Opened(source) => Some(self.matrix(source, format)),
            Source::Unopened { .. } => None,
        }
    }

    /// 割り振りの行列を、定位の移りを捨てて 1 回で出力へ書く。効かせるのは呼び手。
    pub(super) fn apply_routing(&mut self, voice: VoiceId, output: &mut dyn Output) {
        if let Some(matrix) = self.destination(&output.format()) {
            output.set_voice_matrix(voice, &matrix);
            self.blend.jump(matrix);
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
        let paused = request.paused;
        match self
            .readers
            .spawn(id, open, Arc::clone(&self.reader_events))
        {
            Ok(link) => {
                link.credit(PREFETCH_BLOCKS);
                self.sounds
                    .insert(id, SoundEntry::new(request, link, self.now));
                self.ensure_output();
                if !paused {
                    self.wake_output();
                }
            }
            Err(error) => {
                let message = format!("could not start the reader thread: {error}");
                self.refuse(id, &request.path, FailureKind::Open, message);
            }
        }
    }

    /// 止めた所から続ける。まだ鳴らしていない音は、本来の大きさで始める。
    pub(super) fn resume(&mut self, id: SoundId) -> Result<(), Error> {
        let sound = self.sound_mut(id)?;
        if !sound.paused {
            return Ok(());
        }
        // 鳴らしたことも voice も無い音は読み込み中で、鳴り始めるときに `begin` が上限を見る。
        let (bus, sounds_now) = (sound.bus, sound.started || sound.voice.is_some());
        if sounds_now && !self.make_room(bus) {
            let error = Error::Limit;
            tracing::warn!(
                sound = id.0,
                path = %self.sounds[&id].path.display(),
                %error,
                "[mixer] could not resume the sound"
            );
            return Err(error);
        }
        self.wake_output();
        // voice を始めるとすぐに鳴るので、系統とマスターの大きさは、その前に効かせておく。
        self.write_idle_levels(self.now);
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
        // 時計で進む出力は、ブロックを待たずに進むので、途切れない。
        if sound.queue.is_empty() && !self.silent {
            sound.log_underrun(id);
        }
        if tapering {
            return Ok(());
        }
        let gain = sound.first_gain(&output.format(), self.now);
        output.set_voice_gain(voice, gain);
        sound.written = Written::new(gain);
        output.commit();
        self.uncommitted = false;
        if let Err(error) = sound.start(id, voice, &mut **output, self.now) {
            self.output_failed(error);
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
        // 移りの途中なら、次の区切りからの行き先だけが変わる。
        if let (Some(sound), Some(output)) = (self.sounds.get_mut(&id), &mut self.output)
            && let Some(voice) = sound.voice
            && !sound.blend.is_moving()
        {
            sound.apply_routing(voice, &mut **output);
            self.uncommitted = true;
        }
        Ok(())
    }

    /// シークを読み手に頼む。返事は、読み手が答えてから送る。
    pub(super) fn seek(&mut self, id: SoundId, to: SeekTo, reply: ReplySender<()>) {
        if let Err(error) = self.sound_mut(id) {
            reply.send(Err(error));
            return;
        }
        let (Some(sound), output) = (self.sounds.get_mut(&id), self.output.as_deref()) else {
            return;
        };
        let Source::Opened(source) = &sound.source else {
            sound.unopened_seeks.push((to, reply));
            return;
        };
        match sound.seek_target(to, source, output) {
            Ok(frame) => {
                let newest = sound.seeks.back().map_or(sound.generation, |seek| seek.0);
                let generation = newest + 1;
                sound.link.seek(frame, generation);
                sound.seeks.push_back((generation, reply));
            }
            Err(error) => {
                tracing::warn!(
                    sound = id.0,
                    path = %sound.path.display(),
                    %error,
                    "[mixer] could not seek"
                );
                reply.send(Err(error));
            }
        }
    }

    pub(super) fn opened(
        &mut self,
        id: SoundId,
        info: SourceInfo,
        looping: Option<(u64, u64)>,
        start: u64,
    ) {
        let Some(sound) = self.sounds.get_mut(&id) else {
            return;
        };
        sound.source = Source::Opened(info);
        sound.looping = looping;
        sound.next_frame = start;
        for (to, reply) in std::mem::take(&mut sound.unopened_seeks) {
            self.seek(id, to, reply);
        }
    }

    /// 読み手がシークに答えた。移れたなら、前の世代のブロックと voice を手放す。
    pub(super) fn seek_done(&mut self, id: SoundId, generation: u32, result: Result<u64, Error>) {
        let (Some(sound), Some(output)) = (self.sounds.get_mut(&id), &mut self.output) else {
            return;
        };
        let Some((_, reply)) = sound.seeks.pop_front() else {
            return;
        };
        if let Ok(frame) = result {
            sound.generation = generation;
            sound.next_frame = frame;
            sound.link.credit(sound.queue.len() as u32);
            sound.queue.clear();
            self.tapering.extend(sound.retire_voice(id, &mut **output));
        }
        reply.send(result.map(|_| ()));
        self.begin(id);
    }

    pub(super) fn receive_block(&mut self, id: SoundId, generation: u32, block: Arc<Block>) {
        let (Some(sound), Some(output)) = (self.sounds.get_mut(&id), &mut self.output) else {
            return;
        };
        if generation != sound.generation {
            sound.link.credit(1);
            return;
        }
        sound.queue.push_back(Arc::clone(&block));
        let Some(voice) = sound.voice else {
            self.begin(id);
            return;
        };
        if let Err(error) = output.submit(voice, block, 0) {
            self.output_failed(error);
        }
    }

    /// voice の無い音を、ブロックが届いていれば鳴らし始める。
    /// シークの答えか、前の voice の絞りの終わりを待っているなら、まだ始めない。
    pub(super) fn begin(&mut self, id: SoundId) {
        let Some(sound) = self.sounds.get(&id) else {
            return;
        };
        let waits = !sound.seeks.is_empty() || self.tapering.iter().any(|voice| voice.id == id);
        let Some(block) = sound.queue.front().filter(|_| !waits) else {
            return;
        };
        if sound.voice.is_some() {
            return;
        }
        // 中身の無い音声。出力は空のブロックを断る。
        if block.frames == 0 && block.last {
            self.finish(id, self.now, EndReason::Completed);
            return;
        }
        // 鳴らしたことのある音は、もう数に入っている。一時停止の音は、再開のときに見る。
        let (bus, first) = (sound.bus, !sound.started && !sound.paused);
        if first && !self.make_room(bus) {
            let message = "every sounding effect loops".to_owned();
            tracing::warn!(
                sound = id.0,
                path = %self.sounds[&id].path.display(),
                error = %message,
                "[mixer] could not play the sound"
            );
            let kind = FailureKind::Limit;
            self.finish(id, self.now, EndReason::Failed { kind, message });
            return;
        }
        self.rebuild_voice(id);
    }

    /// 捨てる出力の voice を、今の位置だけを残して手放す。
    /// 新しい出力に `begin` を通さずに作り直す音なら `true`。
    pub(super) fn leave_voice(&mut self, id: SoundId) -> bool {
        // 失ったデバイスの進み具合は読まず、列の先頭のブロックの頭（途中から入れたなら、その所）へ戻る。
        let old = self.output.as_deref().filter(|_| self.silent);
        let Some(sound) = self.sounds.get_mut(&id) else {
            return false;
        };
        let (heard, skip) = sound.cursor(old);
        // 始めるのに失敗した音は、効果音の上限を見る所からやり直す。
        let kept = sound.voice.take().is_some() && sound.started;
        sound.taper = None;
        // 前の voice の合図はもう受けないので、鳴らし終えたブロックをここで片付ける。
        for _ in 0..heard {
            self.head_ended(id, self.now);
        }
        if let Some(sound) = self.sounds.get_mut(&id) {
            sound.head = -i64::from(skip);
        }
        kept
    }

    /// voice の無い音に、今の位置から鳴る voice を、今の出力に作る。
    pub(super) fn rebuild_voice(&mut self, id: SoundId) {
        // voice を始めるとすぐに鳴るので、系統とマスターの大きさは、その前に効かせておく。
        self.write_idle_levels(self.now);
        self.commit();
        let (Some(sound), Some(output)) = (self.sounds.get_mut(&id), &mut self.output) else {
            return;
        };
        if let Err(error) = sound.build_voice(id, &mut **output, self.now) {
            self.output_failed(error);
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
        // 止まった出力からは届かない。見張りが 2 度見る前に終わる音は、これでしか進んだと分からない。
        self.output_moved();
        let Some(id) = self.owner(voice) else {
            // 絞っている voice は、音が終わった後も、シークで移った後も、ブロックを鳴らす。
            if self.is_tapering(voice)
                && let Some(output) = &mut self.output
            {
                output.block_done(voice, seq);
            }
            return;
        };
        if let Some(output) = &mut self.output {
            output.block_done(voice, seq);
        }
        debug_assert_eq!(
            self.sounds[&id].queue.front().map(|block| block.seq),
            Some(seq),
            "blocks end in the order of submission"
        );
        self.head_ended(id, time);
    }

    /// 列の先頭のブロックを鳴らし終えた。
    fn head_ended(&mut self, id: SoundId, time: i64) {
        let Some(sound) = self.sounds.get_mut(&id) else {
            return;
        };
        let Some(block) = sound.queue.pop_front() else {
            return;
        };
        sound.head += i64::from(block.frames);
        sound.next_frame = sound.after(&block);
        sound.link.credit(1);
        if block.wraps {
            self.notices.push(Notice::Looped { id, time });
        }
        if block.last {
            self.finish(id, time, EndReason::Completed);
        } else if sound.queue.is_empty() && !sound.paused && !self.silent {
            sound.log_underrun(id);
        }
    }
}
