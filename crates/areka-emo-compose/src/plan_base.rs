//! pattern定義の `base` の置き換え（段の静的な層を、描く順の後の `base` のコマが指す面に替える）。

use std::sync::OnceLock;

use areka_emo_atlas::AtlasTable;

use crate::bind::BindSet;
use crate::origin::{OriginId, OriginKind};
use crate::pattern::PatternState;
use crate::plan::{
    Depth, Level, PlanScratch, Step, order_bind_layer, push_bind_layer, surface_and_binding,
};
use crate::plan_mix::NestWord;
use crate::world::EmoWorld;

/// 層 (ii) の `base` のうち、描く順の最も後（前面の塊 `[mid..)` を後ろから、次に背面の塊
/// `[start..static_start)` を後ろから）で、指す面が面の表に在り今の経路に無いものの、面と置いた側の出どころと手順の中の位置。
fn winner(
    s: &PlanScratch,
    world: &EmoWorld,
    start: usize,
    static_start: usize,
    mid: usize,
) -> Option<(u32, OriginId, u32)> {
    let front = s.steps[mid..].iter().rev();
    let back = s.steps[start..static_start].iter().rev();
    front.chain(back).find_map(|step| match *step {
        Step::Enter {
            surface,
            word: NestWord::Base,
            origin,
            nth,
            ..
        } if world.surface(surface).is_some() && !s.on_path.contains(&surface) => {
            Some((surface, origin, nth))
        }
        _ => None,
    })
}

/// `steps[from..to]` の `base` でない項を前へ詰め、詰めた後の終わりを返す（`[返り値..to)` は捨てる項）。
fn keep_non_bases(steps: &mut [Step], from: usize, to: usize) -> usize {
    let mut kept = from;
    for read in from..to {
        if !matches!(
            steps[read],
            Step::Enter {
                word: NestWord::Base,
                ..
            }
        ) {
            steps.swap(kept, read);
            kept += 1;
        }
    }
    kept
}

/// 段の層 (i)（`s.steps[static_start..mid]`）を、置き換える `base` の指す面へ段の位置で入る積み荷 1 つに替え、
/// 背面と前面の塊のほかの `base` を外す（負けたものも描かない）。背面の塊が `base` だけで空になれば
/// 前面の層の開きも外す。置き換えた面を返す。置き換えないなら何も触らない。
pub(crate) fn replace_root(
    s: &mut PlanScratch,
    level: &Level<'_>,
    start: usize,
    static_start: usize,
    mid: usize,
) -> Option<u32> {
    let (surface, origin, nth) = winner(s, level.world, start, static_start, mid)?;
    let end = s.steps.len();
    let kept = keep_non_bases(&mut s.steps, mid, end);
    s.steps.truncate(kept);
    let base = Step::Enter {
        surface,
        x: level.offset_x,
        y: level.offset_y,
        word: NestWord::Base,
        fit: None,
        opacity: 1.0,
        origin,
        nth,
    };
    s.steps.splice(static_start..mid, std::iter::once(base));
    let mut kept = keep_non_bases(&mut s.steps, start, static_start);
    if kept == start + 1 && matches!(s.steps[start], Step::Front { .. }) {
        kept = start;
    }
    s.steps.drain(kept..static_start);
    Some(surface)
}

/// 根の面 `surface_id` の層 (ii) の背面と前面の塊を組み、[`replace_root`] と同じ判定で置き換える面を答える。
pub(crate) fn root_base(
    world: &EmoWorld,
    surface_id: u32,
    binds: &BindSet,
    pattern: &PatternState,
) -> Option<u32> {
    // 層 (ii) は絵を引かないので、段の欄を満たすだけの空の表で足りる。
    static NO_PICTURES: OnceLock<AtlasTable> = OnceLock::new();
    let (master, binding) = surface_and_binding(world, surface_id)?;
    let mut s = PlanScratch::default();
    let kind = OriginKind::surface(world, surface_id, 0, (0, 0));
    let level = Level {
        world,
        atlas: NO_PICTURES.get_or_init(|| AtlasTable::new(Vec::new(), Vec::new(), Vec::new())),
        master,
        binding,
        surface_id,
        binds,
        pattern,
        sort: world
            .lenders()
            .animation_sort(surface_id, world.animation_sort()),
        offset_x: 0,
        offset_y: 0,
        is_top_level: true,
        origin: OriginId::push(&mut s.origins, None, kind),
    };
    s.on_path.insert(surface_id);
    order_bind_layer(&mut s, &level);
    push_bind_layer(&mut s, &level, Depth::Back);
    let back_end = s.steps.len();
    push_bind_layer(&mut s, &level, Depth::Front);
    winner(&s, world, 0, back_end, back_end).map(|(surface, ..)| surface)
}

#[cfg(test)]
#[path = "plan_base_tests.rs"]
pub(crate) mod tests;
