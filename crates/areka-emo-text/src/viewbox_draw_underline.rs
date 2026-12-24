//! 下線の受け手（COM 層）。
//!
//! 行の TextLayout の下線の区間について、DirectWrite が教える下線の幾何（`DWRITE_UNDERLINE`）と
//! その区間の描画効果を集める。塗る矩形の決め方と面の内側への寄せは純粋層
//! [`crate::underline`] が担い、本モジュールは値を写すだけ（太さ・幅・縦書きの位置・色は
//! DirectWrite と D2D の決め方のまま）。
//!
//! - 受け手は `#[implement(IDWriteTextRenderer1)]`（縦書きの行は `IDWriteTextRenderer1` を持たない
//!   受け手を `DWRITE_E_TEXTRENDERERINCOMPATIBLE` で断るため）。`DrawUnderline` を記録し、
//!   字は書体の顔が絵の形の字形を持つかと色つきの字形が在るかを見て（[`row_faces`]）、頼まれれば見分けの筆の字のインクの範囲を
//!   測る（[`glyph_inks`]）。打ち消し線・埋め込み物は何もしない。画素への寄せの問いには D2D の描画と同じ条件（拡大率 k の変換・
//!   1 DIP＝1 画像画素・寄せは有効＝描画は `D2D1_DRAW_TEXT_OPTIONS_NO_SNAP` を使わない）を答える。
//! - [`collect_underlines`] は区間に下線を立てて `IDWriteTextLayout::Draw` で集め、集めるのが
//!   失敗しても区間の下線を立てる前の状態へ必ず戻す。失敗は `error!`＋`Err`（当該フレームを見送る）。
//! - 描画効果は `ID2D1Brush` へ写して持つ。写せない効果は既定の文字色で塗る印（`None`・`debug!`）。

use std::mem::ManuallyDrop;
use std::sync::{Arc, Mutex};

use windows_core::{BOOL, HRESULT, IUnknown, Interface, Ref, implement};
use windows_numerics::{Matrix3x2, Vector2};

use super::device_err;
use super::glyphs::MarkShift;
use super::pictures::GlyphClass;
use crate::TextLayerError;
use crate::bindings::{
    D2D_RECT_F, DWRITE_E_NOCOLOR, DWRITE_GLYPH_IMAGE_FORMATS, DWRITE_GLYPH_IMAGE_FORMATS_CFF,
    DWRITE_GLYPH_IMAGE_FORMATS_COLR, DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE,
    DWRITE_GLYPH_IMAGE_FORMATS_JPEG, DWRITE_GLYPH_IMAGE_FORMATS_PNG,
    DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8, DWRITE_GLYPH_IMAGE_FORMATS_SVG,
    DWRITE_GLYPH_IMAGE_FORMATS_TIFF, DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE,
    DWRITE_GLYPH_ORIENTATION_ANGLE, DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES,
    DWRITE_GLYPH_ORIENTATION_ANGLE_90_DEGREES, DWRITE_GLYPH_RUN, DWRITE_GLYPH_RUN_DESCRIPTION,
    DWRITE_MATRIX, DWRITE_MEASURING_MODE, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PAINT_FEATURE_LEVEL, DWRITE_READING_DIRECTION_LEFT_TO_RIGHT,
    DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_READING_DIRECTION_TOP_TO_BOTTOM,
    DWRITE_STRIKETHROUGH, DWRITE_TEXT_RANGE, DWRITE_UNDERLINE, E_FAIL, E_INVALIDARG, ID2D1Brush,
    ID2D1DeviceContext, ID2D1DeviceContext7, ID2D1SolidColorBrush, IDWriteFactory2,
    IDWriteFactory4, IDWriteFactory8, IDWriteFontFace, IDWriteInlineObject,
    IDWritePixelSnapping_Impl, IDWriteTextAnalyzer2, IDWriteTextLayout, IDWriteTextRenderer_Impl,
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

/// 行の字形の走りの顔と字形の形。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowFaces {
    /// どれかの顔が絵の形の字形を持つ（か読めない）。
    pub bitmap: bool,
    /// どれかの字形が色つき（か読めない）。
    pub color: bool,
    /// 縁の画素が的の絵の寸で変わりうる描きを含む: 打ち消し線の矩形・輪郭で塗る大きな字（[`OUTLINE_EM`]）・
    /// 変わらないことを確かめていない形式の字形を持つ（か形が読めない）顔。
    pub edged: bool,
}

/// 字の寸（em の物理ピクセル）がこれより大きい走りは、D2D が輪郭で塗ると見なす。
///
/// 縁の画素が的の絵の寸で変わるのは 100 から（99.9 では変わらない）。境の丸めを避けて手前に置く。
const OUTLINE_EM: f32 = 96.0;

/// 大きさ `em` の字を `scale` 倍で描く走りが、[`OUTLINE_EM`] を越えるか。
pub(crate) fn outlined(em: f32, scale: f32) -> bool {
    em * scale > OUTLINE_EM
}

/// 字形の種類の引き方。
pub(crate) type ClassOf<'a> = dyn FnMut(&IDWriteFontFace, u16) -> GlyphClass + 'a;

/// 行の字形の走りの顔が絵の形の字形を持つかと、色つきの字形が在るかを答える。
///
/// 下線を集めるのと同じ受け手で `IDWriteTextLayout::Draw` を 1 回通す（`scale`・`origin` は下線と同じ意味）。
/// 種類は、色の形式を持つ顔の字形だけを、色つきが 1 つ見つかるまで `class` で引く。
/// `Draw` の失敗は `error!`＋`Err`。
pub(crate) fn row_faces(
    layout: &IDWriteTextLayout,
    scale: f32,
    origin: (f32, f32),
    class: &mut ClassOf,
) -> Result<RowFaces, TextLayerError> {
    let recorder = UnderlineRecorder::new(scale, None);
    let faces = Arc::clone(&recorder.faces);
    walk(
        layout,
        recorder,
        origin,
        "IDWriteTextLayout::Draw(字形の顔の形を見る)",
        "DrawGlyphRun(字形の顔の形を見る)",
    )?;
    faces_of(&faces, class)
}

/// 走査が集めた顔と字形から答えを作る。錠を取れなければ `error!`＋`Err`。
fn faces_of(scan: &Mutex<FaceScan>, class: &mut ClassOf) -> Result<RowFaces, TextLayerError> {
    let scan =
        std::mem::take(&mut *scan.try_lock().map_err(|_| {
            device_err("字形の顔の形を読む錠(毒か再入)")(E_FAIL.into())
        })?);
    let mut glyphs = scan.glyphs.iter();
    Ok(RowFaces {
        bitmap: scan.bitmap,
        edged: scan.edged,
        color: scan.unread || glyphs.any(|(face, glyph)| class(face, *glyph) != GlyphClass::Plain),
    })
}

/// 塗りの木を描くときの段（塗りの木を頼めないなら `None`）。
pub(crate) fn paint_level(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
) -> Option<DWRITE_PAINT_FEATURE_LEVEL> {
    factory.cast::<IDWriteFactory8>().ok()?;
    let dc = dc.cast::<ID2D1DeviceContext7>().ok()?;
    // SAFETY: 生きている DC の値を読むだけ。
    Some(unsafe { dc.GetPaintFeatureLevel() })
}

/// 字形 1 つの種類を DirectWrite に聞く（聞けなければ [`GlyphClass::Unproven`]）。
///
/// `paint` は [`paint_level`] の値で、描くときと同じ形式と段で聞く。
/// 字形ごとの `GetGlyphImageFormats` は、色つきの字形にも 0 を返す版の DirectWrite があるので使わない。
pub(crate) fn glyph_class(
    factory: &IDWriteFactory2,
    face: &IDWriteFontFace,
    glyph: u16,
    paint: Option<DWRITE_PAINT_FEATURE_LEVEL>,
) -> GlyphClass {
    let run = DWRITE_GLYPH_RUN {
        fontFace: ManuallyDrop::new(Some(face.clone())),
        fontEmSize: 16.0,
        glyphCount: 1,
        glyphIndices: &glyph,
        ..DWRITE_GLYPH_RUN::default()
    };
    let class = class_of_run(factory, &run, paint);
    drop(ManuallyDrop::into_inner(run.fontFace));
    class.unwrap_or(GlyphClass::Unproven)
}

fn class_of_run(
    factory: &IDWriteFactory2,
    run: &DWRITE_GLYPH_RUN,
    paint: Option<DWRITE_PAINT_FEATURE_LEVEL>,
) -> windows_core::Result<GlyphClass> {
    #[cfg(test)]
    ASKED.set(ASKED.get() + 1);
    #[cfg(test)]
    if FAIL_ASKING.get() {
        return Err(E_FAIL.into());
    }
    let (at, mode) = (Vector2::default(), DWRITE_MEASURING_MODE_NATURAL);
    let parts = match paint {
        Some(level) => {
            let formats = DESIRED_FORMATS | DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE;
            let factory = factory.cast::<IDWriteFactory8>()?;
            // SAFETY: 生きている工場へ、呼び手が持つ生きている走りを渡す。
            unsafe { factory.TranslateColorGlyphRun(at, run, None, formats, level, mode, None, 0) }
        }
        None => {
            let factory = factory.cast::<IDWriteFactory4>()?;
            // SAFETY: 生きている工場へ、呼び手が持つ生きている走りを渡す。
            unsafe { factory.TranslateColorGlyphRun(at, run, None, DESIRED_FORMATS, mode, None, 0) }
        }
    };
    let parts = match parts {
        Err(e) if e.code() == DWRITE_E_NOCOLOR => return Ok(GlyphClass::Plain),
        parts => parts?,
    };
    let mut formats = Vec::new();
    loop {
        let mut more = BOOL(0);
        // SAFETY: 列挙を進めるだけ。出の場所は生きている局所の値。
        unsafe { parts.MoveNext(&mut more) }.ok()?;
        if !more.as_bool() {
            return Ok(class_of_parts(&formats));
        }
        let mut part = std::ptr::null();
        // SAFETY: 出の場所は生きている局所の値。今の走りは次の `MoveNext` まで生きている（null は弾く）。
        let part = unsafe {
            parts.GetCurrentRun(&mut part).ok()?;
            part.as_ref()
        }
        .ok_or(E_INVALIDARG)?;
        formats.push(part.glyphImageFormat);
    }
}

/// 描く部分の形式が `formats` の字形 1 つの種類。
pub(super) fn class_of_parts(formats: &[DWRITE_GLYPH_IMAGE_FORMATS]) -> GlyphClass {
    match formats {
        [one] if one & COLOR_FORMATS == DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE => {
            GlyphClass::PaintTree
        }
        _ => formats
            .iter()
            .fold(GlyphClass::Plain, |class, part| with_part(class, *part)),
    }
}

/// 種類 `class` の走りに、形式 `format` の部分を足した種類（塗りの木も [`GlyphClass::Color`]）。
pub(super) fn with_part(class: GlyphClass, format: DWRITE_GLYPH_IMAGE_FORMATS) -> GlyphClass {
    let color = format & COLOR_FORMATS;
    if color == 0 {
        class
    } else if class == GlyphClass::Unproven || color & !REUSABLE_FORMATS != 0 {
        GlyphClass::Unproven
    } else {
        GlyphClass::Color
    }
}

/// 見分けの筆 1 本の字の、測ったインク（`Draw` の原点込み・拡大率を掛けた物理ピクセル）。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct GlyphInk {
    /// インクの範囲（空白の字のようにインクが無ければ `None`）。
    pub bounds: Option<D2D_RECT_F>,
    /// 色つきの字形を持つ顔の字の大きさ（image px・色つきの字形を持たない顔なら 0）。
    pub color_em: f32,
}

/// [`row_faces`] と同じ 1 回の走査で、見分けの筆 `marks` ごとの字のインクも測る。
///
/// 字の変換（縦書きの回転）と、差して動いた字を戻すずれ `shift` は、描くときと同じに掛ける。`dc` の変換は
/// 呼ぶ前の値へ戻す。測れなければ `error!`＋`Err`。
#[allow(clippy::too_many_arguments)]
pub(crate) fn glyph_inks(
    dc: &ID2D1DeviceContext,
    factory: &IDWriteFactory2,
    layout: &IDWriteTextLayout,
    scale: f32,
    origin: (f32, f32),
    shift: &MarkShift,
    marks: &[&ID2D1SolidColorBrush],
    class: &mut ClassOf,
) -> Result<(Vec<GlyphInk>, RowFaces), TextLayerError> {
    let ids: windows_core::Result<_> = marks.iter().map(|m| m.cast::<IUnknown>()).collect();
    // SAFETY: 生きている工場から作るだけ。
    let analyzer = unsafe { factory.CreateTextAnalyzer() }.and_then(|a| a.cast());
    let probe = Arc::new(InkProbe {
        dc: dc.clone(),
        analyzer: analyzer.map_err(device_err("CreateTextAnalyzer(字のインク)"))?,
        shift: shift.clone(),
        marks: ids.map_err(device_err("見分けの筆の同一性(字のインク)"))?,
        inks: Mutex::new(vec![GlyphInk::default(); marks.len()]),
    });
    let recorder = UnderlineRecorder::new(scale, Some(Arc::clone(&probe)));
    let faces = Arc::clone(&recorder.faces);
    let mut before = Matrix3x2::identity();
    // SAFETY: 生きている DC の変換を局所の値へ写すだけ。
    unsafe { dc.GetTransform(&mut before) };
    let walked = walk(
        layout,
        recorder,
        origin,
        "IDWriteTextLayout::Draw(字のインクを測る)",
        "GetGlyphRunWorldBounds(字のインク)",
    );
    // SAFETY: 生きている DC の変換を戻すだけ。
    unsafe { dc.SetTransform(&before) };
    walked?;
    let inks = std::mem::take(
        &mut *probe
            .inks
            .try_lock()
            .map_err(|_| device_err("字のインクを読む錠(毒か再入)")(E_FAIL.into()))?,
    );
    Ok((inks, faces_of(&faces, class)?))
}

/// 絵の形（PNG・JPEG・TIFF・α 掛けの BGRA）の字形を含む形の組か。
pub(crate) fn has_bitmap_formats(formats: DWRITE_GLYPH_IMAGE_FORMATS) -> bool {
    formats & BITMAP_FORMATS != 0
}

/// 画素が的の絵の寸で変わらないことを確かめていない色の形式（[`REUSABLE_FORMATS`] の外）を含む形の組か。
pub(crate) fn has_unproven_formats(formats: DWRITE_GLYPH_IMAGE_FORMATS) -> bool {
    formats & COLOR_FORMATS & !REUSABLE_FORMATS != 0
}

pub(super) const BITMAP_FORMATS: DWRITE_GLYPH_IMAGE_FORMATS = DWRITE_GLYPH_IMAGE_FORMATS_PNG
    | DWRITE_GLYPH_IMAGE_FORMATS_JPEG
    | DWRITE_GLYPH_IMAGE_FORMATS_TIFF
    | DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8;
pub(super) const COLOR_FORMATS: DWRITE_GLYPH_IMAGE_FORMATS = DWRITE_GLYPH_IMAGE_FORMATS_COLR
    | DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE
    | DWRITE_GLYPH_IMAGE_FORMATS_SVG
    | BITMAP_FORMATS;
/// どの口でも頼める形（塗りの木を頼めるのは `IDWriteFactory8` だけ）。
pub(super) const DESIRED_FORMATS: DWRITE_GLYPH_IMAGE_FORMATS = DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE
    | DWRITE_GLYPH_IMAGE_FORMATS_CFF
    | DWRITE_GLYPH_IMAGE_FORMATS_COLR
    | DWRITE_GLYPH_IMAGE_FORMATS_SVG
    | BITMAP_FORMATS;
/// 覚えた絵を置いても画素が一致すると確かめた色の形式。
const REUSABLE_FORMATS: DWRITE_GLYPH_IMAGE_FORMATS =
    DWRITE_GLYPH_IMAGE_FORMATS_COLR | DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE;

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
    let recorder = UnderlineRecorder::new(scale, None);
    draw_recording(layout, recorder, origin)
}

/// `recorder` で `Draw` し、集めた線を取り出す。記録の錠を取れなければ `error!`＋`Err`。
fn draw_recording(
    layout: &IDWriteTextLayout,
    recorder: UnderlineRecorder,
    origin: (f32, f32),
) -> Result<Vec<RecordedUnderline>, TextLayerError> {
    let recorded = Arc::clone(&recorder.recorded);
    walk(
        layout,
        recorder,
        origin,
        "IDWriteTextLayout::Draw(下線を集める)",
        "DrawUnderline(下線を記録する)",
    )?;
    Ok(std::mem::take(&mut *recorded.try_lock().map_err(|_| {
        device_err("下線の記録を読む錠(毒か再入)")(E_FAIL.into())
    })?))
}

/// `recorder` を受け手に `Draw` を 1 回通す（`drawing` は `Draw` の・`receiving` は受け手の中の失敗の記録の文脈）。
fn walk(
    layout: &IDWriteTextLayout,
    recorder: UnderlineRecorder,
    origin: (f32, f32),
    drawing: &'static str,
    receiving: &'static str,
) -> Result<(), TextLayerError> {
    let failure = Arc::clone(&recorder.failure);
    let renderer: IDWriteTextRenderer1 = recorder.into();
    // SAFETY: 生きている行と受け手。受け手は呼び出しの間だけ使われる。
    unsafe { layout.Draw(None, &renderer, origin.0, origin.1) }
        .ok()
        .map_err(device_err(drawing))?;
    // DirectWrite は受け手の失敗を `Draw` の戻り値へ伝えないので、受け手の側で見張る。
    let failure = failure
        .try_lock()
        .map(|failure| *failure)
        .map_err(|_| device_err("受け手の失敗を読む錠(毒か再入)")(E_FAIL.into()))?;
    match failure {
        Some(hresult) => Err(device_err(receiving)(hresult.into())),
        None => Ok(()),
    }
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
    /// 字形の走りの顔と、色つきかを引く字形（呼び手と共有）。
    faces: Arc<Mutex<FaceScan>>,
    /// 見分けの筆の字のインクの測り（呼び手と共有・測らない走査は `None`）。
    probe: Option<Arc<InkProbe>>,
}

/// 走査が集めた、字形の走りの顔の形。
#[derive(Default)]
struct FaceScan {
    /// 書体の顔のどれかが絵の形の字形を持つ（か形が読めない）。
    bitmap: bool,
    /// [`RowFaces::edged`] の答え。
    edged: bool,
    /// 色つきかを引けない走りが在る。
    unread: bool,
    /// 色の形式を持つ（か形が読めない）顔の走りの、顔と字形の番号。
    glyphs: Vec<(IDWriteFontFace, u16)>,
}

// SAFETY: FaceScan は DirectWrite の書体の顔を持つ。
// 作る: `walk` を呼んだスレッドの `IDWriteTextLayout::Draw`（呼んだスレッドの上で同期に受け手を呼ぶ）。
// 使う・捨てる: 同じスレッドで、`faces_of` が取り出すか、受け手を捨てるとき。
// 健全な理由: `Send` が要るのは受け手の欄 `Arc<Mutex<FaceScan>>` の型の上の制約のためで、集めた顔は走査の 1 回の
// 間に作ったスレッドの外へ出ない。
unsafe impl Send for FaceScan {}

/// 見分けの筆の字のインクを測る部品。
struct InkProbe {
    dc: ID2D1DeviceContext,
    analyzer: IDWriteTextAnalyzer2,
    shift: MarkShift,
    /// 見分けの筆の同一性。
    marks: Vec<IUnknown>,
    /// 見分けの筆ごとの測ったインク。
    inks: Mutex<Vec<GlyphInk>>,
}

// SAFETY: InkProbe は D2D のコンテキスト・DirectWrite の解析器・筆の同一性を持つ。
// 作る: `glyph_inks` を呼んだスレッド。使う: 同じスレッドの `IDWriteTextLayout::Draw`（呼んだスレッドの上で
// 同期に受け手を呼ぶ）。捨てる: 同じスレッドで、`glyph_inks` から戻るとき。
// 健全な理由: `Send` が要るのは受け手の欄 `Arc<InkProbe>` の型の上の制約のためで、部品は `Draw` の 1 回の間に
// 作ったスレッドの外へ出ず、D2D のコンテキストが別のスレッドから触られることは無い。
unsafe impl Send for InkProbe {}
// SAFETY: 共有の参照 `&InkProbe` を持つのは `glyph_inks` を呼んだスレッドだけ（`Draw` は同期に受け手を呼ぶ）。同時の読みは起きない。
unsafe impl Sync for InkProbe {}

impl InkProbe {
    /// 見分けの筆の走りなら、インクの範囲を測ってその筆の分へ足す。
    #[allow(clippy::too_many_arguments)]
    fn measure(
        &self,
        scale: f32,
        at: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        effect: Option<&IUnknown>,
        color: bool,
    ) -> windows_core::Result<()> {
        let effect = effect.map(|e| e.cast::<IUnknown>()).transpose()?;
        let Some(mark) = effect.and_then(|id| self.marks.iter().position(|m| *m == id)) else {
            return Ok(());
        };
        #[cfg(test)]
        if FAIL_MEASURING.get() {
            return Err(E_FAIL.into());
        }
        // SAFETY: DirectWrite が `Draw` の間だけ渡す走り（null は弾く）。
        let run = unsafe { run.as_ref() }.ok_or(E_INVALIDARG)?;
        // SAFETY: DirectWrite が `Draw` の間だけ渡す走りの説明（null は動かさない）。
        let at = match unsafe { description.as_ref() } {
            Some(description) => at + self.shift.at(description.textPosition),
            None => at,
        };
        let world = self.world(scale, at, angle, run.isSideways.as_bool())?;
        let mut b = D2D_RECT_F::default();
        // DC の DPI は 96 のままなので、変換を掛けた後の範囲がそのまま物理ピクセルになる。
        // SAFETY: 生きている DC と走り。書き込み先は生きている局所の値。
        unsafe {
            self.dc.SetTransform(&world);
            self.dc.GetGlyphRunWorldBounds(at, run, mode, &mut b).ok()?;
        }
        if [b.left, b.top, b.right, b.bottom]
            .iter()
            .any(|v| v.is_nan())
        {
            return Err(E_FAIL.into());
        }
        let mut inks = self.inks.try_lock().map_err(|_| {
            tracing::error!("字のインクの錠を取れない(毒か再入)");
            windows_core::Error::from(E_FAIL)
        })?;
        let ink = &mut inks[mark];
        if color {
            ink.color_em = ink.color_em.max(run.fontEmSize);
        }
        if b.left < b.right && b.top < b.bottom {
            ink.bounds = Some(ink.bounds.map_or(b, |had| D2D_RECT_F {
                left: had.left.min(b.left),
                top: had.top.min(b.top),
                right: had.right.max(b.right),
                bottom: had.bottom.max(b.bottom),
            }));
        }
        Ok(())
    }

    /// 走りを描くときの変換（縦書きの向きへの回転 → 拡大率）。
    fn world(
        &self,
        scale: f32,
        at: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        sideways: bool,
    ) -> windows_core::Result<Matrix3x2> {
        let scale = Matrix3x2 {
            m11: scale,
            m22: scale,
            ..Matrix3x2::identity()
        };
        if angle == DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES && !sideways {
            return Ok(scale);
        }
        let mut m = DWRITE_MATRIX::default();
        // SAFETY: 生きている解析器が、生きている行列へ書くだけ。
        unsafe {
            self.analyzer
                .GetGlyphOrientationTransform(angle, sideways, at.x, at.y, &mut m)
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
        Ok(turn * scale)
    }
}

impl UnderlineRecorder {
    fn new(scale: f32, probe: Option<Arc<InkProbe>>) -> UnderlineRecorder {
        UnderlineRecorder {
            scale,
            recorded: Arc::default(),
            failure: Arc::default(),
            faces: Arc::default(),
            probe,
        }
    }

    /// 字形の走りの顔の形を覚え、頼まれていればインクを測る。
    fn glyph_run(
        &self,
        at: Vector2,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        effect: Option<&IUnknown>,
    ) -> HRESULT {
        let color = match self.note_face(run) {
            Ok(color) => color,
            Err(hresult) => return self.fail(hresult),
        };
        let Some(probe) = &self.probe else {
            return HRESULT(0);
        };
        match probe.measure(self.scale, at, angle, mode, run, description, effect, color) {
            Ok(()) => HRESULT(0),
            Err(e) => self.fail(e.code()),
        }
    }

    /// 受け手の失敗を呼び手へ残す。
    fn fail(&self, hresult: HRESULT) -> HRESULT {
        match self.failure.try_lock() {
            Ok(mut failure) => *failure = Some(hresult),
            // 呼び手も同じ錠を取れずに `error!`＋`Err` を返す。
            Err(_) => tracing::error!("受け手の失敗を残す錠を取れない(毒か再入)"),
        }
        hresult
    }

    /// 打ち消し線が在ると覚える。
    fn note_strike(&self) -> HRESULT {
        match self.faces.try_lock() {
            Ok(mut faces) => {
                faces.edged = true;
                HRESULT(0)
            }
            Err(_) => {
                tracing::error!("打ち消し線を覚える錠を取れない(毒か再入)");
                self.fail(E_FAIL)
            }
        }
    }

    /// 字形の走りの書体の顔が絵の形の字形を持つかと、色つきかを引く字形を覚え、顔が色つきの字形を持つかを返す
    /// （顔の形が読めなければ持つ側に倒す）。
    fn note_face(&self, run: *const DWRITE_GLYPH_RUN) -> Result<bool, HRESULT> {
        // SAFETY: DirectWrite が `Draw` の間だけ渡す字形の走り（null は弾く）。
        let run = unsafe { run.as_ref() };
        let face = run.and_then(|run| run.fontFace.as_ref());
        let formats = face
            .and_then(|face| face.cast::<IDWriteFontFace4>().ok())
            // SAFETY: 生きている顔の、引数を取らない問い合わせ。
            .map(|face| unsafe { face.GetGlyphImageFormats2() });
        let color = formats.is_none_or(|formats| formats & COLOR_FORMATS != 0);
        let mut faces = self.faces.try_lock().map_err(|_| {
            tracing::error!("字形の顔の形を覚える錠を取れない(毒か再入)");
            E_FAIL
        })?;
        faces.bitmap |= formats.is_none_or(has_bitmap_formats);
        faces.edged |= formats.is_none_or(has_unproven_formats)
            || run.is_none_or(|run| outlined(run.fontEmSize, self.scale));
        if color {
            match (run, face) {
                (Some(run), Some(face)) if !run.glyphIndices.is_null() => {
                    // SAFETY: 走りの字形の番号の列（null は弾いた）は、`Draw` の間は `glyphCount` 個ある。
                    let glyphs = unsafe {
                        std::slice::from_raw_parts(run.glyphIndices, run.glyphCount as usize)
                    };
                    faces
                        .glyphs
                        .extend(glyphs.iter().map(|g| (face.clone(), *g)));
                }
                _ => faces.unread = true,
            }
        }
        Ok(color)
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
        x: f32,
        y: f32,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        effect: Ref<IUnknown>,
    ) -> HRESULT {
        let angle = DWRITE_GLYPH_ORIENTATION_ANGLE_0_DEGREES;
        let at = Vector2 { x, y };
        self.glyph_run(at, angle, mode, run, description, effect.as_ref())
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
        self.note_strike()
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
        x: f32,
        y: f32,
        angle: DWRITE_GLYPH_ORIENTATION_ANGLE,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        effect: Ref<IUnknown>,
    ) -> HRESULT {
        let at = Vector2 { x, y };
        self.glyph_run(at, angle, mode, run, description, effect.as_ref())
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
            Err(hresult) => self.fail(hresult),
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
        self.note_strike()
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
    /// 真のとき字形の種類の問い合わせが失敗する。
    pub(super) static FAIL_ASKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// 走りの色の部分を DirectWrite に聞いた回数（種類の問い合わせと、描くときの分け）。
    pub(super) static ASKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// 真のとき見分けの筆の字のインクの測りが失敗する。
    pub(super) static FAIL_MEASURING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
#[path = "viewbox_draw_underline_tests.rs"]
mod tests;
