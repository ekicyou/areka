//! エンジンの本体を、時計で進む出力と合成の読み手で動かすテストの道具。

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use windows_core::HRESULT;

use super::core::Core;
use super::{Command, EffectChange, Msg, ReplySender};
use crate::output::silent::{DEVICE_INVALIDATED, Op, Operation, Probe, SilentOutput};
use crate::output::{Output, OutputError, OutputEvent, OutputEventSender, OutputFactory, VoiceId};
use crate::reader::{ChannelLayout, SourceInfo};
use crate::stream::{
    Block, OpenRequest, ReaderEvent, ReaderEventSender, ReaderLink, ReaderSpawner, SpawnError,
};
use crate::types::{
    EndReason, Error, Fade, FailureKind, Notice, PlayRequest, Position, SeekTo, SoundId,
    time_to_frame,
};

/// 1 ミリ秒（100ns 刻み）。
pub(super) const MS: i64 = 10_000;
/// 道具が始まる時刻。
pub(super) const T0: i64 = 1_000 * MS;
/// 1 ミリ秒のフレームの数。合成の音声は 10,000 Hz なので、時刻が割り切れる。
pub(super) const FRAMES: u32 = 10;

pub(super) fn info() -> SourceInfo {
    SourceInfo {
        sample_rate: 1_000 * FRAMES,
        channels: ChannelLayout {
            count: 1,
            mask: None,
        },
        length: None,
        seekable: true,
        loop_tags: None,
    }
}

/// 合成の読み手が渡す音声。
#[derive(Clone)]
pub(super) struct Audio {
    /// ブロックの長さ（ミリ秒）。
    pub blocks: Vec<u32>,
    /// 最後のブロックの後ろで戻る先のブロック。
    pub loops_to: Option<usize>,
    /// 全部のブロックの後ろで起きる失敗。`blocks` が空なら、開くときの失敗。
    pub failure: Option<FailureKind>,
    /// 渡してよいブロックの数。`Rig::deliver` が増やす。
    pub delivered: usize,
    pub info: SourceInfo,
    /// `Rig::open` を呼ぶまで、ファイルを開き終えない。
    pub opens_late: bool,
    /// `Rig::answer` を呼ぶまで、シークに答えない。
    pub seeks_late: bool,
    /// どのシークも、この誤りで断る。
    pub refusal: Option<Error>,
}

impl Audio {
    pub(super) fn new(blocks: &[u32]) -> Self {
        Self {
            blocks: blocks.to_vec(),
            loops_to: None,
            failure: None,
            delivered: usize::MAX,
            info: info(),
            opens_late: false,
            seeks_late: false,
            refusal: None,
        }
    }

    /// `index` 番のブロックの始まりのフレーム。
    fn start_of(&self, index: usize) -> u32 {
        self.blocks[..index].iter().sum::<u32>() * FRAMES
    }
}

pub(super) struct Reader {
    id: SoundId,
    audio: Audio,
    events: ReaderEventSender,
    opened: bool,
    start: u64,
    credit: u32,
    /// 渡したブロックの数。
    pub sent: usize,
    /// 次に渡すブロックと、その頭から飛ばすフレーム。
    next: (usize, u32),
    generation: u32,
    /// まだ答えていないシークの、行き先と世代。
    pub asked: VecDeque<(u64, u32)>,
}

impl Reader {
    fn open(&mut self) {
        self.opened = true;
        if !self.audio.blocks.is_empty() {
            // 長さ 0 のブロックは、始まりの位置では選べない。
            if self.start != 0 {
                self.move_to(self.start);
            }
            let end = self.audio.start_of(self.audio.blocks.len());
            (self.events)(ReaderEvent::Opened {
                id: self.id,
                info: self.audio.info.clone(),
                looping: self
                    .audio
                    .loops_to
                    .map(|to| (self.audio.start_of(to).into(), end.into())),
                start: self.start,
            });
        }
        self.pump();
    }

    /// 音声の外なら `false` を返し、動かない。
    fn move_to(&mut self, frame: u64) -> bool {
        let starts = |index| u64::from(self.audio.start_of(index));
        let index = (0..self.audio.blocks.len()).find(|&index| frame < starts(index + 1));
        if let Some(index) = index {
            self.next = (index, (frame - starts(index)) as u32);
        }
        index.is_some()
    }

    fn answer(&mut self) {
        let (frame, generation) = self.asked.pop_front().expect("no seek was asked");
        let result = if let Some(error) = self.audio.refusal {
            Err(error)
        } else if self.move_to(frame) {
            Ok(frame)
        } else {
            Err(Error::OutOfRange)
        };
        if result.is_ok() {
            self.generation = generation;
        }
        (self.events)(ReaderEvent::SeekDone {
            id: self.id,
            generation,
            result,
        });
        self.pump();
    }

    /// これからのシークを、どれも `error` で断る。
    pub(super) fn refuse(&mut self, error: Error) {
        self.audio.refusal = Some(error);
    }

    fn pump(&mut self) {
        let count = self.audio.blocks.len();
        while self.opened && self.credit > 0 && self.sent < self.audio.delivered {
            let (index, skip) = self.next;
            if index == count {
                if let Some(kind) = self.audio.failure.take() {
                    (self.events)(failed(self.id, kind));
                }
                return;
            }
            let end = index + 1 == count && self.audio.failure.is_none();
            let start = self.audio.start_of(index) + skip;
            let frames = self.audio.start_of(index + 1) - start;
            (self.events)(ReaderEvent::Block {
                id: self.id,
                generation: self.generation,
                block: Arc::new(Block {
                    seq: self.sent as u64,
                    frames,
                    start_frame: start.into(),
                    last: end && self.audio.loops_to.is_none(),
                    wraps: end && self.audio.loops_to.is_some(),
                    pcm: (start..start + frames).map(|frame| frame as f32).collect(),
                }),
            });
            self.next = match self.audio.loops_to {
                Some(to) if index + 1 == count => (to, 0),
                _ => (index + 1, 0),
            };
            self.sent += 1;
            self.credit -= 1;
        }
    }
}

pub(super) fn failed(id: SoundId, kind: FailureKind) -> ReaderEvent {
    ReaderEvent::Failed {
        id,
        kind,
        message: "synthetic".into(),
    }
}

/// 起こしている合成の読み手。
#[derive(Default)]
pub(super) struct Readers {
    /// 次に起こす読み手の音声。無ければ、スレッドを起こせない失敗になる。
    next: Option<Audio>,
    pub running: BTreeMap<SoundId, Reader>,
}

struct Spawner(Arc<Mutex<Readers>>);

impl ReaderSpawner for Spawner {
    fn spawn(
        &mut self,
        id: SoundId,
        open: OpenRequest,
        events: ReaderEventSender,
    ) -> Result<Box<dyn ReaderLink>, SpawnError> {
        let mut readers = self.0.lock().unwrap();
        let audio = readers
            .next
            .take()
            .ok_or_else(|| io::Error::other("no more threads"))?;
        let start = match open.start {
            Position::Frame(frame) => frame,
            Position::Time(time) => time_to_frame(time, audio.info.sample_rate) as u64,
        };
        let mut reader = Reader {
            id,
            audio,
            events,
            opened: false,
            start,
            credit: 0,
            sent: 0,
            next: (0, 0),
            generation: 0,
            asked: VecDeque::new(),
        };
        if !reader.audio.opens_late {
            reader.open();
        }
        readers.running.insert(id, reader);
        Ok(Box::new(Link(id, Arc::clone(&self.0))))
    }
}

struct Link(SoundId, Arc<Mutex<Readers>>);

impl ReaderLink for Link {
    fn credit(&self, blocks: u32) {
        let mut readers = self.1.lock().unwrap();
        let reader = readers.running.get_mut(&self.0).unwrap();
        reader.credit += blocks;
        reader.pump();
    }

    fn seek(&self, frame: u64, generation: u32) {
        let mut readers = self.1.lock().unwrap();
        let reader = readers.running.get_mut(&self.0).unwrap();
        reader.asked.push_back((frame, generation));
        if !reader.audio.seeks_late {
            reader.answer();
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.1.lock().unwrap().running.remove(&self.0);
    }
}

/// 出力の組み立て方と、組み立てた出力の記録（古い順）。
#[derive(Default)]
pub(super) struct Outputs {
    /// 組み立てに掛かる時間。
    pub takes: i64,
    pub fails: bool,
    /// これから組み立てる出力の、失敗させる操作。
    pub fault: Option<Operation>,
    /// これから組み立てる出力は、初めから voice も合図も進めない。
    pub stalled: bool,
    /// これから組み立てる出力のチャンネルの数（既定は 2）。
    pub channels: Option<u16>,
    /// 次の組み立ての間に、受け口へ届く伝言。
    pub during: Vec<Msg>,
    /// 組み立てを始めた時刻（失敗した分も入る）。
    pub attempts: Vec<i64>,
    pub attached: Vec<Arc<Mutex<Probe>>>,
    /// `attached` の出力ごとの、合図の送り口。
    pub events: Vec<OutputEventSender>,
}

struct Factory(Arc<Mutex<Outputs>>, Sender<Msg>);

impl OutputFactory for Factory {
    fn attach(
        &mut self,
        events: OutputEventSender,
        now: i64,
    ) -> (Result<Box<dyn Output>, OutputError>, i64) {
        let mut outputs = self.0.lock().unwrap();
        outputs.attempts.push(now);
        for msg in outputs.during.drain(..) {
            self.1.send(msg).unwrap();
        }
        let now = now + outputs.takes;
        if outputs.fails {
            // ERROR_NOT_FOUND（デバイスが無いときの値）
            let error = OutputError::new(HRESULT(0x8007_0490_u32 as i32), "no device");
            return (Err(error), now);
        }
        let output = SilentOutput::new(now);
        let mut probe = output.probe.lock().unwrap();
        (probe.fault, probe.channels) = (outputs.fault, outputs.channels);
        (probe.stalled, probe.waits) = (outputs.stalled, true);
        drop(probe);
        outputs.attached.push(Arc::clone(&output.probe));
        outputs.events.push(events);
        (Ok(Box::new(output)), now)
    }
}

/// エンジンの本体と、その受け口・時刻・相手役。
pub(super) struct Rig {
    pub core: Core,
    pub now: i64,
    /// `flush` に渡す時刻の、最後の伝言の時刻からの遅れ。エンジンのスレッドは、時計を読み直して渡す。
    pub flush_lag: i64,
    pub outputs: Arc<Mutex<Outputs>>,
    pub readers: Arc<Mutex<Readers>>,
    inbox: Receiver<Msg>,
    played: u64,
}

impl Rig {
    pub(super) fn new() -> Self {
        let (sender, inbox) = channel();
        let outputs = Arc::<Mutex<Outputs>>::default();
        let readers = Arc::<Mutex<Readers>>::default();
        Self {
            core: Core::new(
                Box::new(Factory(Arc::clone(&outputs), sender.clone())),
                Box::new(Spawner(Arc::clone(&readers))),
                sender,
            ),
            now: T0,
            flush_lag: 0,
            outputs,
            readers,
            inbox,
            played: 0,
        }
    }

    /// 鳴らす命令を渡す。`audio` が無ければ、読み手を起こせない。
    pub(super) fn play(
        &mut self,
        request: PlayRequest,
        audio: impl Into<Option<Audio>>,
    ) -> SoundId {
        self.played += 1;
        let id = SoundId(self.played);
        self.readers.lock().unwrap().next = audio.into();
        self.send(Msg::Command(Command::Play { id, request }));
        id
    }

    pub(super) fn prepare_output(&mut self) {
        self.send(Msg::Command(Command::PrepareOutput));
    }

    pub(super) fn close(&mut self) {
        self.send(Msg::Close(None));
    }

    fn ask(&mut self, command: impl FnOnce(ReplySender<()>) -> Command) -> Result<(), Error> {
        let (sender, answer) = channel();
        self.send(Msg::Command(command(ReplySender(sender))));
        answer.try_recv().unwrap()
    }

    pub(super) fn stop(&mut self, id: SoundId) -> Result<(), Error> {
        self.ask(|reply| Command::Stop { id, reply })
    }

    pub(super) fn pause(&mut self, id: SoundId) -> Result<(), Error> {
        self.ask(|reply| Command::Pause { id, reply })
    }

    pub(super) fn resume(&mut self, id: SoundId) -> Result<(), Error> {
        self.ask(|reply| Command::Resume { id, reply })
    }

    pub(super) fn set_volume(&mut self, id: SoundId, volume: f32) -> Result<(), Error> {
        self.ask(|reply| Command::SetVolume { id, volume, reply })
    }

    pub(super) fn set_rate(&mut self, id: SoundId, rate: f32) -> Result<(), Error> {
        self.ask(|reply| Command::SetRate { id, rate, reply })
    }

    pub(super) fn set_balance(&mut self, id: SoundId, balance: f32) -> Result<(), Error> {
        self.ask(|reply| Command::SetBalance { id, balance, reply })
    }

    pub(super) fn set_effect(&mut self, id: SoundId, change: EffectChange) -> Result<(), Error> {
        self.ask(|reply| Command::SetEffect { id, change, reply })
    }

    pub(super) fn fade(&mut self, id: SoundId, fade: Fade) -> Result<(), Error> {
        self.ask(|reply| Command::Fade { id, fade, reply })
    }

    /// シークを頼む。答えは、返した口に後から届く。
    pub(super) fn seek(&mut self, id: SoundId, to: SeekTo) -> Receiver<Result<(), Error>> {
        let (sender, answer) = channel();
        let reply = ReplySender(sender);
        self.send(Msg::Command(Command::Seek { id, to, reply }));
        answer
    }

    /// 伝言を 1 つ渡し、それが起こした伝言も全部渡してから、音量を書く。
    pub(super) fn send(&mut self, msg: Msg) {
        self.core.handle(msg, self.now);
        self.pump();
    }

    /// `output` 番に組み立てた出力から、合図を届ける。
    pub(super) fn emit(&mut self, output: usize, event: OutputEvent) {
        let events = Arc::clone(&self.outputs.lock().unwrap().events[output]);
        events(event);
        self.pump();
    }

    /// 最後に組み立てた出力が、デバイスを失ったと知らせる。
    pub(super) fn lose(&mut self) {
        let last = self.outputs.lock().unwrap().events.len() - 1;
        let code = DEVICE_INVALIDATED.0;
        self.emit(last, OutputEvent::Lost { code });
    }

    /// 最後に組み立てた出力の記録と切り替え。
    pub(super) fn probe(&self) -> Arc<Mutex<Probe>> {
        let outputs = self.outputs.lock().unwrap();
        Arc::clone(outputs.attached.last().expect("no output is attached"))
    }

    /// 受け口が空になるまで、届いた伝言を全部渡しては音量を書く。
    fn pump(&mut self) {
        let mut next = self.inbox.try_recv();
        loop {
            while let Ok(msg) = next {
                self.core.handle(msg, self.now);
                next = self.inbox.try_recv();
            }
            self.core.flush(self.now + self.flush_lag);
            // 出力の組み立てに掛かった分は、時計も進んでいる。
            self.now = self.now.max(self.core.now);
            next = self.inbox.try_recv();
            if next.is_err() {
                return;
            }
        }
    }

    fn with_reader(&mut self, id: SoundId, act: impl FnOnce(&mut Reader)) {
        act(self.readers.lock().unwrap().running.get_mut(&id).unwrap());
        self.pump();
    }

    /// 読み手に、あと `blocks` 個のブロックを渡させる。
    pub(super) fn deliver(&mut self, id: SoundId, blocks: usize) {
        self.with_reader(id, |reader| {
            reader.audio.delivered = reader.audio.delivered.saturating_add(blocks);
            reader.pump();
        });
    }

    /// どの読み手にも、あと `blocks` 個のブロックを、音量を書くより前に渡させる。
    pub(super) fn deliver_together(&mut self, ids: &[SoundId], blocks: usize) {
        let mut readers = self.readers.lock().unwrap();
        for id in ids {
            let reader = readers.running.get_mut(id).unwrap();
            reader.audio.delivered += blocks;
            reader.pump();
        }
        drop(readers);
        self.pump();
    }

    /// 読み手に、ファイルを開き終えさせる。
    pub(super) fn open(&mut self, id: SoundId) {
        self.with_reader(id, Reader::open);
    }

    /// 読み手に、待たせているシークの 1 つ目へ答えさせる。
    pub(super) fn answer(&mut self, id: SoundId) {
        self.with_reader(id, Reader::answer);
    }

    /// 待たせているシークの全部へ答えさせる。終わった音には何もしない。
    pub(super) fn answer_all(&mut self, id: SoundId) {
        let waiting = |rig: &Self| {
            let readers = rig.readers.lock().unwrap();
            readers.running.get(&id).map_or(0, |r| r.asked.len())
        };
        while waiting(self) > 0 {
            self.answer(id);
        }
    }

    /// 締め切りのたびに起こしながら、`time` まで進める。
    pub(super) fn run_until(&mut self, time: i64) {
        while let Some(deadline) = self.core.next_deadline().filter(|&next| next < time) {
            self.jump_to(deadline.max(self.now));
        }
        self.jump_to(time);
    }

    /// 途中の締め切りに間に合わなかったものとして、一度に `time` まで進める。
    pub(super) fn jump_to(&mut self, time: i64) {
        self.now = time;
        self.core.on_deadline(time);
        self.pump();
        let next = self.core.next_deadline();
        assert!(next.is_none_or(|next| next > time), "woken for nothing");
    }

    /// 前に呼んだ後に出た知らせ。
    pub(super) fn notices(&mut self) -> Vec<Notice> {
        self.core.drain_notices().collect()
    }

    /// 音の今の位置。
    pub(super) fn position(&self, id: SoundId) -> u64 {
        self.core.sounds[&id].position(self.core.output.as_deref())
    }

    /// `voice` に入れられたサンプル。合成の音声では、値がフレームの番号になる。
    pub(super) fn samples(&self, voice: VoiceId) -> Vec<f32> {
        self.probe().lock().unwrap().samples[&voice].clone()
    }

    /// 今の出力が受けた操作の全部。
    pub(super) fn ops(&self) -> Vec<Op> {
        self.probe().lock().unwrap().ops.clone()
    }
}

/// どの値も、voice を始める前か `flush` の終わりまでに効いていて、空の組が無い。
#[track_caller]
pub(super) fn assert_committed(ops: &[Op]) {
    let mut waiting = false;
    for op in ops {
        match op {
            Op::Commit => assert!(std::mem::take(&mut waiting), "an empty commit"),
            Op::Start(_) => assert!(!waiting, "started before the commit"),
            Op::SetBusReverb { .. } => assert!(!waiting, "switched before the commit"),
            Op::SetVoiceGain { .. }
            | Op::SetVoiceMatrix { .. }
            | Op::SetVoiceRatio { .. }
            | Op::SetVoiceEffects { .. }
            | Op::SetBusGain { .. }
            | Op::SetMasterGain(_)
            | Op::SetBusMix { .. }
            | Op::SetLimiter(_) => waiting = true,
            _ => {}
        }
    }
    assert!(!waiting, "not committed");
}

/// voice への操作。大きさは百分率の整数に丸める。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Act {
    Create(i32),
    Gain(i32),
    Start,
    Stop,
    Destroy,
}

/// 締め切りのたびに起こしながら `until` ミリ秒まで進め、voice が受けた操作を時刻（ミリ秒）と返す。
/// `seen` 番より前の操作は入れない。
#[track_caller]
pub(super) fn trace(rig: &mut Rig, mut seen: usize, until: i64) -> Vec<(i64, VoiceId, Act)> {
    let percent = |gain: f32| (gain * 100.0).round() as i32;
    let mut acts = Vec::new();
    loop {
        let ops = rig.ops();
        assert_committed(&ops);
        for op in &ops[seen..] {
            let (voice, act) = match op {
                Op::CreateVoice { voice, spec } => (*voice, Act::Create(percent(spec.gain))),
                Op::SetVoiceGain { voice, gain } => (*voice, Act::Gain(percent(*gain))),
                Op::Start(voice) => (*voice, Act::Start),
                Op::Stop(voice) => (*voice, Act::Stop),
                Op::DestroyVoice(voice) => (*voice, Act::Destroy),
                _ => continue,
            };
            acts.push(((rig.now - T0) / MS, voice, act));
        }
        seen = ops.len();
        if rig.now >= at(until) {
            return acts;
        }
        let next = rig.core.next_deadline().unwrap_or(i64::MAX);
        rig.jump_to(next.clamp(rig.now, at(until)));
    }
}

/// 道具が始まってから `ms` ミリ秒の時刻。
pub(super) fn at(ms: i64) -> i64 {
    T0 + ms * MS
}

/// 時刻 `time` に鳴らす音が無くなった出力を止める締め切り。
pub(super) fn suspension(time: i64) -> Option<i64> {
    Some(time + 5_000 * MS)
}

/// 時刻 `time` に進んでいた voice が、1 秒の間止まっていないかを見る締め切り。
pub(super) fn watch(time: i64) -> Option<i64> {
    Some(time + 1_000 * MS)
}

pub(super) fn voice(rig: &Rig, id: SoundId) -> VoiceId {
    rig.core.sounds[&id].voice.unwrap()
}

pub(super) fn ended(id: SoundId, time: i64, reason: EndReason) -> Notice {
    Notice::Ended { id, time, reason }
}

/// 合成の読み手の失敗で終わった知らせ。
pub(super) fn ended_by_reader(id: SoundId, time: i64, kind: FailureKind) -> Notice {
    let message = "synthetic".into();
    ended(id, time, EndReason::Failed { kind, message })
}
