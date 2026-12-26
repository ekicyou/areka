//! EQ の帯域の表と、帯域の重なりを補正した係数。

#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "使い手の音の加工を、元の voice にまだ挿していない"
    )
)]

#[cfg(test)]
#[path = "equalizer_tests.rs"]
mod tests;

use super::section::{Section, usable};

/// 補正をやめてよい誤差（dB）。
const TOLERANCE: f64 = 0.01;

/// 補正を繰り返す回数の上限。
const MAX_STEPS: usize = 20;

/// 1 帯域のゲインの端（dB）。補正が収まらないときも、段の値を有限に保つ。
const MAX_LEVEL: f64 = 120.0;

const FIVE: [f32; 5] = [63.0, 250.0, 1_000.0, 4_000.0, 16_000.0];

const TEN: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];

const FIFTEEN: [f32; 15] = [
    25.0, 40.0, 63.0, 100.0, 160.0, 250.0, 400.0, 630.0, 1_000.0, 1_600.0, 2_500.0, 4_000.0,
    6_300.0, 10_000.0, 16_000.0,
];

const THIRTY_ONE: [f32; 31] = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
    500.0, 630.0, 800.0, 1_000.0, 1_250.0, 1_600.0, 2_000.0, 2_500.0, 3_150.0, 4_000.0, 5_000.0,
    6_300.0, 8_000.0, 10_000.0, 12_500.0, 16_000.0, 20_000.0,
];

/// 帯域が `count` 個のときの、低い方から順の中心の周波数（ukadoc の「帯域の分け方」の表）。
pub(crate) fn centers(count: usize) -> Option<&'static [f32]> {
    match count {
        5 => Some(&FIVE),
        10 => Some(&TEN),
        15 => Some(&FIFTEEN),
        31 => Some(&THIRTY_ONE),
        _ => None,
    }
}

/// 中心の周波数での大きさの合計が `gains`（dB）になる段の列を、低い帯域から順に返す。
///
/// `gains` は [`centers`] と同じ長さ。作れない高さの帯域は除く。残りが全部 0 dB なら空を返す。
pub(crate) fn solve(gains: &[f32], sample_rate: f32) -> Vec<Section> {
    let limit = usable(sample_rate);
    let bands: Vec<(f32, f64)> = centers(gains.len())
        .unwrap_or_default()
        .iter()
        .zip(gains)
        .filter(|&(&center, _)| center <= limit)
        .map(|(&center, &gain)| (center, f64::from(gain)))
        .collect();
    if bands.iter().all(|&(_, gain)| gain == 0.0) {
        return Vec::new();
    }

    let q = quality(gains.len());
    let make = |levels: &[f64]| -> Vec<Section> {
        bands
            .iter()
            .zip(levels)
            .map(|(&(center, _), &level)| Section::bell(center, q, level as f32, sample_rate))
            .collect()
    };
    let mut levels: Vec<f64> = bands.iter().map(|&(_, gain)| gain).collect();
    let mut sections = make(&levels);
    for _ in 0..MAX_STEPS {
        // 1 行は 1 つの中心の周波数で、段ごとの大きさの増え方と、足りない大きさを並べる。
        let mut rows: Vec<Vec<f64>> = bands
            .iter()
            .map(|&(center, gain)| {
                let mut missing = gain;
                let mut row = Vec::with_capacity(bands.len() + 1);
                for section in &sections {
                    let (level, slope) = section.bell_response(center, sample_rate);
                    missing -= level;
                    row.push(slope);
                }
                row.push(missing);
                row
            })
            .collect();
        if rows.iter().all(|row| row[bands.len()].abs() < TOLERANCE) {
            break;
        }
        let Some(steps) = eliminate(&mut rows) else {
            break;
        };
        for (level, step) in levels.iter_mut().zip(steps) {
            *level = (*level + step).clamp(-MAX_LEVEL, MAX_LEVEL);
        }
        sections = make(&levels);
    }
    sections
}

/// 隣の帯域との境目までを 1 帯域の幅にする Q。
fn quality(count: usize) -> f32 {
    let octaves: f32 = match count {
        5 => 2.0,
        10 => 1.0,
        15 => 2.0 / 3.0,
        _ => 1.0 / 3.0,
    };
    let ratio = octaves.exp2();
    ratio.sqrt() / (ratio - 1.0)
}

/// 右端の列を右辺とする連立 1 次方程式を、掃き出し法で解く。解けなければ `None`。
fn eliminate(rows: &mut [Vec<f64>]) -> Option<Vec<f64>> {
    let count = rows.len();
    for column in 0..count {
        let pivot = (column..count)
            .max_by(|&a, &b| rows[a][column].abs().total_cmp(&rows[b][column].abs()))?;
        rows.swap(column, pivot);
        let (done, rest) = rows.split_at_mut(column + 1);
        let top = &done[column];
        for row in rest {
            let factor = row[column] / top[column];
            for (value, above) in row.iter_mut().zip(top).skip(column) {
                *value -= factor * above;
            }
        }
    }
    let mut solution = vec![0.0; count];
    for (i, row) in rows.iter().enumerate().rev() {
        let known: f64 = (i + 1..count).map(|j| row[j] * solution[j]).sum();
        solution[i] = (row[count] - known) / row[i];
    }
    solution.iter().all(|x| x.is_finite()).then_some(solution)
}
