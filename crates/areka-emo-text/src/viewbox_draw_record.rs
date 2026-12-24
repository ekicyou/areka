//! viewbox_draw の子: 文字の区画の 1 フレーム（行の範囲と集まり → 鍵の変わった行だけ命令の列へ記録 →
//! 送りの節と行の節の同期）と、行の絵と既定の丸の印の焼いた絵。

use std::collections::HashMap;
use std::mem::ManuallyDrop;

use bevy_ecs::world::World;

use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::shared::{D2D1Bitmap1, D2D1CommandList, D2D1SolidColorBrush};
use wintf::ecs::color::{ComposeMode, intermediate_format, prepare_dc};
use wintf::numerics::RectF;

use super::glyphs::{ColorPath, Reuse, draw_layout_as};
use super::nodes::{LineNodes, RecordedLine, SyncOutcome};
use super::pictures::{GlyphClass, Picture, PictureUse};
use super::pose::put_still;
use super::render::{LineDraw, MarkerPaint};
use super::underline::{RowFaces, glyph_class, paint_level, row_faces};
use super::{ViewboxExecutor, device_err, none_err};
use crate::TextLayerError;
use crate::bindings::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_LINEAR,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1_PIXEL_FORMAT, D2D1_RECT_F, D2D1_SIZE_U,
    DWRITE_PAINT_FEATURE_LEVEL, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Image, ID2D1SolidColorBrush,
    IDWriteFontFace, IDWriteTextFormat,
};
use crate::canvas::{ChoiceLineContent, ContentCanvas, ResidentContent};
use crate::draw::{FontCatalog, FontFace, ResolvedFont};
use crate::layout::VisibleWindow;
use crate::look::{FontNames, StyleId, StyleTable, TextLook};
use crate::region::ScaleContract;
use crate::underline::{StrokeRect, pull_window};
use crate::viewbox::{LineOverhang, PxRect, block_axis_vector, collect_lines};
use crate::writing::WritingMode;

/// 文字の区画の 1 フレームの入力（`render_styled` が確かめた書式と、住人と 1:1 の実測のはみ出し）。
pub(super) struct LineInput<'a> {
    pub canvas: &'a ContentCanvas,
    pub window: &'a VisibleWindow,
    pub font: &'a ResolvedFont,
    pub mode: WritingMode,
    pub contract: &'a ScaleContract,
    /// 文字の領域の物理寸（余白を含まない）。
    pub size: (u32, u32),
    /// 面が文字の領域より広いか（落ち着いた字を文字の領域の縁で切る）。
    pub margined: bool,
    pub format: &'a IDWriteTextFormat,
    pub overhangs: &'a [LineOverhang],
    pub styles: &'a StyleTable,
}

/// 丸の絵の鍵（k・中心の物理ピクセルの端数の位相 x・y・半径・色の 4 成分。どれもビットそのもの）。
pub(super) type DotKey = (u32, (u32, u32), u32, [u32; 4]);

/// 覚える丸の絵の上限（枚）。
pub(super) const DOTS_MAX: usize = 64;

/// 行の記録の作業の入れ物（焼いた丸の絵と区切りの絵の列）。記録の後は空にして容量だけ残す。
#[derive(Default)]
pub struct RecordScratch {
    dots: Vec<(RectF, ID2D1Bitmap1)>,
    tiles: Vec<(PxRect, Picture)>,
}

impl RecordScratch {
    /// 入れ物の容量まで 0 か。
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.dots.capacity() == 0 && self.tiles.capacity() == 0
    }
}

/// 最後に成功した同期の装飾の表の写しと、その候補列（既定を含む）が解けた顔（空なら次の成功で取り直す）。
#[derive(Default)]
pub(super) struct DrawnStyles {
    table: StyleTable,
    faces: HashMap<FontNames, FontFace>,
}

impl DrawnStyles {
    fn new(table: &StyleTable, default: &TextLook, fonts: &FontCatalog) -> DrawnStyles {
        let mut faces = HashMap::new();
        for id in 0..=table.len() as u32 {
            let name = &table.resolve(StyleId(id), default).name;
            if !faces.contains_key(name) {
                faces.insert(name.clone(), fonts.face_or_default(name));
            }
        }
        DrawnStyles {
            table: table.clone(),
            faces,
        }
    }

    /// 候補列のどれかが、描いたときと違う顔に解けるか。
    fn faces_moved(&self, fonts: &FontCatalog) -> bool {
        self.faces
            .iter()
            .any(|(name, face)| fonts.face_or_default(name) != *face)
    }
}

impl ViewboxExecutor {
    /// 送りの位置を決め、区画と交わる行を集め、鍵の変わった行だけ記録して送りの節と行の節へ同期する。
    ///
    /// 途中の字の欄のある行は焼き分けの記録へ、無い行は今の道へ回す。
    /// 何か書いたら `true`。消去の要求が立っていて行の在る回も、何も書かなくても `true`（消去で外された
    /// 選択肢の当たり行の写しを、呼び手が作り直すため）。行の外の入力（既定の書式・印の見た目・方向・
    /// 合成の色空間）が変わったら覚えた鍵と焼き分けの絵の覚えを忘れて全部の行を記録し直す。台詞の切れ目では、
    /// 途中の字を持つ行と、装飾の番号の指す見た目が替わった行の鍵だけを忘れる（候補列の解ける書体の顔が
    /// 替わっていれば、全部の行の鍵を忘れる）。記録の失敗は記録した所が
    /// `error!` を残し、鍵と絵の覚えを忘れて `Err`（位置は確定しない・次のフレームで全部の行を記録し直す）。
    pub(super) fn sync_lines(
        &mut self,
        input: &LineInput,
        lines: &mut LineNodes,
        world: &mut World,
        scratch: &mut RecordScratch,
    ) -> Result<bool, TextLayerError> {
        let same_input = self
            .line_input
            .as_ref()
            .is_some_and(|(font, mode)| font == input.font && *mode == input.mode);
        if self.forget_lines || !same_input {
            lines.forget();
            self.forget_fade_pictures();
            self.forget_lines = false;
            self.line_input = Some((input.font.clone(), input.mode));
            self.drawn_styles.faces.clear();
        } else if self.planner.clear_pending() {
            if self.drawn_styles.faces_moved(&self.fonts) {
                lines.forget();
                self.drawn_styles.faces.clear();
            }
            let (before, default) = (&self.drawn_styles.table, &input.font.looks.default);
            lines.forget_where(|key| {
                key.fade().is_some() || key.restyled(before, input.styles, default)
            });
        }
        let k = input.contract.scale;
        let target = self
            .planner
            .resolve_position(input.window.block_offset, input.contract);
        let mut specs = collect_lines(
            input.canvas,
            k,
            input.overhangs,
            target.committed,
            input.mode,
            input.size,
        );
        let scroll = block_axis_vector(input.mode, target.committed);
        if input.margined {
            for spec in &mut specs {
                spec.cut_to(input.size, scroll);
            }
        }
        let bound = (input.size.0 as f32 / k, input.size.1 as f32 / k);
        let shift = target.committed as f32 / k;
        // 寄せた下線は送りの位置で変わるので、寄せの答えを鍵に入れる（寄せない行は送りで記録し直さない）。
        let slack = 1.0f32.max(1.0 / k);
        for spec in specs
            .iter_mut()
            .filter(|spec| spec.index >= input.window.first_visible_line)
        {
            let resident = &input.canvas.residents[spec.index];
            let (ResidentContent::GlyphRun(run)
            | ResidentContent::Choice(ChoiceLineContent { run, .. })) = &resident.content
            else {
                continue;
            };
            let (dx, dy) = resident.transform.offset();
            let row = StrokeRect {
                left: dx,
                top: dy,
                right: dx + run.size.0,
                bottom: dy + run.size.1,
            };
            spec.key.set_pull(pull_window(
                self.line_store.strokes(spec.index),
                (dx, dy),
                row,
                input.mode,
                bound,
                shift,
                slack,
            ));
        }
        self.apply_fades(&mut specs);
        let clearing = self.planner.clear_pending();
        let synced = lines.sync(world, scroll, &specs, &mut |spec| {
            #[cfg(test)]
            if FAIL_ROW.get() == Some(spec.index) {
                return Err(none_err("行の記録(テストの失敗)"));
            }
            // 見える窓より前の行で寄せの答えを持つのは、押し出されて切り抜きだけを直す行。線は最後に描いた所に置く。
            let pull = if spec.index >= input.window.first_visible_line {
                Some((bound, shift))
            } else {
                spec.key.pull_shift().map(|shift| (bound, shift))
            };
            if spec.key.fade().is_some() {
                return self.record_fade_line(spec, input, pull);
            }
            let draw = self
                .line_draw(
                    spec.index,
                    &spec.key.resident(),
                    input.format,
                    input.font,
                    input.mode,
                    input.styles,
                    k,
                    0.0,
                    pull,
                )?
                .ok_or_else(|| none_err("sync_lines: 字のある行の描きの部品"))?;
            self.record_line_in(&draw, spec.range, spec.settled_range(), k, scratch)
        });
        let outcome = match synced {
            Ok(outcome) => outcome,
            Err(err) => {
                self.forget_fade_pictures();
                return Err(err);
            }
        };
        self.retire_fade_pictures(&specs);
        self.planner.commit_position(target);
        if self.drawn_styles.faces.is_empty() || self.drawn_styles.table != *input.styles {
            self.drawn_styles =
                DrawnStyles::new(input.styles, &input.font.looks.default, &self.fonts);
        }
        self.stats.full_clears += u64::from(clearing);
        self.stats.line_records += outcome.recorded as u64;
        self.stats.line_spawns += outcome.spawned as u64;
        self.stats.line_despawns += outcome.despawned as u64;
        Ok(outcome != SyncOutcome::default() || (clearing && !specs.is_empty()))
    }

    /// 1 行の描きを行の範囲の絵に焼き、それを 1:1 で置く閉じた命令の列と、描く範囲に依らない宣言の真偽を返す
    /// （`settled` は置く範囲。行の範囲か、文字の領域の縁で切った所）。
    ///
    /// 行の範囲 `range`（整数の物理ピクセル）を装置の絵の最大の寸以下の区切り（[`row_tiles`]）に分け、
    /// 区切りごとの絵を [`Self::bake_tile`] で焼く。命令の列の中では変換を恒等に戻し、どの絵も区切りの
    /// 矩形へ `NEAREST_NEIGHBOR` で置く（D2D の字の描きは整数の平行移動の下で画素が同じだけずれるとは
    /// 限らないので、送りの位置に依らない画素を絵で作る）。宣言は、行の中の
    /// 印の絵を描かず、字形の走りの書体の顔が絵の形の字形を持たないときだけ真。失敗は起きた所で
    /// `error!` を 1 行残して `Err`。
    ///
    /// 命令の列は、記録に使ったこの実行部の DC より先に捨てる（WARP では色つきの字を記録した列を
    /// DC の後に再生・解放すると d2d1.dll が落ちる）。
    #[cfg(test)]
    pub(super) fn record_line(
        &mut self,
        draw: &LineDraw,
        range: PxRect,
        k: f32,
    ) -> Result<RecordedLine, TextLayerError> {
        self.record_line_in(draw, range, range, k, &mut RecordScratch::default())
    }

    /// [`Self::record_line`] の本体。焼いた絵の列は `scratch` の入れ物に積み、返す前に空にする。
    fn record_line_in(
        &mut self,
        draw: &LineDraw,
        range: PxRect,
        settled: PxRect,
        k: f32,
        scratch: &mut RecordScratch,
    ) -> Result<RecordedLine, TextLayerError> {
        let mut dots = std::mem::take(&mut scratch.dots);
        let mut tiles = std::mem::take(&mut scratch.tiles);
        let recorded = self.record_line_with(draw, range, settled, k, &mut dots, &mut tiles);
        dots.clear();
        tiles.clear();
        scratch.dots = dots;
        scratch.tiles = tiles;
        recorded
    }

    fn record_line_with(
        &mut self,
        draw: &LineDraw,
        range: PxRect,
        settled: PxRect,
        k: f32,
        dots: &mut Vec<(RectF, ID2D1Bitmap1)>,
        tiles: &mut Vec<(PxRect, Picture)>,
    ) -> Result<RecordedLine, TextLayerError> {
        let dc = self.dc.as_interface::<ID2D1DeviceContext>();
        prepare_dc(dc, self.compose);
        for marker in &draw.markers {
            if let MarkerPaint::Dot(ellipse, fill) = marker {
                dots.push(self.dot_bitmap(ellipse, fill, k)?);
            }
        }
        let has_image = draw
            .markers
            .iter()
            .any(|m| matches!(m, MarkerPaint::Image(..)));
        let paint = paint_level(self.dc.as_interface(), &self.dwrite);
        let class = &mut |face: &_, glyph| self.class_of(face, glyph, paint);
        let faces = row_faces(&draw.layout, k, (draw.origin.x, draw.origin.y), class)?;
        // 画素の途中に来る縁の濃さは、的の絵の寸で変わる。1:1 で置く絵と小さな字のほかに、
        // `bake_tile` の描く物を、残らず挙げる。
        let hover = draw.hover.as_ref();
        let exact = has_image
            || faces.edged
            || !draw.strokes.is_empty()
            || hover.is_some_and(|hover| !hover.rects.is_empty());

        // SAFETY: 生きている DC の値を読むだけ。
        let max = unsafe {
            self.dc
                .as_interface::<ID2D1DeviceContext>()
                .GetMaximumBitmapSize()
        };
        for tile in row_tiles(range, max) {
            tiles.push((tile, self.bake_tile(draw, dots, tile, k, faces, exact)?));
        }

        let dc = self.dc.as_interface::<ID2D1DeviceContext>();
        // SAFETY: 生きている DC から命令の列を作るだけ。
        let list =
            unsafe { dc.CreateCommandList() }.map_err(device_err("CreateCommandList(行の記録)"))?;
        // SAFETY: 的は直後の EndDraw の後に必ず外す。
        unsafe {
            dc.SetTarget(&list);
            dc.BeginDraw();
        }
        self.dc.set_transform(&Matrix3x2::identity());
        for (tile, picture) in tiles.iter() {
            put_still(&self.dc, settled, *tile, &picture.bitmap, 1.0);
        }
        // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
        let end = unsafe { dc.EndDraw(None, None) }.ok();
        // SAFETY: 的を外すだけ。
        unsafe { dc.SetTarget(None::<&ID2D1Image>) };
        end.map_err(device_err("EndDraw(行の記録)"))?;
        let list = D2D1CommandList::new(list);
        list.close().map_err(device_err("Close(行の記録)"))?;
        Ok(RecordedLine {
            list,
            content: settled,
            range_independent: !has_image && !faces.bitmap,
            holds: tiles.iter().map(|(_, p)| p.hold.clone()).collect(),
        })
    }

    /// 字形の種類（この場所の表に無ければ聞く。`paint` は [`paint_level`] の値）。
    pub(super) fn class_of(
        &self,
        face: &IDWriteFontFace,
        glyph: u16,
        paint: Option<DWRITE_PAINT_FEATURE_LEVEL>,
    ) -> GlyphClass {
        #[cfg(test)]
        if REUSE_OFF.get() {
            return GlyphClass::Plain;
        }
        self.pictures.class(face, glyph, paint.is_some(), || {
            glyph_class(&self.dwrite, face, glyph, paint)
        })
    }

    /// 行 `draw` の帯を塗った絵へ、変換 `world` の下に字を描くときの、覚えた字の絵の使い回しの入力。
    pub(super) fn reuse(&self, draw: &LineDraw, world: &Matrix3x2) -> Reuse {
        let bands = draw.hover.as_ref().map_or(&[][..], |hover| &hover.rects);
        Reuse::new(&self.pictures, bands, world)
    }

    /// 行の範囲の区切り `tile` の絵を、控えから借りて焼く（借りた絵は、`exact` なら区切りと同じ寸で、偽なら右と下が大きいことがある）。
    ///
    /// `scale(k)` に区切りの左上の整数の平行移動を足した変換の下で、ホバーの塗り → 字 → 下線 → 印の順に
    /// 焼く（字の位相は物理ピクセルの端数そのまま）。既定の丸の印は焼いた丸の絵 `dots` を 1:1 に置く。
    /// 行に色つきの字形が在れば（`faces`）、覚えた字の絵を使う受け手で描く。
    fn bake_tile(
        &mut self,
        draw: &LineDraw,
        dots: &[(RectF, ID2D1Bitmap1)],
        tile: PxRect,
        k: f32,
        faces: RowFaces,
        exact: bool,
    ) -> Result<Picture, TextLayerError> {
        let size = (
            (tile.right - tile.left) as u32,
            (tile.bottom - tile.top) as u32,
        );
        let dc = self.dc.as_interface::<ID2D1DeviceContext>();
        let format = intermediate_format(self.compose);
        let row = self
            .pictures
            .take(dc, size, format, PictureUse::Row, exact)
            .map_err(device_err("CreateBitmap(行の絵)"))?;
        // SAFETY: 的は直後の EndDraw の後に必ず外す。
        unsafe {
            dc.SetTarget(&row.bitmap);
            dc.BeginDraw();
        }
        self.dc.clear(None);
        let (left, top) = (-tile.left as f32, -tile.top as f32);
        let shift = Matrix3x2::translation(left, top);
        let scale = Matrix3x2 {
            m11: k,
            m22: k,
            m31: left,
            m32: top,
            ..Matrix3x2::identity()
        };
        self.dc.set_transform(&scale);
        if let Some(hover) = &draw.hover {
            for rect in &hover.rects {
                self.dc.fill_rectangle(rect, &hover.fill);
            }
        }
        let options = self.text_draw_options();
        let layout = &draw.layout;
        let brush = draw.text_brush.as_interface::<ID2D1SolidColorBrush>();
        let path = match self.compose {
            _ if options & D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT == 0 => None,
            ComposeMode::F16 => Some(ColorPath::Art),
            ComposeMode::U8 => faces.color.then_some(ColorPath::Direct),
        };
        let text = match path {
            Some(path) => {
                let reuse = faces.color.then(|| self.reuse(draw, &scale));
                draw_layout_as(
                    dc,
                    &self.dwrite,
                    &row.bitmap,
                    size,
                    layout,
                    draw.origin,
                    brush,
                    scale,
                    path,
                    reuse,
                )
            }
            None => {
                // SAFETY: 描いている最中の DC へ、生きている行と筆で字を描く。
                unsafe { dc.DrawTextLayout(draw.origin, layout, brush, options) };
                Ok(())
            }
        };
        for (rect, stroke) in &draw.strokes {
            match stroke {
                // SAFETY: 描いている最中の DC へ、生きている筆で矩形を塗る。矩形は呼び出しの間生きている。
                Some(stroke) => unsafe { dc.FillRectangle(&to_d2d_rect(rect), stroke) },
                None => self.dc.fill_rectangle(rect, &draw.text_brush),
            }
        }
        let mut dots = dots.iter();
        for marker in &draw.markers {
            match marker {
                MarkerPaint::Dot(..) => {
                    let Some((rect, bitmap)) = dots.next() else {
                        continue;
                    };
                    self.dc.set_transform(&shift);
                    self.dc.draw_bitmap(
                        D2D1Bitmap1::from_ref(bitmap),
                        Some(rect),
                        1.0,
                        D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                        None,
                    );
                    self.dc.set_transform(&scale);
                }
                MarkerPaint::Image(rect, bitmap) => self.dc.draw_bitmap(
                    D2D1Bitmap1::from_ref(bitmap),
                    Some(rect),
                    1.0,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                ),
            }
        }
        // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
        let end = unsafe { dc.EndDraw(None, None) }.ok();
        // SAFETY: 的を外すだけ。
        unsafe { dc.SetTarget(None::<&ID2D1Image>) };
        let text = text.map_err(device_err("字形の走りの描き(行の絵)"));
        let end = end.map_err(device_err("EndDraw(行の絵)"));
        text.and(end)?;
        Ok(row)
    }

    /// 丸の絵と、それを 1:1 で置く整数の物理ピクセルの矩形（同じ鍵なら覚えた絵を返す）。
    ///
    /// 中心の物理ピクセル（画像の画素 ×k）を整数の部分と端数の位相に分け、端数を中に含めて
    /// 恒等の変換で丸を焼く。絵の一辺は 2(⌈半径⌉+1)+1 物理ピクセル。
    pub(super) fn dot_bitmap(
        &mut self,
        ellipse: &D2D1_ELLIPSE,
        fill: &D2D1SolidColorBrush,
        k: f32,
    ) -> Result<(RectF, ID2D1Bitmap1), TextLayerError> {
        let (cx, cy) = (ellipse.point.x * k, ellipse.point.y * k);
        let radius = ellipse.radiusX * k;
        let (ix, iy) = (cx.floor(), cy.floor());
        let (fx, fy) = (cx - ix, cy - iy);
        let margin = radius.ceil() + 1.0;
        let side = 2.0 * margin + 1.0;
        let rect = RectF {
            left: ix - margin,
            top: iy - margin,
            right: ix - margin + side,
            bottom: iy - margin + side,
        };
        // SAFETY: 生きているブラシの色を読むだけ。
        let color = unsafe { fill.as_interface::<ID2D1SolidColorBrush>().GetColor() };
        let key = (
            k.to_bits(),
            (fx.to_bits(), fy.to_bits()),
            ellipse.radiusX.to_bits(),
            [color.r, color.g, color.b, color.a].map(f32::to_bits),
        );
        if let Some(bitmap) = self.dots.get(&key) {
            return Ok((rect, bitmap.clone()));
        }
        let size = D2D1_SIZE_U {
            width: side as u32,
            height: side as u32,
        };
        let dc = self.dc.as_interface::<ID2D1DeviceContext>();
        // SAFETY: 中身を渡さない（null）で作る。性質は呼び出しの間だけ生きる。
        let bitmap = unsafe { dc.CreateBitmap(size, None, 0, &target_props(self.compose)) }
            .map_err(device_err("CreateBitmap(丸の印の絵)"))?;
        // SAFETY: 的は直後の EndDraw の後に必ず外す。
        unsafe {
            dc.SetTarget(&bitmap);
            dc.BeginDraw();
        }
        self.dc.clear(None);
        self.dc.set_transform(&Matrix3x2::identity());
        let center = Vector2 {
            x: margin + fx,
            y: margin + fy,
        };
        self.dc.fill_ellipse(center, radius, radius, fill);
        // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
        let end = unsafe { dc.EndDraw(None, None) }.ok();
        // SAFETY: 的を外すだけ。
        unsafe { dc.SetTarget(None::<&ID2D1Image>) };
        end.map_err(device_err("EndDraw(丸の印の絵)"))?;
        #[cfg(test)]
        {
            self.dots_baked += 1;
        }
        if self.dots.len() >= DOTS_MAX {
            self.dots.clear();
        }
        self.dots.insert(key, bitmap.clone());
        Ok((rect, bitmap))
    }
}

/// 行の範囲を、どの辺も `max` 物理ピクセル以下の区切りへ重ならずに隙間なく分ける（行の順・左上から）。
pub(super) fn row_tiles(range: PxRect, max: u32) -> Vec<PxRect> {
    let step = max.max(1) as i64;
    let cuts = |from: i32, to: i32| {
        let mut cuts = Vec::new();
        let mut at = from as i64;
        while at < to as i64 {
            let end = (at + step).min(to as i64);
            cuts.push((at as i32, end as i32));
            at = end;
        }
        cuts
    };
    let columns = cuts(range.left, range.right);
    cuts(range.top, range.bottom)
        .into_iter()
        .flat_map(|(top, bottom)| {
            columns.iter().map(move |&(left, right)| PxRect {
                left,
                top,
                right,
                bottom,
            })
        })
        .collect()
}

/// 焼く絵の性質（的にできる合成の色空間の形式・α 掛け・96 DPI で絵の画素が物理ピクセルと 1:1）。
pub(super) fn target_props(mode: ComposeMode) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: intermediate_format(mode),
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
        colorContext: ManuallyDrop::new(None),
    }
}

#[cfg(test)]
thread_local! {
    /// 真のとき、どの行も色つきの字形の無い行として記録する（覚えた字の絵を使わない前の手順になる）。
    pub(super) static REUSE_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// その番号の行の記録が、行の節の同期の中で失敗する。
    pub(crate) static FAIL_ROW: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

fn to_d2d_rect(r: &RectF) -> D2D1_RECT_F {
    D2D1_RECT_F {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}
