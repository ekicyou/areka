//! 読み出した状態の型。

use std::path::PathBuf;

use crate::types::{Bus, SoundId};

/// ある時刻のミキサーの状態。
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    /// この状態を読んだ時刻（100ns）。
    pub time: i64,
    /// マスター。
    pub master: BusStatus,
    /// 系統ごと（[`Bus`] の並びの順）。
    pub buses: [BusStatus; 4],
    /// BGM に掛けている割合（0〜100）。
    pub duck: f32,
    /// 開いている音。新しく鳴らした順。
    pub sounds: Vec<SoundStatus>,
}

/// 系統かマスターの音量とミュート。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BusStatus {
    /// 音量（0〜100）。
    pub volume: f32,
    /// ミュートしているか。
    pub muted: bool,
}

impl Default for BusStatus {
    fn default() -> Self {
        Self {
            volume: 100.0,
            muted: false,
        }
    }
}

/// 開いている音 1 つの状態。
#[derive(Clone, Debug, PartialEq)]
pub struct SoundStatus {
    /// 番号。
    pub id: SoundId,
    /// 系統。
    pub bus: Bus,
    /// ファイルのパス。
    pub path: PathBuf,
    /// 読み込み中か。
    pub loading: bool,
    /// 一時停止しているか（読み込み中でも持つ）。
    pub paused: bool,
    /// サンプリング周波数。読み込み中は `None`。
    pub sample_rate: Option<u32>,
    /// 位置（サンプルの番号）。読み込み中は `None`。
    pub position: Option<u64>,
    /// 長さ（サンプルの数）。見積もりしか無ければ `None`。
    pub length: Option<u64>,
    /// 音量（0〜100）。
    pub volume: f32,
    /// 再生速度（1〜400）。
    pub rate: f32,
    /// バランス（-100〜100）。
    pub balance: f32,
    /// ループの区間（始まりと終わり）。ループしなければ `None`。
    /// 長さが分からない音声の全体のループは、終わりの `u64::MAX` がファイルの終わりを表す。
    pub looping: Option<(u64, u64)>,
    /// フェードの途中ならその行き先。
    pub fade: Option<FadeStatus>,
}

/// 途中のフェードの行き先。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeStatus {
    /// 目標の音量（0〜100）。
    pub target: f32,
    /// 終わりの時刻（100ns）。
    pub end: i64,
    /// 終わったら止めるか。
    pub stop_at_end: bool,
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
