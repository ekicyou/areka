//! 下線の受け手（COM 層）。
//!
//! 行の TextLayout の下線の区間について、DirectWrite が教える下線の幾何（`DWRITE_UNDERLINE`）と
//! その区間の描画効果を集める。塗る矩形の決め方と面の内側への寄せは純粋層
//! [`crate::underline`] が担い、本モジュールは値を写すだけ（太さ・幅・縦書きの位置・色は
//! DirectWrite と D2D の決め方のまま）。
//!
//! - 受け手は `#[implement(IDWriteTextRenderer1)]`（縦書きの行は `IDWriteTextRenderer1` を持たない
//!   受け手を `DWRITE_E_TEXTRENDERERINCOMPATIBLE` で断るため）。`DrawUnderline` を記録し、
//!   字は書体の顔が絵の形の字形を持つかだけを見る（[`draws_bitmap_glyphs`]）。打ち消し線・埋め込み物は何もしない。画素への寄せの問いには D2D の描画と同じ条件（拡大率 k の変換・
//!   1 DIP＝1 画像画素・寄せは有効＝描画は `D2D1_DRAW_TEXT_OPTIONS_NO_SNAP` を使わない）を答える。
//! - [`collect_underlines`] は区間に下線を立てて `IDWriteTextLayout::Draw` で集め、集めるのが
//!   失敗しても区間の下線を立てる前の状態へ必ず戻す。失敗は `error!`＋`Err`（当該フレームを見送る）。
//! - 描画効果は `ID2D1Brush` へ写して持つ。写せない効果は既定の文字色で塗る印（`None`・`debug!`）。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use windows_core::{BOOL, HRESULT, IUnknown, Interface, Ref, implement};

use super::device_err;
use crate::TextLayerError;
use crate::bindings::{
    DWRITE_GLYPH_IMAGE_FORMATS, DWRITE_GLYPH_IMAGE_FORMATS_JPEG, DWRITE_GLYPH_IMAGE_FORMATS_PNG,
    DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8, DWRITE_GLYPH_IMAGE_FORMATS_TIFF,
    DWRITE_GLYPH_ORIENTATION_ANGLE, DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES,
    DWRITE_GLYPH_ORIENTATION_ANGLE_90_DEGREES, DWRITE_GLYPH_RUN, DWRITE_GLYPH_RUN_DESCRIPTION,
    DWRITE_MATRIX, DWRITE_MEASURING_MODE, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
    DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_READING_DIRECTION_TOP_TO_BOTTOM,
    DWRITE_STRIKETHROUGH, DWRITE_TEXT_RANGE, DWRITE_UNDERLINE, E_FAIL, E_INVALIDARG, ID2D1Brush,
    IDWriteInlineObject, IDWritePixelSnapping_Impl, IDWriteTextLayout, IDWriteTextRenderer_Impl,
    IDWriteTextRenderer1, IDWriteTextRenderer1_Impl,
};
use crate::bindings_font_face4::IDWriteFontFace4;
use crate::underline::{ReadingAxis, UnderlineRaw};

/// 1 本の線の材料（幾何と、その区間の描画効果のブラシ。`None` は既定の文字色で塗る）。
pub(crate) struct RecordedUnderline {
    /// DirectWrite が教えた下線の値の写し（行の原点基準・画像の画素）。
    pub raw: UnderlineRaw,
    /// 区間の描画効果のブラシ（無い・写せないときは `None`＝既定の文字色）。
    pub brush: Option<ID2D1Brush>,
}

// SAFETY: RecordedUnderline は `ID2D1Brush` を持つ。
// 作る: `collect_underlines` を呼んだスレッド（`IDWriteTextLayout::Draw` は呼んだスレッドの上で同期に受け手の
// `DrawUnderline` を呼ぶ）。使う: 同じスレッドの呼び手（`ViewboxExecutor` の行の生成と描画）が戻り値で受けて塗る。
// 捨てる: 同じスレッドで、塗り終えたとき。
// 健全な理由: `Send` が要るのは受け手の欄 `Arc<Mutex<…>>` の型の上の制約のためで、記録は `Draw` の 1 回の間に
// 作ったスレッドの外へ出ず、D2D のブラシが別のスレッドから触られることは無い。
unsafe impl Send for RecordedUnderline {}

/// 区間に下線を立て、`IDWriteTextLayout::Draw` を記録の受け手へ渡し、区間の下線を戻す。
///
/// 戻す先は立てる前の状態（区間の中の下線の有無の切れ目ごと）。戻しは集めるのが失敗しても
/// 行う。失敗は `error!` を残して `Err`（当該フレームを見送る）。`scale` は描画の拡大率 k
/// （画素への寄せの問いに答える変換）。`origin` は `Draw` に渡す原点＝D2D が字を描く原点
/// （DirectWrite はベースラインを原点込みで装置の画素へ寄せるので、原点×k が整数画素でない行で
/// 原点 (0,0) で集めると字のベースラインと 1 装置画素ずれうる）。線の値はこの原点込みで返る。
/// 区間が空なら何もしない。
pub(crate) fn collect_underlines(
    layout: &IDWriteTextLayout,
    ranges: &[DWRITE_TEXT_RANGE],
    scale: f32,
    origin: (f32, f32),
) -> Result<Vec<RecordedUnderline>, TextLayerError> {
    if ranges.is_empty() {
        return Ok(Vec::new());
    }
    // 立てる前の状態を先に写す（ここで失敗すれば何も変えていない）。
    let mut saved = Vec::new();
    for &range in ranges {
        underline_runs(layout, range, &mut saved)?;
    }
    let collected = set_and_draw(layout, ranges, scale, origin);
    let restored = restore(layout, &saved);
    let recorded = collected?;
    restored?;
    Ok(recorded)
}

/// 行の字形の走りのどれかの書体の顔が絵の形の字形を持つ（か顔の形が読めない）とき真。
///
/// 下線を集めるのと同じ受け手で `IDWriteTextLayout::Draw` を 1 回通す（`scale`・`origin` は下線と同じ意味）。
/// `Draw` の失敗は `error!`＋`Err`。
pub(crate) fn draws_bitmap_glyphs(
    layout: &IDWriteTextLayout,
    scale: f32,
    origin: (f32, f32),
) -> Result<bool, TextLayerError> {
    let bitmap_faces = Arc::new(AtomicBool::new(false));
    let renderer: IDWriteTextRenderer1 = UnderlineRecorder {
        scale,
        recorded: Arc::default(),
        failure: Arc::default(),
        bitmap_faces: Arc::clone(&bitmap_faces),
    }
    .into();
    // SAFETY: 生きている行と受け手。受け手は呼び出しの間だけ使われる。
    unsafe { layout.Draw(None, &renderer, origin.0, origin.1) }
        .ok()
        .map_err(device_err("IDWriteTextLayout::Draw(字形の顔の形を見る)"))?;
    Ok(bitmap_faces.load(Ordering::Relaxed))
}

/// 絵の形（PNG・JPEG・TIFF・α 掛けの BGRA）の字形を含む形の組か。
pub(crate) fn has_bitmap_formats(formats: DWRITE_GLYPH_IMAGE_FORMATS) -> bool {
    let bitmaps = DWRITE_GLYPH_IMAGE_FORMATS_PNG
        | DWRITE_GLYPH_IMAGE_FORMATS_JPEG
        | DWRITE_GLYPH_IMAGE_FORMATS_TIFF
        | DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8;
    formats & bitmaps != 0
}

/// 区間の中の下線の有無を、切れ目ごとの `(有無, 区間)` として `out` へ足す。
fn underline_runs(
    layout: &IDWriteTextLayout,
    range: DWRITE_TEXT_RANGE,
    out: &mut Vec<(bool, DWRITE_TEXT_RANGE)>,
) -> Result<(), TextLayerError> {
    let end = range.startPosition.saturating_add(range.length);
    let mut pos = range.startPosition;
    while pos < end {
        let mut has = BOOL(0);
        let mut run = DWRITE_TEXT_RANGE::default();
        // SAFETY: Windows API 境界。出の場所は生きている局所の 2 つ。
        unsafe { layout.GetUnderline(pos, &mut has, Some(&mut run)) }
            .ok()
            .map_err(device_err("GetUnderline(下線を集める前の写し)"))?;
        // 文字列の終わりの先は長さが果てまで続く区間で返るので、区間の終わりで切る。
        let run_end = run
            .startPosition
            .saturating_add(run.length)
            .clamp(pos + 1, end);
        out.push((
            has.as_bool(),
            DWRITE_TEXT_RANGE {
                startPosition: pos,
                length: run_end - pos,
            },
        ));
        pos = run_end;
    }
    Ok(())
}

/// 区間に下線を立てて記録の受け手で `Draw` する。
fn set_and_draw(
    layout: &IDWriteTextLayout,
    ranges: &[DWRITE_TEXT_RANGE],
    scale: f32,
    origin: (f32, f32),
) -> Result<Vec<RecordedUnderline>, TextLayerError> {
    for &range in ranges {
        // SAFETY: Windows API 境界。生きている行の区間の設定。
        unsafe { layout.SetUnderline(true, range) }
            .ok()
            .map_err(device_err("SetUnderline(下線を集める区間)"))?;
    }
    let recorder = UnderlineRecorder {
        scale,
        recorded: Arc::default(),
        failure: Arc::default(),
        bitmap_faces: Arc::default(),
    };
    draw_recording(layout, recorder, origin)
}

/// `recorder` で `Draw` し、集めた線を取り出す。記録の錠を取れなければ `error!`＋`Err`。
fn draw_recording(
    layout: &IDWriteTextLayout,
    recorder: UnderlineRecorder,
    origin: (f32, f32),
) -> Result<Vec<RecordedUnderline>, TextLayerError> {
    let recorded = Arc::clone(&recorder.recorded);
    let failure = Arc::clone(&recorder.failure);
    let renderer: IDWriteTextRenderer1 = recorder.into();
    // SAFETY: 生きている行と受け手。受け手は呼び出しの間だけ使われる。
    unsafe { layout.Draw(None, &renderer, origin.0, origin.1) }
        .ok()
        .map_err(device_err("IDWriteTextLayout::Draw(下線を集める)"))?;
    // DirectWrite は `DrawUnderline` の失敗を `Draw` の戻り値へ伝えないので、受け手の側で見張る。
    let failure = failure.try_lock().map(|failure| *failure).map_err(|_| {
        device_err("下線の記録の失敗を読む錠(毒か再入)")(E_FAIL.into())
    })?;
    if let Some(hresult) = failure {
        return Err(device_err("DrawUnderline(下線を記録する)")(
            hresult.into(),
        ));
    }
    Ok(std::mem::take(&mut *recorded.try_lock().map_err(|_| {
        device_err("下線の記録を読む錠(毒か再入)")(E_FAIL.into())
    })?))
}

/// 写した状態へ戻す。1 つ失敗しても残りを戻し、最初の失敗を返す。
fn restore(
    layout: &IDWriteTextLayout,
    saved: &[(bool, DWRITE_TEXT_RANGE)],
) -> Result<(), TextLayerError> {
    #[cfg(test)]
    if FAIL_RESTORE.get() {
        return Err(device_err("SetUnderline(下線を戻す)")(E_FAIL.into()));
    }
    let mut first = Ok(());
    for &(has, range) in saved {
        // SAFETY: Windows API 境界。生きている行の区間の設定。
        let result = unsafe { layout.SetUnderline(has, range) }
            .ok()
            .map_err(device_err("SetUnderline(下線を戻す)"));
        if first.is_ok() {
            first = result;
        }
    }
    first
}

/// 下線だけを記録する受け手（`IDWriteTextLayout::Draw` の 1 回の間だけ生きる）。
#[implement(IDWriteTextRenderer1)]
struct UnderlineRecorder {
    /// 描画の拡大率 k（画素への寄せの問いの答え）。
    scale: f32,
    /// 集めた線（呼び手と共有）。
    recorded: Arc<Mutex<Vec<RecordedUnderline>>>,
    /// 記録の失敗（呼び手と共有・`Draw` が伝えないため）。
    failure: Arc<Mutex<Option<HRESULT>>>,
    /// 字形の走りの書体の顔のどれかが絵の形の字形を持つ（か形が読めない）とき真。
    bitmap_faces: Arc<AtomicBool>,
}

impl UnderlineRecorder {
    /// 字形の走りの書体の顔が絵の形の字形を持つか（顔の形が読めなければ持つ側に倒す）を覚える。
    fn note_face(&self, run: *const DWRITE_GLYPH_RUN) {
        // SAFETY: DirectWrite が `Draw` の間だけ渡す字形の走り（null は弾く）。
        let face = unsafe { run.as_ref() }.and_then(|run| run.fontFace.as_ref());
        let formats = face
            .and_then(|face| face.cast::<IDWriteFontFace4>().ok())
            // SAFETY: 生きている顔の、引数を取らない問い合わせ。
            .map(|face| unsafe { face.GetGlyphImageFormats2() });
        if formats.is_none_or(has_bitmap_formats) {
            self.bitmap_faces.store(true, Ordering::Relaxed);
        }
    }

    /// `DrawUnderline` の値を線の材料へ写す。
    fn record(
        &self,
        x: f32,
        y: f32,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        underline: *const DWRITE_UNDERLINE,
        effect: Ref<IUnknown>,
    ) -> Result<RecordedUnderline, HRESULT> {
        #[cfg(test)]
        if FAIL_RECORDING.get() {
            return Err(E_FAIL);
        }
        // SAFETY: DirectWrite が `Draw` の間だけ渡す下線の値（null は弾く）。
        let Some(u) = (unsafe { underline.as_ref() }) else {
            return Err(E_INVALIDARG);
        };
        let reading = match u.readingDirection {
            DWRITE_READING_DIRECTION_LEFT_TO_RIGHT => ReadingAxis::LeftToRight,
            DWRITE_READING_DIRECTION_RIGHT_TO_LEFT => ReadingAxis::RightToLeft,
            DWRITE_READING_DIRECTION_TOP_TO_BOTTOM => ReadingAxis::TopToBottom,
            other => {
                // areka の書き方（DirectionRecipe）は下から上を使わない。
                tracing::error!(
                    reading_direction = other,
                    "下線の読みの向きが areka の書き方に無い"
                );
                return Err(E_INVALIDARG);
            }
        };
        // `stroke_rect` の写し方は、横書きは回さず・縦書きは時計回りに 90 度回す前提
        // （D2D の既定の描き方と同じ）。DirectWrite の向きの角度がその前提と違えば記録しない。
        let expected = match reading {
            ReadingAxis::TopToBottom => DWRITE_GLYPH_ORIENTATION_ANGLE_90_DEGREES,
            ReadingAxis::LeftToRight | ReadingAxis::RightToLeft => {
                DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES
            }
        };
        if angle != expected {
            tracing::error!(
                orientation_angle = angle,
                ?reading,
                "下線の向きの角度が写し方の前提と違う"
            );
            return Err(E_INVALIDARG);
        }
        let brush = effect.as_ref().and_then(|e| match e.cast::<ID2D1Brush>() {
            Ok(brush) => Some(brush),
            Err(_) => {
                tracing::debug!("下線の描画効果をブラシへ写せない——既定の文字色で塗る");
                None
            }
        });
        Ok(RecordedUnderline {
            raw: UnderlineRaw {
                baseline_origin: (x, y),
                width: u.width,
                thickness: u.thickness,
                offset: u.offset,
                reading,
            },
            brush,
        })
    }
}

impl IDWritePixelSnapping_Impl for UnderlineRecorder_Impl {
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
        // SAFETY: DirectWrite が渡す書き込み先（null は上で弾いた）。
        unsafe {
            transform.write(DWRITE_MATRIX {
                m11: self.scale,
                m12: 0.0,
                m21: 0.0,
                m22: self.scale,
                dx: 0.0,
                dy: 0.0,
            })
        };
        HRESULT(0)
    }

    fn GetPixelsPerDip(&self, _context: *const core::ffi::c_void, dip: *mut f32) -> HRESULT {
        if dip.is_null() {
            return E_INVALIDARG;
        }
        // 1 DIP＝1 画像画素（拡大率は変換の側で答える）。
        // SAFETY: DirectWrite が渡す書き込み先（null は上で弾いた）。
        unsafe { dip.write(1.0) };
        HRESULT(0)
    }
}

impl IDWriteTextRenderer_Impl for UnderlineRecorder_Impl {
    fn DrawGlyphRun(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        self.note_face(run);
        HRESULT(0)
    }

    fn DrawUnderline(
        &self,
        context: *const core::ffi::c_void,
        x: f32,
        y: f32,
        underline: *const DWRITE_UNDERLINE,
        effect: Ref<IUnknown>,
    ) -> HRESULT {
        // `IDWriteTextRenderer1` を持つ受け手には DirectWrite は角度つきの口を呼ぶ。
        IDWriteTextRenderer1_Impl::DrawUnderline(
            self,
            context,
            x,
            y,
            DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES,
            underline,
            effect,
        )
    }

    fn DrawStrikethrough(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _strikethrough: *const DWRITE_STRIKETHROUGH,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
    }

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

impl IDWriteTextRenderer1_Impl for UnderlineRecorder_Impl {
    fn DrawGlyphRun(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        self.note_face(run);
        HRESULT(0)
    }

    fn DrawUnderline(
        &self,
        _context: *const core::ffi::c_void,
        x: f32,
        y: f32,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        underline: *const DWRITE_UNDERLINE,
        effect: Ref<IUnknown>,
    ) -> HRESULT {
        let stored = self
            .record(x, y, angle, underline, effect)
            .and_then(|line| match self.recorded.try_lock() {
                Ok(mut recorded) => {
                    recorded.push(line);
                    Ok(())
                }
                Err(_) => {
                    tracing::error!("下線の記録の錠を取れない(毒か再入)");
                    Err(E_FAIL)
                }
            });
        match stored {
            Ok(()) => HRESULT(0),
            Err(hresult) => {
                match self.failure.try_lock() {
                    Ok(mut failure) => *failure = Some(hresult),
                    // 呼び手も同じ錠を取れずに `error!`＋`Err` を返す。
                    Err(_) => tracing::error!("下線の記録の失敗を残す錠を取れない(毒か再入)"),
                }
                hresult
            }
        }
    }

    fn DrawStrikethrough(
        &self,
        _context: *const core::ffi::c_void,
        _x: f32,
        _y: f32,
        _angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        _strikethrough: *const DWRITE_STRIKETHROUGH,
        _effect: Ref<IUnknown>,
    ) -> HRESULT {
        HRESULT(0)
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
    /// 真のとき受け手の `DrawUnderline` が失敗する（下線を集める失敗の檻だけが使う）。
    pub(crate) static FAIL_RECORDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// 真のとき戻しが区間の下線を戻さずに失敗する（戻せなかった行を保持庫から外す檻だけが使う）。
    static FAIL_RESTORE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
#[path = "viewbox_draw_underline_tests.rs"]
mod tests;
