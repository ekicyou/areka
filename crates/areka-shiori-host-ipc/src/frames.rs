//! 札の中身の枠（load-ack・LOAD・v4 の呼び出し・問い合わせ・log）と問い合わせの締め切り。
//!
//! 境界を越えるのはバイト列だけで、数は全部リトルエンディアンの固定の幅。
//! 時刻は引数で受け、この中では時計を呼ばない。

use core::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;

use crate::{IpcError, MsgTag, SendFlavor, send_cds};

/// 枠の読みの失敗（呼び手が記録して捨てる）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    TooShort { need: usize, actual: usize },
    UnknownValue(u8),
    InvalidUtf8,
}

/// load-ack の 1 バイト。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadAck {
    Failed = 0,
    Legacy = 1,
    V3Compat = 3,
    V4 = 4,
}

impl LoadAck {
    pub const fn as_byte(self) -> u8 {
        self as u8
    }

    /// load-ack の枠（1 バイト）を読む。
    pub fn from_frame(frame: &[u8]) -> Result<LoadAck, FrameError> {
        match first_byte(frame)? {
            0 => Ok(LoadAck::Failed),
            1 => Ok(LoadAck::Legacy),
            3 => Ok(LoadAck::V3Compat),
            4 => Ok(LoadAck::V4),
            other => Err(FrameError::UnknownValue(other)),
        }
    }
}

/// v4 の呼び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum V4Method {
    Request = 0,
    Notify = 1,
}

/// 同期の問い合わせ 1 つの上限の製品の値（helper が使う。親は枠の締め切りに従う）。
pub const QUERY_TIMEOUT: Duration = Duration::from_secs(10);
/// 枠の締め切りを、helper の送りの上限より手前に置く幅（親が先にやめる）。
pub const QUERY_GUARD: Duration = Duration::from_millis(100);

fn first_byte(frame: &[u8]) -> Result<u8, FrameError> {
    frame
        .first()
        .copied()
        .ok_or(FrameError::TooShort { need: 1, actual: 0 })
}

fn split_head(frame: &[u8], need: usize) -> Result<(&[u8], &[u8]), FrameError> {
    if frame.len() < need {
        return Err(FrameError::TooShort {
            need,
            actual: frame.len(),
        });
    }
    Ok(frame.split_at(need))
}

fn utf8(bytes: &[u8]) -> Result<&str, FrameError> {
    core::str::from_utf8(bytes).map_err(|_| FrameError::InvalidUtf8)
}

fn u32_at(head: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(head[at..at + 4].try_into().expect("4 bytes"))
}

/// LOAD の中身を組む（受信窓なしは 0 バイト）。
pub fn encode_load_params(inbox_hwnd: Option<u32>) -> Vec<u8> {
    inbox_hwnd.map_or_else(Vec::new, |h| h.to_le_bytes().to_vec())
}

/// LOAD の中身を読む。4 バイト以外は受信窓なしとして読む。
pub fn decode_load_params(frame: &[u8]) -> Result<Option<u32>, FrameError> {
    Ok(<[u8; 4]>::try_from(frame).ok().map(u32::from_le_bytes))
}

pub fn encode_v4_call(method: V4Method, headers: &str) -> Vec<u8> {
    let mut out = vec![method as u8];
    out.extend_from_slice(headers.as_bytes());
    out
}

pub fn decode_v4_call(frame: &[u8]) -> Result<(V4Method, &str), FrameError> {
    let method = match first_byte(frame)? {
        0 => V4Method::Request,
        1 => V4Method::Notify,
        other => return Err(FrameError::UnknownValue(other)),
    };
    Ok((method, utf8(&frame[1..])?))
}

pub fn encode_v4_reply(status: i32, body: &[u8]) -> Vec<u8> {
    let mut out = status.to_le_bytes().to_vec();
    out.extend_from_slice(body);
    out
}

pub fn decode_v4_reply(frame: &[u8]) -> Result<(i32, &[u8]), FrameError> {
    let (head, body) = split_head(frame, 4)?;
    Ok((u32_at(head, 0) as i32, body))
}

pub fn encode_host_query(seq: u32, deadline_tick: u64, text: &str) -> Vec<u8> {
    let mut out = seq.to_le_bytes().to_vec();
    out.extend_from_slice(&deadline_tick.to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

pub fn decode_host_query(frame: &[u8]) -> Result<(u32, u64, &str), FrameError> {
    let (head, text) = split_head(frame, 12)?;
    let deadline = u64::from_le_bytes(head[4..12].try_into().expect("8 bytes"));
    Ok((u32_at(head, 0), deadline, utf8(text)?))
}

pub fn encode_host_reply(seq: u32, status: i32, body: &str) -> Vec<u8> {
    let mut out = seq.to_le_bytes().to_vec();
    out.extend_from_slice(&status.to_le_bytes());
    out.extend_from_slice(body.as_bytes());
    out
}

pub fn decode_host_reply(frame: &[u8]) -> Result<(u32, i32, &str), FrameError> {
    let (head, body) = split_head(frame, 8)?;
    Ok((u32_at(head, 0), u32_at(head, 4) as i32, utf8(body)?))
}

pub fn encode_host_log(level: i32, text: &str) -> Vec<u8> {
    let mut out = level.to_le_bytes().to_vec();
    out.extend_from_slice(text.as_bytes());
    out
}

pub fn decode_host_log(frame: &[u8]) -> Result<(i32, &str), FrameError> {
    let (head, text) = split_head(frame, 4)?;
    Ok((u32_at(head, 0) as i32, utf8(text)?))
}

/// 純粋: 今の時刻（`GetTickCount64`）と上限から枠の締め切りを決める。
pub fn query_deadline(now_tick: u64, timeout: Duration) -> u64 {
    let ms = timeout.saturating_sub(QUERY_GUARD).as_millis();
    now_tick.saturating_add(u64::try_from(ms).unwrap_or(u64::MAX))
}

/// 純粋: 締め切りまでの残り。ちょうど・過ぎていれば None。
pub fn remaining(now_tick: u64, deadline_tick: u64) -> Option<Duration> {
    deadline_tick
        .checked_sub(now_tick)
        .filter(|d| *d > 0)
        .map(Duration::from_millis)
}

/// 上限で戻っても枠と中身を解放しない送り（応答の向きの旗・上限時間だけで待つ）。
///
/// `Err(IpcError::Timeout)` のとき、受け手の手続きは送りが戻った後もまだ中身を読むことがある
/// （同じプロセスの中では WM_COPYDATA は写されずポインタがそのまま渡る）。そのときだけ枠と
/// 中身を手放して読む先を生かす（漏れるのはその 1 通ぶん）。ほかの戻りでは解放する。
pub fn send_copydata_detached(
    target: HWND,
    self_hwnd: HWND,
    tag: MsgTag,
    payload: Vec<u8>,
    timeout: Duration,
) -> Result<(), IpcError> {
    let cds = COPYDATASTRUCT {
        dwData: tag.as_u32() as usize,
        cbData: payload.len() as u32,
        lpData: payload.as_ptr() as *mut core::ffi::c_void,
    };
    let held = Box::new((cds, payload));
    let result = send_cds(SendFlavor::Response, target, self_hwnd, &held.0, timeout);
    if matches!(result, Err(IpcError::Timeout)) {
        Box::leak(held);
    }
    result
}
