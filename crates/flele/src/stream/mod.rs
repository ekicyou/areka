//! 読み手のスレッドの口（開く・ブロックを作る・ループ・シーク）。

mod block;
mod region;
#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

pub(crate) use block::Block;
use block::BlockMaker;

use crate::reader::{OpenError, Reader, SourceInfo};
use crate::types::{Error, FailureKind, Looping, Position, SoundId};

/// 読み手のスレッドの知らせをエンジンの受け口へ送る口。
pub(crate) type ReaderEventSender = Arc<dyn Fn(ReaderEvent) + Send + Sync>;

/// 読み手のスレッドを起こせない失敗。
pub(crate) type SpawnError = std::io::Error;

/// シーク先のサンプルの番号（番号・時間・差のどれで頼まれても、解いた後の値）。
pub(crate) type SeekFrame = u64;

/// 読み手のスレッドに開いてもらうもの。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenRequest {
    pub path: PathBuf,
    pub start: Position,
    pub looping: Looping,
}

/// 読み手のスレッドを起こす口。
pub(crate) trait ReaderSpawner: Send {
    /// `Err` はスレッドを起こせないとき。
    fn spawn(
        &mut self,
        id: SoundId,
        open: OpenRequest,
        events: ReaderEventSender,
    ) -> Result<Box<dyn ReaderLink>, SpawnError>;
}

/// 起こした読み手とのつなぎ。手放すと、止める伝言を送る。
pub(crate) trait ReaderLink {
    fn credit(&self, blocks: u32);
    fn seek(&self, frame: SeekFrame, generation: u32);
}

/// 読み手のスレッドからの知らせ。
#[derive(Debug)]
pub(crate) enum ReaderEvent {
    Opened {
        id: SoundId,
        info: SourceInfo,
        looping: Option<(u64, u64)>,
        start: u64,
    },
    Block {
        id: SoundId,
        generation: u32,
        block: Arc<Block>,
    },
    SeekDone {
        id: SoundId,
        generation: u32,
        result: Result<u64, Error>,
    },
    Failed {
        id: SoundId,
        kind: FailureKind,
        message: String,
    },
}

/// 音 1 つにつき 1 本のスレッドを起こす。
pub(crate) struct ThreadSpawner;

impl ReaderSpawner for ThreadSpawner {
    fn spawn(
        &mut self,
        id: SoundId,
        open: OpenRequest,
        events: ReaderEventSender,
    ) -> Result<Box<dyn ReaderLink>, SpawnError> {
        let link = start(id, open, events, crate::reader::open)?;
        Ok(Box::new(link))
    }
}

enum Message {
    Credit(u32),
    Seek { frame: SeekFrame, generation: u32 },
}

/// 手放すと受け口が閉じ、それが止める伝言になる。
struct ThreadLink(Sender<Message>);

// 送れないのはスレッドが終わった後だけで、その訳は `Failed` で届いている。
impl ReaderLink for ThreadLink {
    fn credit(&self, blocks: u32) {
        let _ = self.0.send(Message::Credit(blocks));
    }

    fn seek(&self, frame: SeekFrame, generation: u32) {
        let _ = self.0.send(Message::Seek { frame, generation });
    }
}

fn start(
    id: SoundId,
    request: OpenRequest,
    events: ReaderEventSender,
    open: impl FnOnce(&Path) -> Result<Box<dyn Reader>, OpenError> + Send + 'static,
) -> Result<ThreadLink, SpawnError> {
    let (sender, inbox) = channel();
    thread::Builder::new()
        .name(format!("audio-reader-{}", id.0))
        .spawn(move || run(id, &request, open, &inbox, &*events))?;
    Ok(ThreadLink(sender))
}

type Failure = (FailureKind, String);

/// スレッドの本体。失敗は panic も含めて、1 行の記録と 1 つの `Failed` にする。
fn run(
    id: SoundId,
    request: &OpenRequest,
    open: impl FnOnce(&Path) -> Result<Box<dyn Reader>, OpenError>,
    inbox: &Receiver<Message>,
    events: &dyn Fn(ReaderEvent),
) {
    let path = request.path.display();
    let result = catch_unwind(AssertUnwindSafe(|| serve(id, request, open, inbox, events)));
    let (kind, message) = match result {
        Ok(Ok(())) => return,
        Ok(Err((kind, message))) => {
            tracing::warn!(sound = id.0, %path, error = %message, "[reader] could not read the audio");
            (kind, message)
        }
        Err(payload) => {
            let reason = payload
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("unknown panic");
            tracing::error!(sound = id.0, %path, error = reason, "[reader] the audio reader panicked");
            (
                FailureKind::Read,
                format!("the audio reader panicked: {reason}"),
            )
        }
    };
    events(ReaderEvent::Failed { id, kind, message });
}

/// 開いてから、つなぎが手放されるまで、頼まれた数のブロックを送る。
fn serve(
    id: SoundId,
    request: &OpenRequest,
    open: impl FnOnce(&Path) -> Result<Box<dyn Reader>, OpenError>,
    inbox: &Receiver<Message>,
    events: &dyn Fn(ReaderEvent),
) -> Result<(), Failure> {
    let at_opening = |error: OpenError| (error.kind, error.message);
    let reader = open(&request.path).map_err(at_opening)?;
    let info = reader.info().clone();
    let checked = region::check(id, request, &info).map_err(at_opening)?;
    let mut maker = BlockMaker::new(reader, &checked).map_err(|error| {
        // 長さが分からない音声では、始まりの位置が外にあることがシークで初めて分かる。
        let kind = match info.length {
            Some(_) => FailureKind::Read,
            None => FailureKind::OutOfRange,
        };
        (kind, error.0)
    })?;
    events(ReaderEvent::Opened {
        id,
        info,
        looping: checked
            .looping
            .map(|region| (region.start, region.end.unwrap_or(u64::MAX))),
        start: checked.start,
    });

    let mut credit = 0u32;
    let mut generation = 0;
    loop {
        let idle = credit == 0 || maker.is_finished();
        let Some(messages) = receive(inbox, idle) else {
            return Ok(());
        };
        for message in messages {
            match message {
                Message::Credit(blocks) => credit = credit.saturating_add(blocks),
                Message::Seek {
                    frame,
                    generation: asked,
                } => {
                    let result = maker.seek(frame).map(|()| frame);
                    if result.is_ok() {
                        generation = asked;
                    }
                    let result = result.map_err(|(error, reason)| {
                        tracing::warn!(
                            sound = id.0,
                            path = %request.path.display(),
                            error = %reason,
                            "[reader] could not seek"
                        );
                        error
                    });
                    events(ReaderEvent::SeekDone {
                        id,
                        generation: asked,
                        result,
                    });
                }
            }
        }
        if credit > 0 && !maker.is_finished() {
            let block = maker
                .next_block()
                .map_err(|error| (FailureKind::Read, error.0))?;
            credit -= 1;
            events(ReaderEvent::Block {
                id,
                generation,
                block: Arc::new(block),
            });
        }
    }
}

/// 届いている伝言を全部受け取る。`wait` なら 1 つ届くまで待つ。`None` は、つなぎが手放されたとき。
fn receive(inbox: &Receiver<Message>, wait: bool) -> Option<Vec<Message>> {
    let mut messages = Vec::new();
    if wait {
        messages.push(inbox.recv().ok()?);
    }
    loop {
        match inbox.try_recv() {
            Ok(message) => messages.push(message),
            Err(TryRecvError::Empty) => return Some(messages),
            Err(TryRecvError::Disconnected) => return None,
        }
    }
}
