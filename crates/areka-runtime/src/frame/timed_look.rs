//! タグの倍率と透明度を表示層へ書き、描く倍率の変わった窓をシェル原点を留めてそろえる。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_present::{EmoPresenter, TagScale, TargetId};
use areka_placement::basepos::MirrorX;
use areka_placement::diag::PlacementRoute;
use areka_placement::display_scaling::seat_display_scaling;
use areka_placement::follow::ResizeRule;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::{error, warn};

use super::display_scaling::{VisibleOrHidden, ZoomSource, seat_has_held_window};
use super::dpi::GhostWindowKind;
use super::osuwari_follow::mirror_osuwari_point;
use super::rescale::{RescaleWindow, rescale_windows};
use super::timed_window::LookState;
use super::{balloon_target, shell_target};

/// 見え方の相が表示層へ求める口（本番は [`EmoPresenter`]・テストは偽の表示層）。
pub(crate) trait LookSink: ZoomSource {
    /// 今のタグの倍率。
    fn tag_scale(&self, target: TargetId) -> TagScale;
    /// タグの倍率を渡す（描き直しはしない）。変わったら `true`。
    fn set_tag_scale(&mut self, target: TargetId, tag: TagScale) -> bool;
    /// 不透明度（0.0〜1.0）を書く。変わったら `true`。
    fn set_opacity(&mut self, world: &mut World, target: TargetId, opacity: f32) -> bool;
    /// 合計の上限がタグの倍率を下げたなら（下げる前, 描いた値）。
    fn tag_scale_capped(&self, target: TargetId) -> Option<(TagScale, TagScale)>;
}

impl LookSink for EmoPresenter {
    fn tag_scale(&self, target: TargetId) -> TagScale {
        self.target_tag_scale(target)
    }

    fn set_tag_scale(&mut self, target: TargetId, tag: TagScale) -> bool {
        self.set_target_tag_scale(target, tag)
    }

    fn set_opacity(&mut self, world: &mut World, target: TargetId, opacity: f32) -> bool {
        self.set_target_opacity(world, target, opacity)
    }

    fn tag_scale_capped(&self, target: TargetId) -> Option<(TagScale, TagScale)> {
        EmoPresenter::tag_scale_capped(self, target)
    }
}

/// スコープごとの見え方を表示層へ書き、描く倍率の変わった窓をキャラクター、バルーンの順でそろえる。
/// 席に整合待ちの窓があれば書かずに `true` を返す（値は進み続け、外れたフレームにその時刻の値を書く）。
///
/// `cap_watch` は倍率の指令を受けてまだ上限を見ていないスコープで、下げていれば 1 回だけ記録して外す。
/// `scaling` に無い（変化の終わった）スコープは、下げていなくても見終えたとして外す。
/// `in_flight` は、動いている窓に着いた後の座り直しの印を付けて真を返す。
pub(super) fn write_looks<S: LookSink>(
    source: &mut S,
    looks: &BTreeMap<u32, LookState>,
    cap_watch: &mut BTreeSet<u32>,
    scaling: &BTreeSet<u32>,
    seat: GhostSeatId,
    world: &mut World,
    in_flight: &mut dyn FnMut(Entity) -> bool,
) -> bool {
    if looks.is_empty() {
        return false;
    }
    if seat_has_held_window(world, seat) {
        return true;
    }
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return false;
    };
    let display = seat_display_scaling(world, seat);
    let mut chars = Vec::new();
    let mut balloons = Vec::new();
    for (&scope, state) in looks {
        let Some(char_window) = windows.char_window(scope as usize) else {
            continue;
        };
        let Some(tag) = TagScale::from_percent(state.tag.0, state.tag.1) else {
            error!(
                event = "tag_scale_unwritten",
                seat = %seat,
                scope,
                tag_x = state.tag.0,
                tag_y = state.tag.1,
                "タグの倍率が有限の値でないので書かない"
            );
            continue;
        };
        let before = source.tag_scale(shell_target(scope));
        if source.set_tag_scale(shell_target(scope), tag) {
            mirror_osuwari_point(world, char_window, tag, in_flight);
            chars.push(RescaleWindow {
                window: char_window,
                scope: scope as usize,
                kind: GhostWindowKind::Char,
                rule: ResizeRule::KeepOrigin(MirrorX {
                    before: before.percent().0 < 0.0,
                    after: tag.percent().0 < 0.0,
                }),
            });
        }
        if let Some(balloon_window) = windows.balloon_window(scope as usize) {
            let balloon = if display.balloon_linked(scope) {
                tag.balloon()
            } else {
                TagScale::ONE
            };
            if source.set_tag_scale(balloon_target(scope), balloon) {
                balloons.push(RescaleWindow {
                    window: balloon_window,
                    scope: scope as usize,
                    kind: GhostWindowKind::Balloon,
                    rule: ResizeRule::Anchor,
                });
            }
        }
        source.set_opacity(world, shell_target(scope), (state.alpha / 100.0) as f32);
    }
    chars.append(&mut balloons);
    if !chars.is_empty() {
        rescale_windows(
            &mut VisibleOrHidden(source),
            seat,
            world,
            &chars,
            PlacementRoute::DisplayScaleChange,
            false,
        );
    }
    cap_watch.retain(|&scope| {
        let Some((requested, drawn)) = source.tag_scale_capped(shell_target(scope)) else {
            return scaling.contains(&scope);
        };
        let (requested_x, requested_y) = requested.percent();
        let (drawn_x, drawn_y) = drawn.percent();
        warn!(
            event = "tag_scale_capped",
            seat = %seat,
            scope,
            requested_x,
            requested_y,
            drawn_x,
            drawn_y,
            "合計の上限を越えるタグの倍率を上限で描く"
        );
        false
    });
    false
}

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "timed_look_tests.rs"]
mod tests;
