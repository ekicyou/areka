//! 伝言と時刻を受けて状態を進めるエンジンの本体。

#[cfg(test)]
#[path = "core_close_tests.rs"]
mod close_tests;
#[cfg(test)]
#[path = "core_duck_tests.rs"]
mod duck_tests;
#[cfg(test)]
#[path = "core_effect_log_tests.rs"]
mod effect_log_tests;
#[cfg(test)]
#[path = "core_effects_tests.rs"]
mod effects_tests;
#[cfg(test)]
#[path = "core_fade_tests.rs"]
mod fade_tests;
#[cfg(test)]
#[path = "core_finish_tests.rs"]
mod finish_tests;
#[cfg(test)]
#[path = "core_limit_tests.rs"]
mod limit_tests;
#[cfg(test)]
#[path = "core_output_tests.rs"]
mod output_tests;
#[cfg(test)]
#[path = "core_play_tests.rs"]
mod play_tests;
#[cfg(test)]
#[path = "core_random_tests.rs"]
mod random_tests;
#[cfg(test)]
#[path = "core_return_tests.rs"]
mod return_tests;
#[cfg(test)]
#[path = "core_reverb_tail_tests.rs"]
mod reverb_tail_tests;
#[cfg(test)]
#[path = "core_reverb_tests.rs"]
mod reverb_tests;
#[cfg(test)]
#[path = "core_seek_tests.rs"]
mod seek_tests;
#[cfg(test)]
#[path = "core_silent_tests.rs"]
mod silent_tests;
#[cfg(test)]
#[path = "core_sound_tests.rs"]
mod sound_tests;
#[cfg(test)]
#[path = "core_status_tests.rs"]
mod status_tests;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use windows_core::HRESULT;

use super::duck::Duck;
use super::finish::Tapering;
use super::gain::{Level, Ramp};
use super::output_state::Progress;
use super::reverb::BusReverb;
use super::sound::SoundEntry;
use super::{Command, Msg};
use crate::output::{EffectKind, Output, OutputError, OutputEvent, OutputFactory};
use crate::status::Snapshot;
use crate::stream::{ReaderEvent, ReaderEventSender, ReaderSpawner};
use crate::types::{Bus, EndReason, Error, Notice, SoundId};

/// 音の一覧と出力を持ち、渡された時刻で進む部品。スレッドも時計も持たない。
pub(crate) struct Core {
    pub(super) outputs: Box<dyn OutputFactory>,
    pub(super) readers: Box<dyn ReaderSpawner>,
    pub(super) inbox: Sender<Msg>,
    pub(super) reader_events: ReaderEventSender,
    /// 音が一覧に在る間は、必ず在る。
    pub(super) output: Option<Box<dyn Output>>,
    /// 出力が合図に付ける番号。遅れて届いた前の出力の合図を、これで見分ける。
    pub(super) output_serial: u64,
    /// デバイスが無く、時計で進む出力で続けている。
    pub(super) silent: bool,
    /// 出力の組み立てを最後に試し終えた時刻。組み立てた出力を据えて鳴らせなかったなら、その時刻。
    pub(super) tried_at: i64,
    /// まだ処理していない出力の失敗。
    pub(super) failure: Option<OutputError>,
    /// 無音の続行の間に組み立てて、まだ据えていない出力。
    pub(super) returning: Option<Box<dyn Output>>,
    /// 失ったと記録して、戻ったとまだ記録していない。
    pub(super) loss_logged: bool,
    /// 始めた voice が無ければ `None`。
    pub(super) progress: Option<Progress>,
    /// 出力を止めている。
    pub(super) suspended: bool,
    /// 今の出力は、音の加工を用意できず、これから作る voice にも挿さない。
    pub(super) sound_effects_omitted: bool,
    /// [`EffectKind`] ごとの、最後に記録した失敗。出力を作り直しても消さない。
    pub(super) logged_omissions: [Option<HRESULT>; 3],
    /// 今の出力のマスターの加工が初めの状態に戻ったことを、記録した。
    pub(super) master_reset_logged: bool,
    /// 組み立てた出力に、鳴らす音が無くなった時刻。
    pub(super) quiet_since: Option<i64>,
    pub(super) sounds: BTreeMap<SoundId, SoundEntry>,
    /// どの音の今の voice でもない、絞り終えたら壊す voice。
    pub(super) tapering: Vec<Tapering>,
    /// [`Bus`] の並びの順。
    pub(super) buses: [Level; 4],
    pub(super) master: Level,
    /// [`Bus`] の並びの順。
    pub(super) reverbs: [BusReverb; 4],
    pub(super) limiter: bool,
    pub(super) duck: Duck,
    /// 出力に書いて、まだ `commit` していない値が在る。
    pub(super) uncommitted: bool,
    /// 前の `flush` の後に、区切りの合図を受けた。
    pub(super) ticked: bool,
    /// 出力に区切りの合図を頼んでいる。
    pub(super) ticking: bool,
    pub(super) notices: Vec<Notice>,
    /// 閉じる伝言を受けた。
    pub(super) closing: bool,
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
            inbox,
            // 送れないのはエンジンが終わった後だけで、合図を使う相手がもう居ない。
            reader_events: Arc::new(move |event| drop(reader_inbox.send(Msg::Reader(event)))),
            output: None,
            output_serial: 0,
            silent: false,
            tried_at: i64::MIN,
            failure: None,
            returning: None,
            loss_logged: false,
            progress: None,
            suspended: false,
            sound_effects_omitted: false,
            logged_omissions: [None; 3],
            master_reset_logged: false,
            quiet_since: None,
            sounds: BTreeMap::new(),
            tapering: Vec::new(),
            buses: [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient]
                .map(|bus| Level::new(Some(bus))),
            master: Level::new(None),
            reverbs: [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient].map(BusReverb::new),
            limiter: false,
            duck: Duck::new(),
            uncommitted: false,
            ticked: false,
            ticking: false,
            notices: Vec::new(),
            closing: false,
            now: i64::MIN,
        }
    }

    pub(crate) fn handle(&mut self, msg: Msg, now: i64) {
        match msg {
            Msg::Command(command) => {
                self.on_deadline(now);
                if !self.closing {
                    self.on_command(command);
                }
            }
            Msg::Reader(event) => {
                self.on_deadline(now);
                self.on_reader(event);
            }
            Msg::Close(_) => {
                self.on_deadline(now);
                self.close();
            }
            // フェードの終わりより先に起きた「最後まで鳴った」が、まだ受け口に残っているかもしれないので、
            // ここではフェードの終わりで止めない。
            Msg::Output { from, event } => {
                self.advance(now);
                if from == self.output_serial {
                    self.on_output(event);
                }
            }
        }
        self.update_duck(self.now);
    }

    /// 時刻を `now` まで進める。
    pub(crate) fn on_deadline(&mut self, now: i64) {
        self.advance(now);
        self.stop_faded(self.now);
    }

    pub(super) fn advance(&mut self, now: i64) {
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
        let output = self.output.as_ref()?;
        output
            .next_deadline()
            .into_iter()
            .chain(self.next_fade_stop().map(|(end, _)| end))
            .chain(self.next_fade_start(output.format().quantum))
            .chain(self.next_taper_timeout())
            .chain(self.next_suspend())
            .chain(self.next_output_check())
            .min()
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
            Command::Pause { id, reply } => {
                reply.send(self.sound_mut(id).map(SoundEntry::pause));
            }
            Command::Resume { id, reply } => reply.send(self.resume(id)),
            Command::Seek { id, to, reply } => self.seek(id, to, reply),
            Command::SetVolume { id, volume, reply } => {
                reply.send(self.sound_mut(id).map(|sound| {
                    sound.volume = Ramp::fixed(volume);
                    sound.stop_at_end = false;
                }));
            }
            Command::SetRate { id, rate, reply } => reply.send(self.set_rate(id, rate)),
            Command::SetBalance { id, balance, reply } => {
                reply.send(self.set_balance(id, balance));
            }
            Command::SetEffect { id, change, reply } => {
                reply.send(self.set_effect(id, change));
            }
            Command::Loudness { id, reply } => reply.send(self.loudness(id)),
            Command::Fade { id, fade, reply } => {
                let now = self.now;
                reply.send(self.sound_mut(id).map(|sound| sound.fade(fade, now)));
            }
            Command::SetBusVolume(bus, volume) => self.buses[bus as usize].status.volume = volume,
            Command::SetBusMuted(bus, muted) => self.buses[bus as usize].status.muted = muted,
            Command::SetMasterVolume(volume) => self.master.status.volume = volume,
            Command::SetMasterMuted(muted) => self.master.status.muted = muted,
            Command::SetDucking(ducking) => self.duck.settings = ducking,
            Command::SetLimiter(on) => self.set_limiter(on),
            Command::SetReverb(bus, reverb) => self.set_reverb(bus, reverb),
            Command::PrepareOutput => self.ensure_output(),
            Command::Status { reply } => reply.send(Ok(self.snapshot())),
        }
    }

    /// 今の時刻の状態。何も書き換えない。
    fn snapshot(&self) -> Snapshot {
        let output = self.output.as_deref();
        Snapshot {
            time: self.now,
            master: self.master.status,
            buses: self.buses.each_ref().map(|level| level.status),
            duck: self.duck.ratio.value(self.now),
            limiter: self.limiter,
            reverbs: self.reverbs.each_ref().map(|reverb| reverb.wanted),
            // 番号の大きい音ほど新しい。
            sounds: self
                .sounds
                .iter()
                .rev()
                .map(|(&id, sound)| sound.status(id, output, self.now))
                .collect(),
        }
    }

    fn on_output(&mut self, event: OutputEvent) {
        match event {
            OutputEvent::BlockEnded { voice, seq, time } => {
                // 同じ時刻なら「最後まで鳴った」にする。
                self.stop_faded(time - 1);
                self.block_ended(voice, seq, time);
            }
            OutputEvent::Tick { .. } => self.ticked = true,
            OutputEvent::Lost { code } => {
                self.output_lost(OutputError::from_hresult(HRESULT(code)));
            }
            OutputEvent::VoiceError { voice, code } => {
                if self.owner(voice).is_some() || self.is_tapering(voice) {
                    self.output_failed(OutputError::from_hresult(HRESULT(code)));
                }
            }
            OutputEvent::Failed { code, operation } => {
                let message = format!("failed to {operation}");
                self.output_failed(OutputError::new(HRESULT(code), message));
            }
            OutputEvent::EffectOmitted { effect, code, kept } => {
                self.log_omission(effect, &OutputError::from_hresult(HRESULT(code)));
                self.sound_effects_omitted |= effect == EffectKind::Sound && !kept;
            }
            OutputEvent::EffectReset { voice } => {
                self.log_effect_reset(voice);
                if voice.is_none() {
                    // OS のリバーブは、1 度壊れた値を出すと、入れ替えるまで戻らないことがある。
                    self.renew_reverbs();
                }
            }
        }
    }

    fn on_reader(&mut self, event: ReaderEvent) {
        match event {
            ReaderEvent::Opened {
                id,
                info,
                looping,
                start,
            } => self.opened(id, info, looping, start),
            ReaderEvent::Block {
                id,
                generation,
                block,
            } => self.receive_block(id, generation, block),
            ReaderEvent::SeekDone {
                id,
                generation,
                result,
            } => self.seek_done(id, generation, result),
            // 記録は、読み手のスレッドが出している。
            ReaderEvent::Failed { id, kind, message } => {
                self.finish(id, self.now, EndReason::Failed { kind, message });
            }
        }
    }

    /// 番号で指された音。終わった音か知らない番号なら [`Error::NoSuchSound`]。
    pub(super) fn sound_mut(&mut self, id: SoundId) -> Result<&mut SoundEntry, Error> {
        self.sounds.get_mut(&id).ok_or_else(|| no_such_sound(id))
    }

    /// 書いた値を、一緒に効かせる。
    pub(super) fn commit(&mut self) {
        if let Some(output) = &mut self.output
            && std::mem::take(&mut self.uncommitted)
        {
            output.commit();
        }
    }
}

/// 番号で指された音が無いことを記録し、その誤りを返す。
pub(super) fn no_such_sound(id: SoundId) -> Error {
    // 終わりと行き違った命令は普通に起きるので、警告にしない。
    tracing::debug!(sound = id.0, "[mixer] no such sound");
    Error::NoSuchSound
}
