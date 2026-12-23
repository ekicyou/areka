//! 始まりの位置とループの区間の検査。

#[cfg(test)]
#[path = "region_tests.rs"]
mod tests;

use super::OpenRequest;
use crate::reader::{LoopTags, OpenError, SourceInfo};
use crate::types::{FailureKind, Looping, Position, SoundId, time_to_frame};

/// 検査を通った後の、始まりの位置とループの区間。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Checked {
    pub start: u64,
    pub looping: Option<Region>,
}

/// ループの区間（終わりの番号は含まない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Region {
    pub start: u64,
    /// `None` はファイルの終わり（長さが分からない音声の全体）。
    pub end: Option<u64>,
}

/// 頼みの始まりの位置とループを、開いた音声の情報に照らす。
pub(crate) fn check(
    id: SoundId,
    open: &OpenRequest,
    info: &SourceInfo,
) -> Result<Checked, OpenError> {
    let looping = match open.looping {
        Looping::Off => None,
        Looping::Whole => Some(usable(whole(info), info)?),
        Looping::Range { start, end } => {
            let end = Some(end);
            Some(usable(Region { start, end }, info)?)
        }
        Looping::FromTags => Some(
            match info.loop_tags.and_then(tagged).map(|r| usable(r, info)) {
                Some(Ok(region)) => region,
                _ => {
                    let region = usable(whole(info), info)?;
                    tracing::warn!(
                        sound = id.0,
                        path = %open.path.display(),
                        "[reader] no usable loop tags; looping the whole file"
                    );
                    region
                }
            },
        ),
    };

    let frame = match open.start {
        Position::Frame(frame) => Some(frame),
        Position::Time(time) => u64::try_from(time_to_frame(time, info.sample_rate)).ok(),
    };
    // 0 は空の音声でも受ける（頼みの既定の値）。
    let mut start = frame
        .filter(|&frame| frame == 0 || info.length.is_none_or(|length| frame < length))
        .ok_or_else(|| out_of_range("start position"))?;
    if start != 0 && !info.seekable {
        tracing::warn!(
            sound = id.0,
            path = %open.path.display(),
            "[reader] audio is not seekable; starting from the beginning"
        );
        start = 0;
    }
    let end = looping.and_then(|region| region.end);
    if end.is_some_and(|end| start >= end) {
        return Err(out_of_range("start position"));
    }
    Ok(Checked { start, looping })
}

fn whole(info: &SourceInfo) -> Region {
    Region {
        start: 0,
        end: info.length,
    }
}

fn tagged(tags: LoopTags) -> Option<Region> {
    let start = tags.start?;
    let end = match tags.length {
        Some(length) => start.checked_add(length),
        None => tags.end,
    }?;
    Some(Region {
        start,
        end: Some(end),
    })
}

/// 始まりが終わりより前で、分かる長さの中に在る区間だけを通す。
/// 長さが分からないときの終わり `u64::MAX` は、ファイルの終わり。
fn usable(region: Region, info: &SourceInfo) -> Result<Region, OpenError> {
    let inside = region
        .end
        .is_none_or(|end| region.start < end && info.length.is_none_or(|length| end <= length));
    let end = region
        .end
        .filter(|&end| info.length.is_some() || end != u64::MAX);
    inside
        .then_some(Region { end, ..region })
        .ok_or_else(|| out_of_range("loop region"))
}

fn out_of_range(what: &str) -> OpenError {
    OpenError {
        kind: FailureKind::OutOfRange,
        message: format!("the {what} is outside the audio"),
    }
}
