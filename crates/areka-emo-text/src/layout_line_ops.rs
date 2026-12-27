//! # layout_line_ops — 行配置の自己完結した補助（純粋層・`layout.rs` の子）
//!
//! [`segment_advance_sum`]（塊の advance 合計）・[`unit_extent`]（最後の 1 字の手前も測る形）と [`resolve_cursor_component`]
//! （`\_l` の 1 軸ぶんの解決と記録への配線）を担う。親 `layout.rs` が `use` で引き直して呼ぶ。
//!
//! **層規律**: 純粋層——`windows` 系 crate への依存を一切持たない（決定論檻）。

use dola::cue::ActorKey;

use crate::cursor_tag::{
    CursorAxis, CursorBasis, CursorWarnGuard, note_out_of_range, resolve_cursor_axis,
    warn_cursor_degrade,
};
use crate::look::GlyphStyles;
use crate::region::TextRegion;
use crate::state::{CursorCoord, TextItem};

use super::GlyphMetrics;
use super::styled::{glyph_style_advance, style_advance};

#[cfg(test)]
thread_local! {
    /// [`segment_advance_sum`] が見た項目の数（合計が全文の頭から数え直さないことの檻）。
    pub(super) static SEGMENT_SUM_VISITS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// 塊の遠端（塊先決の判定式の左辺）＝ `start` に塊の送り幅を 1 字ずつ足した値。
///
/// **渡された列の先頭から** `Glyph` のみを数えた先頭 `len` 個（配置は今の字の位置からの列を
/// 渡す）のグリフ送り幅を、通し番号昇順＝
/// **左畳み込み順**で `start` へ足す。配置も行内位置へ同じ順で 1 字ずつ足すので、`start` に
/// 塊を置く位置を渡せば浮動小数の丸めまで配置の遠端と一致する（0 から合計して残り行幅と
/// 比べると、丸めの 1 ULP で先決と配置が食い違い塊が割れる）。見た目は字の**通し番号**（`base_serial`＝列の頭の字の通し番号＋列の中の
/// 番号）で引く（見た目の番号列は全文の頭から数える）。
/// 塊が書き足しの境目で切られていれば、足りない字は境目の残りの字（通し番号を持たないので
/// 自分の装飾番号で測る）で数え、境目の先へは進まない。
/// 渡された `items` の全部を走るため合計は `visible_count` に依存しない。
/// 字は台本のタグとタグの間のひと続きごとに分かれて届くので、届いた字の列だけを渡すと塊の
/// 後ろの字がまだ無く、字が届くたびに合計が変わりうる。分かち書きの折返しと、
/// 禁則・ぶら下げの折返しでは呼び手
/// （`actor_arrange.rs` の `arrange_lines`）が、再生の前に知らされた台本の全部から作った区間の
/// 全文を渡すので合計は届き方に依らない。全文が無い・届いた字の列が全文の先頭と食い違うときは
/// 届いた字の列が渡り、届いたぶんだけで合計する。
pub(super) fn segment_advance_sum(
    items: &[TextItem],
    len: usize,
    base_serial: usize,
    start: f32,
    font_height: f32,
    metrics: &dyn GlyphMetrics,
    styles: Option<&GlyphStyles<'_>>,
) -> f32 {
    unit_extent(items, len, base_serial, start, font_height, metrics, styles).end
}

/// 字のまとまりを置いたときの、最後の 1 字の手前と遠端の行内位置。
pub(super) struct UnitExtent {
    pub(super) before_last: f32,
    pub(super) end: f32,
}

/// [`segment_advance_sum`] と同じ足し算で、最後の 1 字の手前の位置も返す。
pub(super) fn unit_extent(
    items: &[TextItem],
    len: usize,
    base_serial: usize,
    start: f32,
    font_height: f32,
    metrics: &dyn GlyphMetrics,
    styles: Option<&GlyphStyles<'_>>,
) -> UnitExtent {
    let mut extent = UnitExtent {
        before_last: start,
        end: start,
    };
    let mut add = |advance: f32| {
        extent.before_last = extent.end;
        extent.end += advance;
    };
    let mut serial = 0usize;
    for item in items {
        #[cfg(test)]
        SEGMENT_SUM_VISITS.with(|c| c.set(c.get() + 1));
        match item {
            TextItem::Glyph { text } => {
                if serial >= len {
                    break;
                }
                // 送り幅の決め方は配置ループと**同じ 1 か所**を通す——
                // 塊の合計だけが旧幅のまま取り残されると、塊の収まり判定が
                // 見た目込みの配置と食い違って折返し位置がずれる。
                let (_, advance, _) =
                    glyph_style_advance(text, base_serial + serial, font_height, metrics, styles);
                add(advance);
                serial += 1;
            }
            TextItem::Seam { tail } => {
                for (text, id) in tail.iter().take(len.saturating_sub(serial)) {
                    add(style_advance(text, *id, font_height, metrics, styles).1);
                }
                break;
            }
            TextItem::LineBreak { .. } | TextItem::CursorMove { .. } => {}
        }
    }
    extent
}

/// `\_l` の 1 軸ぶんを解決層へ委譲し、記録の 2 口へ配線する（配線層の責務そのもの）。
///
/// 意味論（基点＋値×係数・縮退の分類）は [`crate::cursor_tag::resolve_cursor_axis`] が持つ。
/// 本関数が足すのは戻り値の 3 形への振り分けだけで、**採る契約は次の 1 行に尽きる**:
///
/// - `Ok(Some(px))`＝移動が成立 → [`note_out_of_range`] で範囲外なら DEBUG を 1 件残し
///   （**位置は動かさない**＝内側へ寄せない）、値をそのまま返す。
/// - `Ok(None)`＝軸省略 → 当該軸不動・**無音**（正典の正常形）。
/// - `Err(degrade)`＝縮退 → guard があれば [`warn_cursor_degrade`]（キャラクター・分岐ごと
///   初回 1 回）。guard 不在（[`LayoutEngine::layout`] 経路）は警告を抑止するだけで、
///   当該軸不動という**純挙動は同一**である。
///
/// すなわち「`Err` のときだけ警告する」——`cursor_tag_resolve_tests.rs` の局所ヘルパ
/// `warn_if_degraded` が写しているのはこの契約である。
pub(super) fn resolve_cursor_component(
    coord: CursorCoord,
    axis: CursorAxis,
    basis: &CursorBasis,
    region: &TextRegion,
    cursor_warn: &mut Option<(&ActorKey, &mut CursorWarnGuard)>,
) -> Option<f32> {
    match resolve_cursor_axis(coord, axis, basis) {
        Ok(Some(value)) => {
            // 範囲外は記録するだけ（値は素通し）。戻り値を使って寄せてはならない。
            note_out_of_range(axis, value, region);
            Some(value)
        }
        Ok(None) => None,
        Err(degrade) => {
            if let Some((actor, guard)) = cursor_warn.as_mut() {
                warn_cursor_degrade(actor, axis, coord, degrade, guard);
            }
            None
        }
    }
}
