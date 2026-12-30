//! viewbox_draw の子: 装飾つきの描画（`render_styled`・行レイアウトと書式の確保・強調の矩形と行の描画の補助・下線を集めて塗る）。

use std::rc::Rc;
use std::sync::Arc;

use areka_emo_present::balloon_marker::MarkerImage;
use bevy_ecs::world::World;

use windows_core::IUnknown;
use windows_numerics::Vector2;
use wintf::com::shared::D2D1SolidColorBrush;
use wintf::ecs::color::brush_color;
use wintf::ecs::types::ColorF;
use wintf::numerics::RectF;

use super::decoration::{
    LineStyles, MarkerRanges, apply_color_ranges, apply_font_ranges, line_styles_into,
    marker_ranges, without_marked,
};
use super::glyphs::MarkShift;
use super::record::{LineInput, RecordScratch};
use super::underline::{RowFaces, collect_underlines};
use super::{ViewboxExecutor, color_f, device_err};
use crate::TextLayerError;
use crate::actor::marker_bitmap;
use crate::bindings::{
    D2D1_ELLIPSE, DWRITE_HIT_TEST_METRICS, DWRITE_TEXT_RANGE, ID2D1Bitmap1, ID2D1Brush,
    ID2D1DeviceContext, ID2D1SolidColorBrush, IDWriteTextFormat, IDWriteTextLayout,
};
use crate::canvas::GlyphRunContent;
use crate::canvas::{ContentCanvas, Resident, ResidentContent};
use crate::draw::{ResolvedFont, text_format};
use crate::inline_marker::{
    CellRect, DOT_OPACITY, InlineMarkerLook, MARKER_GLYPH, dot_in_cell, image_in_cell,
    line_text_into,
};
use crate::layout::{PositionedGlyph, VisibleWindow};
use crate::look::StyleTable;
use crate::region::ScaleContract;
use crate::surface::TextSurface;
use crate::underline::{StrokeRect, pull_inside_at, stroke_overhang, stroke_rect};
use crate::viewbox::LineOverhang;
use crate::writing::WritingMode;

impl ViewboxExecutor {
    /// 装飾入りの 1 フレームの実行。何か書いたら `true`。
    ///
    /// 文字の区画（差し込み口と箱）は行の範囲と集まりを決めて行の節を同期する（`sync_lines`・`world` へ書く）。
    ///
    /// `styles` は当該 actor の装飾の表で、既定の見た目は `font.looks.default`。番号 0 しか
    /// 使われていない行は区間が 1 つになり、既定の見た目が下線も打ち消し線も持たなければ
    /// 範囲指定・色の解除・ブラシ生成のいずれも呼ばず、行の箱寸は `font.height` をそのまま渡す。
    /// それ以外の行は `line_layout_with_strokes`（生成時に 1 度だけフォント系の
    /// 範囲指定）を通り、番号 0 以外の区間がある行は `apply_color_ranges`（毎フレーム色を焼き直す）も通る。
    ///
    /// 下線は行の TextLayout に焼かず、描画資源の確定段で下線の区間が
    /// ある行だけ DirectWrite の幾何と効果を集め（字を描く原点で）、矩形を決めて見える窓の行は面の
    /// 内側へ寄せ、描画段で行の字の後に塗る。
    ///
    /// 範囲指定と描画基盤の呼び出しの失敗は `error!` を残して `Err` を返し、当該フレームを
    /// 見送る（送りの位置は未確定＝次フレーム再試行安全）。
    #[allow(clippy::too_many_arguments)]
    pub fn render_styled(
        &mut self,
        canvas: &ContentCanvas,
        window: &VisibleWindow,
        font: &ResolvedFont,
        mode: WritingMode,
        contract: &ScaleContract,
        surface: &mut TextSurface,
        world: &mut World,
        styles: &StyleTable,
    ) -> Result<bool, TextLayerError> {
        self.render_styled_in(
            canvas,
            window,
            font,
            mode,
            contract,
            surface,
            world,
            styles,
            &mut RecordScratch::default(),
        )
    }

    /// [`Self::render_styled`] の本体。行の記録の作業の入れ物は `scratch` を借りる。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_styled_in(
        &mut self,
        canvas: &ContentCanvas,
        window: &VisibleWindow,
        font: &ResolvedFont,
        mode: WritingMode,
        contract: &ScaleContract,
        surface: &mut TextSurface,
        world: &mut World,
        styles: &StyleTable,
        scratch: &mut RecordScratch,
    ) -> Result<bool, TextLayerError> {
        self.pictures.begin_frame(contract.scale, self.compose);
        let result = self.render_frame(
            canvas, window, font, mode, contract, surface, world, styles, scratch,
        );
        match &result {
            Ok(_) => self.pictures.end_frame(),
            Err(_) => self.pictures.fail(),
        }
        self.line_fades.clear();
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn render_frame(
        &mut self,
        canvas: &ContentCanvas,
        window: &VisibleWindow,
        font: &ResolvedFont,
        mode: WritingMode,
        contract: &ScaleContract,
        surface: &mut TextSurface,
        world: &mut World,
        styles: &StyleTable,
        scratch: &mut RecordScratch,
    ) -> Result<bool, TextLayerError> {
        let size = surface.region_size();
        let format = self.ensure_format(font, mode)?;

        // 全住人の行レイアウトを確保し**実測インクはみ出し**を集める。行レイアウトの生成は
        // ここで一括して起き、以降の記録は保持庫から引く。実測はみ出し（[`LineOverhang`]）は
        // 行の範囲が em ボックス下端のはみ出しを取りこぼさないための入力で、index 整列で集める。
        let creations_before = self.line_store.creations();
        let mut overhangs = std::mem::take(&mut self.overhangs);
        overhangs.clear();
        for (index, resident) in canvas.residents.iter().enumerate() {
            let overhang =
                self.line_overhang(index, resident, &format, font, mode, styles, contract.scale)?;
            overhangs.push(overhang);
        }
        self.stats.line_layout_creations += self.line_store.creations() - creations_before;

        let input = LineInput {
            canvas,
            window,
            font,
            mode,
            contract,
            size,
            margined: surface.size() != size,
            format: &format,
            overhangs: &overhangs,
            styles,
        };
        let changed = self.sync_lines(&input, surface.lines_mut(), world, scratch);
        self.overhangs = overhangs;
        changed
    }

    /// 1 住人の行 TextLayout を確保し、行の箱からの実測のはみ出しを返す（選択肢の行は印の下線と帯の超過分まで広げる）。
    ///
    /// 印の下線の幾何は、ここで行の TextLayout と別の鍵で覚える（マウスの出入りで行を組み直さない）。
    /// 空行とシームの住人は実インクを持たないので 0。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn line_overhang(
        &mut self,
        index: usize,
        resident: &Resident,
        format: &IDWriteTextFormat,
        font: &ResolvedFont,
        mode: WritingMode,
        styles: &StyleTable,
        k: f32,
    ) -> Result<LineOverhang, TextLayerError> {
        let (run, choice) = match &resident.content {
            ResidentContent::GlyphRun(run) => (run, None),
            ResidentContent::Choice(choice) => (&choice.run, Some(choice)),
            ResidentContent::Image(_) | ResidentContent::Surface(_) => {
                return Ok(LineOverhang::default());
            }
        };
        if run.glyphs.is_empty() {
            return Ok(LineOverhang::default());
        }
        let mut text = std::mem::take(&mut self.text_buf);
        line_text_into(&mut text, &run.glyphs);
        let mut line = std::mem::take(&mut self.line_styles);
        let laid =
            self.line_layout_for(index, &text, &mut line, run, format, font, mode, styles, k);
        let extent = line.extent;
        self.text_buf = text;
        self.line_styles = line;
        laid?;
        let ranges: Vec<_> = choice.map_or_else(Vec::new, |choice| {
            marker_ranges(&run.glyphs, &choice.segments)
                .underlines
                .iter()
                .map(|(range, _)| (range.startPosition, range.length))
                .collect()
        });
        self.line_store
            .measure_marker_strokes(index, &ranges, k, |layout| {
                let mut strokes = Vec::new();
                // 描くときと同じく区間ごとに集める（続く 2 つの区間を 1 本に測らない）。
                for &(start, length) in &ranges {
                    let range = DWRITE_TEXT_RANGE {
                        startPosition: start,
                        length,
                    };
                    let recorded = collect_underlines(layout, &[range], k, (0.0, 0.0))?;
                    strokes.extend(recorded.iter().map(|r| stroke_rect(&r.raw)));
                }
                Ok((stroke_overhang(&strokes, mode, extent), strokes))
            })?;
        let measured = self.line_store.overhang(index).unwrap_or_default();
        Ok(match choice {
            // ハイライト帯は em ボックスの外へ出るので、帯の超過分まで広げる（広げないと hover 解除フレームに塗りが残る）。
            Some(choice) => expand_overhang_for_band(
                measured,
                choice.band_extent,
                choice.band_offset,
                choice.run.size,
                mode,
            ),
            None => measured,
        })
    }

    /// 1 住人の描きの部品（原点・行 TextLayout・ホバー・下線・印）を組む。字を持たない住人は `None`。
    ///
    /// 原点は住人の平行移動にブロック軸の `block_offset` を足した所。`pull` が `(範囲, ずらし)` で在れば、
    /// 原点からブロック軸に `ずらし` だけ動いた面の範囲（画像の画素）の内側へ下線を寄せる。
    /// ブラシ生成と `SetDrawingEffect` の失敗は `error!`＋`Err`。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn line_draw(
        &mut self,
        index: usize,
        resident: &Resident,
        format: &IDWriteTextFormat,
        font: &ResolvedFont,
        mode: WritingMode,
        styles: &StyleTable,
        k: f32,
        block_offset: f32,
        pull: Option<((f32, f32), f32)>,
    ) -> Result<Option<LineDraw>, TextLayerError> {
        let (run, choice) = match &resident.content {
            ResidentContent::GlyphRun(run) => (run, None),
            ResidentContent::Choice(choice) => (&choice.run, Some(choice)),
            ResidentContent::Image(_) | ResidentContent::Surface(_) => return Ok(None),
        };
        if run.glyphs.is_empty() {
            return Ok(None);
        }
        let mut text = std::mem::take(&mut self.text_buf);
        line_text_into(&mut text, &run.glyphs);
        let mut line = std::mem::take(&mut self.line_styles);
        let laid =
            self.line_layout_for(index, &text, &mut line, run, format, font, mode, styles, k);
        let full_len = text.encode_utf16().count() as u32;
        self.text_buf = text;
        let layout = laid?;
        let (dx, dy) = resident.transform.offset();
        let origin = match mode {
            WritingMode::HorizontalTb => Vector2 {
                x: dx,
                y: dy + block_offset,
            },
            WritingMode::VerticalRl | WritingMode::VerticalLr => Vector2 {
                x: dx + block_offset,
                y: dy,
            },
        };

        // ── 色の焼き込み順（毎フレーム）: 全範囲の解除 → 装飾の色 → 重ね表示の色 ──
        // 色は `SetDrawingEffect` でキャッシュ層 TextLayout に残るため、フォント系
        // 項目（生成時 1 度）と違って毎フレーム焼き直す。
        if choice.is_some() {
            // SAFETY: Windows API 境界。生きている行の全域の効果を外す。
            unsafe {
                layout.SetDrawingEffect(
                    None::<&IUnknown>,
                    DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: full_len,
                    },
                )
            }
            .ok()
            .map_err(device_err("SetDrawingEffect(reset None)"))?;
        }
        // 装飾の色（既定と異なる色の区間だけ）。Choice 行は直前で解除済みゆえ
        // `reset = false`——解除を二重に行わない。既定だけの行は呼ばない。
        if !line.default_only {
            apply_color_ranges(
                &layout,
                &line.runs,
                styles,
                &font.looks.default,
                &mut self.brushes,
                &self.dc,
                choice.is_none(),
            )?;
        }

        let mut bands = Vec::new();
        for (choice, seg) in choice
            .iter()
            .flat_map(|c| c.segments.iter().map(move |seg| (c, seg)))
        {
            // 帯は em ボックス丈（font.height）ではなく choice.band_extent
            // （横書きは descent 込みの丈・縦書きは em）を、行矩形の左辺（横書きは
            // 上辺）から符号つきの寄せ choice.band_offset だけずらして置く
            // （縦書きの右から左は負＝帯は行矩形の左へ出る）。`derive_hit_rows` へ
            // 渡る 2 値と同一でヒット矩形と同座標系。
            let rect = highlight_rect(
                seg.inline_range,
                (dx, dy),
                block_offset,
                choice.band_extent,
                choice.band_offset,
                mode,
            );
            if let Some(fill) = seg.paint.fill {
                let fill = self.solid_brush(color_f(fill), "CreateSolidColorBrush(fill)")?;
                bands.push((rect, fill));
            }
            if let Some(frame) = seg.paint.frame {
                let frame = self.solid_brush(color_f(frame), "CreateSolidColorBrush(frame)")?;
                bands.extend(frame_rects(rect).map(|side| (side, frame.clone())));
            }
        }
        let marked = choice.map_or_else(MarkerRanges::default, |choice| {
            marker_ranges(&run.glyphs, &choice.segments)
        });
        for &(range, text) in &marked.text {
            let brush = self.solid_brush(color_f(text), "CreateSolidColorBrush(text)")?;
            let brush = brush.as_interface::<ID2D1SolidColorBrush>();
            // SAFETY: Windows API 境界。生きている行の区間へ生きている筆を差す。
            unsafe { layout.SetDrawingEffect(brush, range) }
                .ok()
                .map_err(device_err("SetDrawingEffect(text)"))?;
        }
        // 塗る下線の組: 作者の下線（印の下線と重なる所を除く）と、印の下線の区間ごと。
        let authored = without_marked(&line.underlines, &marked.underlines);
        let mut underlines: Vec<(Vec<DWRITE_TEXT_RANGE>, Option<ID2D1Brush>)> =
            vec![(authored, None)];
        for &(range, pen) in &marked.underlines {
            let pen = self.solid_brush(color_f(pen), "CreateSolidColorBrush(underline)")?;
            let pen = pen.as_interface::<ID2D1SolidColorBrush>().clone();
            underlines.push((vec![range], Some(pen.into())));
        }

        let (marks, shift) = self
            .mark_fading(index, &layout, resident, font, styles, mode)
            .inspect_err(|_| self.line_store.forget(index))?;
        // 見分けの筆を差した後の失敗では行を捨てる（既定だけの行は次の描きが効果を解除しない）。
        let forget_marked = |exec: &mut Self| {
            if !marks.is_empty() {
                exec.line_store.forget(index);
            }
        };

        // 下線: 色と重ね表示の効果を焼いた後に、下線の区間がある行だけ集める
        // （効果はブラシとして線の色になる）。原点は字を描く原点と同じ（DirectWrite の
        // 画素への寄せが字と同じベースラインを返す）。行の箱が丸ごと範囲の外の行の線は
        // 寄せない（`pull_inside` が行の箱で決める）。
        // 行の em の箱（面の上・`resident_rect` と同じ箱）。
        let row = StrokeRect {
            left: origin.x,
            top: origin.y,
            right: origin.x + run.size.0,
            bottom: origin.y + run.size.1,
        };
        let mut strokes = Vec::new();
        for (ranges, pen) in underlines {
            // 下線を集め損ねた行（記録の失敗でも戻しの失敗でも）は保持庫に残さない（次の
            // フレームで下線の立った行を引き当てて二重に描かない）。
            let recorded = collect_underlines(&layout, &ranges, k, (origin.x, origin.y))
                .inspect_err(|_| self.line_store.forget(index))?;
            strokes.extend(recorded.into_iter().map(|recorded| {
                let rect = unshift_stroke(stroke_rect(&recorded.raw), &shift, origin);
                let rect = match pull {
                    Some((bound, shift)) => pull_inside_at(rect, row, mode, bound, shift),
                    None => rect,
                };
                LineStroke {
                    rect: RectF {
                        left: rect.left,
                        top: rect.top,
                        right: rect.right,
                        bottom: rect.bottom,
                    },
                    effect: recorded.brush,
                    pen: pen.clone(),
                }
            }));
        }

        // 印: 目印の字ごとに 1 字分の枠を選択肢の帯と同じ式
        // （帯の太さは行の太さ・ずれ 0）で求め、丸か絵の塗りを組む。
        let markers = self
            .marker_paints(run, line.extent, font, styles, (dx, dy), block_offset, mode)
            .inspect_err(|_| forget_marked(self))?;
        let text_brush = self
            .solid_brush(color_f(font.color), "CreateSolidColorBrush")
            .inspect_err(|_| forget_marked(self))?;

        self.line_styles = line;
        Ok(Some(LineDraw {
            origin,
            layout,
            text_brush,
            bands,
            strokes,
            markers,
            marks,
            shift,
        }))
    }

    /// 1 行の行 TextLayout を装飾込みで確保する（はみ出し収集ループと描画資源の確定段が**同じ引数**で
    /// 呼ぶための 1 点・引数が食い違うと保持庫の鍵が変わって同じ行を 1 フレームに 2 度生成する）。
    ///
    /// 既定だけの行（既定の見た目が下線も打ち消し線も持たないとき）は
    /// [`LineLayoutStore::line_layout`](crate::draw::LineLayoutStore::line_layout) をそのまま通る（空の番号列・
    /// 行の箱寸は `font.height`・焼き処理なし）。
    /// それ以外の行は [`LineLayoutStore::line_layout_with_strokes`](crate::draw::LineLayoutStore::line_layout_with_strokes) を通り、生成時に 1 度だけ
    /// フォント系の範囲指定（[`apply_font_ranges`]）を焼く。下線の区間がある行は、続けて
    /// 下線の幾何を 1 回集め（[`collect_underlines`]・拡大率 `scale`）、線の行の箱からのはみ出し
    /// （[`stroke_overhang`]）を保持庫へ返す——下線は行に焼かないので実測のはみ出しに入らない。
    #[allow(clippy::too_many_arguments)]
    fn line_layout_for(
        &mut self,
        index: usize,
        text: &str,
        line: &mut LineStyles,
        run: &GlyphRunContent,
        format: &IDWriteTextFormat,
        font: &ResolvedFont,
        mode: WritingMode,
        styles: &StyleTable,
        scale: f32,
    ) -> Result<IDWriteTextLayout, TextLayerError> {
        line_styles_into(line, run, font.height, mode, styles, &font.looks.default);
        // 既定の見た目が線を持つなら、既定だけの行も線を焼く道へ。
        let default_strokes = font.looks.default.underline || font.looks.default.strike;
        if line.default_only && !default_strokes {
            return self
                .line_store
                .line_layout(index, text, format, font.height, mode);
        }
        // 台帳は `&mut self.line_store` と同時に借りられないので Rc を複製して渡す。
        let fonts = Rc::clone(&self.fonts);
        let default = &font.looks.default;
        let layout = self.line_store.line_layout_with_strokes(
            index,
            text,
            format,
            line.extent,
            mode,
            &line.ids,
            scale,
            |l| {
                apply_font_ranges(l, &line.runs, styles, default, &fonts)?;
                if line.underlines.is_empty() {
                    return Ok((LineOverhang::default(), Vec::new()));
                }
                let strokes: Vec<_> = collect_underlines(l, &line.underlines, scale, (0.0, 0.0))?
                    .iter()
                    .map(|r| stroke_rect(&r.raw))
                    .collect();
                Ok((stroke_overhang(&strokes, mode, line.extent), strokes))
            },
        )?;
        Ok(layout)
    }

    /// 1 行の印の塗り（目印の字ごとに 1 つ・印の無い行は空）。
    ///
    /// 枠は [`highlight_rect`]（帯の太さ＝行の太さ `extent`・ずれ 0）なので行の矩形に収まり、
    /// 描き直しの範囲からはみ出さない。丸はその字の見た目の大きさと文字色（不透明度
    /// [`DOT_OPACITY`]）、絵は枠の真ん中（[`image_in_cell`]）。D2D の絵を作れない印は塗らない
    /// （記録は [`marker_bitmap`] が残す）。ブラシの生成の失敗はフレームを見送る（`?`）。
    #[allow(clippy::too_many_arguments)]
    fn marker_paints(
        &mut self,
        run: &GlyphRunContent,
        extent: f32,
        font: &ResolvedFont,
        styles: &StyleTable,
        offset: (f32, f32),
        block_offset: f32,
        mode: WritingMode,
    ) -> Result<Vec<MarkerPaint>, TextLayerError> {
        let mut paints = Vec::new();
        for g in run.glyphs.iter().filter(|g| &*g.text == MARKER_GLYPH) {
            let r = highlight_rect(
                (g.inline_pos, g.inline_pos + g.advance),
                offset,
                block_offset,
                extent,
                0.0,
                mode,
            );
            let cell = CellRect {
                left: r.left,
                top: r.top,
                right: r.right,
                bottom: r.bottom,
            };
            match &font.inline_marker {
                InlineMarkerLook::Dot => {
                    let look = styles.resolve(g.style, &font.looks.default);
                    let ((x, y), radius) = dot_in_cell(cell, look.height);
                    let color = ColorF {
                        a: DOT_OPACITY,
                        ..color_f(look.color)
                    };
                    let fill = self.solid_brush(color, "CreateSolidColorBrush(印の丸)")?;
                    let ellipse = D2D1_ELLIPSE {
                        point: Vector2 { x, y },
                        radiusX: radius,
                        radiusY: radius,
                    };
                    paints.push(MarkerPaint::Dot(ellipse, fill));
                }
                InlineMarkerLook::Image(image) => {
                    let Some(bitmap) = self.marker_bitmap_for(image) else {
                        continue;
                    };
                    let p = image_in_cell(cell, image.width, image.height);
                    let rect = RectF {
                        left: p.left,
                        top: p.top,
                        right: p.right,
                        bottom: p.bottom,
                    };
                    paints.push(MarkerPaint::Image(rect, bitmap));
                }
            }
        }
        Ok(paints)
    }

    /// その色の塗りブラシ（覚えていれば同じものを返す・無ければ作って覚える）。生成の失敗は
    /// log-first（`device_err`）でフレームを見送る。範囲の呼び出しの勘定には入れない。
    fn solid_brush(
        &mut self,
        color: ColorF,
        what: &'static str,
    ) -> Result<D2D1SolidColorBrush, TextLayerError> {
        let key = [color.r, color.g, color.b, color.a].map(f32::to_bits);
        if let Some(brush) = self.solid_brushes.get(&key) {
            return Ok(brush.clone());
        }
        let brush = self
            .dc
            .create_solid_color_brush(&brush_color(color, self.compose))
            .map_err(device_err(what))?;
        #[cfg(test)]
        {
            self.created += 1;
        }
        self.solid_brushes.insert(key, brush.clone());
        Ok(brush)
    }

    /// 印の絵の D2D の絵（同じ `Arc` なら覚えた結果を返す）。作れないときは `None`
    /// （[`marker_bitmap`] が `error!` を残す・その印だけ塗らない）。失敗も成功と同じ欄に覚え、
    /// 同じ絵では作り直さない（記録は絵ごとに 1 回）。
    fn marker_bitmap_for(&mut self, image: &Arc<MarkerImage>) -> Option<ID2D1Bitmap1> {
        if let Some((held, bitmap)) = &self.marker_bitmap
            && Arc::ptr_eq(held, image)
        {
            return bitmap.clone();
        }
        let dc = self.dc.as_interface::<ID2D1DeviceContext>();
        let bitmap = marker_bitmap(dc, image, self.compose).ok();
        self.marker_bitmap = Some((Arc::clone(image), bitmap.clone()));
        bitmap
    }

    /// 描画/計測共用 format の確保（[`create_text_format`] 経路・`FormatKey` 不変なら再利用）。
    ///
    /// 既定の見た目（`FormatKey`）/方向の変更は行キャッシュの前提（同一 format で組んだ TextLayout）を
    /// 崩すため、組み直すときは [`LineLayoutStore`](crate::draw::LineLayoutStore) を捨てる。書体の入力の
    /// 変化で覚えた行の鍵を忘れるのは `sync_lines` の側（実運用は actor ごと固定なので通常発火せず、
    /// `debug!` に記録する）。
    pub(super) fn ensure_format(
        &mut self,
        font: &ResolvedFont,
        mode: WritingMode,
    ) -> Result<IDWriteTextFormat, TextLayerError> {
        if let Some(((look, cached_mode), format)) = &self.format {
            if *look == font.looks.default && *cached_mode == mode {
                return Ok(format.clone());
            }
            tracing::debug!(
                ?mode,
                look = ?font.looks.default,
                "既定の見た目/方向が変わったため format と行レイアウトキャッシュを組み直す"
            );
            self.line_store.clear();
            let format = text_format(&self.dwrite, &self.fonts.pick(font), mode)?;
            self.format = Some(((font.looks.default.clone(), mode), format.clone()));
            return Ok(format);
        }
        // 初回生成。
        let format = text_format(&self.dwrite, &self.fonts.pick(font), mode)?;
        self.format = Some(((font.looks.default.clone(), mode), format.clone()));
        Ok(format)
    }
}

/// 1 描画対象行の COM 描画資源（origin＋行 TextLayout＋Choice ハイライト資源）。
pub(super) struct LineDraw {
    /// 描画原点（validrect-local 平行移動＋可視窓オフセット）。
    pub(super) origin: Vector2,
    /// 行 TextLayout（[`LineLayoutStore`](crate::draw::LineLayoutStore) 由来・効果は焼込済み）。
    pub(super) layout: IDWriteTextLayout,
    /// 既定の文字色のブラシ（効果の無い字と、効果の無い下線を塗る）。
    pub(super) text_brush: D2D1SolidColorBrush,
    /// 印の帯と枠の矩形と筆（描く順・image px・住人 transform＋block_offset 反映）。どちらも無い行は空。
    pub(super) bands: Vec<(RectF, D2D1SolidColorBrush)>,
    /// 塗る下線（作者の下線と印の下線・画像の画素・寄せ済み）。下線の区間の無い行は空。
    pub(super) strokes: Vec<LineStroke>,
    /// 塗る印（目印の字ごと・印の無い行は空）。
    pub(super) markers: Vec<MarkerPaint>,
    /// 途中の字に差した見分けの筆（その字の無い行は空）。
    pub(super) marks: Vec<super::fade::FadeMark>,
    /// 見分けの筆を差して動いた字を差す前の位置へ戻すずれ（動かなかった行は空）。
    pub(super) shift: MarkShift,
}

/// 塗る下線 1 本。
pub(super) struct LineStroke {
    pub(super) rect: RectF,
    /// 区間の字に差さっている効果の筆（`None`＝既定の文字色）。
    pub(super) effect: Option<ID2D1Brush>,
    /// 印の線の色の筆（作者の下線は `None`）。
    pub(super) pen: Option<ID2D1Brush>,
}

impl LineStroke {
    /// 線を塗る筆（`None`＝既定の文字色）。
    pub(super) fn brush(&self) -> Option<&ID2D1Brush> {
        self.pen.as_ref().or(self.effect.as_ref())
    }
}

impl LineDraw {
    pub(super) fn has_image(&self) -> bool {
        let image = |m: &MarkerPaint| matches!(m, MarkerPaint::Image(..));
        self.markers.iter().any(image)
    }

    /// 行を焼く絵を、どれも寸ちょうどで借りるか（`faces` はこの行の走査の答え）。
    ///
    /// 画素の途中に来る縁の濃さは、的の絵の寸で変わる。1:1 で置く絵と小さな字のほかに、
    /// 行の絵・残りの絵・字の絵へ描く物を、残らず挙げる。
    pub(super) fn needs_exact(&self, faces: RowFaces) -> bool {
        self.has_image() || faces.edged || !self.strokes.is_empty() || !self.bands.is_empty()
    }
}

/// 文字の位置 0..=`length` の行の座標（終わりの位置は最後の字の後ろの縁）。
pub(super) fn text_points(
    layout: &IDWriteTextLayout,
    length: u32,
) -> Result<Vec<Vector2>, TextLayerError> {
    (0..=length)
        .map(|position| {
            let (at, trailing) = match position.checked_sub(1) {
                Some(last) if position == length => (last, true),
                _ => (position, false),
            };
            let (mut x, mut y) = (0.0, 0.0);
            let mut metrics = DWRITE_HIT_TEST_METRICS::default();
            // SAFETY: Windows API 境界。出力先は呼び出しの間生きている局所の値。
            unsafe { layout.HitTestTextPosition(at, trailing, &mut x, &mut y, &mut metrics) }
                .ok()
                .map_err(device_err("HitTestTextPosition(見分けの筆)"))?;
            Ok(Vector2 { x, y })
        })
        .collect()
}

/// 下線の両端を、見分けの筆を差す前の位置へ戻す（`origin` は下線を集めた原点）。
fn unshift_stroke(rect: StrokeRect, shift: &MarkShift, origin: Vector2) -> StrokeRect {
    if shift.is_empty() {
        return rect;
    }
    let (start, end) = if shift.vertical() {
        (rect.top - origin.y, rect.bottom - origin.y)
    } else {
        (rect.left - origin.x, rect.right - origin.x)
    };
    let (head, tail) = (shift.near(start), shift.near(end));
    StrokeRect {
        left: rect.left + head.x,
        top: rect.top + head.y,
        right: rect.right + tail.x,
        bottom: rect.bottom + tail.y,
    }
}

/// 印 1 つの塗り（画像の画素・合成スケール k の変換の下で塗る）。
pub(super) enum MarkerPaint {
    /// 既定の丸（中心と半径・その字の文字色に不透明度を掛けたブラシ）。
    Dot(D2D1_ELLIPSE, D2D1SolidColorBrush),
    /// 印の絵（置く矩形と D2D の絵）。
    Image(RectF, ID2D1Bitmap1),
}

/// 印の帯の矩形を描画空間（image px・住人 transform＋block_offset 反映）で組む。
///
/// 行内軸＝セグメントの `inline_range`（文字幅）・ブロック軸帯＝`band_offset` だけ内側へ寄せた
/// 起点から `band_extent`（[`ChoiceLineContent::band_extent`](crate::canvas::ChoiceLineContent::band_extent)＝横書きは字の箱の丈（行送りで頭打ち）・
/// 縦書きは em。横書きを em で切ると和文フォントの descent インクが帯からはみ出す。[`ChoiceLineContent::band_offset`](crate::canvas::ChoiceLineContent::band_offset)＝帯を行ボックスの中央へ置く寄せ——近端へ揃えると
/// 帯が上に余りながら下でインクを切る）。住人平行移動 `(dx, dy)` と可視窓オフセット
/// `block_offset`（横＝Y・縦＝X）を反映し、glyph 描画原点と同一系へ揃える（ヒット矩形／指紋と
/// 同座標系）。座標は合成スケール `k` 適用前の image px
/// （呼び手が `SetTransform(scale(k))` 下で `FillRectangle` する）。
fn highlight_rect(
    inline_range: (f32, f32),
    offset: (f32, f32),
    block_offset: f32,
    band_extent: f32,
    band_offset: f32,
    mode: WritingMode,
) -> RectF {
    let (i0, i1) = inline_range;
    let (dx, dy) = offset;
    // ブロック軸の帯の起点は「住人原点 ＋ 可視窓オフセット ＋ 帯の寄せ」。寄せ（band_offset）は
    // 帯を行ボックスの中央へ置くための量で、ヒット導出（`derive_hit_rows`）へ渡す値と同一である。
    match mode {
        WritingMode::HorizontalTb => RectF {
            left: dx + i0,
            top: dy + block_offset + band_offset,
            right: dx + i1,
            bottom: dy + block_offset + band_offset + band_extent,
        },
        WritingMode::VerticalRl | WritingMode::VerticalLr => RectF {
            left: dx + block_offset + band_offset,
            top: dy + i0,
            right: dx + block_offset + band_offset + band_extent,
            bottom: dy + i1,
        },
    }
}

/// 矩形の内側に接する、太さ 1 画像画素の枠の 4 本（重ならず、小さい矩形でも外へ出ない）。
pub(super) fn frame_rects(outer: RectF) -> [RectF; 4] {
    let RectF {
        left,
        top,
        right,
        bottom,
    } = outer;
    let (x0, y0) = ((left + 1.0).min(right), (top + 1.0).min(bottom));
    let (x1, y1) = ((right - 1.0).max(x0), (bottom - 1.0).max(y0));
    let rect = |left, top, right, bottom| RectF {
        left,
        top,
        right,
        bottom,
    };
    [
        rect(left, top, right, y0),
        rect(left, y1, right, bottom),
        rect(left, y0, x0, y1),
        rect(x1, y0, right, y1),
    ]
}

/// Choice 住人の行の範囲を **ハイライト帯の超過分**まで広げた [`LineOverhang`] を返す（純粋）。
///
/// 行の範囲は行の em ボックス（`run_size` の行送りの軸＝行の中で最も大きい字の em）
/// ＋実測インクはみ出しで組まれる。ハイライト帯
/// （`band_extent`＝横書きは字の箱の丈（行送りで頭打ち）・縦書きは em）は行矩形のブロック軸近端から
/// `band_offset` だけ寄せて置かれるので、遠端側の超過分は `band_offset + band_extent − 行の丈` になる。
/// 寄せを数えないと帯の下（縦書きは右）が行の範囲の外へ落ち、hover 解除のフレームで塗りが消し残る。
/// この超過分をブロック軸**遠端**（横書き＝`bottom`・縦書き＝`right`——[`highlight_rect`] が帯を
/// 伸ばす向き）の下限として与え、実測インクはみ出しの方が大きければ実測値を保つ（`max`）。
/// 縦書きの右から左は寄せが負（帯が行矩形の左へ出る）なので、`−band_offset` を**近端**（`left`）の
/// 下限として与える。
pub(super) fn expand_overhang_for_band(
    measured: LineOverhang,
    band_extent: f32,
    band_offset: f32,
    run_size: (f32, f32),
    mode: WritingMode,
) -> LineOverhang {
    let row_extent = match mode {
        WritingMode::HorizontalTb => run_size.1,
        WritingMode::VerticalRl | WritingMode::VerticalLr => run_size.0,
    };
    let excess = (band_offset + band_extent - row_extent).max(0.0);
    match mode {
        WritingMode::HorizontalTb => LineOverhang {
            bottom: measured.bottom.max(excess),
            ..measured
        },
        WritingMode::VerticalRl | WritingMode::VerticalLr => LineOverhang {
            right: measured.right.max(excess),
            // 右から左の寄せは負＝帯は行矩形の左へ −band_offset 出る（広げるだけ・狭めない）。
            left: measured.left.max(-band_offset),
            ..measured
        },
    }
}

/// 選択肢セグメントの resident-local `inline_range` を run のグリフ列へ照合し、`SetDrawingEffect`
/// 用の UTF-16 文字範囲（[`DWRITE_TEXT_RANGE`]）を導く。
///
/// 行 TextLayout の text は `run.glyphs` の文字列（クラスタ）の連結ゆえ、グリフ index と text 位置は
/// 各グリフの文字列の UTF-16 長の累積で 1:1 対応する（範囲の境界はクラスタの境界に揃う）。グリフ中心（`inline_pos + advance/2`）が `inline_range` に入る
/// **連続**グリフ subrange を採り、その手前までの累積を `startPosition`・subrange の累積長を
/// `length` とする（境界がグリフ境界に一致するため中心判定が浮動小数誤差に頑健）。交差グリフ
/// なしは `None`（効果を適用しない）。
pub(super) fn segment_text_range(
    glyphs: &[PositionedGlyph],
    inline_range: (f32, f32),
) -> Option<DWRITE_TEXT_RANGE> {
    let (i0, i1) = inline_range;
    let mut acc: u32 = 0;
    let mut start: Option<u32> = None;
    let mut length: u32 = 0;
    for g in glyphs {
        let units = g.text.encode_utf16().count() as u32;
        let center = g.inline_pos + g.advance * 0.5;
        if center > i0 && center < i1 {
            if start.is_none() {
                start = Some(acc);
            }
            length += units;
        }
        acc += units;
    }
    start.map(|start_position| DWRITE_TEXT_RANGE {
        startPosition: start_position,
        length,
    })
}
