//! 合成 1 回で重ねる画素の上限（命令の置き場の矩形と、上限を越える命令の切り詰め）。

use std::collections::HashMap;

use areka_emo_atlas::{AtlasTable, ElementId};

use crate::fit::Fit;
use crate::plan::{BlitOp, Extent};
use crate::plan_mix::{Event, Mark, events};

/// 半開の矩形 `[x0, x1) × [y0, y1)`（i64・空は `x0 >= x1 || y0 >= y1`）。
#[derive(Clone, Copy)]
struct Area {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
}

impl Area {
    const EMPTY: Area = Area {
        x0: 0,
        y0: 0,
        x1: 0,
        y1: 0,
    };

    fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    fn intersect(self, o: Area) -> Area {
        Area {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }
}

/// 1 つの軸の写し（座標 `p` は `scale * p + offset` へ）。
#[derive(Debug, Clone, Copy)]
struct Axis {
    scale: f64,
    offset: f64,
}

impl Axis {
    const KEEP: Axis = Axis {
        scale: 1.0,
        offset: 0.0,
    };

    /// `at` を左上に置いた面を、大きさ `from` から `to` へ広げ（`flip` なら裏返し）てから、この写しに通す写し。
    fn nested(self, at: i64, from: u32, to: u32, flip: bool) -> Axis {
        let (at, to) = (at as f64, f64::from(to));
        let size = to / f64::from(from);
        let (scale, far) = if flip { (-size, to) } else { (size, 0.0) };
        let offset = at - scale * at + far;
        Axis {
            scale: self.scale * scale,
            offset: self.scale * offset + self.offset,
        }
    }

    /// 空でない区間を写し、外向きに丸める（1 画素に満たなくても空にはしない）。写しが f64 の範囲を越えていて
    /// 場所の分からない区間は、数え落とさないように端から端までとみなす。
    fn span(self, low: i64, high: i64) -> (i64, i64) {
        // 整数から 1/256 画素の内の端は、まとめの 1 枚の丸め方と同じくその整数とみなす（空になるなら寄せない）。
        const EDGE: f64 = 1.0 / 256.0;
        let [a, b] = [low, high].map(|v| self.scale * v as f64);
        // 大きな値どうしの引き算で落ちる桁の分は、外へ広げる。
        let lost = (1.0 + a.abs().max(b.abs()) + self.offset.abs()) * 1e-12;
        let (low, high) = (a.min(b) + self.offset - lost, a.max(b) + self.offset + lost);
        if !(high - low).is_finite() {
            return (i64::MIN, i64::MAX);
        }
        let near = ((low + EDGE).floor(), (high - EDGE).ceil());
        let (low, high) = if near.0 < near.1 {
            near
        } else {
            (low.floor(), high.ceil())
        };
        (low as i64, high as i64)
    }
}

/// 開いている入れ子の段の、段の中の座標から外形の座標への写し（外側の段の大きさと反転を全部掛けた物）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed {
    x: Axis,
    y: Axis,
}

impl Placed {
    const KEEP: Placed = Placed {
        x: Axis::KEEP,
        y: Axis::KEEP,
    };

    /// この段の中の (x, y) に、大きさと反転 `fit` で置いた段の写し。
    fn nested(self, fit: &Fit, x: i64, y: i64) -> Placed {
        #[cfg(test)]
        WORK.set(WORK.get() + 1);
        Placed {
            x: self.x.nested(x, fit.from.0, fit.to.0, fit.flip.0),
            y: self.y.nested(y, fit.from.1, fit.to.1, fit.flip.1),
        }
    }

    fn area(self, area: Area) -> Area {
        #[cfg(test)]
        WORK.set(WORK.get() + 1);
        let (x0, x1) = self.x.span(area.x0, area.x1);
        let (y0, y1) = self.y.span(area.y0, area.y1);
        Area { x0, y0, x1, y1 }
    }
}

/// 命令の置き場（`trim_offset` から `uv_rect` の大きさの矩形を、在れば描く大きさと反転へ写し、配置だけ
/// ずらした物・座標は i64）。`asis` 用の絵（表 `asis` で引く）の在る命令はその絵の置き場。`placement` が
/// 無い命令は空。
fn op_area(op: &BlitOp, atlas: &AtlasTable, asis: &HashMap<ElementId, ElementId>) -> Area {
    // `asis` で置く段の中の命令は語を問わず `asis` 用の絵で描く。`asis` 用の絵は切り詰めない原寸なので
    // 通常の絵の置き場より小さくならず、数えが描く画素を下回らない。
    let element = asis.get(&op.element).copied().unwrap_or(op.element);
    let Some(p) = atlas.entry(element).placement.as_ref() else {
        return Area::EMPTY;
    };
    let (left, top) = (i64::from(p.trim_offset.x), i64::from(p.trim_offset.y));
    let (right, bottom) = (left + i64::from(p.uv_rect.w), top + i64::from(p.uv_rect.h));
    let placed = [left, top, right, bottom];
    let [left, top, right, bottom] = op.fit.map_or(placed, |fit| fit.map_rect(placed));
    let (ox, oy) = op.transform.offset();
    // 位置は i64 の端まで取りうるので飽和で足す（外形・シェルの外形と同じ）。
    Area {
        x0: ox.saturating_add(left),
        y0: oy.saturating_add(top),
        x1: ox.saturating_add(right),
        y1: oy.saturating_add(bottom),
    }
}

/// 合成 1 回で重ねてよい画素の数の、外形の面積に対する倍率（`MAX_AREA` の外形で 2^31 画素）。
/// 仮の値（重ね塗り 64 枚分）で、測り直しの候補。
pub(crate) const PIXEL_FACTOR: u64 = 64;

/// 命令列 `ops` を、外形 `extent` の中で重ねる画素の合計が面積×[`PIXEL_FACTOR`] に収まる頭の部分だけに
/// 切り詰める（計画はこの命令列より多くは重ねない）。描かない描画メソッドの命令は
/// 重ねないので 0 画素に数える。印 `marks` の入れ子の中の命令は、外側の入れ子の大きさを全部掛けた矩形で
/// 数える。`nests` は作業の入れ物。捨てた命令の数を返す。
pub(crate) fn cap_pixels(
    ops: &mut Vec<BlitOp>,
    marks: &[Mark],
    nests: &mut Vec<Placed>,
    extent: Extent,
    atlas: &AtlasTable,
    asis: &HashMap<ElementId, ElementId>,
) -> usize {
    let canvas = Area {
        x0: 0,
        y0: 0,
        x1: extent.w as i64,
        y1: extent.h as i64,
    };
    let limit = u64::from(extent.w) * u64::from(extent.h) * PIXEL_FACTOR;
    let mut spent = 0u64;
    let fitted = |mark: &Mark| matches!(mark, Mark::Open { fit: Some(_), .. });
    let marks = if marks.iter().any(fitted) { marks } else { &[] };
    nests.clear();
    let mut kept = ops.len();
    for event in events(ops, marks) {
        match event {
            Event::Mark(_, Mark::Open { fit, x, y, .. }) => {
                let outer = nests.last().copied().unwrap_or(Placed::KEEP);
                nests.push(fit.map_or(outer, |fit| outer.nested(&fit, x, y)));
            }
            Event::Mark(_, Mark::Close { .. }) => {
                nests.pop();
            }
            Event::Op(i, op) => {
                let area = op_area(op, atlas, asis);
                if !op.method.is_implemented() || area.is_empty() {
                    continue;
                }
                let area = nests.last().map_or(area, |placed| placed.area(area));
                let a = area.intersect(canvas);
                if !a.is_empty() {
                    spent += (a.x1 - a.x0) as u64 * (a.y1 - a.y0) as u64;
                }
                if spent > limit {
                    kept = i;
                    break;
                }
            }
        }
    }
    let dropped = ops.len() - kept;
    ops.truncate(kept);
    dropped
}

#[cfg(test)]
thread_local! {
    /// テストの数え口: この糸で入れ子の大きさを掛けた回数。
    static WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
#[path = "plan_cap_tests.rs"]
mod tests;
