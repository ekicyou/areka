//! 後から当てる値を計画に当てて、同じ型の計画を作る。対象の範囲の大きさもここで答える。
//!
//! 座標は根の原点から数える（まとめの大きさの直しを掛ける前・出どころの表の `at` と同じ）。手間も、
//! 答えの項の数も、出どころと項の数・対象の道筋の長さの和に比例する。
//!
//! 値の載せ方は対象で決まる（`How`）。項が 1 つの element は項そのものに、項が並ぶ element・サーフェス全体・
//! 薄いか切り抜いたまとまりは、続けて並ぶ項を挟む 1 枚の「包み」（`SOURCE_OVER` のまとめ）に載せる。変形だけの
//! まとまりは、普通の重ねの続きだけを包み、ほかの重ね方の項には 1 つずつ同じ行列を掛けて元の層に残す。
//! 変形だけの親子が続きの全部を共にするときは、行列を掛け合わせて 1 枚の包みにする。

use std::collections::HashMap;

use areka_emo_atlas::{AtlasTable, ElementId};

use crate::draw_plan::{DrawPlan, IRect, Mix, PlanItem};
use crate::fit::Fit;
use crate::look::{Affine, Crop, LookIssue, Looks, NoPicture};
use crate::normalized::Transform;
use crate::origin::{OriginId, OriginKind, PathStep, PicturePath};
use crate::outline_walk::{Sides, merge};

#[path = "picture_facts.rs"]
mod picture_facts;
pub use picture_facts::PictureFacts;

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
    /// 当てる値。
    put: Option<Put>,
    /// 値を持つ、自分か一番近い親。
    nearest: Option<OriginId>,
    /// 値を持つ、一番近い親（自分は除く）。
    above: Option<OriginId>,
    /// 値を持つ対象の、自分から根までの数（自分が値を持たなければ、一番近い親の物）。
    depth: u32,
    /// 自分から根へ見て初めの、[`How::Split`] でない対象の `depth`（無ければ 0）。
    solid: u32,
    /// 続いて並ぶ親まで掛け合わせた変形の覚え（[`How::Split`] だけ）。
    direct: Option<Direct>,
    /// つぶれたことを返したか。
    collapsed: bool,
}

/// 対象 1 つに当てる値。
#[derive(Debug, Clone, Copy)]
struct Put {
    how: How,
    /// 範囲の左上からの座標の変形（範囲が空の絵は `None`）。
    turn: Option<Affine>,
    opacity: f32,
    /// 項の座標の切り抜き（項を直に持たない対象は、範囲の左上からの座標）。
    crop: Option<Crop>,
}

/// 値の載せ方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// ただ 1 つの項（か、その項の一番外の包み）。
    Item,
    /// 続けて並ぶ項を全部挟む包み。
    Sheet,
    /// 普通の重ねの続きを挟む包みと、ほかの重ね方の項の 1 つずつ。
    Split,
}

/// 続いて並ぶ [`How::Split`] の親まで掛け合わせた、範囲の左上からの座標の変形と、その上の対象。
type Direct = (Option<Affine>, Option<OriginId>);

/// 項と、同じ層で前と後に並ぶ項とが、どの対象の包みまでを共にするか（対象の `depth` で数え、0 は包みの外）。
#[derive(Debug, Clone, Copy, Default)]
struct Joint {
    before: u32,
    after: u32,
    /// 後に並ぶ項のうち、自分より外の対象までしか次の項と共にしない、初めの物（`after` が 0 なら使わない）。
    looser: usize,
}

/// 層（根か、計画のまとめか、包み）。
#[derive(Debug, Clone, Copy)]
struct Layer {
    /// 包みなら、その対象。
    sheet: Option<OriginId>,
    /// 開きの項の位置。
    start: usize,
    /// 閉じるときに、中身ごと取り除く。
    dropped: bool,
    /// 層の左上。
    corner: (i64, i64),
    /// 計画のまとめ（か根）の左上。計画の項の位置はここから数えてある。
    plan_corner: (i64, i64),
    /// 計画のまとめに載せ終えた対象の、一番内側の `depth`。
    done: u32,
}

/// これから開く包み（`sheet` が `None` なら計画の項）に載せる値。
#[derive(Debug, Clone, Copy)]
struct Held {
    sheet: Option<OriginId>,
    corner: (i64, i64),
    turn: Option<Affine>,
    opacity: f32,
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
    /// 項ごとの、前後の項との続き方（`DrawPlan::items` と同じ並び）。
    joints: Vec<Joint>,
    /// 後ろからたどるときの、層ごとの 1 つ後の項。
    later: Vec<Option<usize>>,
    /// 書き出しで開いている層（外側が先）。
    layers: Vec<Layer>,
    /// 今の項と、その項の手前で開く包み（内側が先）。
    held: Vec<Held>,
    /// 行列をまだ覚えていない [`How::Split`] の並び。
    climb: Vec<OriginId>,
}

/// `plan` に `looks` を当てた計画を `out` へ書く（容量は使い回す）。記録は出さず、`issues` に足す。
///
/// `plan` は合成の計画（変形も切り抜きも持たない）。`out` の面・土台の面・外形は `plan` と同じで、出どころの
/// 2 列は空にする。描いていない対象の値は何も変えない。絵の上下の順も変えない。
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
    scratch.join(plan);
    scratch.layers.clear();
    scratch.layers.push(Layer {
        sheet: None,
        start: 0,
        dropped: false,
        corner: (0, 0),
        plan_corner: (0, 0),
        done: 0,
    });
    for (i, item) in plan.items.iter().enumerate() {
        if matches!(item, PlanItem::GroupEnd) {
            while scratch.close(items) {}
        } else {
            scratch.place(items, i, plan, atlas, issues);
        }
    }
    while scratch.layers.len() > 1 {
        scratch.close(items);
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
            ..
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
            if look.is_identity() {
                continue;
            }
            let how = match plan.origins[at(id)].kind {
                OriginKind::Element { .. } if target.runs == 1 => How::Item,
                OriginKind::Animation { .. } if look.opacity == 1.0 && look.crop.is_none() => {
                    How::Split
                }
                _ => How::Sheet,
            };
            if let (How::Item, Some(crop), Some(item)) = (how, look.crop, target.item) {
                look.crop = Some(item_crop(&plan.items[item], crop, atlas));
            }
            let turn = look.matrix(size_of(range));
            if turn == Err(NoPicture::Collapsed) {
                target.collapsed = true;
                issues.push(LookIssue::Collapsed { path: path.clone() });
            }
            target.put = Some(Put {
                how,
                turn: turn.ok(),
                opacity: look.opacity,
                crop: look.crop.filter(|_| turn.is_ok()),
            });
        }
        for (i, origin) in plan.origins.iter().enumerate() {
            let above = origin.parent.and_then(|p| self.targets[at(p)].nearest);
            let (depth, solid) = above.map_or((0, 0), |id| {
                let above = &self.targets[at(id)];
                (above.depth, above.solid)
            });
            let target = &mut self.targets[i];
            target.above = above;
            (target.nearest, target.depth, target.solid) = match target.put {
                Some(put) if put.how == How::Split => (Some(OriginId(i as u32)), depth + 1, solid),
                Some(_) => (Some(OriginId(i as u32)), depth + 1, depth + 1),
                None => (above, depth, solid),
            };
        }
        // 項の切り抜きは項の座標で、項のほかの値より先に効く。中の対象の値が先に載るなら、包みに載せる。
        for i in 0..self.targets.len() {
            let onto_item = self.targets[i].item.is_some_and(|item| {
                self.targets[at(plan.item_origins[item])].nearest == Some(OriginId(i as u32))
            });
            if let Some(put) = &mut self.targets[i].put
                && put.how == How::Item
                && put.crop.is_some()
                && !onto_item
            {
                put.how = How::Sheet;
            }
        }
    }

    /// 項ごとに、前後に並ぶ項と、どの対象の包みまでを共にするかを求める。
    ///
    /// 同じ対象の項は（`base` のコマを除いて）続けて並ぶので、隣へ移る道の長さの和は、対象の数の定数倍に収まる。
    fn join(&mut self, plan: &DrawPlan) {
        self.joints.clear();
        self.joints.resize(plan.items.len(), Joint::default());
        self.later.clear();
        self.later.push(None);
        for (i, item) in plan.items.iter().enumerate().rev() {
            match item {
                PlanItem::GroupEnd => {
                    self.later.push(None);
                    continue;
                }
                PlanItem::GroupBegin { .. } => drop(self.later.pop()),
                PlanItem::Image { .. } | PlanItem::Fill { .. } => {}
            }
            let Some(later) = self.later.last_mut().and_then(|later| later.replace(i)) else {
                continue;
            };
            let after = self.shared(plan, i, later);
            let mut looser = later;
            while after > 0 && self.joints[looser].after >= after {
                count_step();
                looser = self.joints[looser].looser;
            }
            self.joints[later].before = after;
            (self.joints[i].after, self.joints[i].looser) = (after, looser);
        }
    }

    /// 並んだ項 `i` と `j` が共にする、一番内側の包みの対象の `depth`。
    fn shared(&self, plan: &DrawPlan, i: usize, j: usize) -> u32 {
        let depth = |id: Option<OriginId>| id.map_or(0, |id| self.targets[at(id)].depth);
        let mut ends = [i, j].map(|i| {
            let nearest = self.targets[at(plan.item_origins[i])].nearest;
            (nearest, is_plain(&plan.items[i]))
        });
        while ends[0].0 != ends[1].0 {
            count_step();
            let (next, plain) = &mut ends[usize::from(depth(ends[0].0) < depth(ends[1].0))];
            let Some(target) = next.map(|id| &self.targets[at(id)]) else {
                break;
            };
            *plain |= target.put.is_some_and(|put| put.how == How::Sheet);
            *next = target.above;
        }
        let [(common, a), (_, b)] = ends;
        common.map_or(0, |id| {
            let target = &self.targets[at(id)];
            if a && b { target.depth } else { target.solid }
        })
    }

    /// 対象 `id` の範囲の左上。
    fn corner(&self, id: OriginId) -> (i64, i64) {
        let [x, y, ..] = self.targets[at(id)].range.unwrap_or_default();
        (x, y)
    }

    /// `held` に、対象 `id` の範囲の左上からの座標の変形 `outer` を続けて掛ける。
    fn turn_by(
        &mut self,
        held: &mut Held,
        id: OriginId,
        outer: Option<Affine>,
        plan: &DrawPlan,
        issues: &mut Vec<LookIssue>,
    ) {
        let (Some(inner), Some(outer)) = (held.turn, outer) else {
            held.turn = None;
            return;
        };
        held.turn = inner.then(&outer, minus(held.corner, self.corner(id)));
        if held.turn.is_none() && !std::mem::replace(&mut self.targets[at(id)].collapsed, true) {
            let path = plan.path_of(id);
            issues.push(LookIssue::Collapsed { path });
        }
    }

    /// [`How::Split`] の対象 `id` から、続いて並ぶ [`How::Split`] の親（`depth` が `done` を超える物）を 1 つに
    /// 掛けた変形。
    ///
    /// 深い差し込みの中に続きがいくつ並んでも親をたどり直さないよう、対象ごとに 1 度だけ掛けて覚える。
    /// まとめに載せ終えた対象より内側の対象は、そのまとめの外に項を持たないので、覚えは項の層で変わらない。
    fn direct(
        &mut self,
        id: OriginId,
        done: u32,
        plan: &DrawPlan,
        issues: &mut Vec<LookIssue>,
    ) -> Direct {
        let mut next = Some(id);
        let mut outer = None;
        while let Some(id) = next
            && let target = &self.targets[at(id)]
            && target.depth > done.max(target.solid)
        {
            count_step();
            if let Some(known) = target.direct {
                outer = Some((id, known));
                break;
            }
            next = target.above;
            self.climb.push(id);
        }
        while let Some(id) = self.climb.pop() {
            let mut held = Held {
                sheet: None,
                corner: self.corner(id),
                turn: self.targets[at(id)].put.and_then(|put| put.turn),
                opacity: 1.0,
                crop: None,
            };
            let mut end = next;
            if let Some((parent, (turn, beyond))) = outer {
                self.turn_by(&mut held, parent, turn, plan, issues);
                end = beyond;
            }
            let direct = (held.turn, end);
            self.targets[at(id)].direct = Some(direct);
            outer = Some((id, direct));
        }
        outer.map_or((None, next), |(_, direct)| direct)
    }

    /// `i` 番目の項を、要る包みを閉じ・開いてから、値を内側の対象から順に載せて `items` へ足す。
    fn place(
        &mut self,
        items: &mut Vec<PlanItem>,
        i: usize,
        plan: &DrawPlan,
        atlas: &AtlasTable,
        issues: &mut Vec<LookIssue>,
    ) {
        let (item, origin) = (&plan.items[i], plan.item_origins[i]);
        let layer = self.layers[self.layers.len() - 1];
        let before = self.joints[i].before;
        while let Some(id) = self.layers[self.layers.len() - 1].sheet
            && self.targets[at(id)].depth > before
        {
            self.close(items);
        }
        // 包みは普通の重ねなので、包んだ所から外では、中の項の重ね方に関わらず普通の重ねとして扱う。
        let mut plain = is_plain(item);
        let mut held = Held {
            sheet: None,
            corner: self.places[i],
            turn: Some(Affine::IDENTITY),
            opacity: 1.0,
            crop: None,
        };
        let floor = before.max(layer.done);
        // `run` は続きが狭まる所の項、`end` は開いた包みに掛け合わせる親の手前の `depth`。
        let (mut run, mut end) = (i, u32::MAX);
        let mut next = self.targets[at(origin)].nearest;
        while let Some(id) = next
            && let Target {
                put: Some(put),
                above,
                depth,
                solid,
                ..
            } = self.targets[at(id)]
            && depth > floor
        {
            count_step();
            next = above;
            // 続きの全部が `id` と親を共にする間は、開いた包みに親の行列を掛け合わせる。
            let joined = put.how == How::Split && depth > end;
            if put.how == How::Sheet || (put.how == How::Split && plain && !joined) {
                self.held.push(held);
                held = Held {
                    sheet: Some(id),
                    corner: self.corner(id),
                    turn: Some(Affine::IDENTITY),
                    opacity: 1.0,
                    crop: None,
                };
            }
            if put.how == How::Split && !joined {
                while plain && self.joints[run].after >= depth {
                    count_step();
                    run = self.joints[run].looser;
                }
                end = floor.max(if plain { self.joints[run].after } else { 0 });
                if end <= solid.max(layer.done) {
                    let (turn, beyond) = self.direct(id, layer.done, plan, issues);
                    self.turn_by(&mut held, id, turn, plan, issues);
                    next = beyond;
                    continue;
                }
            }
            held.opacity *= put.opacity;
            held.crop = held.crop.or(put.crop);
            self.turn_by(&mut held, id, put.turn, plan, issues);
            plain |= put.how == How::Sheet;
            if put.how != How::Split {
                end = u32::MAX;
            }
        }
        self.held.push(held);

        while let Some(mut held) = self.held.pop() {
            if held.turn.is_none() {
                (held.opacity, held.crop) = (0.0, None);
            }
            match held.sheet {
                Some(id) => {
                    let black = matches!(item, PlanItem::Fill { .. })
                        && matches!(plan.origins[at(id)].kind, OriginKind::Element { .. })
                        && plan.origins[at(origin)].parent == Some(id);
                    self.open_sheet(items, id, &held, held.turn.is_none() && black);
                }
                None => self.push_item(items, i, &held, plan, atlas),
            }
        }
    }

    /// 対象 `id` の包みを開く。
    fn open_sheet(&mut self, items: &mut Vec<PlanItem>, id: OriginId, held: &Held, dropped: bool) {
        let outer = self.layers[self.layers.len() - 1];
        self.layers.push(Layer {
            sheet: Some(id),
            start: items.len(),
            dropped,
            corner: held.corner,
            ..outer
        });
        items.push(PlanItem::GroupBegin {
            fit: None,
            transform: turned(minus(held.corner, outer.corner), held.turn),
            opacity: held.opacity,
            mix: Mix::SOURCE_OVER,
            range: None,
            crop: held.crop,
        });
    }

    /// `i` 番目の項を、今の層の座標へ移して `held` の値を載せて足す。範囲が空で範囲を持つ項は、中身ごと出さない。
    fn push_item(
        &mut self,
        items: &mut Vec<PlanItem>,
        i: usize,
        held: &Held,
        plan: &DrawPlan,
        atlas: &AtlasTable,
    ) {
        let layer = self.layers[self.layers.len() - 1];
        let (dx, dy) = minus(layer.plan_corner, layer.corner);
        let shift = |x: &mut i64, y: &mut i64| {
            (*x, *y) = (x.saturating_add(dx), y.saturating_add(dy));
        };
        let (mut item, start) = (plan.items[i].clone(), items.len());
        let mut dropped = false;
        match &mut item {
            PlanItem::Image {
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
            } => {
                let (mut x, mut y) = transform.offset();
                shift(&mut x, &mut y);
                *transform = turned((x, y), held.turn);
                *opacity *= held.opacity;
                if let Some(range) = range {
                    shift(&mut range.x, &mut range.y);
                    dropped = held.turn.is_none();
                }
            }
            PlanItem::Fill { rect } => shift(&mut rect.x, &mut rect.y),
            PlanItem::GroupEnd => {}
        }
        if matches!(item, PlanItem::GroupBegin { .. }) {
            self.layers.push(Layer {
                sheet: None,
                start,
                dropped,
                corner: self.places[i],
                plan_corner: self.places[i],
                done: self.targets[at(plan.item_origins[i])].depth,
            });
        } else if dropped {
            return;
        }
        match held.crop {
            Some(crop) => push_cropped(items, item, crop, atlas),
            None => items.push(item),
        }
    }

    /// 一番内側の層を閉じ、包みだったかを答える。何も描かない包みは残さない。
    fn close(&mut self, items: &mut Vec<PlanItem>) -> bool {
        let Some(layer) = self.layers.pop() else {
            return false;
        };
        let empty = layer.sheet.is_some() && items.len() == layer.start + 1;
        if layer.dropped || empty {
            items.truncate(layer.start);
        } else {
            items.push(PlanItem::GroupEnd);
        }
        layer.sheet.is_some()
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

/// (x, y) に置き、何も動かさない写しを除いて変形 `turn` を付けた置き方。
fn turned((x, y): (i64, i64), turn: Option<Affine>) -> Transform {
    let mut transform = Transform::translate(x, y);
    transform.turn = turn.filter(|turn| *turn != Affine::IDENTITY);
    transform
}

/// 普通の重ねの項か。
fn is_plain(item: &PlanItem) -> bool {
    match item {
        PlanItem::Image { mix, .. } | PlanItem::GroupBegin { mix, .. } => *mix == Mix::SOURCE_OVER,
        PlanItem::Fill { .. } | PlanItem::GroupEnd => true,
    }
}

fn minus((x, y): (i64, i64), (left, top): (i64, i64)) -> (i64, i64) {
    (x.saturating_sub(left), y.saturating_sub(top))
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
thread_local! {
    /// テストの数え口: この糸で、項か対象から親の対象へたどった回数。
    static STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn count_step() {
    #[cfg(test)]
    STEPS.set(STEPS.get() + 1);
}

#[cfg(test)]
#[path = "look_apply_tests.rs"]
mod tests;
