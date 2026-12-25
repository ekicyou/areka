//! 描画面を持ち主の範囲より広げる余白と、大きさ・間引きの窓枠の計算。

use super::world_visual::{ReportedIssues, TreeIssue};
use super::{SurfacePlacement, Visual, VisualTransform};
use crate::ecs::Size;
use crate::ecs::graphics::systems::{
    calculate_surface_size_from_global_arrangement, format_entity_name,
};
use crate::ecs::layout::GlobalArrangement;
use crate::ecs::types::{InsetsPx, Rect};
use crate::numerics::Aabb;
use bevy_ecs::prelude::*;
use tracing::warn;

/// 描画面を持ち主の範囲より広げる幅。持ち主の `Arrangement` と `GlobalArrangement` は変わらない。
///
/// 手動の描画面の持ち主に付ける。切り抜き（`Visual::clip`）・`VisualTransform` を持つ持ち主、節の下の
/// 持ち主、下に手動の持ち主を持つ持ち主では、絵の位置か範囲がずれる（`warn!` を残す）。
/// 広げるのをやめるときは、外さずに 0 を書く（外しても描き直しは起きない）。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SurfaceInsets(pub InsetsPx);

/// 余白のある持ち主の検査に読む部品。
pub(crate) type InsetsData = (
    Ref<'static, SurfaceInsets>,
    &'static Visual,
    Has<VisualTransform>,
    Has<SurfacePlacement>,
);

/// 描画面の大きさ（配置の外接枠を切り上げた大きさ ＋ 余白）。外接枠が空なら余白が在っても `None`。
pub(crate) fn surface_size_px(
    global: &GlobalArrangement,
    insets: Option<&SurfaceInsets>,
) -> Option<(u32, u32)> {
    let (w, h) = calculate_surface_size_from_global_arrangement(global)?;
    let i = insets.copied().unwrap_or_default().0;
    let grow = |size: u32, low, high| size.saturating_add_signed(low).saturating_add_signed(high);
    Some((grow(w, i.left, i.right), grow(h, i.top, i.bottom)))
}

/// 根の間引きの窓枠（根からの DIP）。余白が無いか、描画面を作らない（外接枠が空の）持ち主では
/// `size` の矩形そのもの。
/// 余白は画面の向きなので、倍率が負の軸では左右・上下を入れ替えて足す。
pub(crate) fn visible_rect(
    size: Size,
    global: &GlobalArrangement,
    insets: Option<&SurfaceInsets>,
) -> Aabb {
    let has_surface = |_: &&SurfaceInsets| surface_size_px(global, None).is_some();
    let Some(&SurfaceInsets(i)) = insets.filter(has_surface) else {
        return Aabb::new(0.0, 0.0, size.width, size.height);
    };
    let span = |extent: f32, scale: f32, low: i32, high: i32| {
        let dip = |px: i32| px as f32 / scale.abs();
        let (low, high) = if scale < 0.0 {
            (high, low)
        } else {
            (low, high)
        };
        (0.0 - dip(low), extent + dip(high))
    };
    let (left, right) = span(size.width, global.scale_x(), i.left, i.right);
    let (top, bottom) = span(size.height, global.scale_y(), i.top, i.bottom);
    Aabb::new(left, top, right, bottom)
}

/// 見せる範囲（画面の物理ピクセル）。描画面を作らない（外接枠が空の）持ち主では外接枠のまま。
pub(crate) fn visible_bounds(global: &GlobalArrangement, insets: Option<&SurfaceInsets>) -> Rect {
    let has_surface = |_: &&SurfaceInsets| surface_size_px(global, None).is_some();
    let mut bounds = global.bounds;
    if let Some(&SurfaceInsets(i)) = insets.filter(has_surface) {
        bounds.left -= i.left as f32;
        bounds.top -= i.top as f32;
        bounds.right += i.right as f32;
        bounds.bottom += i.bottom as f32;
    }
    bounds
}

/// 余白が 0 でない持ち主 `root` が [`SurfaceInsets`] の制約を破っていれば、続く間 1 度だけ `warn!` を残す。
pub(crate) fn report_unsupported(
    root: Entity,
    name: Option<&Name>,
    (insets, visual, transformed, placed): &(Ref<SurfaceInsets>, &Visual, bool, bool),
    owner_below: bool,
    reported: &mut ReportedIssues,
) {
    let shapes = [
        (visual.clip.is_some(), "clip"),
        (*transformed, "transform"),
        (*placed, "placement"),
        (owner_below, "owner_below"),
    ];
    let Some((_, shape)) = shapes.into_iter().find(|(broken, _)| *broken) else {
        return;
    };
    if **insets != SurfaceInsets::default() && reported.first_seen(root, TreeIssue::Insets(shape)) {
        warn!(
            root = %format_entity_name(root, name),
            shape,
            "[update_draw_trees] 余白と組み合わせられない形の持ち主なので、絵の位置か範囲がずれる"
        );
    }
}
