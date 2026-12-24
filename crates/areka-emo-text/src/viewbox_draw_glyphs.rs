//! 行の字を今の的へ描く受け手（単色の字は直に・色つきの字形は描き方 [`ColorPath`] に従う）。
//!
//! `F16` の的では、色つきの字形（COLR・SVG・絵の形）の色は書体の持つ sRGB の値なので、続きごとに 8 ビットの
//! 透明な絵へ描き、ガンマを外して的へ重ねる。重ねる順は DirectWrite が字形の走りを渡す順のまま。

use std::mem::ManuallyDrop;
use std::sync::{Arc, Mutex, MutexGuard};

use windows_core::{BOOL, HRESULT, IUnknown, Interface, Ref, Result, implement};
use windows_numerics::{Matrix3x2, Vector2};
use wintf::ecs::color::linear_to_srgb;
use wintf::ecs::color_effects::degamma_image;

use self::reuse::Ink;
pub(super) use self::reuse::Reuse;
use super::pictures::GlyphClass;
#[cfg(test)]
use super::underline::ASKED;
use super::underline::{BITMAP_FORMATS, COLOR_FORMATS, DESIRED_FORMATS, with_part};
use crate::bindings::*;

/// 色つきの字形の描き方。
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum ColorPath {
    /// 的へ直に描く（`U8`。`DrawTextLayout` の色つきの字のオプションありと同じ画素）。
    Direct,
    /// sRGB の絵に取り込み、ガンマを外して重ねる（`F16`）。
    #[default]
    Art,
    /// 色つきの字形に分けず、単色の走りとして描く（色つきの字のオプションが無いとき）。
    Mono,
}

/// 見分けの筆の走りの描き先。
pub(super) enum GlyphTarget<'a> {
    Picture(&'a ID2D1Bitmap1),
    Skip,
}

/// 振り分けの描きが集めた打ち消し線 1 本（塗る矩形・そのときの変換・塗る筆・区間の効果）。
pub(super) struct StruckLine {
    pub rect: D2D_RECT_F,
    pub transform: Matrix3x2,
    pub brush: ID2D1Brush,
    /// 受け手に届いたままの区間の効果（効果なしは `None`）。
    pub effect: Option<IUnknown>,
}

/// 見分けの筆を差して動いた字の位置を、差す前の位置へ戻すずれ（文字の位置ごと・行の座標）。
///
/// DirectWrite は効果の違う字の境でカーニングを切るので、差した後の行では境より後ろの字が差す前と違う所に来る。
#[derive(Clone, Default)]
pub(super) struct MarkShift {
    /// 文字の位置ごとの（差した後の点, 差す前の点 − 差した後の点）。どの字も動かなかった行は空。
    points: Vec<(Vector2, Vector2)>,
    vertical: bool,
}

impl MarkShift {
    /// 文字の位置ごとの差す前と差した後の点から作る（行の終わりの位置を含めて同じ数）。
    pub(super) fn new(before: &[Vector2], after: &[Vector2], vertical: bool) -> MarkShift {
        let points: Vec<_> = after
            .iter()
            .zip(before)
            .map(|(a, b)| (*a, *b - *a))
            .collect();
        let moved = points
            .iter()
            .any(|(_, d)| d.x.abs() > 1e-4 || d.y.abs() > 1e-4);
        MarkShift {
            points: if moved { points } else { Vec::new() },
            vertical,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub(super) fn vertical(&self) -> bool {
        self.vertical
    }

    /// 文字の位置 `position` から始まる字のずれ。
    pub(super) fn at(&self, position: u32) -> Vector2 {
        self.points
            .get(position as usize)
            .map_or(Vector2::zero(), |(_, d)| *d)
    }

    /// 差した後の行の中の向きの座標 `inline`（行の座標）にいちばん近い文字の位置のずれ。
    pub(super) fn near(&self, inline: f32) -> Vector2 {
        let along = |p: &Vector2| if self.vertical { p.y } else { p.x };
        self.points
            .iter()
            .min_by(|a, b| {
                (along(&a.0) - inline)
                    .abs()
                    .total_cmp(&(along(&b.0) - inline).abs())
            })
            .map_or(Vector2::zero(), |(_, d)| *d)
    }

    /// 行の中の向きの成分。
    pub(super) fn inline(&self, v: Vector2) -> f32 {
        if self.vertical { v.y } else { v.x }
    }
}

/// 描いている最中に替わるもの。
#[derive(Default)]
struct Canvas {
    /// 今の的（`None` なら行の絵）。
    now: Option<ID2D1Bitmap1>,
    /// 開いている色つきの字形の続きの絵（`None` なら今の的へ直に描いている）。
    art: Option<ID2D1Bitmap1>,
    color: ColorPath,
    /// 的（[`Self::now`]）ごとの、もう描いたインク。`Art` では、開いている続きの絵の分だけ。
    inks: Vec<(Option<ID2D1Bitmap1>, Ink)>,
    /// 見分けの筆（`IUnknown` の同一性）と描き先（`None` は描かない）。
    marked: Vec<(IUnknown, Option<ID2D1Bitmap1>)>,
    /// 塗らずに集めた打ち消し線（`None` ならその場で塗る）。
    struck: Option<Vec<StruckLine>>,
    /// 字と打ち消し線を差す前の位置へ戻すずれと、`Draw` の原点。
    shift: MarkShift,
    origin: Vector2,
}

/// 行の的と、描いている最中の [`Canvas`]。
struct Painter {
    dc: ID2D1DeviceContext4,
    factory: IDWriteFactory4,
    analyzer: IDWriteTextAnalyzer2,
    /// 塗りの木（COLRv1）を描ける口（Windows 11 22H2 から・無ければ COLRv0 の層で描く）。
    paint: Option<(IDWriteFactory8, ID2D1DeviceContext7)>,
    row: ID2D1Bitmap1,
    /// 行の区切りの寸（行の絵はこれより大きいことがある）。
    tile: (u32, u32),
    world: Matrix3x2,
    brush: ID2D1SolidColorBrush,
    art: Mutex<Canvas>,
    /// 最初の失敗（DirectWrite は受け手の失敗を `Draw` の戻り値へ伝えないことがある）。
    failure: Mutex<Option<windows_core::Error>>,
    /// 覚えた字の絵の使い回し（`None` なら、インクも覚えない）。
    reuse: Option<Reuse>,
}

// SAFETY: Painter は D2D のコンテキスト・DirectWrite の工場と解析器・絵・筆・字の絵の取っ手（`Rc`）・走りの写しを持つ。
// 作る: `draw_layout_as` か `draw_layout_split_at` を呼んだスレッド。
// 使う: 同じスレッドの `IDWriteTextLayout::Draw`（呼んだスレッドの上で同期に受け手を呼ぶ）と、その後の後始末。捨てる: 同じスレッドで、呼ばれた関数から戻るとき。
// 健全な理由: `Send` が要るのは受け手の欄 `Arc<Painter>` の型の上の制約のためで、描き手は `Draw` の 1 回の間に
// 作ったスレッドの外へ出ず、D2D のコンテキストが別のスレッドから触られることも、`Rc` の数が別のスレッドで変わることも無い。
unsafe impl Send for Painter {}
// SAFETY: 共有の参照 `&Painter` を持つのは、それを作ったスレッドだけ（`Draw` は同期に受け手を呼ぶ）。同時の読みは起きない。
unsafe impl Sync for Painter {}

/// `row` を的にして描いている最中の `dc` で、行の字を `world` の変換の下に、色つきの字形を `color` で描く。
///
/// `tile` は `row` のうち描く区切りの寸。`reuse` が在れば、色つきの字形だけの走りを覚えた絵で描く。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_layout_as(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    row: &ID2D1Bitmap1,
    tile: (u32, u32),
    layout: &IDWriteTextLayout,
    origin: Vector2,
    brush: &ID2D1SolidColorBrush,
    world: Matrix3x2,
    color: ColorPath,
    reuse: Option<Reuse>,
) -> Result<()> {
    let painter = Painter {
        tile,
        reuse,
        art: Mutex::new(Canvas {
            color,
            ..Canvas::default()
        }),
        ..Painter::new(dc, factory, row, brush, world)?
    };
    draw_with(layout, Arc::new(painter), origin)
}

/// `rest` を的にして描いている最中の `dc` で行の字を描き、見分けの筆の走り（字形と打ち消し線）を `marked` の描き先へ振り分ける。
///
/// 打ち消し線は塗らずに、届いた順に集めて返す（呼び手が字形の後に、区間の効果の筆で描き先を選んで塗る）。
/// `rest` と `marked` の絵は `tile` 以上の寸で、呼ぶ前に透明に消してある。戻ったとき的は `rest`、変換は `world`。
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_layout_split(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    rest: &ID2D1Bitmap1,
    tile: (u32, u32),
    layout: &IDWriteTextLayout,
    origin: Vector2,
    brush: &ID2D1SolidColorBrush,
    world: Matrix3x2,
    color: ColorPath,
    marked: &[(&ID2D1SolidColorBrush, GlyphTarget<'_>)],
) -> Result<Vec<StruckLine>> {
    let shift = MarkShift::default();
    draw_layout_split_at(
        dc, factory, rest, tile, layout, origin, brush, world, color, marked, &shift, None,
    )
}

/// [`draw_layout_split`] に、見分けの筆を差して動いた字を差す前の位置へ戻すずれ `shift` と、覚えた絵の使い回しを渡す。
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_layout_split_at(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    rest: &ID2D1Bitmap1,
    tile: (u32, u32),
    layout: &IDWriteTextLayout,
    origin: Vector2,
    brush: &ID2D1SolidColorBrush,
    world: Matrix3x2,
    color: ColorPath,
    marked: &[(&ID2D1SolidColorBrush, GlyphTarget<'_>)],
    shift: &MarkShift,
    reuse: Option<Reuse>,
) -> Result<Vec<StruckLine>> {
    let marked = marked
        .iter()
        .map(|(brush, target)| {
            let to = match target {
                GlyphTarget::Picture(picture) => Some((*picture).clone()),
                GlyphTarget::Skip => None,
            };
            Ok((brush.cast::<IUnknown>()?, to))
        })
        .collect::<Result<_>>()?;
    let painter = Painter {
        tile,
        reuse,
        art: Mutex::new(Canvas {
            color,
            marked,
            struck: Some(Vec::new()),
            shift: shift.clone(),
            origin,
            ..Canvas::default()
        }),
        ..Painter::new(dc, factory, rest, brush, world)?
    };
    let painter = Arc::new(painter);
    draw_with(layout, Arc::clone(&painter), origin)?;
    Ok(painter.canvas()?.struck.take().unwrap_or_default())
}

/// `painter` を受け手にして `Draw` し、的と変換を戻す。描き手の錠を取れなければ `error!`＋`Err`。
fn draw_with(layout: &IDWriteTextLayout, painter: Arc<Painter>, origin: Vector2) -> Result<()> {
    let renderer: IDWriteTextRenderer1 = ArtRenderer(Arc::clone(&painter)).into();
    // SAFETY: 生きている行と受け手。受け手は呼び出しの間だけ使われる。
    let drawn = unsafe { layout.Draw(None, &renderer, origin.x, origin.y) }.ok();
    // 失敗しても的と変換を戻す。
    let closed = painter.home();
    // SAFETY: 描いている最中の DC の変換を戻す。
    unsafe { painter.dc.SetTransform(&painter.world) };
    let failure = match painter.failure.try_lock() {
        Ok(mut failure) => failure.take(),
        Err(_) => {
            tracing::error!("字の描き手の失敗を読む錠を取れない(毒か再入)");
            return Err(E_FAIL.into());
        }
    };
    match failure {
        Some(e) => Err(e),
        None => drawn.and(closed),
    }
}

impl Painter {
    fn new(
        dc: &ID2D1DeviceContext,
        factory: &IDWriteFactory2,
        row: &ID2D1Bitmap1,
        brush: &ID2D1SolidColorBrush,
        world: Matrix3x2,
    ) -> Result<Self> {
        // SAFETY: 生きている絵の寸を読むだけ。
        let size = unsafe { row.GetPixelSize() };
        Ok(Painter {
            dc: dc.cast()?,
            factory: factory.cast()?,
            // SAFETY: 生きている工場から作るだけ。
            analyzer: unsafe { factory.CreateTextAnalyzer()? }.cast()?,
            paint: factory.cast().ok().zip(dc.cast().ok()),
            row: row.clone(),
            tile: (size.width, size.height),
            world,
            brush: brush.clone(),
            art: Mutex::default(),
            failure: Mutex::default(),
            reuse: None,
        })
    }

    /// 失敗を覚えてから返す。
    fn noted(&self, result: Result<()>) -> Result<()> {
        if let Err(e) = &result {
            match self.failure.try_lock() {
                Ok(mut failure) => {
                    failure.get_or_insert_with(|| e.clone());
                }
                // 呼び手も同じ錠を取れずに `error!`＋`Err` を返す。
                Err(_) => tracing::error!("字の描き手の失敗を残す錠を取れない(毒か再入)"),
            }
        }
        result
    }

    /// 的の錠（取れなければ `error!`＋`Err`）。
    fn canvas(&self) -> Result<MutexGuard<'_, Canvas>> {
        self.art.try_lock().map_err(|_| {
            tracing::error!("字の描き手の的の錠を取れない(毒か再入)");
            E_FAIL.into()
        })
    }

    /// 開いている続きの絵を、ガンマを外して今の的へ重ねて閉じる。
    fn to_row(&self) -> Result<()> {
        let (art, now) = {
            let mut canvas = self.canvas()?;
            (canvas.art.take(), canvas.now.clone())
        };
        self.close(art, now)
    }

    /// 開いている続きを閉じ、的を行の絵へ戻す。
    fn home(&self) -> Result<()> {
        let (art, now) = {
            let mut canvas = self.canvas()?;
            (canvas.art.take(), canvas.now.take())
        };
        let moved = now.is_some();
        let closed = self.close(art, now);
        if moved {
            // SAFETY: 描いている最中の DC の的を行の絵へ戻す。
            unsafe { self.dc.SetTarget(&self.row) };
        }
        closed
    }

    /// 続きの絵 `art` を、ガンマを外して `now`（`None` なら行の絵）へ重ねる。
    fn close(&self, art: Option<ID2D1Bitmap1>, now: Option<ID2D1Bitmap1>) -> Result<()> {
        let Some(art) = art else {
            return Ok(());
        };
        // SAFETY: 描いている最中の DC の的と変換を替える。
        unsafe {
            self.dc.SetTarget(now.as_ref().unwrap_or(&self.row));
            self.dc.SetTransform(&Matrix3x2::identity());
        }
        let dc: &ID2D1DeviceContext = &self.dc;
        let art: &ID2D1Image = &art;
        let image = degamma_image(dc, art);
        if let Ok(image) = &image {
            // SAFETY: 描いている最中の DC へ、生きている効果の出力を 1:1 に描く。
            unsafe {
                self.dc.DrawImage(
                    image.as_interface::<ID2D1Image>(),
                    None,
                    None,
                    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    D2D1_COMPOSITE_MODE_SOURCE_OVER,
                );
            }
        }
        // SAFETY: 描いている最中の DC の変換を戻す。
        unsafe { self.dc.SetTransform(&self.world) };
        image.map(drop)
    }

    /// 的を色つきの字形の続きの絵へ替える（開いていればそのまま続ける）。
    fn to_art(&self) -> Result<()> {
        if self.canvas()?.art.is_some() {
            return Ok(());
        }
        let (width, height) = self.tile;
        let art = self.clean_picture(D2D_SIZE_U { width, height })?;
        let mut canvas = self.canvas()?;
        canvas.art = Some(art);
        canvas.inks.clear();
        Ok(())
    }

    /// 透明な 8 ビットの sRGB の絵を作り、的にする。
    fn clean_picture(&self, size: D2D_SIZE_U) -> Result<ID2D1Bitmap1> {
        #[cfg(test)]
        reuse::MADE.with_borrow_mut(|made| made.push((size.width, size.height)));
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            colorContext: ManuallyDrop::new(None),
        };
        // SAFETY: 中身を渡さずに絵を作り、描いている最中の DC の的にして消す。
        unsafe {
            let picture = self.dc.CreateBitmap(size, None, 0, &props)?;
            self.dc.SetTarget(&picture);
            self.dc.Clear(None);
            Ok(picture)
        }
    }

    /// 区間の効果から描き先を決め、今の的と違えば開いている続きを閉じてから替える（描かない走りなら偽）。
    fn aim(&self, effect: Option<&IUnknown>) -> Result<bool> {
        let to = {
            let canvas = self.canvas()?;
            if canvas.marked.is_empty() {
                return Ok(true);
            }
            let id = effect.map(|e| e.cast::<IUnknown>()).transpose()?;
            let to = match id.and_then(|id| canvas.marked.iter().find(|(m, _)| *m == id)) {
                Some((_, None)) => return Ok(false),
                Some((_, Some(picture))) => Some(picture.clone()),
                None => None,
            };
            if canvas.now == to {
                return Ok(true);
            }
            to
        };
        self.to_row()?;
        // SAFETY: 描いている最中の DC の的を、生きている絵へ替える。
        unsafe { self.dc.SetTarget(to.as_ref().unwrap_or(&self.row)) };
        self.canvas()?.now = to;
        Ok(true)
    }

    /// 区間の効果の描き先へ的を替えて `draw` で描く（描かない走りは描かない）。
    fn routed(
        &self,
        effect: Option<&IUnknown>,
        draw: impl FnOnce(&ID2D1Brush) -> Result<()>,
    ) -> Result<()> {
        if !self.aim(effect)? {
            return Ok(());
        }
        draw(&self.brush(effect))
    }

    /// 区間の効果の筆（無ければ既定の字の筆）。
    fn brush(&self, effect: Option<&IUnknown>) -> ID2D1Brush {
        match effect.and_then(|e| e.cast::<ID2D1Brush>().ok()) {
            Some(brush) => brush,
            None => self.brush.clone().into(),
        }
    }

    /// 絵へ描くときの字の筆（線形の筆の色を sRGB へ戻す）。
    fn srgb_brush(&self, brush: &ID2D1Brush) -> Result<ID2D1Brush> {
        let brush: ID2D1SolidColorBrush = brush.cast()?;
        // SAFETY: 生きている筆の色を読み、呼び出しの間だけ借りる色で筆を作る。
        unsafe {
            let c = brush.GetColor();
            let srgb = D2D1_COLOR_F {
                r: linear_to_srgb(c.r),
                g: linear_to_srgb(c.g),
                b: linear_to_srgb(c.b),
                a: c.a,
            };
            Ok(self.dc.CreateSolidColorBrush(&srgb, None)?.into())
        }
    }

    /// 走りや線を縦書きの向きへ回す変換。
    fn turned(
        &self,
        origin: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        sideways: bool,
    ) -> Result<Matrix3x2> {
        if angle == DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES && !sideways {
            return Ok(self.world);
        }
        let mut m = DWRITE_MATRIX::default();
        // SAFETY: 生きている解析器が、生きている行列へ書くだけ。
        unsafe {
            self.analyzer
                .GetGlyphOrientationTransform(angle, sideways, origin.x, origin.y, &mut m)
                .ok()?;
        }
        let turn = Matrix3x2 {
            m11: m.m11,
            m12: m.m12,
            m21: m.m21,
            m22: m.m22,
            m31: m.dx,
            m32: m.dy,
        };
        Ok(turn * self.world)
    }

    /// 走りを色つきの字形の部分へ分ける（色つきの字形が無ければ `DWRITE_E_NOCOLOR`）。
    fn translate(
        &self,
        origin: Vector2,
        run: *const DWRITE_GLYPH_RUN,
        description: Option<*const DWRITE_GLYPH_RUN_DESCRIPTION>,
        mode: DWRITE_MEASURING_MODE,
    ) -> Result<IDWriteColorGlyphRunEnumerator1> {
        #[cfg(test)]
        ASKED.set(ASKED.get() + 1);
        // SAFETY: DirectWrite が `Draw` の間だけ渡す走りを、その間だけ使う。
        unsafe {
            match &self.paint {
                Some((factory, dc)) => {
                    let formats = DESIRED_FORMATS | DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE;
                    let level = dc.GetPaintFeatureLevel();
                    factory.TranslateColorGlyphRun(
                        origin,
                        run,
                        description,
                        formats,
                        level,
                        mode,
                        None,
                        0,
                    )
                }
                None => self.factory.TranslateColorGlyphRun(
                    origin,
                    run,
                    description,
                    DESIRED_FORMATS,
                    mode,
                    None,
                    0,
                ),
            }
        }
    }

    fn glyph_run(
        &self,
        origin: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        brush: &ID2D1Brush,
    ) -> Result<()> {
        // SAFETY: DirectWrite が `Draw` の間だけ渡す走り（null は弾く）。
        let shape = unsafe { run.as_ref() }.ok_or(E_INVALIDARG)?;
        let turned = self.turned(origin, angle, shape.isSideways.as_bool())?;
        #[cfg(test)]
        self.note_run(origin, angle, &turned, mode, shape, brush)?;
        if !self.place_run(origin, &turned, mode, shape, brush)? {
            let description = (!description.is_null()).then_some(description);
            self.draw_run(origin, &turned, mode, shape, description, brush)?;
        }
        #[cfg(test)]
        if FAIL_RUN.get() {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: 描いている最中の DC の変換を戻す。
        unsafe { self.dc.SetTransform(&self.world) };
        Ok(())
    }

    /// 覚えた絵を使わずに走り全体を描く（変換は `turned` のまま戻る）。
    fn draw_run(
        &self,
        origin: Vector2,
        turned: &Matrix3x2,
        mode: DWRITE_MEASURING_MODE,
        run: &DWRITE_GLYPH_RUN,
        description: Option<*const DWRITE_GLYPH_RUN_DESCRIPTION>,
        brush: &ID2D1Brush,
    ) -> Result<()> {
        let color = self.canvas()?.color;
        let colors = match color {
            ColorPath::Mono => None,
            ColorPath::Direct | ColorPath::Art => {
                match self.translate(origin, run, description, mode) {
                    Err(e) if e.code() == DWRITE_E_NOCOLOR => None,
                    Err(e) => return Err(e),
                    Ok(runs) => Some(runs),
                }
            }
        };
        match colors {
            None => {
                self.to_row()?;
                // SAFETY: 描いている最中の DC と、生きている走りと筆。
                unsafe {
                    self.dc.SetTransform(turned);
                    self.dc.DrawGlyphRun(origin, run, description, brush, mode);
                }
                self.note_plain(origin, turned, mode, run)
            }
            Some(runs) => {
                let mut class = GlyphClass::Plain;
                each_part(&runs, |part| {
                    class = with_part(class, part.glyphImageFormat);
                    self.color_part(part, brush, turned, None)
                })?;
                self.note_drawn(class, origin, turned, mode, run, brush)
            }
        }
    }

    /// 色つきの字形の 1 部分を描く（`Art` の色つきの部分だけを絵へ、ほかは今の的へ直に描く）。
    ///
    /// `to` が在れば、続きの絵を開け閉めせずに、それを的にして描く（`Art` の筆の色は、どの部分も絵と同じにする）。
    fn color_part(
        &self,
        part: &DWRITE_COLOR_GLYPH_RUN1,
        brush: &ID2D1Brush,
        turned: &Matrix3x2,
        to: Option<&ID2D1Image>,
    ) -> Result<()> {
        const FOREGROUND: u16 = 0xFFFF;
        let (format, mode, base) = (part.glyphImageFormat, part.measuringMode, &part.base);
        let at = Vector2 {
            x: base.baselineOriginX,
            y: base.baselineOriginY,
        };
        let has = |formats: DWRITE_GLYPH_IMAGE_FORMATS| format & formats != 0;
        let art = self.canvas()?.color == ColorPath::Art && (to.is_some() || has(COLOR_FORMATS));
        match to {
            // SAFETY: 描いている最中の DC の的を、生きている絵か命令の列へ替える。
            Some(to) => unsafe { self.dc.SetTarget(to) },
            None if art => self.to_art()?,
            None => self.to_row()?,
        }
        let brush = if art {
            self.srgb_brush(brush)?
        } else {
            brush.clone()
        };
        // SAFETY: 描いている最中の DC と、列挙が次へ進むまで生きている走り。
        unsafe {
            self.dc.SetTransform(turned);
            if has(BITMAP_FORMATS) {
                let snap = D2D1_COLOR_BITMAP_GLYPH_SNAP_OPTION_DEFAULT;
                self.dc
                    .DrawColorBitmapGlyphRun(format, at, &base.glyphRun, mode, snap);
            } else if has(DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE)
                && let Some((_, dc)) = &self.paint
            {
                dc.DrawPaintGlyphRun(at, &base.glyphRun, &brush, 0, mode);
            } else if has(DWRITE_GLYPH_IMAGE_FORMATS_SVG) {
                let style = None::<&ID2D1SvgGlyphStyle>;
                self.dc
                    .DrawSvgGlyphRun(at, &base.glyphRun, &brush, style, 0, mode);
            } else {
                let fill = if has(COLOR_FORMATS) && base.paletteIndex != FOREGROUND {
                    let c = &base.runColor;
                    let color = D2D1_COLOR_F {
                        r: c.r,
                        g: c.g,
                        b: c.b,
                        a: c.a,
                    };
                    self.dc.CreateSolidColorBrush(&color, None)?.into()
                } else {
                    brush
                };
                let description = base.glyphRunDescription.cast_const();
                let description = (!description.is_null()).then_some(description);
                self.dc
                    .DrawGlyphRun(at, &base.glyphRun, description, &fill, mode);
            }
        }
        Ok(())
    }

    /// 打ち消し線を、集めるなら区間の効果の筆と集め、そうでなければ区間の効果の描き先へ塗る。
    fn strike(
        &self,
        effect: Option<&IUnknown>,
        origin: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        line: *const DWRITE_STRIKETHROUGH,
    ) -> Result<()> {
        if self.canvas()?.struck.is_none() {
            return self.routed(effect, |brush| {
                self.strikethrough(origin, angle, line, brush)
            });
        }
        let (origin, line) = self.unshifted(origin, line)?;
        let (rect, transform) = self.stroke(origin, angle, &line)?;
        let brush = self.brush(effect);
        if let Some(struck) = &mut self.canvas()?.struck {
            struck.push(StruckLine {
                rect,
                transform,
                brush,
                effect: effect.cloned(),
            });
        }
        Ok(())
    }

    /// 走りの原点を差す前の位置へ戻す（`description` の無い走りは動かさない）。
    fn glyph_origin(
        &self,
        origin: Vector2,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
    ) -> Result<Vector2> {
        // SAFETY: DirectWrite が `Draw` の間だけ渡す走りの説明（null は動かさない）。
        let Some(description) = (unsafe { description.as_ref() }) else {
            return Ok(origin);
        };
        Ok(origin + self.canvas()?.shift.at(description.textPosition))
    }

    /// 打ち消し線の始まりと終わりを差す前の位置へ戻す。
    fn unshifted(
        &self,
        origin: Vector2,
        line: *const DWRITE_STRIKETHROUGH,
    ) -> Result<(Vector2, DWRITE_STRIKETHROUGH)> {
        // SAFETY: DirectWrite が `Draw` の間だけ渡す線の値（null は弾く）。
        let mut line = *unsafe { line.as_ref() }.ok_or(E_INVALIDARG)?;
        let canvas = self.canvas()?;
        let shift = &canvas.shift;
        if shift.is_empty() {
            return Ok((origin, line));
        }
        let start = shift.inline(origin - canvas.origin);
        let (head, tail) = (shift.near(start), shift.near(start + line.width));
        line.width += shift.inline(tail) - shift.inline(head);
        Ok((origin + head, line))
    }

    /// 打ち消し線の矩形と、それを塗る変換。
    fn stroke(
        &self,
        origin: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        line: *const DWRITE_STRIKETHROUGH,
    ) -> Result<(D2D_RECT_F, Matrix3x2)> {
        // SAFETY: DirectWrite が `Draw` の間だけ渡す線の値（null は弾く）。
        let line = unsafe { line.as_ref() }.ok_or(E_INVALIDARG)?;
        let left = origin.x;
        let top = origin.y + line.offset;
        let rect = D2D_RECT_F {
            left,
            top,
            right: left + line.width,
            bottom: top + line.thickness,
        };
        Ok((rect, self.turned(origin, angle, false)?))
    }

    fn strikethrough(
        &self,
        origin: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        line: *const DWRITE_STRIKETHROUGH,
        brush: &ID2D1Brush,
    ) -> Result<()> {
        let (rect, turned) = self.stroke(origin, angle, line)?;
        self.to_row()?;
        // SAFETY: 描いている最中の DC へ、生きている筆で塗り、変換を戻す。
        unsafe {
            self.dc.SetTransform(&turned);
            self.dc.FillRectangle(&rect, brush);
            self.dc.SetTransform(&self.world);
        }
        self.note_line(&rect, &turned)
    }
}

/// 色の部分を順に `draw` へ渡す。
fn each_part(
    parts: &IDWriteColorGlyphRunEnumerator1,
    mut draw: impl FnMut(&DWRITE_COLOR_GLYPH_RUN1) -> Result<()>,
) -> Result<()> {
    loop {
        let mut more = BOOL(0);
        // SAFETY: 列挙を進めるだけ。出の場所は生きている局所の値。
        unsafe { parts.MoveNext(&mut more) }.ok()?;
        if !more.as_bool() {
            return Ok(());
        }
        let mut part = std::ptr::null();
        // SAFETY: 出の場所は生きている局所の値。今の走りは次の `MoveNext` まで生きている（null は弾く）。
        let part = unsafe {
            parts.GetCurrentRun(&mut part).ok()?;
            part.as_ref()
        }
        .ok_or(E_INVALIDARG)?;
        draw(part)?;
    }
}

/// 行の字形の走りと打ち消し線を順に [`Painter`] へ渡す受け手（`Draw` の 1 回の間だけ生きる）。
#[implement(IDWriteTextRenderer1)]
struct ArtRenderer(Arc<Painter>);

impl IDWritePixelSnapping_Impl for ArtRenderer_Impl {
    fn IsPixelSnappingDisabled(
        &self,
        _context: *const core::ffi::c_void,
        disabled: *mut BOOL,
    ) -> HRESULT {
        if disabled.is_null() {
            return E_INVALIDARG;
        }
        // D2D の描画は NO_SNAP を使わない＝寄せは有効。
        // SAFETY: DirectWrite が渡す書き込み先（null は上で弾いた）。
        unsafe { disabled.write(BOOL(0)) };
        HRESULT(0)
    }

    fn GetCurrentTransform(
        &self,
        _context: *const core::ffi::c_void,
        transform: *mut DWRITE_MATRIX,
    ) -> HRESULT {
        if transform.is_null() {
            return E_INVALIDARG;
        }
        let w = &self.0.world;
        // SAFETY: DirectWrite が渡す書き込み先（null は上で弾いた）。
        unsafe {
            transform.write(DWRITE_MATRIX {
                m11: w.m11,
                m12: w.m12,
                m21: w.m21,
                m22: w.m22,
                dx: w.m31,
                dy: w.m32,
            })
        };
        HRESULT(0)
    }

    fn GetPixelsPerDip(&self, _context: *const core::ffi::c_void, dip: *mut f32) -> HRESULT {
        if dip.is_null() {
            return E_INVALIDARG;
        }
        // SAFETY: DirectWrite が渡す書き込み先（null は上で弾いた）。
        unsafe { dip.write(1.0) };
        HRESULT(0)
    }
}

impl IDWriteTextRenderer_Impl for ArtRenderer_Impl {
    fn DrawGlyphRun(
        &self,
        _context: *const core::ffi::c_void,
        x: f32,
        y: f32,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        effect: Ref<IUnknown>,
    ) -> HRESULT {
        let angle = DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES;
        let drawn = self.0.routed(effect.as_ref(), |brush| {
            let at = self.0.glyph_origin(Vector2 { x, y }, description)?;
            self.0.glyph_run(at, angle, mode, run, description, brush)
        });
        self.0.noted(drawn).into()
    }

    /// 下線は行の TextLayout に焼かない。
    fn DrawUnderline(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _underline: *const DWRITE_UNDERLINE,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
    }

    fn DrawStrikethrough(
        &self,
        _context: *const core::ffi::c_void,
        x: f32,
        y: f32,
        line: *const DWRITE_STRIKETHROUGH,
        effect: Ref<IUnknown>,
    ) -> HRESULT {
        let (at, angle) = (Vector2 { x, y }, DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES);
        let drawn = self.0.strike(effect.as_ref(), at, angle, line);
        self.0.noted(drawn).into()
    }

    /// 埋め込み物は使わない。
    fn DrawInlineObject(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _object: Ref<IDWriteInlineObject>,
        _sideways: BOOL,
        _right_to_left: BOOL,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
    }
}

impl IDWriteTextRenderer1_Impl for ArtRenderer_Impl {
    fn DrawGlyphRun(
        &self,
        _context: *const core::ffi::c_void,
        x: f32,
        y: f32,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        effect: Ref<IUnknown>,
    ) -> HRESULT {
        let drawn = self.0.routed(effect.as_ref(), |brush| {
            let at = self.0.glyph_origin(Vector2 { x, y }, description)?;
            self.0.glyph_run(at, angle, mode, run, description, brush)
        });
        self.0.noted(drawn).into()
    }

    fn DrawUnderline(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _underline: *const DWRITE_UNDERLINE,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
    }

    fn DrawStrikethrough(
        &self,
        _context: *const core::ffi::c_void,
        x: f32,
        y: f32,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        line: *const DWRITE_STRIKETHROUGH,
        effect: Ref<IUnknown>,
    ) -> HRESULT {
        let at = Vector2 { x, y };
        let drawn = self.0.strike(effect.as_ref(), at, angle, line);
        self.0.noted(drawn).into()
    }

    fn DrawInlineObject(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _object: Ref<IDWriteInlineObject>,
        _sideways: BOOL,
        _right_to_left: BOOL,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
    }
}

#[cfg(test)]
thread_local! {
    /// 真のとき走りを描いた直後（変換を戻す前）に失敗する。
    static FAIL_RUN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[path = "viewbox_draw_glyph_reuse.rs"]
mod reuse;

#[cfg(test)]
#[path = "viewbox_draw_glyphs_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "viewbox_draw_glyphs_split_tests.rs"]
mod split_tests;
