//! # viewbox_draw_decoration — 行の装飾区間と DirectWrite の範囲指定（COM 層・viewbox_draw.rs の子）
//!
//! 1 行のグリフ列を「連続する同じ装飾番号」＝区間（[`StyleRun`]）へ切り、既定と異なる区間にだけ
//! 既定と異なる項目を焼く。executor 本体（`viewbox_draw.rs`）から切り出したのは、装飾の追加で
//! ファサードを膨らませないため。
//!
//! ## 焼くもの・焼かないもの
//!
//! 焼くのはフォント家族名・幅・大きさ・太さ・斜体・打ち消し線の 6 項目だけで、いずれも
//! **既定（家族名・幅・太さ・斜体は束縛の顔）と値が違うときだけ**発行する（既定と同じ項目への
//! 範囲指定は意味が無く COM 呼出が増えるだけ——これは節約にすぎない）。「既定だけの行は範囲指定
//! 0 回」（既定の見た目が打ち消し線つきの行は行の全体への 1 回だけ）を実際に担っているのは、
//! 呼び手 `line_layout_for` の短絡（`line.default_only` かつ既定の見た目が下線も打ち消し線も
//! 持たない）と、`apply_font_ranges` が外側で行う `if run.style == StyleId::DEFAULT { continue; }`
//! の 2 点で、項目ごとのガードは別の檻が見張る——全撤去すると
//! `a_default_strike_line_with_one_strike_off_run_issues_two_range_calls`（範囲指定の回数）と
//! `a_run_face_bakes_its_stretch_and_an_all_missing_run_stays_bound`（顔の幅）が赤になる。
//! 白抜き（`outline`）と上下付き（`script`）は語彙のみで読まない。打ち消し線の**位置**は
//! DirectWrite の既定に委ね、`SetStrikethrough` の真偽だけを渡す。太字・斜体に対応する書体が
//! 無いときの合成も DirectWrite に委ねる（失敗扱いにしない）。
//!
//! **下線は焼かない**（areka が塗る）。下線を引く区間は [`line_styles`] が
//! [`LineStyles::underlines`] に選び、areka がその区間の DirectWrite の幾何から矩形を決めて字の後に
//! 塗る——横書きはどの行もベースラインの直下、面に収まらなければ面の内側へ寄せる。D2D の
//! `DrawTextLayout` に下線を描かせると、最下行の線が面の外に出て欠けるため。
//!
//! ## 色は毎フレーム焼き直す
//!
//! フォント系の項目は行 TextLayout の生成時に 1 度だけ焼く（[`crate::draw::LineLayoutStore`]
//! が装飾番号列込みで再利用を判定する）。一方**色**は `SetDrawingEffect` でブラシを差すので、
//! 前フレームの重ね表示（選択肢の印）の色がキャッシュ層の TextLayout に残り得る。ゆえに色だけは
//! 毎フレーム「全範囲の解除 → 装飾の色 → 重ね表示の色」の順で焼き直す
//! （[`apply_color_ranges`] が前 2 つ・呼び手が最後の 1 つ）。選択肢の行は呼び手が既に全範囲を
//! 解除しているので、解除を二重に行わないよう `reset = false` で呼ぶ。
//!
//! **層規律**: COM 層——UI スレッド専有。失敗は log-first（`error!`＋`Err`・当該フレーム見送り）
//! で扱い panic しない。

use std::collections::HashMap;

use windows_core::{HSTRING, IUnknown};
use wintf::com::shared::{D2D1DeviceContext, D2D1SolidColorBrush};
use wintf::ecs::color::{ComposeMode, brush_color};

use super::{color_f, device_err};
use crate::TextLayerError;
use crate::bindings::{DWRITE_TEXT_RANGE, ID2D1SolidColorBrush, IDWriteTextLayout};
use crate::canvas::{ChoiceRowSegment, GlyphRunContent};
use crate::color::{ChoicePaint, MarkerPen, Rgb};
use crate::draw::FontCatalog;
use crate::layout::PositionedGlyph;
use crate::look::{StyleId, StyleTable, TextLook};
use crate::writing::WritingMode;

/// 装飾の区間——UTF-16 の文字範囲と、その範囲に効く装飾番号。
#[derive(Clone, Copy, Debug)]
pub(crate) struct StyleRun {
    /// DirectWrite の範囲指定へそのまま渡す UTF-16 文字範囲。
    pub range: DWRITE_TEXT_RANGE,
    /// この範囲に効く装飾番号（[`StyleId::DEFAULT`]＝そのスコープの既定の見た目）。
    pub style: StyleId,
}

/// 行のグリフ列を「連続する同じ装飾番号」の区間へ切る。
///
/// 文字範囲の数え方は印の区間（[`marker_ranges`]）と同じ——行 TextLayout の
/// text は各グリフの文字列（クラスタ）の連結なので、UTF-16 長の累積がそのまま文字位置になる
/// （`𠮷` のようなサロゲートペアは 2 単位・ZWJ 列は部品の単位の合計）。グリフの無い行は区間 0 個。
/// 表示しない空白（空文字の字）は区間を作らない（DirectWrite に長さ 0 の範囲を渡さない）。
#[cfg(test)]
pub(crate) fn style_runs(glyphs: &[PositionedGlyph]) -> Vec<StyleRun> {
    let mut runs = Vec::new();
    style_runs_into(&mut runs, glyphs);
    runs
}

/// [`style_runs`] の入れ物を使い回す形（`runs` は空にしてから詰める）。
fn style_runs_into(runs: &mut Vec<StyleRun>, glyphs: &[PositionedGlyph]) {
    runs.clear();
    let mut acc: u32 = 0;
    for g in glyphs {
        let units = g.text.encode_utf16().count() as u32;
        if units == 0 {
            continue;
        }
        match runs.last_mut() {
            Some(last) if last.style == g.style => last.range.length += units,
            _ => runs.push(StyleRun {
                range: DWRITE_TEXT_RANGE {
                    startPosition: acc,
                    length: units,
                },
                style: g.style,
            }),
        }
        acc += units;
    }
}

/// 行の中で、選択肢の印が決める文字の色と下線の区間（どちらも重なりは無い・位置の順）。
#[derive(Default)]
pub(crate) struct MarkerRanges {
    pub text: Vec<(DWRITE_TEXT_RANGE, Rgb)>,
    pub underlines: Vec<(DWRITE_TEXT_RANGE, MarkerPen)>,
}

/// 作者の下線 `author` から決まった色の印の下線を除き、字の色の印の下線を足した区間（位置の順・重なりは無い）。
pub(crate) fn glyph_underlines(
    author: &[DWRITE_TEXT_RANGE],
    marks: &[(DWRITE_TEXT_RANGE, MarkerPen)],
) -> Vec<DWRITE_TEXT_RANGE> {
    let mut left = Vec::with_capacity(author.len());
    for range in author {
        let end = range.startPosition + range.length;
        let mut at = range.startPosition;
        let mut keep = |from: u32, to: u32| {
            if from < to {
                left.push(DWRITE_TEXT_RANGE {
                    startPosition: from,
                    length: to - from,
                });
            }
        };
        for (cut, _) in marks {
            keep(at, cut.startPosition.min(end));
            at = at.max(cut.startPosition + cut.length);
        }
        keep(at, end);
    }
    let glyph = marks.iter().filter(|(_, pen)| *pen == MarkerPen::Glyph);
    left.extend(glyph.map(|(range, _)| *range));
    left.sort_unstable_by_key(|range| range.startPosition);
    left
}

/// 字ごとに、印の決める文字の色と下線の色を求めて区間にまとめる。
///
/// 字の中央が入る選択肢のうち、色の決まった列の後ろのものを採る（色の無い選択肢は下の値を隠さない）。
/// 表示しない空白（空文字の字）は飛ばす。
pub(crate) fn marker_ranges(
    glyphs: &[PositionedGlyph],
    segments: &[ChoiceRowSegment],
) -> MarkerRanges {
    let mut ranges = MarkerRanges::default();
    let mut at: u32 = 0;
    for g in glyphs {
        let units = g.text.encode_utf16().count() as u32;
        if units == 0 {
            continue;
        }
        let center = g.inline_pos + g.advance * 0.5;
        let text = top(segments, center, |paint| paint.text);
        extend(&mut ranges.text, at, units, text);
        let underline = top(segments, center, |paint| paint.underline);
        extend(&mut ranges.underlines, at, units, underline);
        at += units;
    }
    ranges
}

/// 位置 `center` を含む選択肢のうち、`pick` の値が在る列の後ろのものの値。
fn top<T>(
    segments: &[ChoiceRowSegment],
    center: f32,
    pick: fn(&ChoicePaint) -> Option<T>,
) -> Option<T> {
    segments
        .iter()
        .rev()
        .filter(|seg| holds(seg, center))
        .find_map(|seg| pick(&seg.paint))
}

/// 行の中の位置 `center` が選択肢の中か。
fn holds(seg: &ChoiceRowSegment, center: f32) -> bool {
    center > seg.inline_range.0 && center < seg.inline_range.1
}

/// 選択肢 `seg` の字の番号（字の決め方は [`marker_ranges`] と同じ）。
pub(super) fn segment_glyphs(glyphs: &[PositionedGlyph], seg: &ChoiceRowSegment) -> Vec<u32> {
    (0..)
        .zip(glyphs)
        .filter(|(_, g)| !g.text.is_empty() && holds(seg, g.inline_pos + g.advance * 0.5))
        .map(|(at, _)| at)
        .collect()
}

/// 位置 `at` の字を区間の列の終わりへ足す（続きで同じ色なら伸ばす・色が無ければ何もしない）。
fn extend<T: PartialEq>(
    list: &mut Vec<(DWRITE_TEXT_RANGE, T)>,
    at: u32,
    units: u32,
    color: Option<T>,
) {
    let Some(color) = color else {
        return;
    };
    match list.last_mut() {
        Some((last, c)) if *c == color && last.startPosition + last.length == at => {
            last.length += units;
        }
        _ => list.push((
            DWRITE_TEXT_RANGE {
                startPosition: at,
                length: units,
            },
            color,
        )),
    }
}

/// 行の箱のブロック軸寸（横書き＝高さ・縦書き＝幅）＝行内最大 em。
///
/// **装飾のある行にだけ使う**——`run.size` は行矩形の引き算（f32）なので、既定だけの行では
/// `font.height` と厳密に一致しない可能性がある。「1 画素も変えない」を丸めに
/// 依存させないため、既定だけの行は従来どおり `font.height` をそのまま渡す。
pub(crate) fn block_extent(size: (f32, f32), mode: WritingMode) -> f32 {
    match mode {
        WritingMode::HorizontalTb => size.1,
        WritingMode::VerticalRl | WritingMode::VerticalLr => size.0,
    }
}

/// 1 行ぶんの装飾の切り出し結果（区間列・番号列・行の箱のブロック軸寸）。
///
/// はみ出し収集ループと Phase 1 の**両方**が同じ値で行 TextLayout を引くための束——
/// 引数が食い違うと保持庫の鍵が変わり、同じ行を 1 フレームに 2 度生成してしまう。
#[derive(Default)]
pub(crate) struct LineStyles {
    /// 装飾の区間列。
    pub runs: Vec<StyleRun>,
    /// グリフ序数と同じ順の装飾番号列（保持庫の再利用の鍵）。既定だけの行は空。
    pub ids: Vec<StyleId>,
    /// 行の箱のブロック軸寸（既定だけの行は `font_height`・装飾のある行は [`block_extent`]）。
    pub extent: f32,
    /// 既定の見た目しか使っていない行か（真なら範囲指定・色の解除・ブラシ生成のいずれも行わない）。
    pub default_only: bool,
    /// 下線を引く区間の列（areka が塗る・行の TextLayout には焼かない）。既定の見た目が
    /// 下線つきでなければ、既定だけの行は空。
    pub underlines: Vec<DWRITE_TEXT_RANGE>,
}

/// 行の装飾を切り出す（既定だけの行は従来の引数——空の番号列と `font_height`——へ落とす）。
///
/// 下線の区間は、解決した見た目の下線が真の区間（既定の区間も対象＝バルーンの
/// `font.underline,1` は飾りの無い字にも出る）。作者の `\f[underline,1]` の区間も
/// 入り、`\f[underline,0]` で外した区間と、選択肢とアンカーの印の下線（[`MarkerRanges`]）は入らない。
#[cfg(test)]
pub(crate) fn line_styles(
    run: &GlyphRunContent,
    font_height: f32,
    mode: WritingMode,
    styles: &StyleTable,
    default: &TextLook,
) -> LineStyles {
    let mut line = LineStyles::default();
    line_styles_into(&mut line, run, font_height, mode, styles, default);
    line
}

/// [`line_styles`] の入れ物を使い回す形（`line` の列は空にしてから詰める）。
pub(crate) fn line_styles_into(
    line: &mut LineStyles,
    run: &GlyphRunContent,
    font_height: f32,
    mode: WritingMode,
    styles: &StyleTable,
    default: &TextLook,
) {
    style_runs_into(&mut line.runs, &run.glyphs);
    line.default_only = line.runs.iter().all(|r| r.style == StyleId::DEFAULT);
    line.underlines.clear();
    line.underlines.extend(
        line.runs
            .iter()
            .filter(|r| styles.resolve(r.style, default).underline)
            .map(|r| r.range),
    );
    line.ids.clear();
    if !line.default_only {
        line.ids.extend(run.glyphs.iter().map(|g| g.style));
    }
    line.extent = if line.default_only {
        font_height
    } else {
        block_extent(run.size, mode)
    };
}

/// 既定と異なる区間にだけ、束縛と異なるフォント系項目を焼く。下線は焼かない（[`LineStyles::underlines`] の区間を areka が塗る）。
///
/// 行 TextLayout の**生成時に 1 度だけ**呼ばれる（[`crate::draw::LineLayoutStore::line_layout_with_strokes`]
/// の `decorate` 口）。顔で考える: 束縛の顔は `pick` と同じ規則（[`FontCatalog::face_or_default`]）で
/// 引き、区間の名前が既定と違えば区間の候補列の顔（GDI の名前を含む・全滅なら束縛の顔）を
/// 使う。家族名・幅は束縛の顔と違えば焼き、太さ・斜体は「区間の顔＋区間の太字・斜体」と
/// 「束縛の顔＋既定の太字・斜体」を同じ [`crate::draw::FontFace`] の規則で比べて違えば焼く。
/// 失敗は log-first（`error!`＋`Err`）で当該フレームを見送る。
pub(crate) fn apply_font_ranges(
    layout: &IDWriteTextLayout,
    runs: &[StyleRun],
    styles: &StyleTable,
    default: &TextLook,
    fonts: &FontCatalog,
) -> Result<(), TextLayerError> {
    let bound = fonts.face_or_default(&default.name);
    // 既定の打ち消し線は既定の区間（下のループが飛ばす）にも要るので、行の全体へ 1 回焼く。
    if default.strike && !runs.is_empty() {
        note_range_call();
        let length = runs
            .last()
            .map_or(0, |r| r.range.startPosition + r.range.length);
        let whole = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length,
        };
        // SAFETY: Windows API 境界。生きている行の区間の設定。
        unsafe { layout.SetStrikethrough(true, whole) }
            .ok()
            .map_err(device_err("SetStrikethrough(既定の打ち消し線・行の全体)"))?;
    }
    for run in runs {
        if run.style == StyleId::DEFAULT {
            continue;
        }
        let look = styles.resolve(run.style, default);
        let face = if look.name != default.name {
            fonts.face_or(&look.name, &bound)
        } else {
            bound.clone()
        };

        if face.family != bound.family {
            note_range_call();
            let family = HSTRING::from(face.family.as_str());
            // SAFETY: Windows API 境界。`family` は呼び出しの間生きている NUL で終わる UTF-16。
            unsafe { layout.SetFontFamilyName(family.as_ptr(), run.range) }
                .ok()
                .map_err(device_err("SetFontFamilyName(装飾の区間)"))?;
        }
        if face.stretch != bound.stretch {
            note_range_call();
            // SAFETY: Windows API 境界。生きている行の区間の設定。
            unsafe { layout.SetFontStretch(face.stretch, run.range) }
                .ok()
                .map_err(device_err("SetFontStretch(装飾の区間)"))?;
        }
        if look.height != default.height {
            note_range_call();
            // SAFETY: Windows API 境界。生きている行の区間の設定。
            unsafe { layout.SetFontSize(look.height, run.range) }
                .ok()
                .map_err(device_err("SetFontSize(装飾の区間)"))?;
        }
        let weight = face.weight_with(look.bold);
        if weight != bound.weight_with(default.bold) {
            note_range_call();
            // SAFETY: Windows API 境界。生きている行の区間の設定。
            unsafe { layout.SetFontWeight(weight, run.range) }
                .ok()
                .map_err(device_err("SetFontWeight(装飾の区間)"))?;
        }
        let style = face.style_with(look.italic);
        if style != bound.style_with(default.italic) {
            note_range_call();
            // SAFETY: Windows API 境界。生きている行の区間の設定。
            unsafe { layout.SetFontStyle(style, run.range) }
                .ok()
                .map_err(device_err("SetFontStyle(装飾の区間)"))?;
        }
        if look.strike != default.strike {
            note_range_call();
            // SAFETY: Windows API 境界。生きている行の区間の設定。
            unsafe { layout.SetStrikethrough(look.strike, run.range) }
                .ok()
                .map_err(device_err("SetStrikethrough(装飾の区間)"))?;
        }
    }
    Ok(())
}

/// 既定と異なる色の区間にブラシを差す（描画側の着地点）。
///
/// 既定と異なる色の区間が 1 つも無ければ何も発行しない。1 つでもあれば
/// 「（`reset` が真なら）全範囲の解除 → 区間ごとのブラシ」の順で焼く。
/// 選択肢の行は呼び手が既に全範囲を解除しているので `reset = false` で呼ぶ（二重化を避ける）。
/// 重ね表示（選択肢の印）の色は呼び手がこの後に焼くので、同じ範囲では後勝ちで印の色が勝つ。
pub(crate) fn apply_color_ranges(
    layout: &IDWriteTextLayout,
    runs: &[StyleRun],
    styles: &StyleTable,
    default: &TextLook,
    brushes: &mut BrushCache,
    dc: &D2D1DeviceContext,
    reset: bool,
) -> Result<(), TextLayerError> {
    let colored: Vec<(DWRITE_TEXT_RANGE, (u8, u8, u8))> = runs
        .iter()
        .filter(|r| r.style != StyleId::DEFAULT)
        .filter_map(|r| {
            let look = styles.resolve(r.style, default);
            (look.color != default.color).then_some((r.range, look.color))
        })
        .collect();

    if colored.is_empty() {
        return Ok(());
    }

    if reset {
        note_range_call();
        note_reset_call();
        let length = runs
            .last()
            .map_or(0, |r| r.range.startPosition + r.range.length);
        // SAFETY: Windows API 境界。生きている行の区間の効果を外す。
        unsafe {
            layout.SetDrawingEffect(
                None::<&IUnknown>,
                DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length,
                },
            )
        }
        .ok()
        .map_err(device_err("SetDrawingEffect(reset None・装飾の色)"))?;
    }
    for (range, rgb) in colored {
        let brush = brushes.get_or_create(dc, rgb)?;
        note_range_call();
        // SAFETY: Windows API 境界。生きている行の区間へ生きている筆を差す。
        unsafe { layout.SetDrawingEffect(brush.as_interface::<ID2D1SolidColorBrush>(), range) }
            .ok()
            .map_err(device_err("SetDrawingEffect(装飾の色)"))?;
    }
    Ok(())
}

/// 色ごとの塗りブラシの記憶（同じ色を毎フレーム作り直さない）。
///
/// executor が持ち、台詞の切れ目（`ViewboxExecutor::request_clear`）で空になる——[`StyleTable`] と
/// 同じく寿命は 1 つの台詞のあいだ。上限の数は置かない（台詞が使う色の数が頭打ち）。
#[derive(Default)]
pub(crate) struct BrushCache {
    brushes: HashMap<(u8, u8, u8), D2D1SolidColorBrush>,
    mode: ComposeMode,
}

impl BrushCache {
    /// その色のブラシを返す（無ければ作って覚える）。生成失敗は log-first（`error!`＋`Err`）。
    fn get_or_create(
        &mut self,
        dc: &D2D1DeviceContext,
        rgb: (u8, u8, u8),
    ) -> Result<D2D1SolidColorBrush, TextLayerError> {
        if let Some(brush) = self.brushes.get(&rgb) {
            return Ok(brush.clone());
        }
        note_range_call();
        let brush = dc
            .create_solid_color_brush(&brush_color(color_f(rgb), self.mode))
            .map_err(device_err("CreateSolidColorBrush(装飾の色)"))?;
        self.brushes.insert(rgb, brush.clone());
        Ok(brush)
    }

    /// 筆の色を作る合成の色空間を替える（変われば覚えたブラシを捨てる）。
    pub(super) fn set_mode(&mut self, mode: ComposeMode) {
        if self.mode != mode {
            self.mode = mode;
            self.brushes.clear();
        }
    }

    /// 覚えたブラシを全部捨てる（台詞の切れ目）。
    pub(super) fn clear(&mut self) {
        self.brushes.clear();
    }

    /// 覚えているブラシの数（テスト観測用）。
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.brushes.len()
    }
}

#[cfg(test)]
thread_local! {
    /// 範囲指定・色の解除・ブラシ生成を**実際に発行した回数**（テスト観測用）。
    ///
    /// 保持庫の要素数で数えると同じ鍵で作り直しても増えず「N 回だけ」が恒真になるので、
    /// 発行のたびに 1 増やす素の勘定にしてある。
    pub(super) static RANGE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// 全範囲の解除（`SetDrawingEffect(None, 全域)`）を発行した回数（解除の二重化の見張り）。
    pub(super) static RESET_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 範囲指定・ブラシ生成を 1 件発行したことを記録する（テストビルドのみ実体を持つ）。
#[cfg(test)]
fn note_range_call() {
    RANGE_CALLS.with(|c| c.set(c.get() + 1));
}

#[cfg(not(test))]
fn note_range_call() {}

/// 全範囲の解除を 1 件発行したことを記録する（テストビルドのみ実体を持つ）。
#[cfg(test)]
fn note_reset_call() {
    RESET_CALLS.with(|c| c.set(c.get() + 1));
}

#[cfg(not(test))]
fn note_reset_call() {}
