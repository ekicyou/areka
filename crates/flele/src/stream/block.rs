//! 読み手が作る音声のブロックと、その作り手。

use super::region::Checked;
use crate::reader::{ReadError, Reader};
use crate::types::Error;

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

/// 開いた音声から、頼まれるたびに次のブロックを作る。
pub(super) struct BlockMaker {
    reader: Box<dyn Reader>,
    channels: usize,
    /// 50 ミリ秒分。
    block_frames: u64,
    /// この番号の手前で終わる。`None` はファイルの終わり。
    end: Option<u64>,
    loop_start: Option<u64>,
    /// 次に渡すサンプルの番号。
    position: u64,
    /// 読み手が `position` に居ない。次のブロックの前に移る。
    displaced: bool,
    /// ファイルの終わりを見分けるために先に読んだ、`position` の 1 フレーム。
    ahead: Vec<f32>,
    seq: u64,
    finished: bool,
}

impl BlockMaker {
    /// 始まりの位置へ移った作り手を返す。
    pub(super) fn new(mut reader: Box<dyn Reader>, checked: &Checked) -> Result<Self, ReadError> {
        if checked.start != 0 {
            reader.seek(checked.start)?;
        }
        let info = reader.info();
        Ok(Self {
            channels: usize::from(info.channels.count),
            block_frames: u64::from(info.sample_rate / 20).max(1),
            end: checked.looping.map_or(info.length, |region| region.end),
            loop_start: checked.looping.map(|region| region.start),
            position: checked.start,
            displaced: false,
            ahead: Vec::new(),
            seq: 0,
            finished: false,
            reader,
        })
    }

    /// 最後のブロックを渡し終えた。
    pub(super) fn is_finished(&self) -> bool {
        self.finished
    }

    pub(super) fn next_block(&mut self) -> Result<Block, ReadError> {
        if self.displaced {
            self.reader.seek(self.position)?;
            self.displaced = false;
        }
        let left = self.end.map_or(u64::MAX, |end| end - self.position);
        let room = self.block_frames.min(left) as usize;
        // 終わりが分からない間は、続きが在るかを 1 フレーム先まで読んで見分ける。
        let wanted = room + usize::from(self.end.is_none());

        let mut frames = usize::from(!self.ahead.is_empty());
        let mut pcm = std::mem::take(&mut self.ahead);
        pcm.reserve_exact((wanted - frames) * self.channels);
        while frames < wanted {
            match self.reader.read(&mut pcm, wanted - frames)? {
                0 => break,
                added => frames += added,
            }
        }
        if self.end.is_some() && frames < room {
            return Err(ReadError(
                "the file ended before the expected position".into(),
            ));
        }
        if frames == 0 && self.loop_start.is_some() {
            return Err(ReadError("there is no audio to loop".into()));
        }
        if frames > room {
            self.ahead = pcm.split_off(room * self.channels);
            frames = room;
        }

        let start_frame = self.position;
        self.position += frames as u64;
        let at_end = match self.end {
            Some(end) => self.position == end,
            None => self.ahead.is_empty(),
        };
        let wraps = at_end && self.loop_start.is_some();
        if let Some(start) = self.loop_start.filter(|_| wraps) {
            self.position = start;
            self.displaced = true;
        }
        self.finished = at_end && !wraps;
        let seq = self.seq;
        self.seq += 1;
        Ok(Block {
            seq,
            frames: frames as u32,
            start_frame,
            last: self.finished,
            wraps,
            pcm: pcm.into_boxed_slice(),
        })
    }

    /// 次のブロックを `frame` から作る。失敗したら、続きは元の位置から作る。
    pub(super) fn seek(&mut self, frame: u64) -> Result<(), (Error, String)> {
        let info = self.reader.info();
        let refused = |error: Error| Err((error, error.to_string()));
        if !info.seekable {
            return refused(Error::NotSeekable);
        }
        if self.end.is_some_and(|end| frame >= end) {
            return refused(Error::OutOfRange);
        }
        let failure = match info.length {
            Some(_) => Error::NotSeekable,
            None => Error::OutOfRange,
        };
        self.ahead.clear();
        self.displaced = true;
        self.reader
            .seek(frame)
            .map_err(|error| (failure, error.0))?;
        self.displaced = false;
        self.position = frame;
        self.finished = false;
        Ok(())
    }
}
