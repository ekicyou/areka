//! 伝言と時刻を受けて状態を進めるエンジンの本体。

#[cfg(test)]
#[path = "core_finish_tests.rs"]
mod finish_tests;
#[cfg(test)]
#[path = "core_play_tests.rs"]
mod play_tests;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use windows_core::HRESULT;

use super::sound::SoundEntry;
use super::{Command, Msg};
use crate::output::{Output, OutputError, OutputEvent, OutputEventSender, OutputFactory};
use crate::stream::{ReaderEvent, ReaderEventSender, ReaderSpawner};
use crate::types::{EndReason, Error, Notice, SoundId};

/// 音の一覧と出力を持ち、渡された時刻で進む部品。スレッドも時計も持たない。
pub(crate) struct Core {
    pub(super) outputs: Box<dyn OutputFactory>,
    pub(super) readers: Box<dyn ReaderSpawner>,
    pub(super) output_events: OutputEventSender,
    pub(super) reader_events: ReaderEventSender,
    /// 音が一覧に在る間は、必ず在る。
    pub(super) output: Option<Box<dyn Output>>,
    pub(super) sounds: BTreeMap<SoundId, SoundEntry>,
    pub(super) notices: Vec<Notice>,
    /// 今の処理の時刻。出力の組み立てに掛かった分だけ、渡された時刻より先へ進むことがある。
    pub(super) now: i64,
}

impl Core {
    /// `inbox` は、出力と読み手が合図を入れる受け口。届いた物は、呼び手が `handle` へ渡す。
    pub(crate) fn new(
        outputs: Box<dyn OutputFactory>,
        readers: Box<dyn ReaderSpawner>,
        inbox: Sender<Msg>,
    ) -> Self {
        let reader_inbox = inbox.clone();
        Self {
            outputs,
            readers,
            // 送れないのはエンジンが終わった後だけで、合図を使う相手がもう居ない。
            output_events: Arc::new(move |event| drop(inbox.send(Msg::Output(event)))),
            reader_events: Arc::new(move |event| drop(reader_inbox.send(Msg::Reader(event)))),
            output: None,
            sounds: BTreeMap::new(),
            notices: Vec::new(),
            now: i64::MIN,
        }
    }

    pub(crate) fn handle(&mut self, msg: Msg, now: i64) {
        self.on_deadline(now);
        match msg {
            Msg::Command(command) => self.on_command(command),
            Msg::Output(event) => self.on_output(event),
            Msg::Reader(event) => self.on_reader(event),
        }
    }

    /// 時刻を `now` まで進める。
    pub(crate) fn on_deadline(&mut self, now: i64) {
        self.now = self.now.max(now);
        let mut events = Vec::new();
        if let Some(output) = &mut self.output {
            output.advance(self.now, &mut events);
        }
        for event in events {
            self.on_output(event);
        }
    }

    /// 次に `on_deadline` を呼ぶ時刻。
    pub(crate) fn next_deadline(&self) -> Option<i64> {
        self.output.as_ref()?.next_deadline()
    }

    pub(crate) fn drain_notices(&mut self) -> std::vec::Drain<'_, Notice> {
        self.notices.drain(..)
    }

    fn on_command(&mut self, command: Command) {
        match command {
            Command::Play { id, request } => self.play(id, request),
            Command::Stop { id, reply } => {
                let result = self.sound_mut(id).map(|_| ());
                self.finish(id, self.now, EndReason::Stopped);
                reply.send(result);
            }
        }
    }

    fn on_output(&mut self, event: OutputEvent) {
        match event {
            OutputEvent::BlockEnded { voice, seq, time } => self.block_ended(voice, seq, time),
            OutputEvent::Tick { .. } => {}
            OutputEvent::Lost { code } => {
                let ids: Vec<_> = self.sounds.keys().copied().collect();
                for id in ids {
                    self.output_failed(id, &OutputError::from_hresult(HRESULT(code)));
                }
            }
            OutputEvent::VoiceError { voice, code } => {
                if let Some(id) = self.owner(voice) {
                    self.output_failed(id, &OutputError::from_hresult(HRESULT(code)));
                }
            }
        }
    }

    fn on_reader(&mut self, event: ReaderEvent) {
        match event {
            ReaderEvent::Opened { id, info, .. } => {
                if let Some(sound) = self.sounds.get_mut(&id) {
                    sound.source = Some(info);
                }
            }
            ReaderEvent::Block { id, block, .. } => self.receive_block(id, block),
            ReaderEvent::SeekDone { .. } => {}
            // 記録は、読み手のスレッドが出している。
            ReaderEvent::Failed { id, kind, message } => {
                self.finish(id, self.now, EndReason::Failed { kind, message });
            }
        }
    }

    /// 番号で指された音。終わった音か知らない番号なら [`Error::NoSuchSound`]。
    fn sound_mut(&mut self, id: SoundId) -> Result<&mut SoundEntry, Error> {
        self.sounds.get_mut(&id).ok_or_else(|| {
            // 終わりと行き違った命令は普通に起きるので、警告にしない。
            tracing::debug!(sound = id.0, "[mixer] no such sound");
            Error::NoSuchSound
        })
    }
}
