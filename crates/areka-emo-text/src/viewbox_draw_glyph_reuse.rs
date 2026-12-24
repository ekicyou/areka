//! 字形の絵の使い回し（COM 層）。

#[cfg(test)]
use std::cell::RefCell;
use std::ops::Range;

use windows_core::{Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};

use super::super::pictures::{GlyphKey, LayerId, face_address};
use super::{ColorPath, Painter};
use crate::bindings::*;

impl Painter {
    /// 走り `run`（原点 `origin`・描くときの変換 `turned`）の字形のうち `part` だけを描く単位の鍵。
    ///
    /// 使い回せない単位（単色の描き方・単色でない筆・字形や送りの無い走り・右から左の走りの一部）は `None`。
    #[cfg_attr(not(test), expect(dead_code))]
    #[allow(clippy::too_many_arguments)]
    fn unit_key(
        &self,
        layer: LayerId,
        origin: Vector2,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
        part: Range<usize>,
        brush: &ID2D1Brush,
    ) -> Result<Option<GlyphKey>> {
        let art = match self.canvas()?.color {
            ColorPath::Mono => return Ok(None),
            ColorPath::Direct => false,
            ColorPath::Art => true,
        };
        let (Some(face), Ok(brush)) = (&*run.fontFace, brush.cast::<ID2D1SolidColorBrush>()) else {
            return Ok(None);
        };
        let count = run.glyphCount as usize;
        let right_to_left = run.bidiLevel % 2 == 1;
        if run.glyphIndices.is_null()
            || run.glyphAdvances.is_null()
            || part.is_empty()
            || part.end > count
            || right_to_left && part != (0..count)
        {
            return Ok(None);
        }
        // SAFETY: 走りの列は null でなく（ずれの列だけは null を弾く）、どれも字形の数だけ在り、呼び出しの間生きている。
        let (glyphs, advances, offsets) = unsafe {
            (
                std::slice::from_raw_parts(run.glyphIndices, count),
                std::slice::from_raw_parts(run.glyphAdvances, count),
                (!run.glyphOffsets.is_null())
                    .then(|| std::slice::from_raw_parts(run.glyphOffsets, count)),
            )
        };
        let pen: f32 = advances[..part.start].iter().sum();
        // 字形 1 つでは、送りは描く所を変えない（右から左の走りも、書体の持つ送りの分だけ戻って描く）。
        let kept = match part.len() {
            1 => &[],
            _ => &advances[part.clone()],
        };
        let offsets = offsets.map_or(&[][..], |offsets| &offsets[part.clone()]);
        // SAFETY: 生きている筆の色を読むだけ。
        let color = unsafe { brush.GetColor() };
        let t = turned;
        Ok(Some(GlyphKey {
            layer,
            face: face_address(face),
            glyphs: glyphs[part].into(),
            advances: kept.iter().map(|a| a.to_bits()).collect(),
            offsets: offsets
                .iter()
                .map(|o| (o.advanceOffset.to_bits(), o.ascenderOffset.to_bits()))
                .collect(),
            em: run.fontEmSize.to_bits(),
            sideways: run.isSideways.as_bool(),
            bidi: run.bidiLevel,
            measuring: mode,
            transform: [t.m11, t.m12, t.m21, t.m22, t.m31, t.m32].map(f32::to_bits),
            origin: ((origin.x + pen).to_bits(), origin.y.to_bits()),
            brush: [color.r, color.g, color.b, color.a].map(f32::to_bits),
            art,
            paint_tree: self.paint.is_some(),
        }))
    }

    /// [`KEYS`] を置いたテストへ、届いた走りの字形 1 つずつの鍵を渡す。
    #[cfg(test)]
    pub(super) fn note_keys(
        &self,
        origin: Vector2,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
        brush: &ID2D1Brush,
    ) -> Result<()> {
        KEYS.with_borrow_mut(|keys| {
            let Some((layer, keys)) = keys else {
                return Ok(());
            };
            for i in 0..run.glyphCount as usize {
                keys.extend(self.unit_key(*layer, origin, turned, mode, run, i..i + 1, brush)?);
            }
            Ok(())
        })
    }
}

#[cfg(test)]
thread_local! {
    /// 鍵を集める場所と、集めた鍵（受け手に届いた順）。
    static KEYS: RefCell<Option<(LayerId, Vec<GlyphKey>)>> = const { RefCell::new(None) };
}

#[cfg(test)]
#[path = "viewbox_draw_glyph_reuse_tests.rs"]
mod tests;
