//! エンジンの本体を、時計で進む出力と合成の読み手で動かすテストの道具。

use std::collections::BTreeMap;
use std::io;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use windows_core::HRESULT;

use super::core::Core;
use super::{Command, Msg, ReplySender};
use crate::output::silent::{Op, Probe, SilentOutput};
use crate::output::{Output, OutputError, OutputEventSender, OutputFactory};
use crate::reader::{ChannelLayout, SourceInfo};
use crate::stream::{
    Block, OpenRequest, ReaderEvent, ReaderEventSender, ReaderLink, ReaderSpawner, SpawnError,
};
use crate::types::{EndReason, Error, Fade, FailureKind, Notice, PlayRequest, SoundId};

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
}

impl Audio {
    pub(super) fn new(blocks: &[u32]) -> Self {
        Self {
            blocks: blocks.to_vec(),
            loops_to: None,
            failure: None,
            delivered: usize::MAX,
        }
    }
}

pub(super) struct Reader {
    id: SoundId,
    audio: Audio,
    events: ReaderEventSender,
    credit: u32,
    /// 渡したブロックの数。
    pub sent: usize,
}

impl Reader {
    fn pump(&mut self) {
        let count = self.audio.blocks.len();
        while self.credit > 0 && self.sent < self.audio.delivered {
            let index = match self.audio.loops_to {
                _ if self.sent < count => self.sent,
                Some(to) => to + (self.sent - count) % (count - to),
                None => {
                    if let Some(kind) = self.audio.failure.take() {
                        (self.events)(failed(self.id, kind));
                    }
                    return;
                }
            };
            let end = index + 1 == count && self.audio.failure.is_none();
            let frames = self.audio.blocks[index] * FRAMES;
            let before: u32 = self.audio.blocks[..index].iter().sum();
            (self.events)(ReaderEvent::Block {
                id: self.id,
                generation: 0,
                block: Arc::new(Block {
                    seq: self.sent as u64,
                    frames,
                    start_frame: u64::from(before * FRAMES),
                    last: end && self.audio.loops_to.is_none(),
                    wraps: end && self.audio.loops_to.is_some(),
                    pcm: vec![0.0; frames as usize].into(),
                }),
            });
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
        _open: OpenRequest,
        events: ReaderEventSender,
    ) -> Result<Box<dyn ReaderLink>, SpawnError> {
        let mut readers = self.0.lock().unwrap();
        let audio = readers
            .next
            .take()
            .ok_or_else(|| io::Error::other("no more threads"))?;
        if !audio.blocks.is_empty() {
            events(ReaderEvent::Opened {
                id,
                info: info(),
                looping: None,
                start: 0,
            });
        }
        let reader = Reader {
            id,
            audio,
            events,
            credit: 0,
            sent: 0,
        };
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

    fn seek(&self, _frame: u64, _generation: u32) {
        unimplemented!("the synthetic reader does not seek")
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
    pub attached: Vec<Arc<Mutex<Probe>>>,
}

struct Factory(Arc<Mutex<Outputs>>);

impl OutputFactory for Factory {
    fn attach(
        &mut self,
        _events: OutputEventSender,
        now: i64,
    ) -> (Result<Box<dyn Output>, OutputError>, i64) {
        let mut outputs = self.0.lock().unwrap();
        let now = now + outputs.takes;
        if outputs.fails {
            // ERROR_NOT_FOUND（デバイスが無いときの値）
            let error = OutputError::new(HRESULT(0x8007_0490_u32 as i32), "no device");
            return (Err(error), now);
        }
        let output = SilentOutput::new(now);
        outputs.attached.push(Arc::clone(&output.probe));
        (Ok(Box::new(output)), now)
    }
}

/// エンジンの本体と、その受け口・時刻・相手役。
pub(super) struct Rig {
    pub core: Core,
    pub now: i64,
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
                Box::new(Factory(Arc::clone(&outputs))),
                Box::new(Spawner(Arc::clone(&readers))),
                sender,
            ),
            now: T0,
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

    pub(super) fn fade(&mut self, id: SoundId, fade: Fade) -> Result<(), Error> {
        self.ask(|reply| Command::Fade { id, fade, reply })
    }

    /// 伝言を 1 つ渡し、それが起こした伝言も全部渡してから、音量を書く。
    pub(super) fn send(&mut self, msg: Msg) {
        self.core.handle(msg, self.now);
        self.pump();
    }

    fn pump(&mut self) {
        while let Ok(msg) = self.inbox.try_recv() {
            self.core.handle(msg, self.now);
        }
        self.core.flush(self.now);
    }

    /// 読み手に、あと `blocks` 個のブロックを渡させる。
    pub(super) fn deliver(&mut self, id: SoundId, blocks: usize) {
        let mut readers = self.readers.lock().unwrap();
        let reader = readers.running.get_mut(&id).unwrap();
        reader.audio.delivered = reader.audio.delivered.saturating_add(blocks);
        reader.pump();
        drop(readers);
        self.pump();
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
    }

    /// 前に呼んだ後に出た知らせ。
    pub(super) fn notices(&mut self) -> Vec<Notice> {
        self.core.drain_notices().collect()
    }

    /// 今の出力が受けた操作の全部。
    pub(super) fn ops(&self) -> Vec<Op> {
        let outputs = self.outputs.lock().unwrap();
        let probe = outputs.attached.last().expect("no output is attached");
        probe.lock().unwrap().ops.clone()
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
            Op::SetVoiceGain { .. }
            | Op::SetVoiceMatrix { .. }
            | Op::SetVoiceRatio { .. }
            | Op::SetBusGain { .. }
            | Op::SetMasterGain(_) => waiting = true,
            _ => {}
        }
    }
    assert!(!waiting, "not committed");
}

pub(super) fn ended(id: SoundId, time: i64, reason: EndReason) -> Notice {
    Notice::Ended { id, time, reason }
}

/// 合成の読み手の失敗で終わった知らせ。
pub(super) fn ended_by_reader(id: SoundId, time: i64, kind: FailureKind) -> Notice {
    let message = "synthetic".into();
    ended(id, time, EndReason::Failed { kind, message })
}
