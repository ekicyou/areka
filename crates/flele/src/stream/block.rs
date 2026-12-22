//! 読み手が作る音声のブロック。

/// デコードした音声の一区切り。
#[derive(Debug, PartialEq)]
pub(crate) struct Block {
    pub seq: u64,
    pub frames: u32,
    /// ファイルの上の位置。
    pub start_frame: u64,
    /// 音の最後。
    pub last: bool,
    /// この後ろでループの始まりへ戻る。
    pub wraps: bool,
    pub pcm: Box<[f32]>,
}
