//! 後から当てる値を計画に当てて、同じ型の計画を作る。対象の範囲の大きさもここで答える。
//!
//! 座標は根の原点から数える（まとめの大きさの直しを掛ける前・出どころの表の `at` と同じ）。手間は、出どころと
//! 項の数・対象の道筋の長さの和に比例する。

use std::collections::HashMap;

use areka_emo_atlas::{AtlasTable, ElementId};

use crate::draw_plan::{DrawPlan, IRect, Mix, PlanItem};
use crate::fit::Fit;
use crate::look::{Affine, Crop, LookIssue, Looks, NoPicture};
use crate::normalized::Transform;
use crate::origin::{OriginId, OriginKind, PathStep, PicturePath};
use crate::outline_walk::{Sides, merge};

/// 出どころ 1 つの、今の計画での様子（`DrawPlan::origins` と同じ並び）。
#[derive(Debug, Clone, Copy, Default)]
struct Target {
    /// 道筋の上の置いた側（差し込んだ側のアニメーションは飛ばす）。
    owner: OriginId,
    /// 自分と下の出どころの、一番外側の項の数。
    runs: i64,
    /// 自分の絵かまとめの項（`asis` の入れ子は、置いた面の中身のまとめ）。
    item: Option<usize>,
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
    /// 項の座標の切り抜き。
    crop: Option<Crop>,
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
/// 当てるのは、項が 1 つ（絵 1 枚か、全体を包むまとめ）の element の値。切り抜いた絵は、原寸の絵 1 枚を中に
/// 置くまとめになる。項が並ぶ element・平らに並んだ入れ子の切り抜き・アニメーションのまとまり・サーフェス全体は、
/// まだ項を変えない。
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
    scratch.attach(plan, atlas, looks, issues);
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
        let shown = scratch.put_on(items, i, plan, atlas, issues);
        if !shown && matches!(item, PlanItem::GroupBegin { .. }) {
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
        for (i, (item, &origin)) in plan.items.iter().zip(&plan.item_origins).enumerate() {
            let sheet = matches!(item, PlanItem::GroupBegin { .. });
            let placed = matches!(plan.origins[at(origin)].kind, OriginKind::Surface { .. });
            if sheet || matches!(item, PlanItem::Image { .. }) {
                let owner = if sheet && placed {
                    origin.parent(&plan.origins)
                } else {
                    origin
                };
                targets[at(owner)].item.get_or_insert(i);
            }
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
    fn attach(
        &mut self,
        plan: &DrawPlan,
        atlas: &AtlasTable,
        looks: &Looks,
        issues: &mut Vec<LookIssue>,
    ) {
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
            if look.is_identity() || !lone {
                continue;
            }
            if let Some(crop) = look.crop {
                let Some(item) = target.item else {
                    continue;
                };
                look.crop = Some(item_crop(&plan.items[item], crop, atlas));
            }
            let turn = look.matrix(size_of(range));
            if turn == Err(NoPicture::Collapsed) {
                issues.push(LookIssue::Collapsed { path: path.clone() });
            }
            target.put = Some(Put {
                turn: turn.ok(),
                opacity: look.opacity,
                crop: look.crop,
            });
        }
        for (i, origin) in plan.origins.iter().enumerate() {
            let above = origin.parent.and_then(|p| self.targets[at(p)].nearest);
            let target = &mut self.targets[i];
            target.nearest = target.put.map(|_| OriginId(i as u32)).or(above);
        }
    }

    /// `i` 番目の項に、その項 1 つで描かれる対象の値を内側から順に載せて `items` へ足す。項を出さないなら `false`。
    fn put_on(
        &mut self,
        items: &mut Vec<PlanItem>,
        i: usize,
        plan: &DrawPlan,
        atlas: &AtlasTable,
        issues: &mut Vec<LookIssue>,
    ) -> bool {
        let mut item = plan.items[i].clone();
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
        }) = &mut item
        else {
            items.push(item);
            return true;
        };
        let (x, y) = self.places[i];
        let (mut turn, mut crop) = (Some(Affine::IDENTITY), None);
        let mut next = self.targets[at(plan.item_origins[i])].nearest;
        // 載せ終えた対象に着いたら、その上も同じ項に載せ終えている（まとめの中の項は、まとめの項より後に来る）。
        while let Some(id) = next
            && let Some(put) = self.targets[at(id)].put.take()
        {
            *opacity *= put.opacity;
            // 切り抜きを持てるのは、この項を直に持つ対象 1 つだけ。
            crop = crop.or(put.crop);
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
            None => (*opacity, crop) = (0.0, None),
        }
        match crop {
            Some(crop) => push_cropped(items, item, crop, atlas),
            None => items.push(item),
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

/// 絵 `element` の切り抜く前の絵と、その中での `element` の左上。
fn original_of(atlas: &AtlasTable, element: ElementId) -> (ElementId, (u32, u32)) {
    atlas.unclipped(element).unwrap_or((element, (0, 0)))
}

/// 元画像の座標（まとめなら中の座標）の矩形 `crop` を画像の範囲で切り、項 `item` の座標へ直す。
///
/// 範囲を持たないまとめは、外形からはみ出した中の絵も描くので、矩形を外形で切らない。
fn item_crop(item: &PlanItem, crop: Crop, atlas: &AtlasTable) -> Crop {
    let ((w, h), (left, top)) = match *item {
        PlanItem::Image { element, .. } => {
            let (picture, corner) = original_of(atlas, element);
            let original = atlas.entry(picture).original;
            ((original.w, original.h), corner)
        }
        PlanItem::GroupBegin {
            fit,
            range: Some(range),
            ..
        } => (fit.map_or((range.w, range.h), |fit| fit.from), (0, 0)),
        _ => return crop,
    };
    let axis = |v: f32, size: u32, corner: u32| v.clamp(0.0, size as f32) - corner as f32;
    Crop {
        left: axis(crop.left, w, left),
        top: axis(crop.top, h, top),
        right: axis(crop.right, w, left),
        bottom: axis(crop.bottom, h, top),
    }
}

/// 項 `item` を `crop` で切り抜いて `items` へ足す。まとめはそのまま切り抜き、絵は切り抜く前の絵 1 枚を中に置く
/// まとめにする。
fn push_cropped(items: &mut Vec<PlanItem>, item: PlanItem, crop: Crop, atlas: &AtlasTable) {
    let (PlanItem::Image {
        fit,
        transform,
        opacity,
        mix,
        range,
        ..
    }
    | PlanItem::GroupBegin {
        fit,
        transform,
        opacity,
        mix,
        range,
        ..
    }) = item
    else {
        items.push(item);
        return;
    };
    let range = range.map(|IRect { x, y, .. }| {
        let outer = [
            crop.left.floor(),
            crop.top.floor(),
            crop.right.ceil(),
            crop.bottom.ceil(),
        ]
        .map(|v| v as i64);
        let sides = fit.map_or(outer, |fit| fit.map_rect(outer));
        let (w, h) = size_of(sides);
        let (x, y) = (x.saturating_add(sides[0]), y.saturating_add(sides[1]));
        IRect { x, y, w, h }
    });
    items.push(PlanItem::GroupBegin {
        fit,
        transform,
        opacity,
        mix,
        range,
        crop: Some(crop),
    });
    if let PlanItem::Image { element, .. } = item {
        let (element, (left, top)) = original_of(atlas, element);
        items.push(PlanItem::Image {
            element,
            fit: None,
            transform: Transform::translate(-i64::from(left), -i64::from(top)),
            opacity: 1.0,
            mix: Mix::SOURCE_OVER,
            range: None,
        });
        items.push(PlanItem::GroupEnd);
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
