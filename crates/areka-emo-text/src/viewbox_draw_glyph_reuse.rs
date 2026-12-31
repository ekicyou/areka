//! 字形の絵の使い回し（COM 層）。

#[cfg(test)]
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::ops::Range;
use std::rc::Rc;

use windows_core::{BOOL, Interface, Result};
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::{D2D1Bitmap1, D2D1DeviceContext};
use wintf::numerics::RectF;

#[cfg(test)]
use super::super::pictures::Fault;
use super::super::pictures::{
    GlyphClass, GlyphEntry, GlyphKey, GlyphKind, LayerId, LayerPictures, PictureUse, face_address,
    new_picture,
};
use super::super::underline::{COLOR_FORMATS, glyph_class, outlined};
use super::{ColorPath, Painter, each_part};
use crate::bindings::*;
use crate::viewbox::PxRect;

/// 覚えた字の絵の使い回しの入力。
pub(in super::super) struct Reuse {
    pub pictures: Rc<LayerPictures>,
    /// 行の帯の物理ピクセルの矩形（外向きに丸めたもの）。重なる字は、覚えた絵を置かずに直に描く。
    pub under: Vec<PxRect>,
    /// 行が、縁の画素が的の絵の寸で変わりうる描きを含むか（続きの絵を区切りと同じ寸で借りる）。
    pub edged: bool,
}

impl Reuse {
    /// `bands`（変換 `world` を掛ける前の矩形）を先に塗った絵へ、`world` の下に字を描くときの入力。
    pub(in super::super) fn new(
        pictures: &Rc<LayerPictures>,
        bands: &[RectF],
        world: &Matrix3x2,
        edged: bool,
    ) -> Reuse {
        let band = |r: &RectF| D2D_RECT_F {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        };
        let under = bands.iter().map(|r| mapped(&band(r), world));
        Reuse {
            pictures: Rc::clone(pictures),
            under: under.filter_map(|r| ink_rect(&r)).collect(),
            edged,
        }
    }
}

/// 的にもう描いたインク 1 つ。矩形は、描いた画素より小さくならない。
pub(super) enum Ink {
    Rect(PxRect),
    /// 単色の字だけの走り。
    Plain(PxRect),
    /// 前の手順で描いた、まだ測っていない走り。
    Run(Unit),
    /// 測れない（的の全部と見る）。
    All,
}

impl Ink {
    /// `ink` と画素を分け合うか（まだ測っていない走りは偽。縁が接するだけなら分け合わない）。
    ///
    /// `over_text` なら、単色の字だけの走りとは分け合ってよい（偽を答える）。
    fn covers(&self, ink: PxRect, over_text: bool) -> bool {
        match self {
            Ink::Plain(_) if over_text => false,
            Ink::Rect(rect) | Ink::Plain(rect) => rect.intersect(ink).is_some(),
            Ink::Run(_) => false,
            Ink::All => true,
        }
    }
}

/// 1 枚の絵に焼く字形の並びの写し（DirectWrite の渡す走りは、受け手から戻ると無効になる）。
pub(super) struct Unit {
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

/// 変換 `by`（拡大と 90 度ごとの回転と平行移動だけ）を掛けた矩形。
fn mapped(rect: &D2D_RECT_F, by: &Matrix3x2) -> D2D_RECT_F {
    let at = |x: f32, y: f32| {
        (
            x * by.m11 + y * by.m21 + by.m31,
            x * by.m12 + y * by.m22 + by.m32,
        )
    };
    // 向かい合う 2 つの角で足りる。
    let (a, b) = (at(rect.left, rect.top), at(rect.right, rect.bottom));
    D2D_RECT_F {
        left: a.0.min(b.0),
        top: a.1.min(b.1),
        right: a.0.max(b.0),
        bottom: a.1.max(b.1),
    }
}

/// 測った範囲の [`ink_rect`]。数でない範囲は、測れなかったと見る。
fn measured(bounds: &D2D_RECT_F) -> Result<Option<PxRect>> {
    let D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    } = *bounds;
    if [left, top, right, bottom].iter().any(|v| v.is_nan()) {
        return Err(E_FAIL.into());
    }
    Ok(ink_rect(bounds))
}

impl Painter {
    /// 走り `run` を覚えた絵で描けたら真。
    ///
    /// 偽なら、的・変換・開いている続きの絵は呼ぶ前のままで、呼び手が走り全体を描く。
    pub(super) fn place_run(
        &self,
        origin: Vector2,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
        brush: &ID2D1Brush,
    ) -> Result<bool> {
        let Some(pictures) = self.reuse.as_ref().map(|reuse| &reuse.pictures) else {
            return Ok(false);
        };
        // 焼く下敷きは行の絵より大きいので、輪郭で塗る字は、焼くと縁の画素が変わる。
        if outlined(run.fontEmSize, turned.m11.hypot(turned.m12)) {
            return Ok(false);
        }
        let Some(colored) = self.color_glyphs(pictures, origin, turned, mode, run, brush)? else {
            return Ok(false);
        };
        let all = 0..run.glyphCount as usize;
        // 単色の字の上に置いても直の描きと画素が同じなのは、塗りの木の字形 1 つの絵だけ。COLR の層と、中で字形が
        // 重なる走りは、1 枚にまとめると重ねる計算の丸めが変わる。
        let each = colored
            .into_iter()
            .map(|(i, class)| (i..i + 1, class == GlyphClass::PaintTree))
            .collect();
        // 右から左の走りは、字形ごとの単位の鍵を作れない。
        let splits = match (all.len(), run.bidiLevel % 2) {
            (1, _) => vec![each],
            (_, 1) => vec![vec![(all, false)]],
            _ => vec![each, vec![(all, false)]],
        };
        'split: for parts in splits {
            let mut found = Vec::new();
            for (part, over_text) in parts {
                let (layer, at) = (pictures.layer(), part.clone());
                let Some(key) = self.unit_key(layer, origin, turned, mode, run, at, brush)? else {
                    return Ok(false);
                };
                let (cut, picture) =
                    match self.unit_picture(pictures, key, run, part, brush, self.tile)? {
                        Some(GlyphKind::Blank) => continue,
                        Some(GlyphKind::Color {
                            cut,
                            bitmap: Some(picture),
                        }) => (cut, picture),
                        _ => return Ok(false),
                    };
                let meets = |(had, _): &(PxRect, _)| had.intersect(cut).is_some();
                if found.iter().any(meets) || !self.clear_of(cut, over_text)? {
                    continue 'split;
                }
                found.push((cut, picture));
            }
            // 1 枚でも置いた後に直の描きへ戻ると二重に描くので、全部を決めてから置く。
            for (cut, picture) in &found {
                self.place(*cut, picture)?;
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// 色つきの字形の番号と種類（見えない字形は除く）。見える単色の字形か確かめていない形式の字形が混ざる走りと、
    /// 色つきの字形の無い走りは `None`。
    fn color_glyphs(
        &self,
        pictures: &LayerPictures,
        origin: Vector2,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
        brush: &ID2D1Brush,
    ) -> Result<Option<Vec<(usize, GlyphClass)>>> {
        let Some((face, glyphs, ..)) = columns(run) else {
            return Ok(None);
        };
        let mut colored = Vec::new();
        for (i, glyph) in glyphs.iter().enumerate() {
            match self.class_of(pictures, face, *glyph) {
                class @ (GlyphClass::PaintTree | GlyphClass::Color) => colored.push((i, class)),
                GlyphClass::Unproven => return Ok(None),
                GlyphClass::Plain => {
                    let Some(unit) = Unit::of(run, i..i + 1, origin, *turned, mode, brush) else {
                        return Ok(None);
                    };
                    let ink = unit.with_run(|run| self.plain_ink(origin, turned, mode, run));
                    // SAFETY: 描いている最中の DC の変換を戻す。
                    unsafe { self.dc.SetTransform(&self.world) };
                    match ink {
                        Ok(None) => {}
                        Ok(Some(_)) => return Ok(None),
                        Err(e) => {
                            tracing::debug!(error = %e, "字のインクを測れない(見える字と見る)");
                            return Ok(None);
                        }
                    }
                }
            }
        }
        Ok((!colored.is_empty()).then_some(colored))
    }

    /// 字形 `glyph` の種類（表に無ければ聞く）。
    fn class_of(&self, pictures: &LayerPictures, face: &IDWriteFontFace, glyph: u16) -> GlyphClass {
        pictures.class(face, glyph, self.paint.is_some(), || {
            // SAFETY: 生きている DC の値を読むだけ。
            let level = |dc: &ID2D1DeviceContext7| unsafe { dc.GetPaintFeatureLevel() };
            let paint = self.paint.as_ref().map(|(_, dc)| level(dc));
            glyph_class(&self.factory, face, glyph, paint)
        })
    }

    /// 描いた走りの色つきの字形を数える。
    #[cfg(test)]
    fn count_drawn(&self, run: &DWRITE_GLYPH_RUN) {
        let (Some(reuse), Some((face, glyphs, ..))) = (&self.reuse, columns(run)) else {
            return;
        };
        let class = |glyph: &&u16| self.class_of(&reuse.pictures, face, **glyph);
        let colored = glyphs.iter().filter(|g| class(g) != GlyphClass::Plain);
        let drawn = colored.count() as u64;
        reuse.pictures.tally(|store| store.glyphs_drawn += drawn);
    }

    /// 走り `run`（原点 `origin`・描くときの変換 `turned`）の字形のうち `part` だけを描く単位の鍵。
    ///
    /// 使い回せない単位（単色の描き方・単色でない筆・字形や送りの無い走り・右から左の走りの一部）は `None`。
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
    ///
    /// 呼んでよいのは、見える字形がすべて [`GlyphClass::PaintTree`] か [`GlyphClass::Color`] の単位だけ（[`Self::color_glyphs`] で確かめる）。
    /// ほかの単位は、失敗せずに、直の描きと違う画素の絵になりうる。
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

    /// 的を色つきの字形の続きの絵へ替える（開いていればそのまま続ける）。
    pub(super) fn to_art(&self) -> Result<()> {
        if self.canvas()?.art.is_some() {
            return Ok(());
        }
        let (width, height) = self.tile;
        let art = self.work_picture(D2D_SIZE_U { width, height }, PictureUse::Art)?;
        let mut canvas = self.canvas()?;
        canvas.art = Some(art);
        canvas.inks.clear();
        Ok(())
    }

    /// 寸 `size` 以上の続きの絵か焼く下敷きを、透明に消して的にする。
    ///
    /// 使い回しが在れば、この描きの中で使い終わった絵を使い直すか、控えから借りる。無ければ新しく作る。
    fn work_picture(&self, size: D2D_SIZE_U, of: PictureUse) -> Result<ID2D1Bitmap1> {
        let Some(reuse) = &self.reuse else {
            return self.clean_picture(size);
        };
        #[cfg(test)]
        ASKED_SIZES.with_borrow_mut(|sizes| sizes.push((size.width, size.height)));
        let fits = |picture: &ID2D1Bitmap1| {
            // SAFETY: 生きている絵の寸を読むだけ。
            let had = unsafe { picture.GetPixelSize() };
            had.width >= size.width && had.height >= size.height
        };
        let had = self.canvas()?.work.iter().find_map(|(had, picture)| {
            (*had == of && fits(&picture.bitmap)).then(|| picture.bitmap.clone())
        });
        let bitmap = match had {
            Some(bitmap) => {
                #[cfg(test)]
                reuse.pictures.tally(|store| store.count(of, false));
                bitmap
            }
            None => {
                let format = DXGI_FORMAT_B8G8R8A8_UNORM;
                // 焼く下敷きには、輪郭で塗る字と確かめていない形式の字形を描かない。
                let exact = of == PictureUse::Art && reuse.edged;
                let size = (size.width, size.height);
                let picture = reuse.pictures.take(&self.dc, size, format, of, exact)?;
                let bitmap = picture.bitmap.clone();
                self.canvas()?.work.push((of, picture));
                bitmap
            }
        };
        self.clear_onto(&bitmap);
        Ok(bitmap)
    }

    /// 透明な 8 ビットの sRGB の絵を作り、的にする。
    fn clean_picture(&self, size: D2D_SIZE_U) -> Result<ID2D1Bitmap1> {
        #[cfg(test)]
        ASKED_SIZES.with_borrow_mut(|sizes| sizes.push((size.width, size.height)));
        let size = (size.width, size.height);
        let picture = new_picture(&self.dc, size, DXGI_FORMAT_B8G8R8A8_UNORM)?.bitmap;
        self.clear_onto(&picture);
        Ok(picture)
    }

    /// 描いている最中の DC の的を `picture` へ替え、透明に消す。
    fn clear_onto(&self, picture: &ID2D1Bitmap1) {
        // SAFETY: 生きている絵を、描いている最中の DC の的にして消すだけ。
        unsafe {
            self.dc.SetTarget(picture);
            self.dc.Clear(None);
        }
    }

    /// 単位を焼き、インクの所を切り出す。戻ったとき（失敗でも）的は呼ぶ前のまま、変換は `world`。
    ///
    /// `None` は、焼く下敷きの右か下からはみ出した単位。
    fn bake_unit(&self, unit: &Unit, tile: (u32, u32)) -> Result<Option<GlyphKind>> {
        self.away(|| self.bake_away(unit, tile))
    }

    /// 的と変換を替える `draw` を呼び、失敗しても、的を呼ぶ前へ、変換を `world` へ戻す。
    fn away<T>(&self, draw: impl FnOnce() -> Result<T>) -> Result<T> {
        let mut before = None;
        // SAFETY: 描いている最中の DC の的を読むだけ。書き込み先は局所の値。
        unsafe { self.dc.GetTarget(&mut before) };
        let drawn = draw();
        // SAFETY: 描いている最中の DC の的と変換を戻す。
        unsafe {
            self.dc.SetTarget(before.as_ref());
            self.dc.SetTransform(&self.world);
        }
        drawn
    }

    /// 命令の列 `list` を閉じて測ったインク。的は `off`、変換は恒等になる。
    fn list_ink(&self, list: &ID2D1CommandList, off: &ID2D1Bitmap1) -> Result<Option<PxRect>> {
        let mut bounds = D2D_RECT_F::default();
        // SAFETY: 命令の列を的から外して閉じ、生きている局所の値へ範囲を書かせる。
        unsafe {
            self.dc.SetTarget(off);
            list.Close().ok()?;
            self.dc.SetTransform(&Matrix3x2::identity());
            self.dc.GetImageWorldBounds(list, &mut bounds).ok()?;
        }
        measured(&bounds)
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
        let work = self.work_picture(size, PictureUse::Bake)?;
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
        #[cfg(test)]
        unit.with_run(|run| self.count_drawn(run));
        let Some(ink) = self.list_ink(&list, &work)? else {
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
    fn place(&self, cut: PxRect, picture: &ID2D1Bitmap1) -> Result<()> {
        if self.canvas()?.color == ColorPath::Art {
            self.to_art()?;
        }
        let (left, top) = (cut.left, cut.top);
        self.lay(picture, cut.translate(-left, -top), (left, top));
        // SAFETY: 描いている最中の DC の変換を戻す。
        unsafe { self.dc.SetTransform(&self.world) };
        #[cfg(test)]
        if let Some(reuse) = &self.reuse {
            reuse.pictures.tally(|store| store.glyphs_placed += 1);
        }
        self.note_ink(Ink::Rect(cut))
    }

    /// 今の的に描く物のインクを覚えるか。
    ///
    /// `Art` の色つきの字形は続きの絵の中でだけ重なるので、続きの絵が閉じていれば覚えない。
    fn inking(&self) -> Result<bool> {
        if self.reuse.is_none() {
            return Ok(false);
        }
        let canvas = self.canvas()?;
        Ok(canvas.color != ColorPath::Art || canvas.art.is_some())
    }

    /// 今の的にインクを足す。
    fn note_ink(&self, ink: Ink) -> Result<()> {
        if self.inking()? {
            let mut canvas = self.canvas()?;
            let now = canvas.now.clone();
            canvas.inks.push((now, ink));
        }
        Ok(())
    }

    /// 測ったインクを `kind` で足す。測れなければ、的の全部を足す。
    fn note_measured(&self, ink: Result<Option<PxRect>>, kind: fn(PxRect) -> Ink) -> Result<()> {
        match ink {
            Ok(None) => Ok(()),
            Ok(Some(rect)) => self.note_ink(kind(rect)),
            Err(e) => {
                tracing::debug!(error = %e, "描いた字か線のインクを測れない(的の全部と見る)");
                self.note_ink(Ink::All)
            }
        }
    }

    /// 描いた単色の走りのインクを足す。
    pub(super) fn note_plain(
        &self,
        origin: Vector2,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
    ) -> Result<()> {
        if !self.inking()? {
            return Ok(());
        }
        self.note_measured(self.plain_ink(origin, turned, mode, run), Ink::Plain)
    }

    /// その場で塗った打ち消し線のインクを足す。
    pub(super) fn note_line(&self, line: &D2D_RECT_F, turned: &Matrix3x2) -> Result<()> {
        if !self.inking()? {
            return Ok(());
        }
        self.note_measured(measured(&mapped(line, turned)), Ink::Rect)
    }

    /// 前の手順で描いた、種類 `class` の色つきの部分を持つ走りのインクを足す。
    pub(super) fn note_drawn(
        &self,
        class: GlyphClass,
        origin: Vector2,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
        brush: &ID2D1Brush,
    ) -> Result<()> {
        #[cfg(test)]
        self.count_drawn(run);
        if !self.inking()? {
            return Ok(());
        }
        let all = 0..run.glyphCount as usize;
        let unit = match class {
            // この形式では、測った範囲が足りることを確かめていない。
            GlyphClass::Unproven => None,
            _ => Unit::of(run, all, origin, *turned, mode, brush),
        };
        self.note_ink(unit.map_or(Ink::All, Ink::Run))
    }

    /// 今の的（`Art` では続きの絵）に先に在るインクと、`ink` が画素を分け合わないか。
    ///
    /// `over_text` なら、単色の字だけの走りとの重なりは数えない。
    /// 前の手順で描いた走りは、ここで初めて測る。
    fn clear_of(&self, ink: PxRect, over_text: bool) -> Result<bool> {
        let Some(reuse) = &self.reuse else {
            return Ok(false);
        };
        #[cfg(test)]
        if reuse.pictures.fault() == Fault::IgnoreInk {
            return Ok(true);
        }
        let (now, mut inks, banded) = {
            let mut canvas = self.canvas()?;
            let art = canvas.color == ColorPath::Art;
            if art && canvas.art.is_none() {
                return Ok(true);
            }
            let banded = !art && canvas.now.is_none();
            (canvas.now.clone(), std::mem::take(&mut canvas.inks), banded)
        };
        let covered = |inks: &[(Option<ID2D1Bitmap1>, Ink)]| {
            inks.iter()
                .any(|(on, had)| *on == now && had.covers(ink, over_text))
        };
        let under = banded && reuse.under.iter().any(|r| r.intersect(ink).is_some());
        let mut meets = under || covered(&inks);
        if !meets {
            inks = inks
                .into_iter()
                .flat_map(|(on, had)| {
                    let had = match had {
                        Ink::Run(unit) if on == now => self.inks_of(&reuse.pictures, &unit),
                        had => vec![had],
                    };
                    had.into_iter().map(move |ink| (on.clone(), ink))
                })
                .collect();
            meets = covered(&inks);
        }
        self.canvas()?.inks = inks;
        Ok(!meets)
    }

    /// 走りの写しのインク（測れなければ的の全部）。
    fn inks_of(&self, pictures: &LayerPictures, unit: &Unit) -> Vec<Ink> {
        match self.unit_inks(pictures, unit) {
            Ok(rects) => rects.into_iter().map(Ink::Rect).collect(),
            Err(e) => {
                tracing::debug!(error = %e, "描いた走りのインクを測れない(的の全部と見る)");
                vec![Ink::All]
            }
        }
    }

    /// 走り 1 本か、中の全部の字形のインクを覚えていればそれを、無ければ測ったインクを答える。
    fn unit_inks(&self, pictures: &LayerPictures, unit: &Unit) -> Result<Vec<PxRect>> {
        let count = unit.glyphs.len();
        let key = |part| {
            let (origin, turned, brush) = (unit.origin, &unit.turned, &unit.brush);
            unit.with_run(|run| {
                self.unit_key(
                    pictures.layer(),
                    origin,
                    turned,
                    unit.mode,
                    run,
                    part,
                    brush,
                )
            })
        };
        let known = |key: &Option<GlyphKey>| pictures.glyph(key.as_ref()?);
        let rect = |kind| match kind {
            GlyphKind::Color { cut, .. } => Some(cut),
            GlyphKind::Blank => None,
        };
        let whole = key(0..count)?;
        if let Some(kind) = known(&whole) {
            return Ok(rect(kind).into_iter().collect());
        }
        let each = (0..count).map(|i| Ok(known(&key(i..i + 1)?)));
        if let Some(kinds) = each.collect::<Result<Option<Vec<_>>>>()? {
            return Ok(kinds.into_iter().filter_map(rect).collect());
        }
        let (ink, mixed) = self.away(|| self.measure_away(unit))?;
        #[cfg(test)]
        pictures.tally(|store| store.inks_measured += 1);
        // 焼く下敷きからはみ出しただけの走りは覚えない（行が伸びれば焼けるようになる）。
        if mixed && let Some(key) = whole {
            let kind = ink.map_or(GlyphKind::Blank, |cut| GlyphKind::Color {
                cut,
                bitmap: None,
            });
            pictures.remember(key, GlyphEntry::new(&unit.face, kind));
        }
        Ok(ink.into_iter().collect())
    }

    /// 走りのインクと、見える単色の部分が混ざるか（的と変換を替えたまま戻る）。
    ///
    /// `Art` では、単色の部分は続きの絵を閉じて行の絵へ描かれるので、最後の単色の部分より後だけを測る。
    fn measure_away(&self, unit: &Unit) -> Result<(Option<PxRect>, bool)> {
        let art = self.canvas()?.color == ColorPath::Art;
        // SAFETY: 生きている DC から命令の列を作るだけ。
        let fresh = || unsafe { self.dc.CreateCommandList() };
        let (mut list, mut mixed) = (fresh()?, false);
        unit.with_run(|run| {
            let parts = self.translate(unit.origin, run, None, unit.mode)?;
            each_part(&parts, |part| {
                if part.glyphImageFormat & COLOR_FORMATS == 0 {
                    let base = &part.base;
                    let at = Vector2 {
                        x: base.baselineOriginX,
                        y: base.baselineOriginY,
                    };
                    let ink =
                        self.plain_ink(at, &unit.turned, part.measuringMode, &base.glyphRun)?;
                    mixed |= ink.is_some();
                    if art {
                        list = fresh()?;
                        return Ok(());
                    }
                }
                self.color_part(part, &unit.brush, &unit.turned, Some(&list))
            })
        })?;
        Ok((self.list_ink(&list, &self.row)?, mixed))
    }

    /// 単色の走りのインク（外向きに 1 画素広げる。変換は `turned` のまま戻る）。
    fn plain_ink(
        &self,
        origin: Vector2,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
    ) -> Result<Option<PxRect>> {
        let mut bounds = D2D_RECT_F::default();
        // SAFETY: 描いている最中の DC と、生きている走り。書き込み先は局所の値。
        unsafe {
            self.dc.SetTransform(turned);
            let asked = self
                .dc
                .GetGlyphRunWorldBounds(origin, run, mode, &mut bounds);
            asked.ok()?;
        }
        Ok(measured(&bounds)?.map(|ink| PxRect {
            left: ink.left.saturating_sub(1),
            top: ink.top.saturating_sub(1),
            right: ink.right.saturating_add(1),
            bottom: ink.bottom.saturating_add(1),
        }))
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
    /// 受け手が頼んだ絵の寸（頼んだ順。作った絵のほかに、借りた絵と使い直した絵も載る）。
    pub(super) static ASKED_SIZES: RefCell<Vec<(u32, u32)>> = const { RefCell::new(Vec::new()) };
}

#[cfg(test)]
#[path = "viewbox_draw_glyph_reuse_tests.rs"]
mod tests;
