//! 倍率の変わった窓をそろえる段（[`rescale_windows`]）。DPI の相と表示倍率の相が共有する。

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::warn;

use areka_emo_present::TargetId;
use wintf::ecs::{SizeI, WindowDragging, WindowPos};

use areka_placement::chain_finalize::ChainRect;
use areka_placement::chain_realign;
use areka_placement::diag::PlacementRoute;
use areka_placement::display_scaling::seat_display_scaling;
use areka_placement::follow::{ResizeRule, refollow_balloon};
use areka_placement::layout_basis::note_late_extent;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;

use super::balloon_offset_follow::{
    OffsetFollowOutcome, converge_balloon_after_skipped_write, rescale_balloon_follow_offset,
};
use super::dpi::{
    GhostWindowKind, ScaleReportSource, reconcile_window_size_by, reproject_char_window_by,
};
use super::{balloon_target, shell_target};
use crate::target_map::window_scope;

/// そろえる窓 1 つ（窓・スコープ・種別・キャラ窓の位置の決め方）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RescaleWindow {
    pub window: Entity,
    pub scope: usize,
    pub kind: GhostWindowKind,
    pub rule: ResizeRule,
}

/// 倍率の変わった窓の、ずれ・絵・大きさ・位置をそろえる。
pub(super) fn rescale_windows<S: ScaleReportSource>(
    source: &mut S,
    seat: GhostSeatId,
    world: &mut World,
    windows: &[RescaleWindow],
    route: PlacementRoute,
) {
    // 変わる直前のキャラ窓の矩形の控え。
    // 最初のキャラ窓を書く直前に 1 度だけ取る。待ちの札で窓ごとにフレームが割れても、まだ
    // 書かれていない窓の `WindowPos` は変わる前のままなので、最初の武装の控えが正しい。
    let mut before_rects: Option<Vec<(usize, ChainRect)>> = None;
    for &RescaleWindow {
        window,
        scope,
        kind,
        rule,
    } in windows
    {
        if matches!(kind, GhostWindowKind::Char) && before_rects.is_none() {
            before_rects = Some(chain_realign::snapshot_char_rects(world, seat));
        }
        let Some(scope) = window_scope(scope) else {
            continue;
        };
        let target = match kind {
            GhostWindowKind::Char => shell_target(scope),
            GhostWindowKind::Balloon => balloon_target(scope),
        };
        // 拡大率遷移でのバルーン追従オフセットの追随。**寸の再取得より前**に済ませるので、
        // `resize_window_to` 手順 6 の随伴追従は必ず新しいオフセットで書かれる。対象はキャラ窓だけ
        // ——追従 Component はキャラ窓が持つ。
        let offset_outcome = match kind {
            GhostWindowKind::Char => {
                let zoom = seat_display_scaling(world, seat).zooms(scope).shell;
                rescale_balloon_follow_offset(world, window, scope, zoom)
            }
            GhostWindowKind::Balloon => OffsetFollowOutcome::Unchanged,
        };
        // 再導出→（差分があれば）再表示。`None` は「**窓寸**を触らない」が正しい（前表示・前寸の維持）。
        // `None` は k 不変とは同義でない（不可視・未表示・失敗に加え、k は変わったが丸め後の物理寸が同じ
        // 場合も `None`・`refresh_scale` の doc）ゆえ、文字層 k 追従の判断材料にはこの戻り値を使わない
        // （[`run_text_scale_phase`] を参照）。
        // **位置**は寸の再導出結果に条件付けない（下の `None` 腕）。
        let wrote = match source.refresh_scale_report(world, target) {
            Some(new_size) => {
                let before = world.get::<WindowPos>(window).and_then(|wp| wp.size);
                let wrote = reconcile_window_size_by(world, window, kind, new_size, route, rule);
                // 遷移後の連鎖再解決の武装: **キャラ窓の窓寸が変わったとき**だけ武装する。
                // 寸が変わらなければ隣接は崩れず（表情差替と同じ）、バルーン窓は連鎖の構成要素
                // ではない。比べるのは報告寸でなく窓の寸なので、縮退で書かなかったフレームも
                // ここで落ちる。
                let after = world.get::<WindowPos>(window).and_then(|wp| wp.size);
                // 原点を留める窓は解き直さない（解き直すと原点が動く）。
                if matches!(kind, GhostWindowKind::Char)
                    && matches!(rule, ResizeRule::Anchor)
                    && before.is_some()
                    && before != after
                {
                    // 控えはキャラ窓の腕で必ず取られている。武装済みなら渡しても使われない。
                    chain_realign::arm_chain_realign(
                        world,
                        seat,
                        before_rects.clone().unwrap_or_default(),
                    );
                }
                if let (GhostWindowKind::Balloon, Some(before), Some(after)) = (kind, before, after)
                    && before != after
                    && after.width <= before.width
                    && after.height <= before.height
                    && world.get::<WindowDragging>(window).is_none()
                    && let Some(c) =
                        seat_windows(world, seat).and_then(|w| w.char_window(scope as usize))
                {
                    refollow_balloon(world, c, route);
                }
                wrote
            }
            // 再導出結果なし: 寸は触らないが、**位置は現寸のまま射影 T を一度通す**。
            // バルーン窓は位置据置きのまま（位置は従属量ゆえ、キャラ窓確定後の
            // [`follow_balloon`]＝`resize_window_to` 手順 6/7 が随伴させる）。
            None => match kind {
                GhostWindowKind::Char => reproject_char_window_by(world, window, route, rule),
                GhostWindowKind::Balloon => false,
            },
        };
        // 収束の保証: オフセットが実際に動いたのに窓書込が
        // 起きなかった腕でだけ、随伴追従を **1 度**呼んでバルーンを新しい位置へ寄せる。
        // 2 条件のどちらを落としても意味が変わる——動いていなければ寄せる先は現在値と
        // 同じ（`follow_balloon` が冗長な書込を出す）、書込が起きていれば
        // `resize_window_to` 手順 6 が既に新しいオフセットで随伴させており二重書込になる。
        // 予算（キャラ ≤1・バルーン ≤1・別経路 0）は保たれる: ここへ来る腕はキャラ書込が
        // 0 だった腕だけである。
        if matches!(offset_outcome, OffsetFollowOutcome::Changed) && !wrote {
            converge_balloon_after_skipped_write(world, window, route);
        }
        let drawn = drawn_size(source, world, target);
        note_late_extent(world, window, drawn);
    }
}

/// `target` を今の倍率で描いたときの窓の大きさ（出せなければ `None`）。
pub(super) fn drawn_size<S: ScaleReportSource>(
    source: &S,
    world: &World,
    target: TargetId,
) -> Option<SizeI> {
    let (w, h) = source.drawn_extent(world, target)?;
    match (i32::try_from(w), i32::try_from(h)) {
        (Ok(w), Ok(h)) => Some(SizeI::new(w, h)),
        _ => {
            warn!(
                ?target,
                w, h, "描いたときの大きさが i32 域を超えるので、後から届く大きさとして使わない"
            );
            None
        }
    }
}
