//! 2 つ目の areka から 1 つ目への頼みと答えの形（版 1）。

use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// この areka が話す頼みの版。
pub(crate) const VERSION: u16 = 1;
/// 頭の長さ（バイト）。版が上がっても変えない。
pub(crate) const HEAD_LEN: usize = 12;
/// 頼みの本文の上限（バイト）。
pub(crate) const MAX_BODY: usize = 1024 * 1024;
/// 頼みの種類の値。
pub(crate) const KIND_REQUEST: u16 = 0x0001;

const MARK: [u8; 4] = *b"ARKB";
const CALL_GHOST: u32 = 1;
const DELETE_SOURCE: u32 = 2;
const GHOST_NONE: u8 = 0;
const GHOST_NAME: u8 = 1;
const GHOST_PATH: u8 = 2;

/// 頼みの番号（送り直しを見分ける）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestId([u8; 16]);

impl RequestId {
    /// プロセスの番号と、1970 年からの時間から作る。
    pub fn new(process_id: u32, since_epoch: Duration) -> Self {
        let nanos = since_epoch.as_nanos() as u64;
        let mut bytes = [0; 16];
        bytes[..4].copy_from_slice(&process_id.to_le_bytes());
        bytes[8..].copy_from_slice(&nanos.to_le_bytes());
        Self(bytes)
    }
}

/// 頼みが指すゴースト。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhostPoint {
    Name(String),
    /// 送る側が [`settle`](super::settle) で揃えた絶対パス。受け取った側はディスクで解決し直さない。
    Path(PathBuf),
}

/// 2 つ目の areka から 1 つ目への頼み。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootAsk {
    pub id: RequestId,
    pub ghost: Option<GhostPoint>,
    /// 入れる NAR（書いた順）。
    pub archives: Vec<PathBuf>,
    pub call_ghost: bool,
    pub delete_source: bool,
}

/// 1 つ目の答えの語。値は頭の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub(crate) enum AnswerWord {
    Accepted = 0x0101,
    Closing = 0x0102,
    VersionMismatch = 0x0103,
    TooLong = 0x0104,
    Malformed = 0x0105,
    NotPicked = 0x0106,
}

/// 頼みと答えに共通の頭。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Head {
    pub version: u16,
    pub kind: u16,
    pub body_len: u32,
}

impl Head {
    /// 答えの語。知らない種類は None。
    pub(crate) fn answer(&self) -> Option<AnswerWord> {
        use AnswerWord::*;
        [
            Accepted,
            Closing,
            VersionMismatch,
            TooLong,
            Malformed,
            NotPicked,
        ]
        .into_iter()
        .find(|word| *word as u16 == self.kind)
    }
}

/// 頭を読む。目印が違えば None。
pub(crate) fn read_head(bytes: [u8; HEAD_LEN]) -> Option<Head> {
    let [m0, m1, m2, m3, v0, v1, k0, k1, l0, l1, l2, l3] = bytes;
    ([m0, m1, m2, m3] == MARK).then(|| Head {
        version: u16::from_le_bytes([v0, v1]),
        kind: u16::from_le_bytes([k0, k1]),
        body_len: u32::from_le_bytes([l0, l1, l2, l3]),
    })
}

/// 答えの全体（頭だけ）。
pub(crate) fn answer_head(word: AnswerWord) -> [u8; HEAD_LEN] {
    head_bytes(word as u16, 0)
}

fn head_bytes(kind: u16, body_len: u32) -> [u8; HEAD_LEN] {
    let mut bytes = [0; HEAD_LEN];
    bytes[..4].copy_from_slice(&MARK);
    bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
    bytes[6..8].copy_from_slice(&kind.to_le_bytes());
    bytes[8..].copy_from_slice(&body_len.to_le_bytes());
    bytes
}

/// 頼みの全体（頭と本文）。本文が上限を超えれば、その長さを返す。
pub(crate) fn encode(ask: &BootAsk) -> Result<Vec<u8>, usize> {
    let mut frame = vec![0; HEAD_LEN];
    frame.extend(ask.id.0);
    let flags = if ask.call_ghost { CALL_GHOST } else { 0 }
        | if ask.delete_source { DELETE_SOURCE } else { 0 };
    frame.extend(flags.to_le_bytes());
    match &ask.ghost {
        None => frame.push(GHOST_NONE),
        Some(GhostPoint::Name(name)) => {
            frame.push(GHOST_NAME);
            put_text(&mut frame, name.encode_utf16());
        }
        Some(GhostPoint::Path(path)) => {
            frame.push(GHOST_PATH);
            put_path(&mut frame, path);
        }
    }
    frame.extend((ask.archives.len() as u32).to_le_bytes());
    for archive in &ask.archives {
        put_path(&mut frame, archive);
    }

    let body_len = frame.len() - HEAD_LEN;
    if body_len > MAX_BODY {
        return Err(body_len);
    }
    frame[..HEAD_LEN].copy_from_slice(&head_bytes(KIND_REQUEST, body_len as u32));
    Ok(frame)
}

fn put_path(frame: &mut Vec<u8>, path: &Path) {
    put_text(frame, path.as_os_str().encode_wide());
}

fn put_text(frame: &mut Vec<u8>, units: impl Iterator<Item = u16>) {
    let count_at = frame.len();
    frame.extend([0; 4]);
    frame.extend(units.flat_map(u16::to_le_bytes));
    let count = (frame.len() - count_at - 4) / 2;
    frame[count_at..count_at + 4].copy_from_slice(&(count as u32).to_le_bytes());
}

/// 版 1 の頼みの本文を解く。読めなければ理由を返す。
pub(crate) fn decode(body: &[u8]) -> Result<BootAsk, &'static str> {
    let mut rest = Rest(body);
    let id = RequestId(rest.array()?);
    let flags = rest.u32()?;
    if flags & !(CALL_GHOST | DELETE_SOURCE) != 0 {
        return Err("知らない旗が立っている");
    }
    let ghost = match rest.array()? {
        [GHOST_NONE] => None,
        [GHOST_NAME] => Some(GhostPoint::Name(
            String::from_utf16(&rest.text()?).map_err(|_| "名前が UTF-16 として正しくない")?,
        )),
        [GHOST_PATH] => Some(GhostPoint::Path(rest.path()?)),
        _ => return Err("ゴーストの指定の種類を知らない"),
    };
    // どの NAR も、単位の数の 4 バイトは必ず使う。
    let count = rest.count(4)?;
    let mut archives = Vec::with_capacity(count);
    for _ in 0..count {
        archives.push(rest.path()?);
    }
    if !rest.0.is_empty() {
        return Err("本文の最後に余りがある");
    }
    Ok(BootAsk {
        id,
        ghost,
        archives,
        call_ghost: flags & CALL_GHOST != 0,
        delete_source: flags & DELETE_SOURCE != 0,
    })
}

/// まだ読んでいない本文。
struct Rest<'a>(&'a [u8]);

impl Rest<'_> {
    fn array<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
        let (taken, rest) = self.0.split_first_chunk().ok_or("本文が途中で切れている")?;
        self.0 = rest;
        Ok(*taken)
    }

    fn u32(&mut self) -> Result<u32, &'static str> {
        self.array().map(u32::from_le_bytes)
    }

    /// 1 つが `least` バイト以上の物の数。残りの長さに収まらない数は断る。
    fn count(&mut self, least: usize) -> Result<usize, &'static str> {
        let count = self.u32()? as usize;
        if count > self.0.len() / least {
            return Err("書かれた数が残りの長さを超えている");
        }
        Ok(count)
    }

    fn text(&mut self) -> Result<Vec<u16>, &'static str> {
        let count = self.count(2)?;
        let (taken, rest) = self.0.split_at(count * 2);
        self.0 = rest;
        Ok(taken
            .chunks_exact(2)
            .map(|unit| u16::from_le_bytes([unit[0], unit[1]]))
            .collect())
    }

    fn path(&mut self) -> Result<PathBuf, &'static str> {
        Ok(OsString::from_wide(&self.text()?).into())
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
