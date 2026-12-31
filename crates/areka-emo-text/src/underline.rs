//! 下線の幾何（純粋層）。
//!
//! DirectWrite が `IDWriteTextRenderer::DrawUnderline` で教える下線の値（COM 層
//! `viewbox_draw_underline.rs` が数値に写して渡す）から、areka が塗る矩形を決める。
//!
//! - 横書き（左から右・右から左）は線の上端をベースラインに置く（DirectWrite の
//!   `offset` は使わない＝どの行も同じ規則）。太さと幅は DirectWrite の値のまま。
//! - 縦書き（上から下）は DirectWrite の `offset` と太さのまま、D2D の既定の描き方と同じ向き
//!   （ベースラインの原点の周りに時計回りに 90 度）へ回す（側と位置は今のまま）。
//! - 面に収まらない線だけを行送りの軸で面の内側へ寄せる。太さは保ち、行内の
//!   軸は動かさない。面は広げない（下線の有無でレイアウトを変えない）。行の箱が丸ごと
//!   面の外の行の線は寄せない（行の箱で決める・線の矩形だけでは最下行と見分けられない）。
//!
//! 本モジュールは `windows` に依存しない（層の檻 `PURE_SOURCES` が走査する）。

use crate::viewbox::LineOverhang;
use crate::writing::WritingMode;

/// 下線の行内の向き（DirectWrite の `DWRITE_UNDERLINE::readingDirection` の写し）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadingAxis {
    /// 左から右（線はベースラインの原点から右へ伸びる）。
    LeftToRight,
    /// 右から左（線はベースラインの原点から左へ伸びる）。
    RightToLeft,
    /// 上から下（縦書き。線はベースラインの原点から下へ伸びる）。
    TopToBottom,
}

/// DirectWrite が下線について教える値の写し（行の原点基準・画像の画素）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UnderlineRaw {
    /// ベースラインの原点（`DrawUnderline` の `baselineOriginX/Y`）。
    pub baseline_origin: (f32, f32),
    /// 行内の軸の長さ。
    pub width: f32,
    /// 太さ。
    pub thickness: f32,
    /// ベースラインからのずれ（正＝字から離れる側）。横書きでは使わない。
    pub offset: f32,
    /// 行内の向き。
    pub reading: ReadingAxis,
}

/// 塗る矩形（画像の画素・面の左上が原点）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StrokeRect {
    /// 左辺。
    pub left: f32,
    /// 上辺。
    pub top: f32,
    /// 右辺。
    pub right: f32,
    /// 下辺。
    pub bottom: f32,
}

/// 塗る矩形を決める（`raw.baseline_origin` は行の原点の面の上の位置）。
///
/// 横書き（左から右・右から左）は上端をベースラインに置く（offset を使わない）。
/// 縦書き（上から下）は DirectWrite の offset と太さのまま、D2D の既定の描き方と同じく
/// ベースラインの原点の周りに時計回りに 90 度回す（横書きの「下」が縦書きの「左」になる）。
pub(crate) fn stroke_rect(raw: &UnderlineRaw) -> StrokeRect {
    let x = raw.baseline_origin.0;
    let y = raw.baseline_origin.1;
    let t = raw.thickness;
    match raw.reading {
        // 右から左でも DirectWrite が渡す原点は線の左端。
        ReadingAxis::LeftToRight | ReadingAxis::RightToLeft => StrokeRect {
            left: x,
            top: y,
            right: x + raw.width,
            bottom: y + t,
        },
        // 横書きの矩形 [0, width] × [offset, offset + t] を (u, v) → (−v, u) で回す。
        ReadingAxis::TopToBottom => StrokeRect {
            left: x - raw.offset - t,
            top: y,
            right: x - raw.offset,
            bottom: y + raw.width,
        },
    }
}

/// 行送りの軸（横書き＝縦・縦書き＝横）で、面の範囲 `[0, bound]` に収まらなければ内側へ寄せる。
///
/// 寄せるのは行の箱（`row`＝その行の em の箱・面の上の位置）が面にかかる行の線だけで、行の箱が
/// 丸ごと面の外の行の線はそのまま返す。線の矩形だけでは、線が面の外に落ちる最下行
/// と面の外の行を見分けられない。
/// 太さは保つ（太さが範囲より大きければ 0 の側に揃える）。行内の軸は動かさない。
/// 収まっていれば同じ矩形を返す。`bound`＝面の物理寸 ÷ k（画像の画素・`(幅, 高さ)`）。
#[cfg(test)]
pub(crate) fn pull_inside(
    rect: StrokeRect,
    row: StrokeRect,
    mode: WritingMode,
    bound: (f32, f32),
) -> StrokeRect {
    pull_inside_at(rect, row, mode, bound, 0.0)
}

/// [`pull_inside`] の、矩形の座標から行送りの軸に `shift` だけ動いた所を面の原点とする形
/// （面の範囲は矩形の座標で `[-shift, bound - shift]`）。
pub(crate) fn pull_inside_at(
    rect: StrokeRect,
    row: StrokeRect,
    mode: WritingMode,
    bound: (f32, f32),
    shift: f32,
) -> StrokeRect {
    // 1 本の軸の [lo, hi] を [near, near + limit] の内側へ寄せる（長さは保つ）。行の箱 [row_lo, row_hi] が
    // 丸ごと面の外なら寄せない。
    let near = 0.0 - shift;
    let pull = |lo: f32, hi: f32, row_lo: f32, row_hi: f32, limit: f32| {
        let (len, far) = (hi - lo, near + limit);
        if row_lo >= far || row_hi <= near {
            (lo, hi)
        } else if len > limit || lo < near {
            (near, near + len)
        } else if hi > far {
            (far - len, far)
        } else {
            (lo, hi)
        }
    };
    match mode {
        WritingMode::HorizontalTb => {
            let (top, bottom) = pull(rect.top, rect.bottom, row.top, row.bottom, bound.1);
            StrokeRect {
                top,
                bottom,
                ..rect
            }
        }
        WritingMode::VerticalRl | WritingMode::VerticalLr => {
            let (left, right) = pull(rect.left, rect.right, row.left, row.right, bound.0);
            StrokeRect {
                left,
                right,
                ..rect
            }
        }
    }
}

/// [`pull_inside_at`] が線を動かしうるときの面の範囲（行送りの軸の近い端と遠い端のビット）。動かさないと
/// 分かるとき（線が無い・行の箱が丸ごと面の外・どの線も端から `slack` より内側）は `None`。
///
/// `strokes` は原点 (0, 0) で集めた線の矩形で、`origin` だけずらして見る。集めた原点と描く原点で
/// 画素への寄せが食い違っても取りこぼさないよう、端から `slack` の内側にかかる線も動かしうるとみなす。
pub(crate) fn pull_window(
    strokes: &[StrokeRect],
    origin: (f32, f32),
    row: StrokeRect,
    mode: WritingMode,
    bound: (f32, f32),
    shift: f32,
    slack: f32,
) -> Option<(u32, u32)> {
    let horizontal = matches!(mode, WritingMode::HorizontalTb);
    let block = |r: &StrokeRect| {
        if horizontal {
            (r.top, r.bottom)
        } else {
            (r.left, r.right)
        }
    };
    let (o, limit) = if horizontal {
        (origin.1, bound.1)
    } else {
        (origin.0, bound.0)
    };
    let near = 0.0 - shift;
    let far = near + limit;
    let (row_lo, row_hi) = block(&row);
    if row_lo >= far || row_hi <= near {
        return None;
    }
    strokes
        .iter()
        .any(|r| {
            let (lo, hi) = block(r);
            let (lo, hi) = (lo + o, hi + o);
            hi - lo > limit || lo < near + slack || hi > far - slack
        })
        .then_some((near.to_bits(), far.to_bits()))
}

/// 行の箱（行送りの軸 `[0, extent]`・行の原点基準）から線がはみ出す量を、はみ出した側の欄に
/// 入れて返す（はみ出さない側と行内の軸の欄は 0）。`strokes` は `origin = (0, 0)`・拡大率 `k` で決めた矩形。
///
/// 線の位置は装置の画素へ寄せられるので、描く原点では集めた所と 1 装置画素までずれる。その分も
/// 足す（足さないと、行の範囲から外れた線の縁が切れる）。
pub(crate) fn stroke_overhang(
    strokes: &[StrokeRect],
    mode: WritingMode,
    extent: f32,
    k: f32,
) -> LineOverhang {
    let slack = 1.0 / k;
    // 行送りの軸の両端で、行の箱 [0, extent] から出た量の最大（出なければ 0）。
    let (before, after) = strokes.iter().fold((0.0f32, 0.0f32), |(b, a), s| {
        let (lo, hi) = match mode {
            WritingMode::HorizontalTb => (s.top, s.bottom),
            WritingMode::VerticalRl | WritingMode::VerticalLr => (s.left, s.right),
        };
        (b.max(slack - lo), a.max(hi - extent + slack))
    });
    match mode {
        WritingMode::HorizontalTb => LineOverhang {
            top: before,
            bottom: after,
            ..Default::default()
        },
        WritingMode::VerticalRl | WritingMode::VerticalLr => LineOverhang {
            left: before,
            right: after,
            ..Default::default()
        },
    }
}

#[cfg(test)]
#[path = "underline_tests.rs"]
mod tests;
