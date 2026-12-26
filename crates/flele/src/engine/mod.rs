//! エンジンのスレッドの入口と、その受け口に入る伝言。

mod core;
#[cfg(test)]
mod core_test_support;
mod duck;
mod effects;
mod finish;
mod gain;
mod limits;
mod output_state;
mod reverb;
mod routing;
mod sound;
#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
#[cfg(test)]
pub(crate) mod thread_test_support;

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use self::core::Core;
pub(crate) use self::effects::EffectChange;
use crate::effects::{Loudness, Reverb};
use crate::output::{OutputEvent, OutputFactory};
use crate::status::Snapshot;
use crate::stream::{ReaderEvent, ReaderSpawner};
use crate::types::{Bus, Ducking, Error, Fade, Notice, PlayRequest, SeekTo, SoundId};

/// 伝言が続けて届いても、これだけ処理したら、音量を書いて知らせを渡す（100ns）。
/// 音量を 20 ミリ秒以下の間隔で書けるように、音声の処理の区切り（普通は 10 ミリ秒）より短くする。
const BATCH: i64 = 50_000;

/// エンジンのスレッドを起こし、その受け口を返す。知らせは、そのスレッドの上で `sink` へ渡す。
pub(crate) fn spawn(
    outputs: Box<dyn OutputFactory>,
    readers: Box<dyn ReaderSpawner>,
    sink: impl FnMut(Notice) + Send + 'static,
) -> io::Result<(Sender<Msg>, JoinHandle<()>)> {
    let (sender, inbox) = channel();
    let own = sender.clone();
    let thread = thread::Builder::new().name("mixer".into()).spawn(move || {
        // 出力はスレッドを移れないので、それを持つ `Core` も、作る所から捨てる所までこの上に置く。
        run(Core::new(outputs, readers, own), inbox, crate::now, sink);
    })?;
    Ok((sender, thread))
}

/// スレッドの本体。閉じ終わるまで動かし、持ち物を全部捨ててから、閉じる命令に答える。
fn run(core: Core, inbox: Receiver<Msg>, clock: fn() -> i64, sink: impl FnMut(Notice)) {
    match catch_unwind(AssertUnwindSafe(|| serve(core, inbox, clock, sink))) {
        Ok(Some(reply)) => reply.send(Ok(())),
        Ok(None) => {}
        // 受け口が捨てられたので、答えを待つ命令も、これからの命令も「閉じている」になる。
        Err(_) => tracing::error!(
            "[mixer] the engine thread panicked; its open sounds end without a notice"
        ),
    }
}

/// 閉じ終わるまで伝言と締め切りを処理し、閉じる命令の答えの口を返す。
fn serve(
    mut core: Core,
    inbox: Receiver<Msg>,
    clock: fn() -> i64,
    mut sink: impl FnMut(Notice),
) -> Option<ReplySender<()>> {
    let mut closer = None;
    // 出力が壊れて閉じ終わるのは `flush` の中だけで、その後は起きる締め切りが無い。
    while !core.is_closed() {
        // `core` も送り口を持つので、受け口が切れることは無い。
        let mut next = match core.next_deadline() {
            None => inbox.recv().ok(),
            Some(deadline) => {
                let ticks = deadline.saturating_sub(clock()).max(0) as u64;
                let wait = Duration::from_micros(ticks.div_ceil(10));
                inbox.recv_timeout(wait).ok()
            }
        };
        let until = clock() + BATCH;
        loop {
            let Some(mut msg) = next else {
                // 締め切りより先に起きた合図が残っていないと分かってから、締め切りを片付ける。
                core.on_deadline(clock());
                break;
            };
            if let Msg::Close(reply) = &mut msg {
                closer = reply.take();
            }
            core.handle(msg, clock());
            if clock() >= until {
                break;
            }
            next = inbox.try_recv().ok();
        }
        core.flush(clock());
        for notice in core.drain_notices() {
            sink(notice);
        }
    }
    closer
}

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
    /// 答えの口は、`Core` を捨てた後に答えるスレッドの本体が、先に抜き取る。
    Close(Option<ReplySender<()>>),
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
    SetEffect {
        id: SoundId,
        change: EffectChange,
        reply: ReplySender<()>,
    },
    Loudness {
        id: SoundId,
        reply: ReplySender<Option<Loudness>>,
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
    SetLimiter(bool),
    SetReverb(Bus, Option<Reverb>),
    /// 最初の音の前に、出力を組み立てておく。
    PrepareOutput,
    Status {
        reply: ReplySender<Snapshot>,
    },
}

/// 命令の答えを 1 回だけ送る口。答えずに手放すことは「閉じている」を表す。
pub(crate) struct ReplySender<T>(pub(crate) Sender<Result<T, Error>>);

impl<T> ReplySender<T> {
    pub(crate) fn send(self, result: Result<T, Error>) {
        // 答えを受け取らずに捨てた呼び手には、送れなくてよい。
        let _ = self.0.send(result);
    }
}
