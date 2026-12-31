//! 描いている対象ごとの、値を当てる前の大きさと切り抜き。

use areka_emo_atlas::{AtlasTable, ElementId};

use super::{LookScratch, at, original_of, sides, size_of};
use crate::draw_plan::{DrawPlan, PlanItem};
use crate::origin::{OriginId, OriginKind, PicturePath};
use crate::outline_walk::merge;

/// 計画が描いている対象 1 つの、値を当てる前の事実。
#[derive(Clone, Debug, PartialEq)]
pub struct PictureFacts {
    /// 対象。
    pub path: PicturePath,
    /// 対象の範囲の大きさ（[`DrawPlan::size_of`] と同じ）。
    pub size: (u32, u32),
    /// 切り抜きを数える座標の大きさ（画像は切り抜く前の絵、入れ子を置いた element は拡大する前の外形）。
    pub source: (u32, u32),
    /// `source` の座標で、今見せている物を全部含む矩形（左・上・右・下）。この矩形で切っても絵は変わらない。
    ///
    /// 画像は静的な切り抜き。ほかは全体に、外形からはみ出して描いている絵を足した矩形（外形の外を描かない
    /// `replace` の入れ子は外形だけ）なので、負にも `source` より大きくもなる。
    pub shown: [i64; 4],
}

impl DrawPlan {
    /// 描いている対象の全部の事実（[`DrawPlan::pictures`] と同じ並び）。
    pub fn picture_facts(&self, atlas: &AtlasTable) -> Vec<PictureFacts> {
        let mut scratch = LookScratch::default();
        scratch.measure(self, atlas);
        let answer = |(i, target): (usize, &super::Target)| {
            let (range, drawn) = (target.range?, target.drawn?);
            let id = OriginId(i as u32);
            let size = size_of(range);
            let own = target
                .item
                .filter(|_| matches!(self.origins[at(id)].kind, OriginKind::Element { .. }))
                .map(|item| &self.items[item]);
            let (source, shown) = match own {
                Some(&PlanItem::Image { element, .. }) => {
                    let (picture, (left, top)) = original_of(atlas, element);
                    let original = |id: ElementId| {
                        let original = atlas.entry(id).original;
                        (original.w, original.h)
                    };
                    let corner = (left.into(), top.into());
                    (original(picture), sides(corner, original(element)))
                }
                _ => {
                    let source = target.fit.map_or(size, |fit| fit.from);
                    let mut shown = Some(sides((0, 0), source));
                    let bounded = matches!(own, Some(PlanItem::GroupBegin { range: Some(_), .. }));
                    if !bounded {
                        let [x, y, ..] = range;
                        merge(
                            &mut shown,
                            Some(drawn),
                            x.saturating_neg(),
                            y.saturating_neg(),
                        );
                    }
                    (source, shown?)
                }
            };
            Some(PictureFacts {
                path: self.path_of(id),
                size,
                source,
                shown,
            })
        };
        let targets = scratch.targets.iter().enumerate();
        targets.filter_map(answer).collect()
    }
}

#[cfg(test)]
#[path = "picture_facts_tests.rs"]
mod tests;
