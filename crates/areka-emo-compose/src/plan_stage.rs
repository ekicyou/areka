//! 段の積み荷の並び（背面の塊 → 前面の開き → 層 (i) → 前面の塊）。

use super::{
    FrameMark, Level, PlanScratch, Step, order_bind_layer, push_direct, push_static_element_ops,
};
use crate::origin::{OriginId, OriginKind};

impl PlanScratch {
    /// 面の段を開く: 祖先に積み、段の積み荷（背面の塊 → 前面の開き → 層 (i) → 前面の塊）を作る。
    /// 背面の塊が空なら前面の開きを積まない。
    pub(super) fn open(&mut self, level: &Level<'_>) {
        self.visited.push(level.surface_id);
        self.on_path.insert(level.surface_id);
        let start = self.steps.len();
        let frame = FrameMark {
            start,
            read: start,
            front: false,
        };
        self.frames.push(frame);
        order_bind_layer(self, level);
        push_bind_layer(self, level, Depth::Back);
        if self.steps.len() > start {
            self.steps.push(Step::Front {
                surface: level.surface_id,
                x: level.offset_x,
                y: level.offset_y,
                origin: level.origin,
            });
        }
        let static_start = self.steps.len();
        push_static_element_ops(self, level);
        let mid = self.steps.len();
        push_bind_layer(self, level, Depth::Front);
        let base = crate::plan_base::replace_root(self, level, start, static_start, mid);
        if level.is_top_level {
            self.root_base = base;
        }
    }
}

/// 層 (ii) の塊の別（`background` の付いた animation は背面）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Depth {
    Back,
    Front,
}

/// 層 (ii) のうち塊 `depth` の id の寄与（コマ優先・無ければ `always` の経過 0 か着せ替えの手順）を、
/// [`order_bind_layer`] の順に積む。`insert` で差し込まれる着せ替えは本来の位置では積まず、差し込んだ側の塊に積む。
pub(crate) fn push_bind_layer(s: &mut PlanScratch, level: &Level<'_>, depth: Depth) {
    for k in 0..s.merged_ids.len() {
        let id = s.merged_ids[k];
        let anim = s.anims.get(&id).map(|&i| &level.master.animations[i]);
        let back = anim.is_some_and(|a| a.options.background);
        if back != (depth == Depth::Back) || s.claims.contains_key(&id) {
            continue;
        }
        let kind = OriginKind::Animation { id };
        let origin = OriginId::push(&mut s.origins, Some(level.origin), kind);
        if push_direct(&mut s.steps, &s.anims, level, id, origin) {
            crate::bind_steps::push_bind_contribution(s, level, id, origin);
        }
    }
}
