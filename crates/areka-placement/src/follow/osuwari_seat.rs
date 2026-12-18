//! お座りの状態の部品と、位置を書く道の振り分け口。
//!
//! 部品 [`OsuwariSeat`] を書くのはこのモジュールだけ。不変条件: 窓の `Anchored` が
//! `Anchor::Osuwari` のとき、かつそのときだけ [`OsuwariSeat`] が付く。

use areka_emo_compose::ScaleRatio;
use bevy_ecs::prelude::*;
use tracing::{info, warn};
use wintf::ecs::{DPI, Point, SizeI, WindowPos};

use super::super::basepos::{BaseposResolver, CanonDefaultBasepos};
use super::super::display_scaling::seat_display_scaling;
use super::super::osuwari_args::OsuwariSpec;
use super::super::reset_pos::DefaultPlacementBasis;
use super::super::seat::{GhostSeatId, seat_ghost_name};
use super::super::seat_windows::seat_state;
use super::super::spawn::GhostWindowMarker;
use super::super::sticky_group_ledger::StickyGroupLedger;
use super::super::windowposition::scale_signed;
use super::super::{AuthorDpi, scope_scaling};
use super::{
    Anchor, Anchored, AxisRatios, BalloonFollowTrigger, CharWindowMarker, MonitorChoice,
    MonitorDpiTable, MonitorKey, MonitorPick, MonitorSnapshot, PlacementRoute, PointPx, RectPx,
    SeatCause, SeatInput, SizePx, WindowPoints, apply_visibility_guard, clamp_grown_free_default,
    follow_balloon, follow_sticky_move, monitor_frames, project_anchor, seat_position,
};

/// 表示層が実際に絵に掛けた拡大率 k。areka-runtime が大きさの着地で押し込む。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownShellScale(pub ScaleRatio);

/// お座りの状態（窓ごと・保存しない）。
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct OsuwariSeat {
    pub spec: OsuwariSpec,
    /// 未決（起動の直後）は `None`。
    pub monitor: Option<MonitorKey>,
    pub ratio: AxisRatios,
    pub last_placed: Option<PointPx>,
    /// 組の子の記録を 1 回にする。
    pub child_noted: bool,
}

impl OsuwariSeat {
    /// オプションだけを持つ、まだ座っていない状態。
    pub fn new(spec: OsuwariSpec) -> Self {
        Self {
            spec,
            monitor: None,
            ratio: AxisRatios::default(),
            last_placed: None,
            child_noted: false,
        }
    }
}

/// 位置を書く原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceCause {
    Resit,
    Drag { cursor: PointPx },
    Script,
    Pattern,
}

/// 遷移の守りを当てるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardPolicy {
    Apply,
    Skip,
}

/// 窓への書き込みが通った後に確定する比率と前回の位置（台本の原因だけが持つ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SeatCommit {
    ratio: AxisRatios,
    last_placed: PointPx,
}

/// 振り分け口の答え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub position: PointPx,
    pub guard: GuardPolicy,
    /// 台本の原因でお座りの窓を座らせたときだけ `Some`。書き込みが通ったら [`commit_osuwari_move`] へ渡す。
    pub commit: Option<SeatCommit>,
}

/// 位置を書く道の振り分け口。辺と free は辺への射影、お座りはお座りの計算。
pub fn place_anchored(
    world: &mut World,
    window: Entity,
    anchor: Anchor,
    raw: PointPx,
    size: SizePx,
    cause: PlaceCause,
) -> Placed {
    match anchor {
        Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free => Placed {
            position: project_anchor(anchor, raw, size, world.get_resource::<MonitorSnapshot>()),
            guard: GuardPolicy::Apply,
            commit: None,
        },
        Anchor::Osuwari => place_osuwari(world, window, raw, size, cause),
    }
}

/// 大きさの変化で書く位置。振り分け口を座り直しで通し、守りが要る向きだけ遷移の守りと大きく育った free の寄せを当てる。
pub(super) fn plan_resize_position(
    world: &mut World,
    window: Entity,
    anchor: Anchor,
    route: PlacementRoute,
    old_rect: Option<RectPx>,
    raw: PointPx,
    size: SizePx,
) -> PointPx {
    let placed = place_anchored(world, window, anchor, raw, size, PlaceCause::Resit);
    match placed.guard {
        GuardPolicy::Skip => placed.position,
        GuardPolicy::Apply => {
            let guarded = apply_visibility_guard(
                window,
                route,
                world.get_resource::<MonitorSnapshot>(),
                old_rect,
                raw,
                placed.position,
                size,
            );
            clamp_grown_free_default(world, window, anchor, route, guarded, size)
        }
    }
}

/// 大きさの変化で書いた後の随伴。バルーンはふだんの決まりで付いて動き、お座りの組の親なら組の子も同じ量だけ動く。
pub(super) fn follow_after_resize(
    world: &mut World,
    window: Entity,
    from: PointPx,
    to: PointPx,
    route: PlacementRoute,
) {
    follow_balloon(
        world,
        window,
        Point { x: to.x, y: to.y },
        BalloonFollowTrigger::Placement(route),
    );
    match world.get::<Anchored>(window).map(|a| a.0) {
        Some(Anchor::Osuwari) => {}
        Some(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free) | None => {
            return;
        }
    }
    let who = Who::of(world, window);
    if let (Some(seat), Some(scope)) = (who.seat, who.scope.and_then(|s| u32::try_from(s).ok()))
        && !is_sticky_child(world, seat, scope)
    {
        let delta = PointPx {
            x: to.x.saturating_sub(from.x),
            y: to.y.saturating_sub(from.y),
        };
        follow_sticky_move(world, seat, scope, delta);
    }
}

/// 台本の原因で座らせた窓の比率と前回の位置を、窓への書き込みが通った後に確定する。
pub fn commit_osuwari_move(world: &mut World, window: Entity, commit: SeatCommit) {
    if let Some(mut seat) = world.get_mut::<OsuwariSeat>(window) {
        seat.ratio = commit.ratio;
        seat.last_placed = Some(commit.last_placed);
        return;
    }
    let who = Who::of(world, window);
    warn!(
        event = "osuwari_seat_missing",
        seat = who.seat_no(),
        ghost = who.ghost(world),
        scope = who.scope,
        "お座りの状態が無いので比率と前回の位置を確定しない"
    );
}

/// 組の子か（組の中でスコープ番号がいちばん小さい窓が親・組に入っていない窓は子でない）。
pub fn is_sticky_child(world: &World, seat: GhostSeatId, scope: u32) -> bool {
    seat_state::<StickyGroupLedger>(world, seat)
        .and_then(|ledger| ledger.group_of(scope))
        .and_then(|group| group.members.first())
        .is_some_and(|&parent| parent != scope)
}

struct Who {
    seat: Option<GhostSeatId>,
    scope: Option<usize>,
}

impl Who {
    fn of(world: &World, window: Entity) -> Self {
        Self {
            seat: world.get::<GhostWindowMarker>(window).map(|m| m.seat),
            scope: world.get::<CharWindowMarker>(window).map(|m| m.scope),
        }
    }

    fn seat_no(&self) -> Option<u32> {
        self.seat.map(GhostSeatId::get)
    }

    fn ghost(&self, world: &World) -> String {
        self.seat
            .map(|seat| seat_ghost_name(world, seat).to_owned())
            .unwrap_or_default()
    }

    fn is_child(&self, world: &World) -> bool {
        match (self.seat, self.scope.and_then(|s| u32::try_from(s).ok())) {
            (Some(seat), Some(scope)) => is_sticky_child(world, seat, scope),
            _ => false,
        }
    }
}

fn place_osuwari(
    world: &mut World,
    window: Entity,
    raw: PointPx,
    size: SizePx,
    cause: PlaceCause,
) -> Placed {
    let unchanged = Placed {
        position: raw,
        guard: GuardPolicy::Skip,
        commit: None,
    };
    let who = Who::of(world, window);
    let Some(seat) = world.get::<OsuwariSeat>(window).cloned() else {
        warn!(
            event = "osuwari_seat_missing",
            seat = who.seat_no(),
            ghost = who.ghost(world),
            scope = who.scope,
            "向きがお座りなのにお座りの状態が無いので位置を変えない"
        );
        return unchanged;
    };
    if who.is_child(world) {
        if !seat.child_noted {
            info!(
                event = "osuwari_sticky_child",
                seat = who.seat_no(),
                ghost = who.ghost(world),
                scope = who.scope,
                "組の子なのでお座りを当てない"
            );
            if let Some(mut s) = world.get_mut::<OsuwariSeat>(window) {
                s.child_noted = true;
            }
        }
        return unchanged;
    }

    let center = window_center(world, window, raw, size);
    let kept = match seat.monitor {
        Some(key) => MonitorChoice::Kept { key, center },
        None => MonitorChoice::At(center),
    };
    let (monitor, seat_cause, deferred) = match cause {
        PlaceCause::Resit => (kept, SeatCause::Resit, false),
        PlaceCause::Drag { cursor } => (
            MonitorChoice::At(cursor),
            SeatCause::Moved {
                raw,
                remember: true,
            },
            false,
        ),
        PlaceCause::Script => (
            kept,
            SeatCause::Moved {
                raw,
                remember: true,
            },
            true,
        ),
        PlaceCause::Pattern => (
            kept,
            SeatCause::Moved {
                raw,
                remember: false,
            },
            false,
        ),
    };
    let frames = match (
        world.get_resource::<MonitorSnapshot>(),
        world.get_resource::<MonitorDpiTable>(),
    ) {
        (Some(snapshot), Some(table)) => monitor_frames(snapshot, table),
        _ => Vec::new(),
    };
    let k = shell_scale(world, window, &who);
    let base = CanonDefaultBasepos.basepos(SizeI {
        width: size.w,
        height: size.h,
    });
    let input = SeatInput {
        frames: &frames,
        monitor,
        size,
        points: WindowPoints {
            base,
            osuwari: base,
        },
        spec: &seat.spec,
        offset_px: PointPx {
            x: scale_signed(seat.spec.x, k),
            y: scale_signed(seat.spec.y, k),
        },
        ratio: seat.ratio,
        last_placed: seat.last_placed,
    };
    let outcome = match seat_position(&input, seat_cause) {
        Ok(outcome) => outcome,
        Err(reason) => {
            warn!(
                event = "osuwari_refused",
                seat = who.seat_no(),
                ghost = who.ghost(world),
                scope = who.scope,
                reason = ?reason,
                monitors = frames.len(),
                w = size.w,
                h = size.h,
                "モニタが無いか窓の大きさが分からないので座らせない"
            );
            return unchanged;
        }
    };
    let replaced = match outcome.pick {
        MonitorPick::SameHandle | MonitorPick::SameBounds | MonitorPick::PointInside => false,
        MonitorPick::ContainsCenter | MonitorPick::Primary => true,
    };
    if replaced {
        warn!(
            event = "osuwari_monitor_replaced",
            seat = who.seat_no(),
            ghost = who.ghost(world),
            scope = who.scope,
            pick = ?outcome.pick,
            monitor = outcome.monitor.id.0,
            "控えたモニタが見つからないので別のモニタに座らせる"
        );
    }
    let commit = SeatCommit {
        ratio: outcome.ratio,
        last_placed: outcome.position,
    };
    if let Some(mut s) = world.get_mut::<OsuwariSeat>(window) {
        s.monitor = Some(outcome.monitor);
        if !deferred {
            s.ratio = commit.ratio;
            s.last_placed = Some(commit.last_placed);
        }
    }
    Placed {
        position: outcome.position,
        guard: GuardPolicy::Skip,
        commit: deferred.then_some(commit),
    }
}

/// 窓の今の位置に `size` で置いた矩形の中心（位置が読めなければ `raw` に置く）。
fn window_center(world: &World, window: Entity, raw: PointPx, size: SizePx) -> PointPx {
    let at = world
        .get::<WindowPos>(window)
        .and_then(|wp| wp.position)
        .map_or(raw, |p| PointPx { x: p.x, y: p.y });
    PointPx {
        x: at.x.saturating_add(size.w / 2),
        y: at.y.saturating_add(size.h / 2),
    }
}

/// `--x=`・`--y=` に掛ける k。部品が無い（まだ一度も着地していない）窓だけ、窓の DPI・席の表示倍率・
/// シェルの作者基準 DPI から導く。
fn shell_scale(world: &World, window: Entity, who: &Who) -> ScaleRatio {
    if let Some(shown) = world.get::<ShownShellScale>(window) {
        return shown.0;
    }
    let dpi = world
        .get::<DPI>(window)
        .map(|dpi| u32::from(dpi.dpi_x))
        .filter(|&dpi| dpi > 0);
    let basis = who
        .seat
        .and_then(|seat| seat_state::<DefaultPlacementBasis>(world, seat));
    let scope = who.scope.and_then(|s| u32::try_from(s).ok());
    match (who.seat, scope, dpi, basis) {
        (Some(seat), Some(scope), Some(dpi), Some(basis)) => {
            let author = AuthorDpi {
                shell: basis.source.shell_author_dpi(),
                balloon: basis.balloon.author_dpi,
            };
            scope_scaling(dpi, author, seat_display_scaling(world, seat).zooms(scope)).shell
        }
        _ => {
            warn!(
                event = "osuwari_scale_unknown",
                seat = who.seat_no(),
                ghost = who.ghost(world),
                scope = who.scope,
                has_dpi = dpi.is_some(),
                has_basis = basis.is_some(),
                "拡大率 k が分からないので等倍でずれを換算する"
            );
            ScaleRatio::ONE
        }
    }
}
