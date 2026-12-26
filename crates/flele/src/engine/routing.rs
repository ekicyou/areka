//! 出力への割り振りの行列。

#[cfg(test)]
#[path = "routing_tests.rs"]
mod tests;

use crate::effects::Placement;
use crate::output::OutputFormat;
use crate::reader::ChannelLayout;

/// 音声のチャンネルを出力へ割り振る行列。`balance` は -100（左だけ）〜100（右だけ）。
///
/// `placement` があれば音声を 1 点にまとめ、左右の配分（出力が 2 チャンネル以上のとき）と
/// 距離の減衰を掛ける。値は呼び手が端に収めておく。
///
/// 長さは音声のチャンネル数 × 出力のチャンネル数。並びは XAudio2 の `SetOutputMatrix` と同じで、
/// 音声の s 番から出力の d 番への係数は `[音声のチャンネル数 * d + s]`。
pub(crate) fn output_matrix(
    source: &ChannelLayout,
    output: &OutputFormat,
    balance: f32,
    placement: Option<Placement>,
) -> Vec<f32> {
    let sources = usize::from(source.count);
    let outputs = usize::from(output.channels.count);
    let (mut left, mut right) = shares(balance);
    if let Some(Placement { side, distance }) = placement {
        let gain = 1.0 / distance.max(1.0);
        let (l, r) = if outputs == 1 {
            (1.0, 1.0)
        } else {
            shares(side)
        };
        left *= l * gain;
        right *= r * gain;
    }
    let mut matrix = vec![0.0; sources * outputs];
    for (s, (l, r)) in fold(source).into_iter().enumerate() {
        let (l, r) = match placement {
            Some(_) => ((l + r) / 2.0, (l + r) / 2.0),
            None => (l, r),
        };
        let (l, r) = (l * left, r * right);
        if outputs == 1 {
            matrix[s] = (l + r) / 2.0;
        } else if outputs > 1 {
            // 前左と前右は WAV の並びの下位 2 ビットなので、いつも 0 番と 1 番。
            matrix[s] = l;
            matrix[sources + s] = r;
        }
    }
    matrix
}

/// 左右の寄せ（-100〜100）から、左と右の割合。寄せた側は 1 のまま。
fn shares(side: f32) -> (f32, f32) {
    (1.0 - side.max(0.0) / 100.0, 1.0 + side.min(0.0) / 100.0)
}

/// 音声のチャンネルごとの、左と右への係数。
fn fold(source: &ChannelLayout) -> Vec<(f32, f32)> {
    match source.count {
        1 => return vec![(1.0, 1.0)],
        2 => return vec![(1.0, 0.0), (0.0, 1.0)],
        _ => {}
    }
    // 位置が数と合わないときは、WAV の決まりの並びとみなす。
    let mut mask = source
        .mask
        .filter(|m| m.count_ones() == u32::from(source.count) && m >> 18 == 0)
        .unwrap_or(match source.count {
            3 => 0x7,
            4 => 0x33,
            5 => 0x37,
            6 => 0x3F,
            7 => 0x70F,
            8 => 0x63F,
            _ => 0,
        });
    (0..source.count)
        .map(|_| {
            let position = mask.isolate_lowest_one();
            mask ^= position;
            coefficients(position)
        })
        .collect()
}

/// `dwChannelMask` の 1 ビットが指す位置の、左と右への係数。
fn coefficients(position: u32) -> (f32, f32) {
    const HALF_POWER: f32 = std::f32::consts::FRAC_1_SQRT_2;
    match position {
        // 前左
        0x1 => (1.0, 0.0),
        // 前右
        0x2 => (0.0, 1.0),
        // 後左・前中央左寄り・横左・上前左・上後左
        0x10 | 0x40 | 0x200 | 0x1000 | 0x8000 => (HALF_POWER, 0.0),
        // 後右・前中央右寄り・横右・上前右・上後右
        0x20 | 0x80 | 0x400 | 0x4000 | 0x20000 => (0.0, HALF_POWER),
        // 中央・後中央・上中央・上前中央・上後中央
        0x4 | 0x100 | 0x800 | 0x2000 | 0x10000 => (HALF_POWER, HALF_POWER),
        // 低音と、位置の無いチャンネル
        _ => (0.0, 0.0),
    }
}
