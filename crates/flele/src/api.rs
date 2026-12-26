//! 呼び手の口（値の検査・番号の発行・返事の口・閉じ方）。

#[cfg(test)]
#[path = "api_tests.rs"]
mod tests;

use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

use crate::effects::{
    Loudness, Muffle, Placement, Reverb, check_effects, check_equalizer, check_muffle,
    check_placement, check_preamp, check_reverb,
};
use crate::engine::{self, Command, EffectChange, Msg, ReplySender};
use crate::output::OutputFactory;
use crate::output::xaudio::XaFactory;
use crate::status::Snapshot;
use crate::stream::{ReaderSpawner, ThreadSpawner};
use crate::types::{
    BALANCE, Bus, Ducking, Error, Fade, Notice, PlayRequest, RATE, SeekTo, SoundId, VOLUME,
    clamp_logged,
};

/// 音を鳴らす口。写しは同じ物を指し、どのスレッドからも使える。
///
/// どの命令も、処理を待たずに戻る。命令は送った順に処理される。
/// [`close`](Self::close) を呼ぶか、写しが全部無くなると、開いている音を全部止めて片付ける。
///
/// 範囲の外の値は、近い方の端の値に収めて記録する。数でない値は [`Error::InvalidValue`] で断る。
#[derive(Clone)]
pub struct Mixer(Arc<Shared>);

struct Shared {
    /// 閉じた後は `None`。
    inbox: Mutex<Option<Sender<Msg>>>,
    engine: ThreadId,
}

impl Mixer {
    /// 音の知らせを受け取る関数を渡して開く。音声のデバイスは、音を頼まれるまで開かない。
    ///
    /// `sink` は、この `Mixer` のスレッドが呼ぶ。戻るまで音の処理が止まるので、すぐに戻ること。
    /// 中で命令を送ってよいが、[`Reply::wait`] では待てない。`sink` が panic すると、
    /// 開いている音は知らせを出さずに終わり、後の命令は [`Error::Closed`] になる。
    ///
    /// `sink` が `Mixer` の写しを持つと、写しが無くならないので、[`close`](Self::close) を呼ぶこと。
    ///
    /// スレッドを起こせなければ [`Error::Thread`] を返す。
    pub fn open(sink: impl FnMut(Notice) + Send + 'static) -> Result<Mixer, Error> {
        let outputs = Box::new(XaFactory::new(crate::now));
        Self::start(outputs, Box::new(ThreadSpawner), sink)
    }

    fn start(
        outputs: Box<dyn OutputFactory>,
        readers: Box<dyn ReaderSpawner>,
        sink: impl FnMut(Notice) + Send + 'static,
    ) -> Result<Mixer, Error> {
        let (inbox, engine) = engine::spawn(outputs, readers, sink).map_err(|error| {
            tracing::error!(%error, "[mixer] could not start the engine thread");
            Error::Thread
        })?;
        Ok(Self(Arc::new(Shared {
            inbox: Mutex::new(Some(inbox)),
            engine: engine.thread().id(),
        })))
    }

    /// 鳴らすよう頼み、音の番号を返す。番号は使い回さない。
    ///
    /// 番号を返した音には、[`Notice::Ended`] がちょうど 1 回届く。ファイルを開けないことも、それで分かる。
    pub fn play(&self, mut request: PlayRequest) -> Result<SoundId, Error> {
        request.volume = self.check("volume", request.volume, VOLUME)?;
        request.rate = self.check("rate", request.rate, RATE)?;
        request.balance = self.check("balance", request.balance, BALANCE)?;
        request.effects = check_effects(request.effects)?;

        static NEXT: AtomicU64 = AtomicU64::new(1);
        let inbox = self.0.lock();
        let inbox = inbox.as_ref().ok_or(Error::Closed)?;
        // 番号の順が鳴らす順になるように、送り終えるまで口を放さない。
        let id = SoundId(NEXT.fetch_add(1, Ordering::Relaxed));
        let command = Command::Play { id, request };
        inbox
            .send(Msg::Command(command))
            .map_err(|_| Error::Closed)?;
        Ok(id)
    }

    /// 音を止める。
    pub fn stop(&self, id: SoundId) -> Reply<()> {
        self.ask(Ok(id), |id, reply| Command::Stop { id, reply })
    }

    /// 音を今の位置で一時停止する。
    pub fn pause(&self, id: SoundId) -> Reply<()> {
        self.ask(Ok(id), |id, reply| Command::Pause { id, reply })
    }

    /// 一時停止した音を続きから鳴らす。同時に鳴らせる数の上限に達していれば [`Error::Limit`]。
    pub fn resume(&self, id: SoundId) -> Reply<()> {
        self.ask(Ok(id), |id, reply| Command::Resume { id, reply })
    }

    /// 音の位置を移す。返事は、移れるかが分かってから届く。
    ///
    /// 音声の外への移動は [`Error::OutOfRange`]、移れない音声なら [`Error::NotSeekable`]。
    pub fn seek(&self, id: SoundId, to: SeekTo) -> Reply<()> {
        self.ask(Ok(to), |to, reply| Command::Seek { id, to, reply })
    }

    /// 音の音量（0〜100）を変える。途中のフェードは捨てる。
    pub fn set_volume(&self, id: SoundId, volume: f32) -> Reply<()> {
        self.ask(self.check("volume", volume, VOLUME), |volume, reply| {
            Command::SetVolume { id, volume, reply }
        })
    }

    /// 音の再生速度（1〜400）を変える。音の高さも一緒に変わる。
    pub fn set_rate(&self, id: SoundId, rate: f32) -> Reply<()> {
        self.ask(self.check("rate", rate, RATE), |rate, reply| {
            Command::SetRate { id, rate, reply }
        })
    }

    /// 音のバランス（-100 は左だけ、100 は右だけ）を変える。
    pub fn set_balance(&self, id: SoundId, balance: f32) -> Reply<()> {
        self.ask(self.check("balance", balance, BALANCE), |balance, reply| {
            Command::SetBalance { id, balance, reply }
        })
    }

    /// 音の定位を変える。`None` なら定位を外す。
    pub fn set_placement(&self, id: SoundId, placement: Option<Placement>) -> Reply<()> {
        let placement = self.check_open().and_then(|()| check_placement(placement));
        self.set_effect(id, placement.map(EffectChange::Placement))
    }

    /// 音の EQ を、低い帯域から順のゲイン（dB・-24〜24）の列に変える。空の列は EQ を外す。
    ///
    /// 列の個数が 0・5・10・15・31 のどれでもなければ [`Error::InvalidEffect`]。
    pub fn set_equalizer(&self, id: SoundId, gains: &[f32]) -> Reply<()> {
        let gains = self
            .check_open()
            .and_then(|()| check_equalizer(gains.to_vec()));
        self.set_effect(id, gains.map(EffectChange::Equalizer))
    }

    /// 音のプリアンプ（dB・-24〜24）を変える。
    pub fn set_preamp(&self, id: SoundId, gain: f32) -> Reply<()> {
        let gain = self.check_open().and_then(|()| check_preamp(gain));
        self.set_effect(id, gain.map(EffectChange::Preamp))
    }

    /// 音のこもらせるフィルタを入れ替える。`None` なら外す。
    ///
    /// 下の端が上の端以上の [`Muffle::BandPass`] は [`Error::InvalidEffect`]。
    pub fn set_muffle(&self, id: SoundId, muffle: Option<Muffle>) -> Reply<()> {
        let muffle = self.check_open().and_then(|()| check_muffle(muffle));
        self.set_effect(id, muffle.map(EffectChange::Muffle))
    }

    /// 音の音量を測るかどうかを変える。
    pub fn set_metered(&self, id: SoundId, metered: bool) -> Reply<()> {
        self.set_effect(id, Ok(EffectChange::Metered(metered)))
    }

    /// 音の、直前に測った音量を読む。測るのは、加工で音量を測ると頼んだ音だけ。
    ///
    /// 分からないときは `None`。測ると頼んでいない音、デバイスが無い間、読み込み中の音、
    /// 加工を用意できずに省いている音がそうなる。
    /// 一時停止中の音と、シークで移る間の鳴っていない音は、値が 0（時刻は読んだ時）になる。
    pub fn loudness(&self, id: SoundId) -> Reply<Option<Loudness>> {
        self.ask(Ok(id), |id, reply| Command::Loudness { id, reply })
    }

    /// 音の音量を、決めた長さで目標まで動かす。
    pub fn fade(&self, id: SoundId, fade: Fade) -> Reply<()> {
        self.ask(
            self.check("volume", fade.target, VOLUME),
            |target, reply| {
                let fade = Fade { target, ..fade };
                Command::Fade { id, fade, reply }
            },
        )
    }

    /// 系統の音量（0〜100）を変える。
    pub fn set_bus_volume(&self, bus: Bus, volume: f32) -> Result<(), Error> {
        let volume = self.check("volume", volume, VOLUME)?;
        self.send(Command::SetBusVolume(bus, volume))
    }

    /// 系統のミュートを切り替える。
    pub fn set_bus_muted(&self, bus: Bus, muted: bool) -> Result<(), Error> {
        self.send(Command::SetBusMuted(bus, muted))
    }

    /// マスターの音量（0〜100）を変える。
    pub fn set_master_volume(&self, volume: f32) -> Result<(), Error> {
        let volume = self.check("volume", volume, VOLUME)?;
        self.send(Command::SetMasterVolume(volume))
    }

    /// マスターのミュートを切り替える。
    pub fn set_master_muted(&self, muted: bool) -> Result<(), Error> {
        self.send(Command::SetMasterMuted(muted))
    }

    /// ダッキングの設定を変える。次に下げるか戻すときから効く。
    pub fn set_ducking(&self, mut ducking: Ducking) -> Result<(), Error> {
        ducking.depth = self.check("ducking depth", ducking.depth, VOLUME)?;
        self.send(Command::SetDucking(ducking))
    }

    /// リミッターを入れるか切る。入れている間は、合わせた音を音割れしない大きさに抑える。初めは切ってある。
    ///
    /// 出力を開く前や、デバイスが無い間に呼んでもよい。次に開く出力から効く。
    pub fn set_limiter(&self, on: bool) -> Result<(), Error> {
        self.send(Command::SetLimiter(on))
    }

    /// 系統のリバーブを変える。`None` なら外す。初めは、どの系統も無し。
    ///
    /// 系統の全部の音に掛かる。効きの割合だけを変えたときは、残響が続く。
    /// 種類を変えるか外すと、前の残響は残らない。
    ///
    /// 出力を開く前や、デバイスが無い間に呼んでもよい。次に開く出力から効く。
    pub fn set_reverb(&self, bus: Bus, reverb: Option<Reverb>) -> Result<(), Error> {
        self.check_open()?;
        self.send(Command::SetReverb(bus, check_reverb(reverb)?))
    }

    /// 開いている音・系統・マスターの状態を読む。
    pub fn status(&self) -> Reply<Snapshot> {
        self.ask(Ok(()), |(), reply| Command::Status { reply })
    }

    /// 前もって音声のデバイスを開く。最初の音が、開く時間の分だけ遅れるのを避ける。
    pub fn prepare_output(&self) -> Result<(), Error> {
        self.send(Command::PrepareOutput)
    }

    /// 開いている音を全部止めて閉じる。返事は、知らせを渡し終え、音声のデバイスを手放してから届く。
    ///
    /// 写しのどれかで先に閉じていれば、返事は [`Error::Closed`] になる。
    pub fn close(&self) -> Reply<()> {
        let (sender, reply) = self.reply();
        self.0.close(Some(sender));
        reply
    }

    /// 範囲の外の値を端に収めて、記録する。閉じた後なら、どの値でも [`Error::Closed`]。
    fn check(&self, name: &str, value: f32, range: RangeInclusive<f32>) -> Result<f32, Error> {
        self.check_open()?;
        clamp_logged(name, value, range)
    }

    fn check_open(&self) -> Result<(), Error> {
        self.0.lock().as_ref().map(|_| ()).ok_or(Error::Closed)
    }

    fn set_effect(&self, id: SoundId, change: Result<EffectChange, Error>) -> Reply<()> {
        self.ask(change, |change, reply| Command::SetEffect {
            id,
            change,
            reply,
        })
    }

    fn send(&self, command: Command) -> Result<(), Error> {
        let inbox = self.0.lock();
        let inbox = inbox.as_ref().ok_or(Error::Closed)?;
        inbox.send(Msg::Command(command)).map_err(|_| Error::Closed)
    }

    /// 検査を通った値から作った命令を送り、その返事の口を返す。
    fn ask<V, T>(
        &self,
        value: Result<V, Error>,
        command: impl FnOnce(V, ReplySender<T>) -> Command,
    ) -> Reply<T> {
        let (sender, reply) = self.reply();
        match value {
            // 送れなければ、答えの口が一緒に捨てられて「閉じている」になる。
            Ok(value) => drop(self.send(command(value, sender))),
            Err(error) => sender.send(Err(error)),
        }
        reply
    }

    fn reply<T>(&self) -> (ReplySender<T>, Reply<T>) {
        let (sender, answer) = channel();
        let engine = self.0.engine;
        (ReplySender(sender), Reply { answer, engine })
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Option<Sender<Msg>>> {
        self.inbox.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 命令がこの後ろに入らないように、口を放さずに送って外す。
    fn close(&self, reply: Option<ReplySender<()>>) {
        let mut inbox = self.lock();
        if let Some(inbox) = inbox.take() {
            // 送れないのは、エンジンが panic で先に終わったときだけ。
            let _ = inbox.send(Msg::Close(reply));
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.close(None);
    }
}

/// 命令の返事を後で受け取る口。受け取らずに捨ててもよい。
pub struct Reply<T> {
    answer: Receiver<Result<T, Error>>,
    engine: ThreadId,
}

impl<T> Reply<T> {
    /// 届いていれば返事を取り出す。まだなら `None`。
    ///
    /// 返事が届かないまま [`Mixer`] が閉じたときと、もう取り出した後は [`Error::Closed`] になる。
    pub fn try_take(&self) -> Option<Result<T, Error>> {
        match self.answer.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Error::Closed)),
        }
    }

    /// 返事が届くまで待つ。
    ///
    /// [`Mixer::open`] に渡した関数の中では、返事を作るスレッドを止めてしまうので待てない。
    /// まだ届いていなければ、記録を残して [`Error::Closed`] を返す。
    pub fn wait(self) -> Result<T, Error> {
        if thread::current().id() == self.engine {
            return self.try_take().unwrap_or_else(|| {
                tracing::error!("[mixer] a reply cannot be waited for on the engine thread");
                Err(Error::Closed)
            });
        }
        self.answer.recv().unwrap_or(Err(Error::Closed))
    }
}
