//! # draw_line_store — 行 TextLayout の生成・キャッシュ（COM 層・draw ファサードの子）
//!
//! [`LineLayoutStore`]（行 TextLayout の共有ストア）と、行の実測インクはみ出しを担う。
//! 本番 `ViewboxExecutor` が行レイアウトを得る経路（親ファサード `draw.rs` の子）。生成規則と再利用の鍵は次のとおり。
//!
//! - 再利用の鍵は**内容文字列＋装飾番号列**（装飾だけが変わった行を古い見た目の
//!   まま再利用しない）。
//! - 生成の工程に **`decorate`**（生成時 1 度だけのフォント系範囲指定）が挟まり、順序は
//!   「生成 → `decorate` → はみ出し実測」になる。装飾はインクの張り出しを変えるので、
//!   はみ出しは焼いた後の行から測る。
//! - 下線は行に焼かず areka が塗る。下線のある行は
//!   [`line_layout_with_strokes`](LineLayoutStore::line_layout_with_strokes) の `decorate` が
//!   線の行の箱からのはみ出しを返し、実測のはみ出しと欄ごとの大きい方で合わせて持つ。
//! - 選択肢の印の下線はマウスの出入りで変わるので、行の鍵に入れず、区間と拡大率の別の鍵で
//!   持つ（[`measure_marker_strokes`](LineLayoutStore::measure_marker_strokes)）。
//! - はみ出しは行の箱の辺から測り、行の終わりの側（横書き＝右・縦書き＝下）だけは行の長さ
//!   （字の送りの和）から測る。
//! - 行送り軸の箱寸は呼び手が渡す `block_extent`。**既定だけの行は `font_height`**
//!   （`ViewboxExecutor::line_layout_for` が [`line_layout`](LineLayoutStore::line_layout) へ
//!   落とす）で、装飾のある行だけが行内最大 em（`viewbox_draw_decoration::block_extent`）に
//!   なる——装飾のない台本の生成物は生成口を直に呼んで組んだ行と 1 ビットも違わない。
//!
//! **層規律**: COM 層——UI スレッド専有。失敗は log-first（`tracing::error!`＋`Err`）で
//! 扱い panic しない。
//!
//! 親から `pub(crate) use` で再輸出されるため、crate 内から見た入口は
//! `crate::draw::LineLayoutStore` のまま変わらない。

use std::collections::HashMap;

use super::metrics::{cluster_metrics, overhang_metrics};
use super::{PROBE_MAX_EXTENT, create_line_layout, device_err};
use crate::TextLayerError;
use crate::bindings::{IDWriteFactory2, IDWriteTextFormat, IDWriteTextLayout};
use crate::look::StyleId;
use crate::underline::StrokeRect;
use crate::viewbox::LineOverhang;
use crate::writing::WritingMode;

/// キャッシュ済みの行 TextLayout（行内容の正本文字列＋行内の装飾番号列＋実測インクはみ出しと
/// 対で保持・**文字列と番号列がどちらも同じとき**だけ再利用）。`overhang` は生成時に一度だけ
/// [`overhang_metrics`] で実測（確定行は再計測しない）——
/// 行の範囲が em ボックス下端はみ出しを取りこぼさないための実測値。
///
/// 番号列（`styles`）を鍵に含めるのは、装飾だけが変わった行を古い見た目のまま
/// 再利用しないため。装飾を焼くのは生成時 1 度だけなので、焼いた後の見た目は番号列で一意に
/// 定まる（同じ番号列＝同じ見た目）。
struct CachedLineLayout {
    text: String,
    styles: Vec<StyleId>,
    layout: IDWriteTextLayout,
    overhang: LineOverhang,
    /// areka が塗る下線の矩形（原点 (0, 0) で集めた・画像の画素）。
    strokes: Vec<StrokeRect>,
    /// 線を集めた拡大率のビット（画素への寄せが拡大率で変わるので、違えば組み直す）。
    scale_bits: u32,
    /// 選択肢の印の下線（無い行は `None`）。
    marker: Option<MarkerStrokes>,
}

/// 覚えた印の下線の幾何（`ranges` と `scale_bits` が鍵）。
struct MarkerStrokes {
    ranges: Vec<(u32, u32)>,
    scale_bits: u32,
    overhang: LineOverhang,
    strokes: Vec<StrokeRect>,
}

/// 行 TextLayout の生成・キャッシュを担う共有ストア（複数の描画実行が**同一経路**で
/// 行レイアウトを得るための抽出型）。
///
/// 生成規則（[`create_line_layout`] で作る＝行内軸＝[`PROBE_MAX_EXTENT`](super::PROBE_MAX_EXTENT)・
/// 行送り軸＝呼び手が渡す行の箱寸・縦書きは列のレシピ・同一 format・
/// 生成直後に `decorate` を 1 度）・キー（canvas 行 index）・破棄規律
/// （[`clear`](Self::clear) が全破棄・[`forget`](Self::forget) が 1 行）を両描画実行で共有する——TextLayout 生成経路の完全共有に
/// より **byte 等価**を構造化する。装飾を使わない呼び出し
/// （[`line_layout`](Self::line_layout)・行の箱寸は `font_height`・`decorate` は何もしない）の
/// 生成物は生成口を直に呼んで組んだ行と同一。再利用の判定は内容文字列と装飾番号列の一致。
/// UI スレッド専有（COM 層規律）。
///
/// `pub(crate)`: `ViewboxExecutor`（viewbox_draw.rs）が行レイアウトを得るため crate 内へ公開する。
pub(crate) struct LineLayoutStore {
    /// 行 TextLayout 生成用 factory（probe/描画と同一の `IDWriteFactory2`）。
    factory: IDWriteFactory2,
    /// 行 TextLayout キャッシュ（key＝canvas 行 index。使い回すのは内容が前と同じ行だけで、
    /// 字が現れている途中の行や、追記の始まりで字の列が切られた後に変わった行は作り直す）。
    cache: HashMap<usize, CachedLineLayout>,
    /// 行 TextLayout の累計生成回数（**常時コンパイル**・後続の `DrawStats` へ集計する
    /// ため `#[cfg(test)]` にしない）。
    creations: u64,
}

impl LineLayoutStore {
    /// factory を束ねて空ストアを生成する（factory は clone 保持）。
    pub(crate) fn new(factory: &IDWriteFactory2) -> LineLayoutStore {
        LineLayoutStore {
            factory: factory.clone(),
            cache: HashMap::new(),
            creations: 0,
        }
    }

    /// 行 TextLayout の取得（装飾なし・内容不変なら再利用・変化時のみ生成して置換）。
    ///
    /// 行の箱寸は「行内軸＝折返し無効寸（[`PROBE_MAX_EXTENT`](super::PROBE_MAX_EXTENT)・折返しは純粋層で決定済み
    /// ＝再折返しさせない）・行送り軸＝`font_height`」。方向レシピ（LEADING/NEAR）により
    /// 行は箱の書字開始角に付くため、描画原点＝行矩形原点で位置が定まる。
    ///
    /// 実体は [`line_layout_decorated`](Self::line_layout_decorated) への委譲——空の番号列と
    /// 何もしない焼き処理を渡すので、生成物は生成口を直に呼んで組んだ行と同一
    /// （`draw_line_store_tests.rs` §3 が突き合わせで固定）。
    pub(crate) fn line_layout(
        &mut self,
        index: usize,
        text: &str,
        format: &IDWriteTextFormat,
        font_height: f32,
        mode: WritingMode,
    ) -> Result<IDWriteTextLayout, TextLayerError> {
        self.line_layout_decorated(index, text, format, font_height, mode, &[], |_| Ok(()))
    }

    /// 行 TextLayout の取得（装飾込み）。
    ///
    /// 再利用の鍵は **内容文字列と装飾番号列の両方**——どちらかが違えば作り直す（装飾だけが
    /// 変わった行を古い見た目のまま再利用しない）。`decorate` は**生成時に 1 度だけ**呼ぶ
    /// 入口で、行内のフォント系 run を DirectWrite の範囲指定へ焼く（再利用のときは呼ばない
    /// ——だから `FnOnce` で足りる）。
    ///
    /// 焼く順序は「生成 → `decorate` → はみ出し実測」。装飾はインクの張り出しを変える
    /// （太字・斜体・大きさ）ので、はみ出しは焼いた後の行から測らなければならない。
    /// `decorate` が失敗した行は保持庫へ入れずに `Err` を返す（半端に焼けた行を掴ませない）。
    pub(crate) fn line_layout_decorated(
        &mut self,
        index: usize,
        text: &str,
        format: &IDWriteTextFormat,
        block_extent: f32,
        mode: WritingMode,
        style_ids: &[StyleId],
        decorate: impl FnOnce(&IDWriteTextLayout) -> Result<(), TextLayerError>,
    ) -> Result<IDWriteTextLayout, TextLayerError> {
        // 線を集めないので拡大率に依らない（1 で覚える）。
        self.line_layout_with_strokes(
            index,
            text,
            format,
            block_extent,
            mode,
            style_ids,
            1.0,
            |l| decorate(l).map(|()| (LineOverhang::default(), Vec::new())),
        )
    }

    /// 行 TextLayout の取得（装飾込み・`decorate` が線のはみ出しも返す形）。
    ///
    /// [`line_layout_decorated`](Self::line_layout_decorated) と同じ生成・再利用の規則で、
    /// `decorate` は焼いた後に areka が塗る線（下線）の行の箱からのはみ出しと、原点 (0, 0) の線の矩形を返す。下線は
    /// 行の TextLayout に焼かないので `GetOverhangMetrics` の実測に入らない——その分を
    /// 実測のはみ出しと**欄ごとの大きい方**で合わせて持つ（描き替えの範囲が線を取りこぼさない）。
    /// 線は拡大率 `scale` で集めるので、再利用は `scale` も同じときだけ。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn line_layout_with_strokes(
        &mut self,
        index: usize,
        text: &str,
        format: &IDWriteTextFormat,
        block_extent: f32,
        mode: WritingMode,
        style_ids: &[StyleId],
        scale: f32,
        decorate: impl FnOnce(
            &IDWriteTextLayout,
        ) -> Result<(LineOverhang, Vec<StrokeRect>), TextLayerError>,
    ) -> Result<IDWriteTextLayout, TextLayerError> {
        if let Some(cached) = self.cache.get(&index)
            && cached.text == text
            && cached.styles == style_ids
            && cached.scale_bits == scale.to_bits()
        {
            return Ok(cached.layout.clone());
        }
        let layout = create_line_layout(&self.factory, text, format, block_extent, mode)?;
        self.creations += 1;
        let (stroke_overhang, strokes) = decorate(&layout)?;
        let measured = measure_line_overhang(&layout, mode)?;
        let overhang = wider(measured, stroke_overhang);
        self.cache.insert(
            index,
            CachedLineLayout {
                text: text.to_owned(),
                styles: style_ids.to_vec(),
                layout: layout.clone(),
                overhang,
                strokes,
                scale_bits: scale.to_bits(),
                marker: None,
            },
        );
        Ok(layout)
    }

    /// キャッシュ済み行の実測インクはみ出し（[`LineOverhang`]・印の下線の分も含む）——`ViewboxExecutor` が plan へ渡す。
    /// 未生成 index は `None`（呼び手は既定 0＝em ボックス丈として扱う）。
    pub(crate) fn overhang(&self, index: usize) -> Option<LineOverhang> {
        self.cache.get(&index).map(|c| match &c.marker {
            Some(marker) => wider(c.overhang, marker.overhang),
            None => c.overhang,
        })
    }

    /// キャッシュ済み行の下線の矩形（原点 (0, 0)・線の無い行と未生成 index は空）。
    pub(crate) fn strokes(&self, index: usize) -> &[StrokeRect] {
        self.cache.get(&index).map_or(&[], |c| &c.strokes)
    }

    /// 印の下線の幾何を覚える。区間か拡大率が前と違うときだけ `measure` を呼ぶ。空の区間は消す。
    ///
    /// 行の TextLayout は組み直さない。行を組み直すか捨てると、この覚えも消える。`measure` が失敗した行は
    /// 捨てる（下線を集めた後に戻すのが失敗した行を掴ませない）。
    pub(crate) fn measure_marker_strokes(
        &mut self,
        index: usize,
        ranges: &[(u32, u32)],
        scale: f32,
        measure: impl FnOnce(
            &IDWriteTextLayout,
        ) -> Result<(LineOverhang, Vec<StrokeRect>), TextLayerError>,
    ) -> Result<(), TextLayerError> {
        let Some(line) = self.cache.get_mut(&index) else {
            return Ok(());
        };
        if ranges.is_empty() {
            line.marker = None;
            return Ok(());
        }
        let scale_bits = scale.to_bits();
        if line
            .marker
            .as_ref()
            .is_some_and(|m| m.ranges == ranges && m.scale_bits == scale_bits)
        {
            return Ok(());
        }
        let (overhang, strokes) = match measure(&line.layout) {
            Ok(measured) => measured,
            Err(err) => {
                self.forget(index);
                return Err(err);
            }
        };
        line.marker = Some(MarkerStrokes {
            ranges: ranges.to_vec(),
            scale_bits,
            overhang,
            strokes,
        });
        Ok(())
    }

    /// 覚えた印の下線の矩形（原点 (0, 0)・無い行は空）。
    pub(crate) fn marker_strokes(&self, index: usize) -> &[StrokeRect] {
        self.cache
            .get(&index)
            .and_then(|c| c.marker.as_ref())
            .map_or(&[], |m| &m.strokes)
    }

    /// キャッシュを全破棄する（Clear cue の適用点・全部を捨てるのはこの口だけ）。
    pub(crate) fn clear(&mut self) {
        self.cache = Default::default();
    }

    /// 1 行だけ捨てる（次に引くとき作り直す）。焼いた後の状態を戻せなかった行を掴ませない口
    /// （下線を集めた後に戻すのが失敗した行）。
    pub(crate) fn forget(&mut self, index: usize) {
        self.cache.remove(&index);
    }

    /// 行 TextLayout の累計生成回数（常時コンパイル・`DrawStats` 集計とテスト観測の共通読み口）。
    /// `ViewboxExecutor::render_styled`（viewbox_draw_render.rs）が本フレームの生成増分を `DrawStats`
    /// （`line_layout_creations`）へ集計するために非テストビルドでも読む。
    pub(crate) fn creations(&self) -> u64 {
        self.creations
    }
}

/// 2 つのはみ出しの、欄ごとの大きい方。
fn wider(a: LineOverhang, b: LineOverhang) -> LineOverhang {
    LineOverhang {
        top: a.top.max(b.top),
        bottom: a.bottom.max(b.bottom),
        left: a.left.max(b.left),
        right: a.right.max(b.right),
    }
}

/// 行 TextLayout の実測インクはみ出し（[`LineOverhang`]・image px・全成分 ≥ 0）を返す。
///
/// [`overhang_metrics`]（`GetOverhangMetrics`）はレイアウトボックス各辺
/// からのはみ出し（正＝外側・DIP）を返す。ブロック軸と行の頭の側は行の箱の辺そのものから測る。
/// 行の終わりの側（横書き＝右・縦書き＝下）は箱が `PROBE_MAX_EXTENT` で遠く、1e6 の f32 の刻み
/// （1/16 DIP）に埋もれるので、行の向きの箱寸を行の長さ（字の送りの和）より少し長くして測り直し、
/// 行の長さからのはみ出しへ直して、箱寸を元へ戻す（折り返さない長さなので字の並びは変わらない）。
fn measure_line_overhang(
    layout: &IDWriteTextLayout,
    mode: WritingMode,
) -> Result<LineOverhang, TextLayerError> {
    let o = overhang_metrics(layout).map_err(device_err("GetOverhangMetrics(line)"))?;
    let len: f32 = cluster_metrics(layout)
        .map_err(device_err("GetClusterMetrics(line)"))?
        .iter()
        .map(|c| c.width)
        .sum();
    let probe_box = len.ceil() + 1.0;
    let set_inline = |extent: f32| {
        // SAFETY: この行の箱の行の向きの寸を変えるだけ（呼び手が持つ生きた COM の参照）。
        unsafe {
            match mode {
                WritingMode::HorizontalTb => layout.SetMaxWidth(extent),
                WritingMode::VerticalRl | WritingMode::VerticalLr => layout.SetMaxHeight(extent),
            }
        }
        .ok()
        .map_err(device_err("SetMaxWidth/Height(line)"))
    };
    set_inline(probe_box)?;
    let tight = overhang_metrics(layout);
    set_inline(PROBE_MAX_EXTENT)?;
    let tight = tight.map_err(device_err("GetOverhangMetrics(line end)"))?;
    let end = |past_box: f32| (probe_box + past_box - len).max(0.0);
    let (right, bottom) = match mode {
        WritingMode::HorizontalTb => (end(tight.right), o.bottom),
        WritingMode::VerticalRl | WritingMode::VerticalLr => (o.right, end(tight.bottom)),
    };
    Ok(LineOverhang {
        top: o.top.max(0.0),
        bottom: bottom.max(0.0),
        left: o.left.max(0.0),
        right: right.max(0.0),
    })
}

#[cfg(test)]
#[path = "draw_line_store_tests.rs"]
mod tests;
