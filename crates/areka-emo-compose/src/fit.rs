//! 描く大きさと反転。元の大きさの絵を広げ・縮めて裏返す決まり。

use std::collections::HashMap;

use areka_emo_atlas::{AtlasTable, ElementId};
use areka_parsers::shell::ElementOptions;
use bevy_ecs::prelude::Resource;

use crate::look::Affine;
use crate::nesting::ElementKind;
use crate::plan::surface_and_binding;
use crate::world::EmoWorld;

/// 元の大きさの絵を、描く大きさへ広げ・縮めて裏返す決まり。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fit {
    /// 元の大きさ（どちらの辺も 0 でない）。
    pub from: (u32, u32),
    /// 描く大きさ。
    pub to: (u32, u32),
    /// （左右, 上下）に裏返すか。
    pub flip: (bool, bool),
}

impl Fit {
    /// 元の座標の矩形 [左, 上, 右, 下] を、描く座標へ外向きに丸めて写す。
    pub(crate) fn map_rect(&self, [left, top, right, bottom]: [i64; 4]) -> [i64; 4] {
        // 飽和した端（`i64` の両端）が来るので `i128` で掛ける。
        let axis = |low: i64, high: i64, from: u32, to: u32, flip: bool| {
            let (from, to) = (i128::from(from), i128::from(to));
            let low = (i128::from(low) * to).div_euclid(from);
            let high = -(-i128::from(high) * to).div_euclid(from);
            let (low, high) = if flip {
                (to - high, to - low)
            } else {
                (low, high)
            };
            [low, high].map(|v| v.clamp(i64::MIN.into(), i64::MAX.into()) as i64)
        };
        let [left, right] = axis(left, right, self.from.0, self.to.0, self.flip.0);
        let [top, bottom] = axis(top, bottom, self.from.1, self.to.1, self.flip.1);
        [left, top, right, bottom]
    }

    /// 元の座標の点を、描く座標の近い整数へ写す（真ん中は大きい方へ丸めてから裏返す）。
    pub(crate) fn map_point(&self, (x, y): (i64, i64)) -> (i64, i64) {
        let axis = |v: i64, from: u32, to: u32, flip: bool| {
            let (from, to) = (i128::from(from), i128::from(to));
            let v = (2 * i128::from(v) * to + from).div_euclid(2 * from);
            let v = if flip { to - v } else { v };
            v.clamp(i64::MIN.into(), i64::MAX.into()) as i64
        };
        (
            axis(x, self.from.0, self.to.0, self.flip.0),
            axis(y, self.from.1, self.to.1, self.flip.1),
        )
    }

    /// 軸ごと（x, y）の（割合, ずれ）。元の座標 `p` は `割合 * p + ずれ` へ写る。
    pub(crate) fn axes(&self) -> [(f64, f64); 2] {
        let axis = |from: u32, to: u32, flip: bool| {
            let (scale, to) = (f64::from(to) / f64::from(from), f64::from(to));
            if flip { (-scale, to) } else { (scale, 0.0) }
        };
        [
            axis(self.from.0, self.to.0, self.flip.0),
            axis(self.from.1, self.to.1, self.flip.1),
        ]
    }

    /// 大きさ `from` の絵に `--scaling` を効かせた決まり。大きさも向きも変わらないか、辺が 0 なら `None`。
    pub(crate) fn of(options: &ElementOptions, from: (u32, u32)) -> Option<Self> {
        let (to, flip) = options.scaled_size(from)?;
        (to != from || flip != (false, false)).then_some(Self { from, to, flip })
    }

    /// 元の座標を描く座標へ写す行列。裏返しても描く範囲は `(0,0)`〜`to` のまま。
    pub fn matrix(&self) -> Affine {
        let [(m11, dx), (m22, dy)] = self.axes();
        Affine {
            m11: m11 as f32,
            m12: 0.0,
            m21: 0.0,
            m22: m22 as f32,
            dx: dx as f32,
            dy: dy as f32,
        }
    }

    /// どちらかの軸が縮むか。
    pub fn shrinks(&self) -> bool {
        self.to.0 < self.from.0 || self.to.1 < self.from.1
    }
}

/// (面の番号, element の並びの添字) → 描く大きさと反転の表。大きさも向きも変わらない行は載せない。
#[derive(Debug, Default, Resource)]
pub(crate) struct ElementFits(pub(crate) HashMap<(u32, usize), Fit>);

impl ElementFits {
    /// 画像と動く絵の行の分（入れ子の面の行は、外形の表を作る走査が子の外形から求める）。
    pub(crate) fn of_pictures(world: &EmoWorld, atlas: &AtlasTable) -> Self {
        let mut fits = HashMap::new();
        for surface in world.surface_ids() {
            let Some((master, binding)) = surface_and_binding(world, surface) else {
                continue;
            };
            for (row, (element, bound)) in master.elements.iter().zip(&binding.0).enumerate() {
                let fit = picture_size(world, atlas, element.kind, *bound)
                    .and_then(|from| Fit::of(&element.options, from));
                fits.extend(fit.map(|fit| ((surface, row), fit)));
            }
        }
        Self(fits)
    }
}

/// 画像と動く絵の行の元の大きさ（動く絵は全部のコマに共通）。入れ子の面・未束縛の画像・子の定義が無い
/// 動く絵は `None`。
fn picture_size(
    world: &EmoWorld,
    atlas: &AtlasTable,
    kind: ElementKind,
    bound: Option<ElementId>,
) -> Option<(u32, u32)> {
    match kind {
        ElementKind::Film(film) => world.film_sheet(film).map(|sheet| sheet.original),
        _ => bound.map(|id| {
            let original = atlas.entry(id).original;
            (original.w, original.h)
        }),
    }
}

/// 面 `surface` の `row` 番目の画像か動く絵の行の、描く大きさ（元の大きさの分からない行は `None`）。
pub(crate) fn drawn_size(
    world: &EmoWorld,
    atlas: &AtlasTable,
    (surface, row): (u32, usize),
    kind: ElementKind,
    bound: Option<ElementId>,
) -> Option<(u32, u32)> {
    match world.element_fit(surface, row) {
        Some(fit) => Some(fit.to),
        None => picture_size(world, atlas, kind, bound),
    }
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "plan_fit_tests.rs"]
mod plan_tests;
