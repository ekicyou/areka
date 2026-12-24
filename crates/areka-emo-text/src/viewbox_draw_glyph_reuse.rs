//! 字形の絵の使い回し（COM 層）。

#[cfg(test)]
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::ops::Range;

use windows_core::{BOOL, Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::{D2D1Bitmap1, D2D1DeviceContext};
use wintf::numerics::RectF;

use super::super::pictures::{
    GlyphEntry, GlyphKey, GlyphKind, LayerId, LayerPictures, face_address,
};
use super::{ColorPath, Painter, each_part};
use crate::bindings::*;
use crate::viewbox::PxRect;

/// 1 枚の絵に焼く字形の並びの写し（DirectWrite の渡す走りは、受け手から戻ると無効になる）。
struct Unit {
    face: IDWriteFontFace,
    em: f32,
    glyphs: Box<[u16]>,
    advances: Box<[f32]>,
    offsets: Box<[DWRITE_GLYPH_OFFSET]>,
    sideways: BOOL,
    bidi: u32,
    mode: DWRITE_MEASURING_MODE,
    /// 単位の原点（変換を掛ける前）と、描くときの変換。
    origin: Vector2,
    turned: Matrix3x2,
    brush: ID2D1Brush,
}

impl Unit {
    /// 走り `run` の字形 `part` の写し（顔か字形の列の無い走りは `None`）。
    fn of(
        run: &DWRITE_GLYPH_RUN,
        part: Range<usize>,
        origin: Vector2,
        turned: Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        brush: &ID2D1Brush,
    ) -> Option<Unit> {
        let (face, glyphs, advances, offsets) = columns(run)?;
        Some(Unit {
            face: face.clone(),
            em: run.fontEmSize,
            glyphs: glyphs.get(part.clone())?.into(),
            advances: advances.get(part.clone())?.into(),
            offsets: offsets.get(part).unwrap_or_default().into(),
            sideways: run.isSideways,
            bidi: run.bidiLevel,
            mode,
            origin,
            turned,
            brush: brush.clone(),
        })
    }

    /// 写しから組んだ走りを `read` に渡す。
    fn with_run<T>(&self, read: impl FnOnce(&DWRITE_GLYPH_RUN) -> T) -> T {
        let mut run = DWRITE_GLYPH_RUN {
            fontFace: ManuallyDrop::new(Some(self.face.clone())),
            fontEmSize: self.em,
            glyphCount: self.glyphs.len() as u32,
            glyphIndices: self.glyphs.as_ptr(),
            glyphAdvances: self.advances.as_ptr(),
            glyphOffsets: match self.offsets.is_empty() {
                true => std::ptr::null(),
                false => self.offsets.as_ptr(),
            },
            isSideways: self.sideways,
            bidiLevel: self.bidi,
        };
        let out = read(&run);
        // SAFETY: 走りの持つ顔を 1 度だけ落とす。この後は走りを読まない。
        unsafe { ManuallyDrop::drop(&mut run.fontFace) };
        out
    }
}

/// 走りの顔と、字形・送り・ずれの列。
type Columns<'a> = (
    &'a IDWriteFontFace,
    &'a [u16],
    &'a [f32],
    &'a [DWRITE_GLYPH_OFFSET],
);

/// 走りの列（ずれの無い走りは空の列。顔か、字形か送りの列が無ければ `None`）。
fn columns(run: &DWRITE_GLYPH_RUN) -> Option<Columns<'_>> {
    let face = run.fontFace.as_ref()?;
    if run.glyphIndices.is_null() || run.glyphAdvances.is_null() {
        return None;
    }
    let count = run.glyphCount as usize;
    // SAFETY: 列は null でなく（ずれの列だけは null を弾く）、どれも字形の数だけ在り、走りを借りる間生きている。
    unsafe {
        Some((
            face,
            std::slice::from_raw_parts(run.glyphIndices, count),
            std::slice::from_raw_parts(run.glyphAdvances, count),
            match run.glyphOffsets.is_null() {
                true => &[],
                false => std::slice::from_raw_parts(run.glyphOffsets, count),
            },
        ))
    }
}

/// 測ったインクの範囲を外向きに丸めた矩形。インクが無ければ（左右か上下が逆の矩形で届く）`None`。
fn ink_rect(bounds: &D2D_RECT_F) -> Option<PxRect> {
    let inked = bounds.left < bounds.right && bounds.top < bounds.bottom;
    inked.then(|| PxRect {
        left: bounds.left.floor() as i32,
        top: bounds.top.floor() as i32,
        right: bounds.right.ceil() as i32,
        bottom: bounds.bottom.ceil() as i32,
    })
}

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
        let (Some((face, glyphs, advances, offsets)), Ok(brush)) =
            (columns(run), brush.cast::<ID2D1SolidColorBrush>())
        else {
            return Ok(None);
        };
        let count = glyphs.len();
        let right_to_left = run.bidiLevel % 2 == 1;
        if part.is_empty() || part.end > count || right_to_left && part != (0..count) {
            return Ok(None);
        }
        let pen: f32 = advances[..part.start].iter().sum();
        // 字形 1 つでは、送りは描く所を変えない（右から左の走りも、書体の持つ送りの分だけ戻って描く）。
        let kept = match part.len() {
            1 => &[],
            _ => &advances[part.clone()],
        };
        let offsets = offsets.get(part.clone()).unwrap_or_default();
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

    /// 走り `run` の `part` を描く単位の絵（鍵は [`Self::unit_key`]）。覚えに無ければ、寸 `tile` の区切りのために
    /// 今の的と変換を変えずに焼いて覚える。
    ///
    /// `None`（焼く下敷きの右か下からはみ出した。覚えない）と、絵の無い `Color`（大きすぎる）は、前の手順で描く。
    #[cfg_attr(not(test), expect(dead_code))]
    fn unit_picture(
        &self,
        pictures: &LayerPictures,
        key: GlyphKey,
        run: &DWRITE_GLYPH_RUN,
        part: Range<usize>,
        brush: &ID2D1Brush,
        tile: (u32, u32),
    ) -> Result<Option<GlyphKind>> {
        // 鍵と 1 ビットも違わない所へ焼く。
        let [m11, m12, m21, m22, m31, m32] = key.transform.map(f32::from_bits);
        let turned = Matrix3x2 {
            m11,
            m12,
            m21,
            m22,
            m31,
            m32,
        };
        let origin = Vector2 {
            x: f32::from_bits(key.origin.0),
            y: f32::from_bits(key.origin.1),
        };
        let mode = key.measuring;
        #[cfg(test)]
        let key = pictures.faulted(key);
        if let Some(known) = pictures.glyph(&key) {
            return Ok(Some(known));
        }
        let Some(unit) = Unit::of(run, part, origin, turned, mode, brush) else {
            return Ok(None);
        };
        let Some(mut kind) = self.bake_unit(&unit, tile)? else {
            return Ok(None);
        };
        let kept = pictures.remember(key, GlyphEntry::new(&unit.face, kind.clone()));
        if !kept && let GlyphKind::Color { bitmap, .. } = &mut kind {
            *bitmap = None;
        }
        Ok(Some(kind))
    }

    /// 単位を焼き、インクの所を切り出す。戻ったとき（失敗でも）的は呼ぶ前のまま、変換は `world`。
    ///
    /// `None` は、焼く下敷きの右か下からはみ出した単位。
    fn bake_unit(&self, unit: &Unit, tile: (u32, u32)) -> Result<Option<GlyphKind>> {
        let mut before = None;
        // SAFETY: 描いている最中の DC の的を読むだけ。書き込み先は局所の値。
        unsafe { self.dc.GetTarget(&mut before) };
        let baked = self.bake_away(unit, tile);
        // SAFETY: 描いている最中の DC の的と変換を戻す。
        unsafe {
            self.dc.SetTarget(before.as_ref());
            self.dc.SetTransform(&self.world);
        }
        baked
    }

    /// [`Self::bake_unit`] の本体（的と変換を替えたまま戻る）。
    ///
    /// 小さな絵へずらして直に焼くと、装置の上の位置の最後の桁が変わり、違う字の絵が選ばれることがある。
    /// 行の絵と同じ左上の大きな絵へ、行と同じ変換で焼いてから切り出す。
    fn bake_away(&self, unit: &Unit, tile: (u32, u32)) -> Result<Option<GlyphKind>> {
        // 行の右と下の縁をまたぐ字形も、全部焼けるだけの余り。
        let room = 2.0 * unit.em * unit.turned.m11.hypot(unit.turned.m12);
        // SAFETY: 生きている DC の値を読むだけ。
        let most = unsafe { self.dc.GetMaximumBitmapSize() };
        let long = |side: u32| side.saturating_add(room.ceil() as u32).min(most);
        let size = D2D_SIZE_U {
            width: long(tile.0),
            height: long(tile.1),
        };
        let work = self.clean_picture(size)?;
        // SAFETY: 生きている DC から命令の列を作るだけ。
        let list = unsafe { self.dc.CreateCommandList()? };
        unit.with_run(|run| {
            let parts = self.translate(unit.origin, run, None, unit.mode)?;
            let (brush, turned) = (&unit.brush, &unit.turned);
            each_part(&parts, |part| {
                self.color_part(part, brush, turned, Some(&list))?;
                self.color_part(part, brush, turned, Some(&work))
            })
        })?;
        let mut bounds = D2D_RECT_F::default();
        // SAFETY: 命令の列を的から外して閉じ、生きている局所の値へ範囲を書かせる。
        unsafe {
            self.dc.SetTarget(&work);
            list.Close().ok()?;
            self.dc.SetTransform(&Matrix3x2::identity());
            self.dc.GetImageWorldBounds(&list, &mut bounds).ok()?;
        }
        let Some(ink) = ink_rect(&bounds) else {
            return Ok(Some(GlyphKind::Blank));
        };
        let cut = PxRect {
            left: ink.left.max(0),
            top: ink.top.max(0),
            ..ink
        };
        if cut.right <= 0 || cut.bottom <= 0 {
            return Ok(Some(GlyphKind::Blank));
        }
        if cut.right as u32 > size.width || cut.bottom as u32 > size.height {
            return Ok(None);
        }
        let picture = self.clean_picture(D2D_SIZE_U {
            width: (cut.right - cut.left) as u32,
            height: (cut.bottom - cut.top) as u32,
        })?;
        self.lay(&work, cut, (-cut.left, -cut.top));
        Ok(Some(GlyphKind::Color {
            cut,
            bitmap: Some(picture),
        }))
    }

    /// 焼いた絵を、色つきの字形の描き先の `cut` の所へ置く。
    #[cfg_attr(not(test), expect(dead_code))]
    fn place(&self, cut: PxRect, picture: &ID2D1Bitmap1) -> Result<()> {
        if self.canvas()?.color == ColorPath::Art {
            self.to_art()?;
        }
        let (left, top) = (cut.left, cut.top);
        self.lay(picture, cut.translate(-left, -top), (left, top));
        // SAFETY: 描いている最中の DC の変換を戻す。
        unsafe { self.dc.SetTransform(&self.world) };
        Ok(())
    }

    /// `picture` の `from` の所を、`by` だけずらして 1:1 で今の的へ描く（変換は恒等のまま戻る）。
    fn lay(&self, picture: &ID2D1Bitmap1, from: PxRect, by: (i32, i32)) {
        let rect = |r: PxRect| RectF {
            left: r.left as f32,
            top: r.top as f32,
            right: r.right as f32,
            bottom: r.bottom as f32,
        };
        // SAFETY: 描いている最中の DC の変換を替えるだけ。
        unsafe { self.dc.SetTransform(&Matrix3x2::identity()) };
        let dc: &ID2D1DeviceContext = &self.dc;
        D2D1DeviceContext::from_ref(dc).draw_bitmap(
            D2D1Bitmap1::from_ref(picture),
            Some(&rect(from.translate(by.0, by.1))),
            1.0,
            D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            Some(&rect(from)),
        );
    }

    /// [`KEYS`] か [`RUNS`] を置いたテストへ、届いた走りの字形 1 つずつの鍵か、走りの写しを渡す。
    #[cfg(test)]
    pub(super) fn note_run(
        &self,
        origin: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
        brush: &ID2D1Brush,
    ) -> Result<()> {
        RUNS.with_borrow_mut(|runs| {
            if let Some(runs) = runs {
                let all = 0..run.glyphCount as usize;
                let unit = Unit::of(run, all, origin, *turned, mode, brush);
                runs.extend(unit.map(|unit| (angle, unit)));
            }
        });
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
    /// 集めた走りと、その向き（受け手に届いた順）。
    static RUNS: RefCell<Option<Vec<(DWRITE_GLYPH_ORIENTATION_ANGLE, Unit)>>> =
        const { RefCell::new(None) };
}

#[cfg(test)]
#[path = "viewbox_draw_glyph_reuse_tests.rs"]
mod tests;
