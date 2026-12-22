//! 子から持ち込む当たりの形を、入れ子の面の絵と同じにずらし・広げ・裏返す計算。

use areka_parsers::shell::{CollisionBounds, CollisionRegion, CollisionShape};

use crate::fit::Fit;

/// 広げ・縮めて裏返した入れ子の `region` に添える写し。領域の画像を欄の x・y に置いた座標 `p` は、
/// 軸ごとに `scale * p + offset` へ写る（`scale` が負の軸は裏返し）。段を重ねても丸めない。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegionMap {
    /// 縦横の割合（x, y）。
    pub scale: (f64, f64),
    /// ずれ（x, y）。
    pub offset: (f64, f64),
}

impl RegionMap {
    const KEEP: RegionMap = RegionMap {
        scale: (1.0, 1.0),
        offset: (0.0, 0.0),
    };

    /// この写しの後に、大きさと反転 `fit` と、ずれ (dx, dy) を掛けた写し。
    fn then(self, fit: Option<Fit>, (dx, dy): (i64, i64)) -> RegionMap {
        let [x, y] = fit.map_or([(1.0, 0.0); 2], |fit| fit.axes());
        RegionMap {
            scale: (x.0 * self.scale.0, y.0 * self.scale.1),
            offset: (
                x.0 * self.offset.0 + x.1 + dx as f64,
                y.0 * self.offset.1 + y.1 + dy as f64,
            ),
        }
    }
}

/// 子の列の形 `shape`（写しが在れば `map`）を、大きさと反転 `fit` で写してから `offset` だけ飽和の足し算で
/// ずらす。点は近い整数へ丸める。広げ・縮めた円は楕円になる。写しの付く `region` は欄を変えずに写しへ掛ける。
pub(crate) fn placed(
    shape: CollisionShape,
    map: Option<RegionMap>,
    fit: Option<Fit>,
    offset: (i64, i64),
) -> (CollisionShape, Option<RegionMap>) {
    let point = |p: (i64, i64)| {
        let (x, y) = fit.map_or(p, |fit| fit.map_point(p));
        (x.saturating_add(offset.0), y.saturating_add(offset.1))
    };
    let flip = fit.map_or((false, false), |fit| fit.flip);
    let bounds = |b: CollisionBounds| {
        let (mut left, mut top) = point((b.left, b.top));
        let (mut right, mut bottom) = point((b.right, b.bottom));
        if flip.0 {
            std::mem::swap(&mut left, &mut right);
        }
        if flip.1 {
            std::mem::swap(&mut top, &mut bottom);
        }
        CollisionBounds {
            left,
            top,
            right,
            bottom,
        }
    };
    let shape = match shape {
        CollisionShape::Rect(b) => CollisionShape::Rect(bounds(b)),
        CollisionShape::Ellipse(b) => CollisionShape::Ellipse(bounds(b)),
        CollisionShape::Circle { x, y, radius } if fit.is_some_and(|fit| fit.to != fit.from) => {
            CollisionShape::Ellipse(bounds(CollisionBounds {
                left: x.saturating_sub(radius),
                top: y.saturating_sub(radius),
                right: x.saturating_add(radius),
                bottom: y.saturating_add(radius),
            }))
        }
        CollisionShape::Circle { x, y, radius } => {
            let (x, y) = point((x, y));
            CollisionShape::Circle { x, y, radius }
        }
        CollisionShape::Polygon(points) => {
            CollisionShape::Polygon(points.into_iter().map(point).collect())
        }
        CollisionShape::Region(r) if fit.is_some() || map.is_some() => {
            let map = map.unwrap_or(RegionMap::KEEP).then(fit, offset);
            return (CollisionShape::Region(r), Some(map));
        }
        CollisionShape::Region(r) => {
            let (x, y) = point((r.x, r.y));
            CollisionShape::Region(CollisionRegion { x, y, ..r })
        }
    };
    (shape, None)
}

#[cfg(test)]
#[path = "hit_map_tests.rs"]
mod tests;
