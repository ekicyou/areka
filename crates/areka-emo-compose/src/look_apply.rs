//! 後から当てる値を計画に当てて、同じ型の計画を作る。対象の範囲の大きさもここで答える。
//!
//! 座標は根の原点から数える（まとめの大きさの直しを掛ける前・出どころの表の `at` と同じ）。手間は、出どころと
//! 項の数・対象の道筋の長さの和に比例する。

use std::collections::HashMap;

use areka_emo_atlas::AtlasTable;

use crate::draw_plan::{DrawPlan, PlanItem};
use crate::fit::Fit;
use crate::look::{Affine, LookIssue, Looks, NoPicture};
use crate::origin::{OriginId, OriginKind, PathStep, PicturePath};
use crate::outline_walk::{Sides, merge};

/// 出どころ 1 つの、今の計画での様子（`DrawPlan::origins` と同じ並び）。
#[derive(Debug, Clone, Copy, Default)]
struct Target {
    /// 道筋の上の置いた側（差し込んだ側のアニメーションは飛ばす）。
    owner: OriginId,
    /// 自分と下の出どころの、一番外側の項の数。
    runs: i64,
    /// 自分のまとめが持つ大きさの直し。
    fit: Option<Fit>,
    /// 自分と下の出どころが描いている絵を囲む矩形。
    drawn: Option<Sides>,
    /// 対象としての範囲（描いていなければ `None`）。
    range: Option<Sides>,
    /// まだ項に載せていない値。
    put: Option<Put>,
    /// 値を持つ、自分か一番近い親。
    nearest: Option<OriginId>,
}

/// 対象 1 つに当てる値。
#[derive(Debug, Clone, Copy)]
struct Put {
    /// 範囲の左上からの座標の変形（範囲が空の絵は `None`）。
    turn: Option<Affine>,
    opacity: f32,
}

/// [`apply_looks`] の作業の入れ物（空にして使い回す）。
#[derive(Debug, Default)]
pub struct LookScratch {
    targets: Vec<Target>,
    /// 項ごとの左上（`DrawPlan::items` と同じ並び）。
    places: Vec<(i64, i64)>,
    /// 開いているまとめの左上と出どころ。
    groups: Vec<((i64, i64), OriginId)>,
    /// （置いた側, 道筋の段）→ 出どころ。
    index: HashMap<(OriginId, PathStep), OriginId>,
}

/// `plan` に `looks` を当てた計画を `out` へ書く（容量は使い回す）。記録は出さず、`issues` に足す。
///
/// `plan` は合成の計画（変形も切り抜きも持たない）。`out` の面・土台の面・外形は `plan` と同じで、出どころの
/// 2 列は空にする。描いていない対象の値は何も変えない。
///
/// 当てるのは、項が 1 つ（絵 1 枚か、全体を包むまとめ）の element の変形と透過度。切り抜きを持つ値・項が並ぶ
/// element・アニメーションのまとまり・サーフェス全体は、まだ項を変えない。
pub fn apply_looks(
    plan: &DrawPlan,
    atlas: &AtlasTable,
    looks: &Looks,
    out: &mut DrawPlan,
    scratch: &mut LookScratch,
    issues: &mut Vec<LookIssue>,
) {
    let DrawPlan {
        surface_id,
        base_surface,
        extent,
        items,
        origins,
        item_origins,
    } = out;
    (*surface_id, *base_surface, *extent) = (plan.surface_id, plan.base_surface, plan.extent);
    items.clear();
    origins.clear();
    item_origins.clear();
    if looks.is_empty() {
        items.extend_from_slice(&plan.items);
        return;
    }

    scratch.measure(plan, atlas);
    scratch.attach(plan, looks, issues);
    // 出さないまとめの中で、まだ閉じていないまとめの数。
    let mut hidden = 0usize;
    for (i, item) in plan.items.iter().enumerate() {
        if hidden > 0 {
            match item {
                PlanItem::GroupBegin { .. } => hidden += 1,
                PlanItem::GroupEnd => hidden -= 1,
                PlanItem::Image { .. } | PlanItem::Fill { .. } => {}
            }
            continue;
        }
        let mut item = item.clone();
        if scratch.put_on(&mut item, i, plan, issues) {
            items.push(item);
        } else if matches!(item, PlanItem::GroupBegin { .. }) {
            hidden = 1;
        }
    }
}

impl LookScratch {
    /// 出どころごとの範囲と項の数、項ごとの左上、道筋の索引を求める。
    fn measure(&mut self, plan: &DrawPlan, atlas: &AtlasTable) {
        let Self {
            targets,
            places,
            groups,
            index,
        } = self;
        targets.clear();
        targets.resize(plan.origins.len(), Target::default());
        index.clear();
        for (i, origin) in plan.origins.iter().enumerate() {
            let (Some(parent), Some(step)) = (origin.parent, origin.step()) else {
                continue;
            };
            let animation = |kind| matches!(kind, OriginKind::Animation { .. });
            let inserted = animation(origin.kind) && animation(plan.origins[at(parent)].kind);
            let owner = if inserted {
                targets[at(parent)].owner
            } else {
                parent
            };
            targets[i].owner = owner;
            index.insert((owner, step), OriginId(i as u32));
        }

        places.clear();
        groups.clear();
        for (item, &origin) in plan.items.iter().zip(&plan.item_origins) {
            let group = groups.last().copied();
            let target = &mut targets[at(origin)];
            let place = match *item {
                PlanItem::GroupEnd => {
                    groups.pop();
                    places.push((0, 0));
                    continue;
                }
                PlanItem::Image {
                    element,
                    fit,
                    transform,
                    ..
                } => {
                    let original = atlas.entry(element).original;
                    let size = fit.map_or((original.w, original.h), |fit| fit.to);
                    let place = shifted(transform.offset(), group);
                    let sides = sides(place, size);
                    merge(&mut target.drawn, Some(sides), 0, 0);
                    target.range = Some(sides);
                    place
                }
                PlanItem::Fill { rect } => {
                    let place = shifted((rect.x, rect.y), group);
                    merge(
                        &mut target.drawn,
                        Some(sides(place, (rect.w, rect.h))),
                        0,
                        0,
                    );
                    place
                }
                PlanItem::GroupBegin { fit, transform, .. } => {
                    let place = shifted(transform.offset(), group);
                    target.fit = fit;
                    groups.push((place, origin));
                    place
                }
            };
            places.push(place);
            // まとめの出どころは、いつも中の項の出どころの親か自分。中の項を引けば、一番外側の項だけが残る。
            targets[at(origin)].runs += 1;
            if let Some((_, group)) = group {
                targets[at(group)].runs -= 1;
            }
        }

        // 置いた側は必ず先に積まれるので、後ろから足せば下の出どころが全部そろっている。
        for (i, origin) in plan.origins.iter().enumerate().rev() {
            let target = targets[i];
            let Some(drawn) = target.drawn else {
                continue;
            };
            let range = match (origin.kind, target.range, target.fit) {
                (OriginKind::Surface { at, size, .. }, ..) => Some(sides(at, size)),
                (OriginKind::Animation { .. }, ..) => Some(drawn),
                (OriginKind::Element { .. }, Some([x, y, ..]), Some(fit)) => {
                    Some(sides((x, y), fit.to))
                }
                (OriginKind::Element { .. }, range, _) => range,
            };
            targets[i].range = range;
            let Some(parent) = origin.parent else {
                continue;
            };
            let parent = &mut targets[at(parent)];
            parent.runs += target.runs;
            match (target.range, target.fit) {
                (Some([x, y, ..]), Some(fit)) => {
                    let mut inner = None;
                    merge(
                        &mut inner,
                        Some(drawn),
                        x.saturating_neg(),
                        y.saturating_neg(),
                    );
                    merge(&mut parent.drawn, inner.map(|r| fit.map_rect(r)), x, y);
                }
                _ => merge(&mut parent.drawn, Some(drawn), 0, 0),
            }
            if matches!(origin.kind, OriginKind::Surface { .. }) {
                parent.range = range;
            }
        }
    }

    /// 道筋 `path` の指す出どころ（描いていない物も答える）。
    fn find(&self, plan: &DrawPlan, path: &PicturePath) -> Option<OriginId> {
        if path.root != plan.surface_id || self.targets.is_empty() {
            return None;
        }
        let mut steps = path.steps.iter();
        steps.try_fold(OriginId::default(), |owner, &step| {
            self.index.get(&(owner, step)).copied()
        })
    }

    /// 描いている対象の値を、当てる形にして出どころに付ける。
    fn attach(&mut self, plan: &DrawPlan, looks: &Looks, issues: &mut Vec<LookIssue>) {
        for (path, look) in looks {
            let Some(id) = self.find(plan, path) else {
                continue;
            };
            let target = &mut self.targets[at(id)];
            let Some(range) = target.range else {
                continue;
            };
            let (mut look, dropped) = look.finite();
            issues.extend(dropped.into_iter().map(|field| LookIssue::NotFinite {
                path: path.clone(),
                field,
            }));
            look.opacity = look.opacity.clamp(0.0, 1.0);
            let kind = plan.origins[at(id)].kind;
            let lone = target.runs == 1 && matches!(kind, OriginKind::Element { .. });
            if look.is_identity() || look.crop.is_some() || !lone {
                continue;
            }
            let turn = look.matrix(size_of(range));
            if turn == Err(NoPicture::Collapsed) {
                issues.push(LookIssue::Collapsed { path: path.clone() });
            }
            target.put = Some(Put {
                turn: turn.ok(),
                opacity: look.opacity,
            });
        }
        for (i, origin) in plan.origins.iter().enumerate() {
            let above = origin.parent.and_then(|p| self.targets[at(p)].nearest);
            let target = &mut self.targets[i];
            target.nearest = target.put.map(|_| OriginId(i as u32)).or(above);
        }
    }

    /// `i` 番目の項 `item` に、その項 1 つで描かれる対象の値を内側から順に載せる。項を出さないなら `false`。
    fn put_on(
        &mut self,
        item: &mut PlanItem,
        i: usize,
        plan: &DrawPlan,
        issues: &mut Vec<LookIssue>,
    ) -> bool {
        let (PlanItem::Image {
            transform,
            opacity,
            range,
            ..
        }
        | PlanItem::GroupBegin {
            transform,
            opacity,
            range,
            ..
        }) = item
        else {
            return true;
        };
        let (x, y) = self.places[i];
        let mut turn = Some(Affine::IDENTITY);
        let mut next = self.targets[at(plan.item_origins[i])].nearest;
        // 載せ終えた対象に着いたら、その上も同じ項に載せ終えている（まとめの中の項は、まとめの項より後に来る）。
        while let Some(id) = next
            && let Some(put) = self.targets[at(id)].put.take()
        {
            *opacity *= put.opacity;
            if let (Some(inner), Some(outer)) = (turn, put.turn) {
                let [left, top, ..] = self.targets[at(id)].range.unwrap_or_default();
                let from = (x.saturating_sub(left), y.saturating_sub(top));
                turn = inner.then(&outer, from);
                if turn.is_none() {
                    let path = plan.path_of(id);
                    issues.push(LookIssue::Collapsed { path });
                }
            } else {
                turn = None;
            }
            let parent = plan.origins[at(id)].parent;
            next = parent.and_then(|p| self.targets[at(p)].nearest);
        }
        match turn {
            Some(turn) => transform.turn = (turn != Affine::IDENTITY).then_some(turn),
            None if range.is_some() => return false,
            None => *opacity = 0.0,
        }
        true
    }
}

impl DrawPlan {
    /// 対象の範囲の大きさ。今描いていなければ `None`。
    ///
    /// element は静的な値を掛けた後の矩形、サーフェスは外形、アニメーションは今描いている絵を囲む矩形。
    pub fn size_of(&self, atlas: &AtlasTable, path: &PicturePath) -> Option<(u32, u32)> {
        let mut scratch = LookScratch::default();
        scratch.measure(self, atlas);
        let id = scratch.find(self, path)?;
        scratch.targets[at(id)].range.map(size_of)
    }
}

fn at(id: OriginId) -> usize {
    id.0 as usize
}

fn shifted((x, y): (i64, i64), group: Option<((i64, i64), OriginId)>) -> (i64, i64) {
    let ((left, top), _) = group.unwrap_or_default();
    (left.saturating_add(x), top.saturating_add(y))
}

fn sides((x, y): (i64, i64), (w, h): (u32, u32)) -> Sides {
    let (right, bottom) = (x.saturating_add(w.into()), y.saturating_add(h.into()));
    [x, y, right, bottom]
}

fn size_of([left, top, right, bottom]: Sides) -> (u32, u32) {
    let side = |low: i64, high: i64| u32::try_from(high.saturating_sub(low)).unwrap_or(u32::MAX);
    (side(left, right), side(top, bottom))
}

#[cfg(test)]
#[path = "look_apply_tests.rs"]
mod tests;
