//! バルーンの面の定義と事実から、プロパティの値を導く純粋な関数。

use areka_emo_text::draw::ResolvedFont;

#[cfg(test)]
#[path = "balloon_props_derive_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "balloon_props_lines_tests.rs"]
mod balloon_props_lines_tests;

/// 半角 1 字の測りの口（UI スレッドの DirectWrite か、テストの決まった値）。
pub(crate) type MeasureAdvance<'a> = &'a dyn Fn(&ResolvedFont, &str) -> Option<f32>;

/// 長さ `extent` に、丈 `font_height`・送り `pitch` の行が丸ごと入る数。
/// 表示のあふれの判定（最新の行の遠い端 ≤ 境）と同じ数え方。
pub(crate) fn fit_count(extent: f32, font_height: f32, pitch: f32) -> u32 {
    if extent < font_height {
        return 0;
    }
    ((extent - font_height) / pitch).floor() as u32 + 1
}

/// A〜Z の送り幅が全部同じなら字の高さの半分、違えば平均（四捨五入）。測りの口が None を返したら None。
pub(crate) fn char_width_of(font: &ResolvedFont, measure: MeasureAdvance<'_>) -> Option<u32> {
    let mut buf = [0u8; 4];
    let advances = ('A'..='Z')
        .map(|c| measure(font, c.encode_utf8(&mut buf)))
        .collect::<Option<Vec<f32>>>()?;
    let width = if advances.iter().all(|&a| a == advances[0]) {
        font.height / 2.0
    } else {
        advances.iter().sum::<f32>() / advances.len() as f32
    };
    Some(width.round() as u32)
}
