//! バルーンの面の定義と事実から、プロパティの値を導く純粋な関数。

use areka_emo_text::actor::ResolvedBalloonText;
use areka_emo_text::draw::ResolvedFont;
use areka_emo_text::state::TextLayerConfig;
use areka_emo_text::writing::{WritingDirectionDecision, WritingMode};
use areka_parsers::balloon::BalloonModel;

use crate::balloon_face_facts::FaceFact;
use crate::balloon_props::FaceProps;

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

/// 面 1 つの定義と事実から、プロパティの値の束を導く。
pub(crate) fn derive_face_props(
    model: &BalloonModel,
    fact: &FaceFact,
    config: &TextLayerConfig,
    measure: MeasureAdvance<'_>,
) -> FaceProps {
    let text = ResolvedBalloonText::resolve(model, fact.extent);
    let r = &text.region;
    let (sx, sy) = r.start();
    let near = match text.mode {
        WritingMode::HorizontalTb => r.left(),
        WritingMode::VerticalRl | WritingMode::VerticalLr => r.top(),
    };
    let far = r.wrap_threshold().min(r.inline_limit()).max(near);
    let (width, width_initial, height, height_initial) = match text.mode {
        WritingMode::HorizontalTb => (
            far - r.left(),
            far - sx,
            r.bottom() - r.top(),
            r.bottom() - sy,
        ),
        WritingMode::VerticalRl => (r.right() - r.left(), sx - r.left(), far - r.top(), far - sy),
        WritingMode::VerticalLr => (
            r.right() - r.left(),
            r.right() - sx,
            far - r.top(),
            far - sy,
        ),
    };
    let [width, width_initial, height, height_initial] =
        [width, width_initial, height, height_initial].map(|v| v.max(0.0));
    let across = match text.mode {
        WritingMode::HorizontalTb => height_initial,
        WritingMode::VerticalRl | WritingMode::VerticalLr => width_initial,
    };
    let lines = fit_count(
        across,
        text.font.height,
        config.line_pitch(text.font.height),
    );
    FaceProps {
        validwidth: round_px(width),
        validwidth_initial: round_px(width_initial),
        validheight: round_px(height),
        validheight_initial: round_px(height_initial),
        lines,
        lines_initial: lines,
        basepos: (round_px(sx), round_px(sy)),
        char_width: char_width_of(&text.font, measure),
        background: fact.dominant_color,
        vertical: WritingDirectionDecision::resolve(model).vertical_property_value() == 1,
    }
}

fn round_px(v: f32) -> i32 {
    v.round() as i32
}
