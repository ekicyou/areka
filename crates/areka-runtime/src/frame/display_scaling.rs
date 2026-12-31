//! 表示倍率の相（[`run_display_scaling_phase`]）。届いた知らせを席の値に畳み、描く倍率の変わる窓を同じフレームでそろえる。

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::mpsc::Receiver;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use tracing::{debug, error, info};
use wintf::ecs::DPI;
use wintf::ecs::world::TickWaker;

use areka_emo_present::presenter::NativeExtent;
use areka_emo_present::{
    DEFAULT_AUTHOR_DPI, DisplayZoom, EmoPresenter, ScalePolicy, ScaleRatio, TargetId, derive_scale,
};
use areka_interface::skin::SkinKind;
use areka_placement::descript_window_keys::BalloonSyncScale;
use areka_placement::diag::PlacementRoute;
use areka_placement::display_scaling::{DisplayScaling, StandardSizes, seat_display_scaling};
use areka_placement::dpi_sync::DpiSyncHold;
use areka_placement::follow::ResizeRule;
use areka_placement::reseed_scaling::{
    reseed_for_scaling, scaling_reseed_scopes, take_keyword_bases,
};
use areka_placement::script_balloon::rescale_unsettled_standard;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::{put_seat_state, seat_windows};

use super::dpi::{GhostWindowKind, ScaleReportSource};
use super::rescale::{RescaleWindow, rescale_windows};
use super::{RuntimeWiring, balloon_target, shell_target};
use crate::scaling_write::ScalingChange;
use crate::scope_scale::percent_text;
use crate::switch_assets::SwapNatives;
use crate::target_map::{target_scope, window_scope};

/// 表示倍率の相が表示層へ求める口（本番は [`EmoPresenter`]・テストは偽の表示層）。
// 公開の `FrameHarness::run_display_scaling_phase` が名指すので開ける
pub trait ZoomSource: ScaleReportSource {
    /// 表示倍率を渡す（描き直しはしない）。変わったら `true`。
    fn set_zoom(&mut self, target: TargetId, zoom: DisplayZoom) -> bool;
    /// target が見えているか（未装着は `false`）。
    fn is_visible(&self, target: TargetId) -> bool;
    /// 見えていない target の窓の大きさだけを今の倍率で出す。
    fn resize_hidden_report(&mut self, world: &World, target: TargetId) -> Option<(u32, u32)>;
}

impl ZoomSource for EmoPresenter {
    fn set_zoom(&mut self, target: TargetId, zoom: DisplayZoom) -> bool {
        self.set_target_zoom(target, zoom)
    }

    fn is_visible(&self, target: TargetId) -> bool {
        self.target_visible(target).unwrap_or(false)
    }

    fn resize_hidden_report(&mut self, world: &World, target: TargetId) -> Option<(u32, u32)> {
        self.resize_hidden(world, target)
    }
}

/// 見えている target は描き直し、見えていない target は窓の大きさだけを出す報告源。
pub(super) struct VisibleOrHidden<'a, S>(pub(super) &'a mut S);

impl<S: ZoomSource> ScaleReportSource for VisibleOrHidden<'_, S> {
    fn refresh_scale_report(&mut self, world: &mut World, target: TargetId) -> Option<(u32, u32)> {
        if self.0.is_visible(target) {
            self.0.refresh_scale_report(world, target)
        } else {
            self.0.resize_hidden_report(world, target)
        }
    }

    fn take_scale_report(&mut self, target: TargetId) -> Option<(u32, u32)> {
        self.0.take_scale_report(target)
    }

    fn drawn_extent(&self, world: &World, target: TargetId) -> Option<(u32, u32)> {
        self.0.drawn_extent(world, target)
    }
}

/// 表示倍率の相。装着の前は知らせを受け口に残す。
pub(super) fn run_display_scaling_phase(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
) {
    if !wiring.attached {
        return;
    }
    let RuntimeWiring {
        presenter,
        scaling_rx,
        capped,
        ..
    } = wiring;
    display_scaling_phase_with(presenter, scaling_rx, capped, seat, world);
}

/// 表示倍率の相の本体（表示層を抽象化した中核）。
pub(super) fn display_scaling_phase_with<S: ZoomSource>(
    source: &mut S,
    notices: &Receiver<ScalingChange>,
    capped: &mut HashSet<TargetId>,
    seat: GhostSeatId,
    world: &mut World,
) {
    // 待ちの間に取り出すと、待っている窓だけが古い倍率のまま残り、値の変わりが 1 フレームにそろわない。
    if seat_has_held_window(world, seat) {
        TickWaker::new().wake();
        return;
    }
    let mut changes = notices.try_iter().peekable();
    if changes.peek().is_none() {
        return;
    }
    let before = seat_display_scaling(world, seat);
    let after = changes.fold(before.clone(), fold_change);
    if after == before {
        return;
    }
    info!(
        event = "display_scaling_changed",
        seat = seat.get(),
        ghost = seat_ghost_name(world, seat),
        shell_before = before.shell.percent(),
        shell_after = after.shell.percent(),
        balloon_sync_before = before.balloon_sync,
        balloon_sync_after = after.balloon_sync,
        "ゴーストの表示倍率が変わった"
    );
    put_seat_state(world, seat, after.clone());

    let windows = pass_zooms_and_pick_changed(source, world, seat, &before, &after);
    note_capped_in_seat(capped, seat, world);
    if windows.is_empty() {
        return;
    }
    let changed: BTreeSet<usize> = windows.iter().map(|w| w.scope).collect();
    let reseed = scaling_reseed_scopes(world, seat, &changed);
    // 材料はキャラクターの最初の大きさの変わりで使い切られるので、窓の大きさを変える前に外す。
    let keyword_pending = take_keyword_bases(world, seat, &reseed);
    rescale_windows(
        &mut VisibleOrHidden(source),
        seat,
        world,
        &windows,
        PlacementRoute::DisplayScaleChange,
    );
    rescale_unsettled(world, seat, &changed, &before, &after);
    if !reseed.is_empty() {
        reseed_for_scaling(world, seat, &reseed, &keyword_pending);
    }
}

/// 席の全窓について、合計の上限で下げ始めた窓を 1 回ずつ記録する。
fn note_capped_in_seat(capped: &mut HashSet<TargetId>, seat: GhostSeatId, world: &World) {
    let Some(ghost_windows) = seat_windows(world, seat) else {
        return;
    };
    let mut all = Vec::new();
    for scope in ghost_windows.scopes() {
        for (window, kind) in [
            (ghost_windows.char_window(scope), GhostWindowKind::Char),
            (
                ghost_windows.balloon_window(scope),
                GhostWindowKind::Balloon,
            ),
        ] {
            if let Some(window) = window {
                all.push(RescaleWindow {
                    window,
                    scope,
                    kind,
                    rule: ResizeRule::Anchor,
                });
            }
        }
    }
    note_capped_windows(capped, seat, world, &all);
}

/// 扱った窓について、合計の上限で下げ始めた窓を 1 回ずつ記録する。
pub(super) fn note_capped_windows(
    capped: &mut HashSet<TargetId>,
    seat: GhostSeatId,
    world: &World,
    windows: &[RescaleWindow],
) {
    if windows.is_empty() {
        return;
    }
    let scaling = seat_display_scaling(world, seat);
    let shown: Vec<(TargetId, DisplayZoom, u32)> = windows
        .iter()
        .filter_map(|w| {
            let id = window_scope(w.scope)?;
            let dpi = u32::from(world.get::<DPI>(w.window)?.dpi_x);
            let (target, zoom) = match w.kind {
                GhostWindowKind::Char => (shell_target(id), scaling.zooms(id).shell),
                GhostWindowKind::Balloon => (balloon_target(id), scaling.zooms(id).balloon),
            };
            Some((target, zoom, dpi))
        })
        .collect();
    note_capped(capped, seat, world, &shown);
}

/// 合計の上限で下げ始めた窓を 1 回ずつ記録する（`shown` は target・覚えた表示倍率・窓の DPI）。下げなくなった窓は集合から出す。
pub(super) fn note_capped(
    capped: &mut HashSet<TargetId>,
    seat: GhostSeatId,
    world: &World,
    shown: &[(TargetId, DisplayZoom, u32)],
) {
    for &(target, zoom, dpi) in shown {
        if !zoom.is_capped(dpi) {
            capped.remove(&target);
        } else if capped.insert(target) {
            let screen =
                ScaleRatio::new(dpi, u32::from(DEFAULT_AUTHOR_DPI)).unwrap_or(ScaleRatio::ONE);
            info!(
                event = "display_zoom_capped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope = target_scope(target).0,
                window = ?target_scope(target).1,
                remembered = zoom.percent(),
                applied = %percent_text(zoom.applied(dpi)),
                screen_scale = %percent_text(screen),
                "合計の上限で表示倍率を下げて描く"
            );
        }
    }
}

/// シェルの差し替えの後、連動の強制を読み直し、差し替えていないバルーンの倍率を合わせる。
///
/// 差し替えたシェルの表示倍率は変わらないので、そろえるのはバルーンだけになる。覚えている連携の値は書かない。
pub(super) fn relink_after_shell_switch<S: ZoomSource>(
    source: &mut S,
    capped: &mut HashSet<TargetId>,
    seat: GhostSeatId,
    world: &mut World,
    forced: BalloonSyncScale,
) {
    let before = seat_display_scaling(world, seat);
    if before.forced == forced {
        return;
    }
    let after = DisplayScaling {
        forced,
        ..before.clone()
    };
    put_seat_state(world, seat, after.clone());
    let mut windows = pass_zooms_and_pick_changed(source, world, seat, &before, &after);
    note_capped_in_seat(capped, seat, world);
    // 整合待ちの札のある窓には書かない。渡した倍率は、札が外れたときに拡大率の相が描く。
    windows.retain(|w| {
        let held = world.get::<DpiSyncHold>(w.window).is_some();
        if held {
            debug!(
                event = "relink_held",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope = w.scope,
                "整合待ちの札のある窓の倍率は、札が外れるフレームに合わせる"
            );
        }
        !held
    });
    // 台本のバルーンの付け直しは、続く descript の段の解き直しに任せる。
    rescale_windows(
        &mut VisibleOrHidden(source),
        seat,
        world,
        &windows,
        PlacementRoute::DisplayScaleChange,
    );
}

/// 差し替えの前の、スコープごとの標準の位置の材料。
pub(super) fn standard_sizes_before(
    world: &World,
    seat: GhostSeatId,
) -> BTreeMap<usize, StandardSizes> {
    let Some(windows) = seat_windows(world, seat) else {
        return BTreeMap::new();
    };
    windows
        .scopes()
        .filter_map(|scope| {
            let char_window = windows.char_window(scope)?;
            Some((scope, *world.get::<StandardSizes>(char_window)?))
        })
        .collect()
}

/// 差し替えの後始末の終わりに、差し替えた側の標準の位置の材料を新しい絵の採寸の大きさで書く。
///
/// 後始末の解き直しは今出している面の大きさを書くので、差し替えていない側は差し替えの前の材料へ戻す。
/// 窓は動かさない。測れなかったスコープは差し替えた窓の元の大きさで代える。
pub(super) fn write_swapped_standard_sizes(
    world: &mut World,
    seat: GhostSeatId,
    kind: SkinKind,
    before: &BTreeMap<usize, StandardSizes>,
    measured: &SwapNatives,
) {
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return;
    };
    for scope in windows.scopes() {
        let (Some(char_window), Some(balloon_window)) =
            (windows.char_window(scope), windows.balloon_window(scope))
        else {
            continue;
        };
        let swapped_window = match kind {
            SkinKind::Shell => char_window,
            SkinKind::Balloon => balloon_window,
        };
        let native = measured
            .get(&scope)
            .or_else(|| world.get::<NativeExtent>(swapped_window))
            .copied();
        let base = before
            .get(&scope)
            .or_else(|| world.get::<StandardSizes>(char_window))
            .copied();
        let (Some(native), Some(mut sizes)) = (native, base) else {
            error!(
                event = "standard_sizes_unwritten",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                ?kind,
                "差し替えた絵の大きさか前の材料が無いので、標準の位置の材料を今のまま残す"
            );
            continue;
        };
        match kind {
            SkinKind::Shell => sizes.char = native,
            SkinKind::Balloon => sizes.balloon = native,
        }
        world.entity_mut(char_window).insert(sizes);
    }
}

/// 着地の前の台本のバルーンの仮の標準を、キャラクターの窓と同じ比で直す。
fn rescale_unsettled(
    world: &mut World,
    seat: GhostSeatId,
    scopes: &BTreeSet<usize>,
    before: &DisplayScaling,
    after: &DisplayScaling,
) {
    let Some(windows) = seat_windows(world, seat).cloned() else {
        return;
    };
    for &scope in scopes {
        if let (Some(id), Some(c)) = (window_scope(scope), windows.char_window(scope)) {
            rescale_unsettled_standard(world, c, before.zooms(id).shell, after.zooms(id).shell);
        }
    }
}

fn fold_change(mut scaling: DisplayScaling, change: ScalingChange) -> DisplayScaling {
    match change {
        ScalingChange::Shell(zoom) => scaling.shell = zoom,
        ScalingChange::BalloonSync(on) => scaling.balloon_sync = on,
    }
    scaling
}

pub(super) fn seat_has_held_window(world: &World, seat: GhostSeatId) -> bool {
    seat_windows(world, seat).is_some_and(|windows| {
        windows.scopes().any(|scope| {
            [windows.char_window(scope), windows.balloon_window(scope)]
                .into_iter()
                .flatten()
                .any(|window| world.get::<DpiSyncHold>(window).is_some())
        })
    })
}

/// 全スコープの target へ新しい表示倍率を渡し、窓の今の DPI で描く倍率の変わる窓を、キャラクターを全部、その後にバルーンの順で返す。
fn pass_zooms_and_pick_changed<S: ZoomSource>(
    source: &mut S,
    world: &World,
    seat: GhostSeatId,
    before: &DisplayScaling,
    after: &DisplayScaling,
) -> Vec<RescaleWindow> {
    let Some(ghost_windows) = seat_windows(world, seat) else {
        return Vec::new();
    };
    let mut chars = Vec::new();
    let mut balloons = Vec::new();
    for scope in ghost_windows.scopes() {
        let Some(id) = window_scope(scope) else {
            continue;
        };
        let (old, new) = (before.zooms(id), after.zooms(id));
        source.set_zoom(shell_target(id), new.shell);
        source.set_zoom(balloon_target(id), new.balloon);
        let picks = [
            (
                ghost_windows.char_window(scope),
                GhostWindowKind::Char,
                old.shell,
                new.shell,
                &mut chars,
            ),
            (
                ghost_windows.balloon_window(scope),
                GhostWindowKind::Balloon,
                old.balloon,
                new.balloon,
                &mut balloons,
            ),
        ];
        for (window, kind, old, new, out) in picks {
            if let Some(window) = window
                && draw_scale_changes(world, window, old, new)
            {
                out.push(RescaleWindow {
                    window,
                    scope,
                    kind,
                    rule: ResizeRule::Anchor,
                });
            }
        }
    }
    chars.append(&mut balloons);
    chars
}

/// 窓の今の DPI で、表示倍率の変わりが描く倍率を変えるか（作者の基準は両辺で同じなので既定で比べる）。
fn draw_scale_changes(world: &World, window: Entity, old: DisplayZoom, new: DisplayZoom) -> bool {
    if old == new {
        return false;
    }
    let dpi = world.get::<DPI>(window).map(|d| (d.dpi_x, d.dpi_y));
    let scale = |zoom| derive_scale(ScalePolicy::new(DEFAULT_AUTHOR_DPI, zoom), dpi);
    scale(old) != scale(new)
}

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_tests.rs"]
mod tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_reseed_tests.rs"]
mod reseed_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_cap_tests.rs"]
mod cap_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_boot_match_tests.rs"]
mod boot_match_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_round_trip_tests.rs"]
mod round_trip_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_hidden_tests.rs"]
mod hidden_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_overlap_tests.rs"]
mod overlap_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_chain_tests.rs"]
mod chain_tests;

#[cfg(all(test, target_pointer_width = "64"))]
#[path = "display_scaling_notice_tests.rs"]
mod notice_tests;
