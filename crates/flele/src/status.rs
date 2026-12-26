//! 読み出した状態の型。

use std::path::PathBuf;

use crate::effects::{Effects, Reverb};
use crate::types::{Bus, Looping, PlayRequest, Position, SoundId};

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
    /// 系統ごとのリバーブ（[`Bus`] の並びの順）。範囲の外の値を渡されたなら、端に収めた後の値。
    pub reverbs: [Option<Reverb>; 4],
    /// リミッターを入れているか。
    pub limiter: bool,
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
    /// 今の位置（[`Position::Frame`]）。ファイルを開くまでは、頼まれた始まりの位置。
    pub position: Position,
    /// 長さ（サンプルの数）。読み込み中と、見積もりしか無いときは `None`。
    pub length: Option<u64>,
    /// 音量（0〜100）。
    pub volume: f32,
    /// 再生速度（1〜400）。
    pub rate: f32,
    /// バランス（-100〜100）。
    pub balance: f32,
    /// 加工。範囲の外の値を渡されたなら、端に収めた後の値。
    pub effects: Effects,
    /// ループの区間（[`Looping::Range`]）か [`Looping::Off`]。ファイルを開くまでは、頼まれたループの仕方。
    /// 長さが分からない音声の全体のループは、終わりの `u64::MAX` がファイルの終わりを表す。
    pub looping: Looping,
    /// フェードの途中ならその行き先。
    pub fade: Option<FadeStatus>,
}

impl SoundStatus {
    /// 読み出した値で鳴らし直す頼みを作る。
    ///
    /// 途中のフェードは引き継がず、音量は読み出した時の値になる。
    /// ファイルを開く前に読み出した音は、頼まれた始まりの位置とループの仕方のままになる。
    pub fn to_request(&self) -> PlayRequest {
        // ループしない音は、鳴り終わりぎわに位置が長さと同じになりうる。
        // そのまま渡すと、音声の外として断られる。
        let last = self
            .length
            .map_or(u64::MAX, |length| length.saturating_sub(1));
        PlayRequest {
            volume: self.volume,
            rate: self.rate,
            balance: self.balance,
            effects: self.effects.clone(),
            start: match self.position {
                Position::Frame(frame) => Position::Frame(frame.min(last)),
                time => time,
            },
            looping: self.looping,
            paused: self.paused,
            ..PlayRequest::new(self.path.clone(), self.bus)
        }
    }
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
