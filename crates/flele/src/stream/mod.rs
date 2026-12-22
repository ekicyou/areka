//! 読み手のスレッドの口（開く・ブロックを作る・ループ・シーク）。

mod block;
mod region;
#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

pub(crate) use block::Block;

use crate::reader::SourceInfo;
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
