//! 音の加工（定位・EQ・こもらせるフィルタ・リバーブ）と測った音量の型、値の検査。

use crate::types::{BALANCE, DECIBEL, DISTANCE, Error, FREQUENCY, VOLUME, clamp_all, clamp_logged};

/// 音 1 つに掛ける加工。`Default` は何も掛けない。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    /// 定位。`None` なら定位しない。
    pub placement: Option<Placement>,
    /// 低い帯域から順のゲイン（dB・-24〜24）。0・5・10・15・31 個。
    pub equalizer: Vec<f32>,
    /// プリアンプ（dB・-24〜24）。
    pub preamp: f32,
    /// こもらせるフィルタ。`None` なら掛けない。
    pub muffle: Option<Muffle>,
    /// 音量を測るか。
    pub metered: bool,
}

/// 音が聞こえる方向と遠さ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// 左右（-100 は左、0 は正面、100 は右）。
    pub side: f32,
    /// 距離（0 以上。1 以下では小さくならない）。
    pub distance: f32,
}

/// こもらせるフィルタ。周波数は Hz で 20〜20,000。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Muffle {
    /// 境目より高い成分を減らす。
    LowPass {
        /// 境目の周波数。
        cutoff: f32,
    },
    /// 2 つの端の間の成分を残す。下の端は上の端より低くする。
    BandPass {
        /// 下の端の周波数。
        low: f32,
        /// 上の端の周波数。
        high: f32,
    },
}

/// 系統 1 つに掛けるリバーブ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reverb {
    /// 響きの種類。
    pub preset: ReverbPreset,
    /// 効きの割合（0〜100。0 は元の音だけ、100 は響きだけ）。
    pub mix: f32,
}

/// 響きの種類（I3DL2 のプリセット）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReverbPreset {
    /// 汎用。
    Generic,
    /// 防音の小部屋。
    PaddedCell,
    /// 部屋。
    Room,
    /// 浴室。
    Bathroom,
    /// 居間。
    LivingRoom,
    /// 石の部屋。
    StoneRoom,
    /// 講堂。
    Auditorium,
    /// コンサートホール。
    ConcertHall,
    /// 洞窟。
    Cave,
    /// 競技場。
    Arena,
    /// 格納庫。
    Hangar,
    /// じゅうたん敷きの廊下。
    CarpetedHallway,
    /// 廊下。
    Hallway,
    /// 石の回廊。
    StoneCorridor,
    /// 路地。
    Alley,
    /// 森。
    Forest,
    /// 街。
    City,
    /// 山。
    Mountains,
    /// 採石場。
    Quarry,
    /// 平原。
    Plain,
    /// 駐車場。
    ParkingLot,
    /// 下水管。
    SewerPipe,
    /// 水の中。
    Underwater,
    /// 小さい部屋。
    SmallRoom,
    /// 中くらいの部屋。
    MediumRoom,
    /// 大きい部屋。
    LargeRoom,
    /// 中くらいのホール。
    MediumHall,
    /// 大きいホール。
    LargeHall,
    /// 鉄板リバーブ。
    Plate,
}

/// 測った音量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// 実効値（0〜100。0 は無音）。
    pub value: f32,
    /// その音を処理した時刻（[`now`](crate::now) と同じ物差し）。
    pub time: i64,
}

/// 加工の全部の欄を検査して、端に収めた値を返す。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "鳴らす頼みに加工が入るまで使い手が無い")
)]
pub(crate) fn check_effects(effects: Effects) -> Result<Effects, Error> {
    Ok(Effects {
        placement: check_placement(effects.placement)?,
        equalizer: check_equalizer(effects.equalizer)?,
        preamp: check_preamp(effects.preamp)?,
        muffle: check_muffle(effects.muffle)?,
        metered: effects.metered,
    })
}

pub(crate) fn check_placement(placement: Option<Placement>) -> Result<Option<Placement>, Error> {
    let Some(Placement { side, distance }) = placement else {
        return Ok(None);
    };
    Ok(Some(Placement {
        side: clamp_logged("side", side, BALANCE)?,
        distance: clamp_logged("distance", distance, DISTANCE)?,
    }))
}

pub(crate) fn check_equalizer(mut gains: Vec<f32>) -> Result<Vec<f32>, Error> {
    if !matches!(gains.len(), 0 | 5 | 10 | 15 | 31) {
        return Err(Error::InvalidEffect);
    }
    clamp_all("equalizer gain", &mut gains, DECIBEL)?;
    Ok(gains)
}

pub(crate) fn check_preamp(gain: f32) -> Result<f32, Error> {
    clamp_logged("preamp", gain, DECIBEL)
}

pub(crate) fn check_muffle(muffle: Option<Muffle>) -> Result<Option<Muffle>, Error> {
    let frequency = |name, value| clamp_logged(name, value, FREQUENCY);
    Ok(match muffle {
        None => None,
        Some(Muffle::LowPass { cutoff }) => Some(Muffle::LowPass {
            cutoff: frequency("cutoff frequency", cutoff)?,
        }),
        Some(Muffle::BandPass { low, high }) => {
            let low = frequency("lower cutoff frequency", low)?;
            let high = frequency("upper cutoff frequency", high)?;
            if low >= high {
                return Err(Error::InvalidEffect);
            }
            Some(Muffle::BandPass { low, high })
        }
    })
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "響きを変える口ができるまで使い手が無い")
)]
pub(crate) fn check_reverb(reverb: Option<Reverb>) -> Result<Option<Reverb>, Error> {
    let Some(Reverb { preset, mix }) = reverb else {
        return Ok(None);
    };
    let mix = clamp_logged("reverb mix", mix, VOLUME)?;
    Ok(Some(Reverb { preset, mix }))
}

#[cfg(test)]
#[path = "effects_tests.rs"]
mod tests;
