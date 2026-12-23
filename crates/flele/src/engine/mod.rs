//! エンジンのスレッドの入口と、その受け口に入る伝言。

mod core;
#[cfg(test)]
mod core_test_support;
mod duck;
mod finish;
mod gain;
mod limits;
mod output_state;
mod routing;
mod sound;

use std::sync::mpsc::Sender;

use crate::output::OutputEvent;
use crate::status::Snapshot;
use crate::stream::ReaderEvent;
use crate::types::{Bus, Ducking, Error, Fade, PlayRequest, SeekTo, SoundId};

/// エンジンの受け口に入る伝言。
pub(crate) enum Msg {
    Command(Command),
    /// `from` は、合図を出した出力の番号。
    Output {
        from: u64,
        event: OutputEvent,
    },
    Reader(ReaderEvent),
    /// 開いている音を全部止めて、片付ける。後から届く命令には答えない。
    Close,
}

/// 呼び手からの命令。
pub(crate) enum Command {
    /// `id` は、まだ使っていない番号。
    Play {
        id: SoundId,
        request: PlayRequest,
    },
    Stop {
        id: SoundId,
        reply: ReplySender<()>,
    },
    Pause {
        id: SoundId,
        reply: ReplySender<()>,
    },
    Resume {
        id: SoundId,
        reply: ReplySender<()>,
    },
    /// 答えは、読み手が移り終えてから届く。
    Seek {
        id: SoundId,
        to: SeekTo,
        reply: ReplySender<()>,
    },
    SetVolume {
        id: SoundId,
        volume: f32,
        reply: ReplySender<()>,
    },
    SetRate {
        id: SoundId,
        rate: f32,
        reply: ReplySender<()>,
    },
    SetBalance {
        id: SoundId,
        balance: f32,
        reply: ReplySender<()>,
    },
    Fade {
        id: SoundId,
        fade: Fade,
        reply: ReplySender<()>,
    },
    SetBusVolume(Bus, f32),
    SetBusMuted(Bus, bool),
    SetMasterVolume(f32),
    SetMasterMuted(bool),
    SetDucking(Ducking),
    /// 最初の音の前に、出力を組み立てておく。
    PrepareOutput,
    Status {
        reply: ReplySender<Snapshot>,
    },
}

/// 命令の答えを 1 回だけ送る口。答えずに手放すことは「閉じている」を表す。
pub(crate) struct ReplySender<T>(pub(crate) Sender<Result<T, Error>>);

impl<T> ReplySender<T> {
    fn send(self, result: Result<T, Error>) {
        // 答えを受け取らずに捨てた呼び手には、送れなくてよい。
        let _ = self.0.send(result);
    }
}
