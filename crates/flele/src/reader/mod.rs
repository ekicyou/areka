//! 読み手の口と音声の情報（形式の見分け）。

#[cfg(any(feature = "wav", feature = "vorbis", feature = "flac", feature = "mp3"))]
mod symphonia;
#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

use crate::types::FailureKind;

/// 形式ごとの読み手の口。
pub(crate) trait Reader: Send {
    fn info(&self) -> &SourceInfo;
    /// out に最大 max_frames フレームを足し、足したフレームの数を返す。0 はファイルの終わり。
    fn read(&mut self, out: &mut Vec<f32>, max_frames: usize) -> Result<usize, ReadError>;
    /// 次の read が frame ちょうどから始まるようにする。
    fn seek(&mut self, frame: u64) -> Result<(), ReadError>;
}

/// 開いた音声の情報。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceInfo {
    pub sample_rate: u32,
    pub channels: ChannelLayout,
    /// 正しく分かるときだけ。
    pub length: Option<u64>,
    pub seekable: bool,
    pub loop_tags: Option<LoopTags>,
}

/// チャンネルの数と並び。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChannelLayout {
    pub count: u16,
    /// WAV の `dwChannelMask` と同じビット。位置が分からなければ `None`。
    pub mask: Option<u32>,
}

/// コメントのタグ `LOOPSTART`・`LOOPLENGTH`・`LOOPEND`（在った物だけ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LoopTags {
    pub start: Option<u64>,
    pub length: Option<u64>,
    pub end: Option<u64>,
}

/// 読み取りの途中の失敗。
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub(crate) struct ReadError(pub String);

/// 開くときの失敗。
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub(crate) struct OpenError {
    pub kind: FailureKind,
    pub message: String,
}
