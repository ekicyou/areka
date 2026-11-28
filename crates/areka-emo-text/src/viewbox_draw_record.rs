//! viewbox_draw の子: 文字の区画の 1 フレーム（行の範囲と集まり → 鍵の変わった行だけ命令の列へ記録 →
//! 送りの節と行の節の同期）と、既定の丸の印の焼いた絵の覚え。

use std::mem::ManuallyDrop;

use bevy_ecs::world::World;

use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_ELLIPSE,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1Bitmap1,
    ID2D1Image, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};
use wintf::com::d2d::D2D1DeviceContextExt;

use super::nodes::{LineNodes, RecordedLine, SyncOutcome};
use super::render::{LineDraw, MarkerPaint};
use super::underline::draws_bitmap_glyphs;
use super::{ViewboxExecutor, device_err, none_err};
use crate::TextLayerError;
use crate::canvas::{ChoiceLineContent, ContentCanvas, ResidentContent};
use crate::draw::ResolvedFont;
use crate::layout::VisibleWindow;
use crate::look::StyleTable;
use crate::region::ScaleContract;
use crate::underline::{StrokeRect, pull_window};
use crate::viewbox::{LineOverhang, block_axis_vector, collect_lines};
use crate::writing::WritingMode;

/// 文字の区画の 1 フレームの入力（`render_styled` が確かめた書式と、住人と 1:1 の実測のはみ出し）。
pub(super) struct LineInput<'a> {
    pub canvas: &'a ContentCanvas,
    pub window: &'a VisibleWindow,
    pub font: &'a ResolvedFont,
    pub mode: WritingMode,
    pub contract: &'a ScaleContract,
    pub size: (u32, u32),
    pub format: &'a IDWriteTextFormat,
    pub overhangs: &'a [LineOverhang],
    pub styles: &'a StyleTable,
}

/// 丸の絵の鍵（k・中心の物理ピクセルの端数の位相 x・y・半径・色の 4 成分。どれもビットそのもの）。
pub(super) type DotKey = (u32, (u32, u32), u32, [u32; 4]);

impl ViewboxExecutor {
    /// 送りの位置を決め、区画と交わる行を集め、鍵の変わった行だけ記録して送りの節と行の節へ同期する。
    ///
    /// 何か書いたら `true`。行の外の入力（既定の書式・印の見た目・方向・台詞の切れ目）が変わったら
    /// 覚えた鍵を忘れて全部の行を記録し直す。記録の失敗は記録した所が `error!` を残し、鍵を忘れて
    /// `Err`（位置は確定しない・次のフレームで全部の行を記録し直す）。
    pub(super) fn sync_lines(
        &mut self,
        input: &LineInput,
        lines: &mut LineNodes,
        world: &mut World,
    ) -> Result<bool, TextLayerError> {
        let same_input = self
            .line_input
            .as_ref()
            .is_some_and(|(font, mode)| font == input.font && *mode == input.mode);
        if self.forget_lines || !same_input {
            lines.forget();
            self.forget_lines = false;
            self.line_input = Some((input.font.clone(), input.mode));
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
        let clearing = u64::from(self.planner.clear_pending());
        let outcome = lines.sync(
            world,
            block_axis_vector(input.mode, target.committed),
            &specs,
            &mut |index| {
                let pull = (index >= input.window.first_visible_line).then_some((bound, shift));
                let draw = self
                    .line_draw(
                        index,
                        &input.canvas.residents[index],
                        input.format,
                        input.font,
                        input.mode,
                        input.styles,
                        k,
                        0.0,
                        pull,
                    )?
                    .ok_or_else(|| none_err("sync_lines: 字のある行の描きの部品"))?;
                self.record_line(&draw, k)
            },
        )?;
        self.planner.commit_position(target);
        self.stats.full_clears += clearing;
        self.stats.line_records += outcome.recorded as u64;
        self.stats.line_spawns += outcome.spawned as u64;
        self.stats.line_despawns += outcome.despawned as u64;
        Ok(outcome != SyncOutcome::default())
    }

    /// 1 行の描きを閉じた命令の列へ記録し、描く範囲に依らない宣言の真偽を添える。
    ///
    /// `scale(k)` の下でホバーの塗り → 字 → 下線 → 印の順に記録する。透明の塗りは記録しない。
    /// 既定の丸の印は焼いた絵を恒等の変換で整数の物理ピクセルへ 1:1 に置く（絵は的を命令の列へ
    /// 替える前に焼く）。宣言は、行の中の印の絵を描かず、字形の走りの書体の顔が絵の形の字形を
    /// 持たないときだけ真。失敗は起きた所で `error!` を 1 行残して `Err`。
    ///
    /// 命令の列は、記録に使ったこの実行部の DC より先に捨てる（WARP では色つきの字を記録した列を
    /// DC の後に再生・解放すると d2d1.dll が落ちる）。
    pub(super) fn record_line(
        &mut self,
        draw: &LineDraw,
        k: f32,
    ) -> Result<RecordedLine, TextLayerError> {
        let mut dots = Vec::new();
        for marker in &draw.markers {
            if let MarkerPaint::Dot(ellipse, fill) = marker {
                dots.push(self.dot_bitmap(ellipse, fill, k)?);
            }
        }
        let has_image = draw
            .markers
            .iter()
            .any(|m| matches!(m, MarkerPaint::Image(..)));
        let bitmap_faces = draws_bitmap_glyphs(&draw.layout, k, (draw.origin.X, draw.origin.Y))?;

        // SAFETY: 生きている DC から命令の列を作るだけ。
        let list = unsafe { self.dc.CreateCommandList() }
            .map_err(device_err("CreateCommandList(行の記録)"))?;
        // SAFETY: 的は直後の EndDraw の後に必ず外す。
        unsafe {
            self.dc.SetTarget(&list);
            self.dc.BeginDraw();
        }
        let scale = Matrix3x2 {
            M11: k,
            M22: k,
            ..Matrix3x2::identity()
        };
        self.dc.set_transform(&scale);
        if let Some(hover) = &draw.hover {
            for rect in &hover.rects {
                self.dc.fill_rectangle(rect, &hover.fill);
            }
        }
        self.dc.draw_text_layout(
            draw.origin,
            &draw.layout,
            &draw.text_brush,
            self.text_draw_options(),
        );
        for (rect, stroke) in &draw.strokes {
            match stroke {
                Some(stroke) => self.dc.fill_rectangle(rect, stroke),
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
                    self.dc.set_transform(&Matrix3x2::identity());
                    self.dc.draw_bitmap(
                        bitmap,
                        Some(rect),
                        1.0,
                        D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                        None,
                        None,
                    );
                    self.dc.set_transform(&scale);
                }
                MarkerPaint::Image(rect, bitmap) => self.dc.draw_bitmap(
                    bitmap,
                    Some(rect),
                    1.0,
                    D2D1_INTERPOLATION_MODE_LINEAR,
                    None,
                    None,
                ),
            }
        }
        // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
        let end = unsafe { self.dc.EndDraw(None, None) };
        // SAFETY: 的を外すだけ。
        unsafe { self.dc.SetTarget(None::<&ID2D1Image>) };
        end.map_err(device_err("EndDraw(行の記録)"))?;
        // SAFETY: 記録を終えた命令の列を閉じるだけ。
        unsafe { list.Close() }.map_err(device_err("Close(行の記録)"))?;
        Ok(RecordedLine {
            list,
            range_independent: !has_image && !bitmap_faces,
        })
    }

    /// 丸の絵と、それを 1:1 で置く整数の物理ピクセルの矩形（同じ鍵なら覚えた絵を返す）。
    ///
    /// 中心の物理ピクセル（画像の画素 ×k）を整数の部分と端数の位相に分け、端数を中に含めて
    /// 恒等の変換で丸を焼く。絵の一辺は 2(⌈半径⌉+1)+1 物理ピクセル。
    pub(super) fn dot_bitmap(
        &mut self,
        ellipse: &D2D1_ELLIPSE,
        fill: &ID2D1SolidColorBrush,
        k: f32,
    ) -> Result<(D2D_RECT_F, ID2D1Bitmap1), TextLayerError> {
        let (cx, cy) = (ellipse.point.X * k, ellipse.point.Y * k);
        let radius = ellipse.radiusX * k;
        let (ix, iy) = (cx.floor(), cy.floor());
        let (fx, fy) = (cx - ix, cy - iy);
        let margin = radius.ceil() + 1.0;
        let side = 2.0 * margin + 1.0;
        let rect = D2D_RECT_F {
            left: ix - margin,
            top: iy - margin,
            right: ix - margin + side,
            bottom: iy - margin + side,
        };
        // SAFETY: 生きているブラシの色を読むだけ。
        let color = unsafe { fill.GetColor() };
        let key = (
            k.to_bits(),
            (fx.to_bits(), fy.to_bits()),
            ellipse.radiusX.to_bits(),
            [color.r, color.g, color.b, color.a].map(f32::to_bits),
        );
        if let Some(bitmap) = self.dots.get(&key) {
            return Ok((rect, bitmap.clone()));
        }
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
        let size = D2D_SIZE_U {
            width: side as u32,
            height: side as u32,
        };
        // SAFETY: 中身を渡さない（null）で作る。props は呼び出しの間だけ生きる。
        let bitmap = unsafe { self.dc.CreateBitmap(size, None, 0, &props) }
            .map_err(device_err("CreateBitmap(丸の印の絵)"))?;
        // SAFETY: 的は直後の EndDraw の後に必ず外す。
        unsafe {
            self.dc.SetTarget(&bitmap);
            self.dc.BeginDraw();
        }
        self.dc.clear(None);
        self.dc.set_transform(&Matrix3x2::identity());
        let baked = D2D1_ELLIPSE {
            point: Vector2 {
                X: margin + fx,
                Y: margin + fy,
            },
            radiusX: radius,
            radiusY: radius,
        };
        self.dc.fill_ellipse(&baked, fill);
        // SAFETY: BeginDraw と対の EndDraw。的は成否によらず外す。
        let end = unsafe { self.dc.EndDraw(None, None) };
        // SAFETY: 的を外すだけ。
        unsafe { self.dc.SetTarget(None::<&ID2D1Image>) };
        end.map_err(device_err("EndDraw(丸の印の絵)"))?;
        #[cfg(test)]
        {
            self.dots_baked += 1;
        }
        self.dots.insert(key, bitmap.clone());
        Ok((rect, bitmap))
    }
}
