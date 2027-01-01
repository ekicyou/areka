//! 公開の値の型・知らせ・誤りと、時間と値の換算。

use std::ops::RangeInclusive;
use std::path::PathBuf;

use crate::effects::Effects;

const TICKS_PER_SEC: i128 = 10_000_000;

/// 音量・ダッキングの深さ・響きの効きの割合の範囲（百分率）。
pub(crate) const VOLUME: RangeInclusive<f32> = 0.0..=100.0;
/// 再生速度の範囲（百分率）。
pub(crate) const RATE: RangeInclusive<f32> = 1.0..=400.0;
/// バランス・定位の左右の範囲（百分率）。
pub(crate) const BALANCE: RangeInclusive<f32> = -100.0..=100.0;
/// 定位の距離の範囲。
pub(crate) const DISTANCE: RangeInclusive<f32> = 0.0..=f32::MAX;
/// EQ の帯域とプリアンプのゲインの範囲（dB）。
pub(crate) const DECIBEL: RangeInclusive<f32> = -24.0..=24.0;
/// こもらせるフィルタの周波数の範囲（Hz）。
pub(crate) const FREQUENCY: RangeInclusive<f32> = 20.0..=20_000.0;

/// 範囲の外の値を端に収める。NaN は [`Error::InvalidValue`]。
pub(crate) fn clamp_value(value: f32, range: RangeInclusive<f32>) -> Result<f32, Error> {
    if value.is_nan() {
        return Err(Error::InvalidValue);
    }
    Ok(value.clamp(*range.start(), *range.end()))
}

/// 全部の値を端に収め、外の値が在れば警告を 1 行だけ残す。
pub(crate) fn clamp_all(
    name: &str,
    values: &mut [f32],
    range: RangeInclusive<f32>,
) -> Result<(), Error> {
    let mut first = None;
    for value in values {
        let used = clamp_value(*value, range.clone())?;
        if used != *value {
            first.get_or_insert((*value, used));
            *value = used;
        }
    }
    if let Some((value, used)) = first {
        tracing::warn!(value, used, "[mixer] the {name} is out of range");
    }
    Ok(())
}

/// 1 つの値の [`clamp_all`]。
pub(crate) fn clamp_logged(
    name: &str,
    value: f32,
    range: RangeInclusive<f32>,
) -> Result<f32, Error> {
    let mut values = [value];
    clamp_all(name, &mut values, range)?;
    Ok(values[0])
}

/// 時間（100ns）をサンプルの番号へ。
pub(crate) fn time_to_frame(time: i64, sample_rate: u32) -> i64 {
    div_round(i128::from(time) * i128::from(sample_rate), TICKS_PER_SEC)
}

/// 最も近い整数（中間は 0 から遠い側）。`i64` の外は端に収める。`den` は正。
fn div_round(num: i128, den: i128) -> i64 {
    let rounded = (num + num.signum() * (den / 2)) / den;
    rounded.clamp(i64::MIN.into(), i64::MAX.into()) as i64
}

/// 音を入れる系統。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bus {
    /// BGM。
    Bgm,
    /// ボイス。
    Voice,
    /// 効果音。
    Effect,
    /// 環境音。
    Ambient,
}

/// 鳴らした音の番号。新しい音ほど大きい。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SoundId(pub(crate) u64);

/// 鳴らす頼み。[`PlayRequest::new`] で既定の値を作り、欄を書き換えて使う。
#[derive(Clone, Debug, PartialEq)]
pub struct PlayRequest {
    /// ファイルのパス。
    pub path: PathBuf,
    /// 系統。
    pub bus: Bus,
    /// 音量（0〜100）。
    pub volume: f32,
    /// 再生速度（1〜400）。
    pub rate: f32,
    /// バランス（-100〜100）。
    pub balance: f32,
    /// 加工。最初のサンプルから効く。
    pub effects: Effects,
    /// 始まりの位置。
    pub start: Position,
    /// ループ。
    pub looping: Looping,
    /// 一時停止で始めるか。
    pub paused: bool,
    /// フェードイン。
    pub fade_in: Option<FadeIn>,
}

impl PlayRequest {
    /// 既定の値の頼みを作る（音量 100・速度 100・バランス 0・加工なし・先頭から・ループなし）。
    pub fn new(path: impl Into<PathBuf>, bus: Bus) -> Self {
        Self {
            path: path.into(),
            bus,
            volume: 100.0,
            rate: 100.0,
            balance: 0.0,
            effects: Effects::default(),
            start: Position::Frame(0),
            looping: Looping::Off,
            paused: false,
            fade_in: None,
        }
    }
}

/// 音声の中の位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    /// サンプルの番号（チャンネルをまとめて 1）。
    Frame(u64),
    /// 先頭からの時間（100ns）。
    Time(i64),
}

/// ループの仕方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looping {
    /// ループしない。
    Off,
    /// ファイルの全体。
    Whole,
    /// サンプルの番号の区間。長さが分からない音声では、終わりの `u64::MAX` はファイルの終わりを表す。
    Range {
        /// 区間の始まり。
        start: u64,
        /// 区間の終わり（この番号は含まない）。
        end: u64,
    },
    /// ファイルのコメントのタグから読む。
    FromTags,
}

/// シークの行き先。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeekTo {
    /// サンプルの番号。
    Frame(u64),
    /// 先頭からの時間（100ns）。
    Time(i64),
    /// 今の位置からの差（100ns）。
    TimeDelta(i64),
}

/// フェードの命令。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    /// 目標の音量（0〜100）。
    pub target: f32,
    /// 長さ（100ns）。
    pub duration: i64,
    /// 命令の時刻（[`now`](crate::now) と同じ物差し）。
    pub at: i64,
    /// 終わったら止めるか。
    pub stop_at_end: bool,
}

/// フェードインの指定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FadeIn {
    /// 長さ（100ns）。
    pub duration: i64,
    /// 命令の時刻（[`now`](crate::now) と同じ物差し）。
    pub at: i64,
}

/// ダッキングの設定。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ducking {
    /// 下げた先の割合（0〜100。100 なら下げず、0 なら聞こえなくなる）。
    pub depth: f32,
    /// 下げる時間（100ns）。
    pub attack: i64,
    /// 戻す時間（100ns）。
    pub release: i64,
}

impl Default for Ducking {
    fn default() -> Self {
        Self {
            depth: 40.0,
            attack: 2_000_000,
            release: 6_000_000,
        }
    }
}

/// 呼び手へ届く知らせ。`time` は起きた時刻（100ns）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// 音が終わった。1 つの音に 1 回だけ届く。
    Ended {
        /// 音の番号。
        id: SoundId,
        /// 終わった時刻。
        time: i64,
        /// 終わりの理由。
        reason: EndReason,
    },
    /// ループの区間の始まりへ戻った。
    Looped {
        /// 音の番号。
        id: SoundId,
        /// 戻った時刻。
        time: i64,
    },
}

/// 音が終わった理由。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// 最後まで鳴った。
    Completed,
    /// 止められた。
    Stopped,
    /// 失敗した。
    Failed {
        /// 失敗の種類。
        kind: FailureKind,
        /// 説明の文。
        message: String,
    },
}

/// 音の失敗の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// 開けない。
    Open,
    /// 形式を読めない。
    Unsupported,
    /// 途中で読めなくなった。
    Read,
    /// 上限。
    Limit,
    /// 渡された値が音声の外。
    OutOfRange,
}

/// 曲のタグ。取れない項目は `None`。
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tags {
    /// 題名。
    pub title: Option<String>,
    /// 歌手。複数在れば `; ` でつなぐ。
    pub artist: Option<String>,
    /// アルバムの歌手。複数在れば `; ` でつなぐ。
    pub album_artist: Option<String>,
    /// アルバム。
    pub album: Option<String>,
    /// ジャンル。複数在れば `; ` でつなぐ。
    pub genre: Option<String>,
    /// 年（4 桁の西暦）。
    pub year: Option<u16>,
    /// 曲番号。総数は含まない。
    pub track: Option<u64>,
    /// 表紙の画像。
    pub artwork: Option<Artwork>,
}

/// 表紙の画像。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artwork {
    /// 画像の種類（`image/jpeg` など）。ファイルから分からなければ `None`。
    pub media_type: Option<String>,
    /// 画像のファイルの中身。
    pub data: Vec<u8>,
}

/// 呼び手の口が返す誤り。
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// 閉じた後の命令。
    #[error("the mixer is closed")]
    Closed,
    /// 数でない値。
    #[error("the value is not a number")]
    InvalidValue,
    /// 加工に使えない値（EQ の個数、バンドパスの端の順）。
    #[error("the effect value is not usable")]
    InvalidEffect,
    /// 知らない番号か、終わった音。
    #[error("no such sound")]
    NoSuchSound,
    /// 位置が音声の外。
    #[error("the position is out of range")]
    OutOfRange,
    /// シークできない音声。
    #[error("the sound is not seekable")]
    NotSeekable,
    /// 上限に達した。
    #[error("too many sounds")]
    Limit,
    /// エンジンのスレッドを起こせない。
    #[error("could not start the engine thread")]
    Thread,
}

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
