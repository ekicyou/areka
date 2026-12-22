//! お座りの状態の部品と、位置を書く道の振り分け口。
//!
//! 部品 [`OsuwariSeat`] を付け外しするのも書くのもこのモジュール（`target` と `last_sat` だけは相手を選ぶ側が書き、
//! 相手が変わったら `clip` も `Clear` に戻す）。不変条件: 窓の `Anchored` が
//! `Anchor::Osuwari` のとき、かつそのときだけ [`OsuwariSeat`] が付く。

use areka_emo_compose::ScaleRatio;
use areka_emo_present::presenter::ShownOsuwariPoint;
use bevy_ecs::prelude::*;
use tracing::{info, warn};
use wintf::ecs::window::WindowId;
use wintf::ecs::{DPI, Point, SizeI, WindowHandle, WindowPos};

use super::super::basepos::{BaseposResolver, CanonDefaultBasepos};
use super::super::config::Alignment;
use super::super::display_scaling::seat_display_scaling;
use super::super::osuwari_args::{OsuwariNote, OsuwariSpec, parse_descript_osuwari};
use super::super::reset_pos::DefaultPlacementBasis;
use super::super::seat::{GhostSeatId, seat_ghost_name};
use super::super::seat_windows::{seat_state, seat_windows};
use super::super::spawn::GhostWindowMarker;
use super::super::sticky_group_ledger::StickyGroupLedger;
use super::super::windowposition::scale_signed;
use super::super::{AuthorDpi, scope_scaling};
use super::osuwari_geometry::center_of;
use super::osuwari_watch::acquire_osuwari_target;
use super::sticky_follow::follow_sticky_seat_unborn;
use super::{
    Anchor, AnchorSource, Anchored, AxisRatios, BalloonFollow, BalloonFollowTrigger,
    CharWindowMarker, ClipState, DpiSyncHold, MonitorChoice, MonitorDpiTable, MonitorKey,
    MonitorPick, MonitorSnapshot, PlacementRoute, PointPx, RectPx, SeatCause, SeatInput,
    SeatTarget, SeatedOn, SizePx, StickyStep, WindowPoints, apply_visibility_guard,
    clamp_grown_free_default, follow_balloon, follow_sticky_move, is_char_dragging, monitor_frames,
    project_anchor, resize_window_to, scale_point, seat_position, sync_drag_writer,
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
    /// 今の相手の窓（相手が無ければ `None`）。
    pub target: Option<SeatTarget>,
    /// 直前に座れた窓（`--target=active`）。
    pub last_sat: Option<WindowId>,
    pub clip: ClipState,
    pub seated: SeatedOn,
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
            target: None,
            last_sat: None,
            clip: ClipState::Clear,
            seated: SeatedOn::Base,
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

/// 1 回の計算の結果のうち状態へ書く分（台本の原因では、窓への書き込みが通った後に確定する）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SeatCommit {
    ratio: AxisRatios,
    last_placed: PointPx,
    size: SizePx,
    /// 計算したときの相手。
    target: Option<SeatTarget>,
    /// 進めた見切れの状態（変わらないか、進めない計算なら `None`）。
    clip: Option<ClipState>,
    seated: SeatedOn,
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
    follow_sticky_children(world, window, from, to, false);
}

/// お座りの組の親を動かした量だけ組の子を動かす。`parent_unborn` は親がまだ作られていない（起動・後から足した窓）とき。
fn follow_sticky_children(
    world: &mut World,
    window: Entity,
    from: PointPx,
    to: PointPx,
    parent_unborn: bool,
) {
    let who = Who::of(world, window);
    if let (Some(seat), Some(scope)) = (who.seat, who.scope.and_then(|s| u32::try_from(s).ok()))
        && !is_sticky_child(world, seat, scope)
    {
        let delta = PointPx {
            x: to.x.saturating_sub(from.x),
            y: to.y.saturating_sub(from.y),
        };
        match parent_unborn {
            true => follow_sticky_seat_unborn(world, seat, scope, delta),
            false => follow_sticky_move(world, seat, scope, delta, StickyStep::Final),
        }
    }
}

/// 台本の原因で座らせた窓の比率・前回の位置・見切れの状態を、窓への書き込みが通った後に確定する。
pub fn commit_osuwari_move(world: &mut World, window: Entity, commit: SeatCommit) {
    if write_seat(world, window, commit) {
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

/// 計算の結果を状態の部品へ書く。部品が無ければ偽。座る所か見切れの状態が変わったら 1 行残す。
fn write_seat(world: &mut World, window: Entity, commit: SeatCommit) -> bool {
    let Some(mut seat) = world.get_mut::<OsuwariSeat>(window) else {
        return false;
    };
    seat.ratio = commit.ratio;
    seat.last_placed = Some(commit.last_placed);
    // 移動の途中で相手が変わったら、前の相手での状態で上書きすると着いた後の座り直しが新しい相手を断る。
    if seat.target != commit.target {
        return true;
    }
    let before = (seat.seated, seat.clip);
    seat.seated = commit.seated;
    seat.clip = commit.clip.unwrap_or(seat.clip);
    let after = (seat.seated, seat.clip);
    if after != before {
        let who = Who::of(world, window);
        info!(
            event = "osuwari_seated",
            seat = who.seat_no(),
            ghost = who.ghost(world),
            scope = who.scope,
            on = match after.0 {
                SeatedOn::Target => "target",
                SeatedOn::Base => "base",
            },
            clip = ?after.1,
            target = ?commit.target.map(|t| t.frame),
            x = commit.last_placed.x,
            y = commit.last_placed.y,
            w = commit.size.w,
            h = commit.size.h,
            "お座りの座る所か見切れの状態が変わった"
        );
    }
    true
}

/// お座りを始める。組の子なら当てずに偽。指定し直しは直前に座れた窓だけを引き継ぎ、前の比率は引き継がない。
///
/// 相手の窓をこの場で決め、今の大きさのまま大きさの変化の一本道で座らせる。大きさが読めないかドラッグ中なら向きだけ変え、
/// 座らせるのは次に位置を書く道に回す。
pub fn begin_osuwari(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    window: Entity,
    spec: OsuwariSpec,
    by_script: bool,
    notes: &[OsuwariNote],
) -> bool {
    let ghost = seat_ghost_name(world, seat).to_owned();
    let source = if by_script { "script" } else { "descript" };
    if is_sticky_child(world, seat, scope) {
        info!(
            event = "osuwari_sticky_child",
            seat = %seat,
            ghost,
            scope,
            source,
            "組の子なのでお座りを当てない"
        );
        return false;
    }
    warn_ignored_options(seat, &ghost, scope, notes);
    let descript = match (by_script, world.get::<AnchorSource>(window)) {
        (false, _) => Anchor::Osuwari,
        (true, Some(s)) => s.descript,
        (true, None) => {
            warn!(
                event = "osuwari_source_missing",
                seat = %seat,
                ghost,
                scope,
                "吸着の向きの出どころが無いので descript の向きを free とみなす"
            );
            Anchor::Free
        }
    };
    info!(
        event = "osuwari_started",
        seat = %seat,
        ghost,
        scope,
        source,
        options = ?spec,
        "お座りを始めた"
    );
    // `target` は前と比べて変化を 1 行だけ記録するために写し、すぐ下で決め直す。
    let (target, last_sat) = world
        .get::<OsuwariSeat>(window)
        .map_or((None, None), |before| (before.target, before.last_sat));
    world.entity_mut(window).insert((
        Anchored(Anchor::Osuwari),
        AnchorSource {
            descript,
            by_script,
        },
        OsuwariSeat {
            target,
            last_sat,
            ..OsuwariSeat::new(spec)
        },
    ));
    sync_drag_writer(world);
    acquire_osuwari_target(world, window);
    resit_now(world, window, PlacementRoute::MoveCue);
    true
}

/// descript のお座りを組の子に当てる。状態の部品を新しく付けるが座らせず、組の子の記録はここで 1 回だけ出す。
pub(crate) fn attach_osuwari_unseated(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    window: Entity,
    spec: OsuwariSpec,
    notes: &[OsuwariNote],
) {
    let ghost = seat_ghost_name(world, seat).to_owned();
    warn_ignored_options(seat, &ghost, scope, notes);
    info!(
        event = "osuwari_sticky_child",
        seat = %seat,
        ghost,
        scope,
        source = "descript",
        "組の子なのでお座りの部品だけ付けて座らせない"
    );
    world.entity_mut(window).insert((
        Anchored(Anchor::Osuwari),
        AnchorSource {
            descript: Anchor::Osuwari,
            by_script: false,
        },
        OsuwariSeat {
            child_noted: true,
            ..OsuwariSeat::new(spec)
        },
    ));
    sync_drag_writer(world);
}

/// descript がお座りの窓のうち、まだ始めていない窓すべてでお座りを始める（起動と後から足した窓）。
///
/// 読めなかった項目はここで記録する。組の子には状態の部品だけを付けて座らせない。
pub fn begin_descript_osuwari(world: &mut World, seat: GhostSeatId) {
    let Some(gw) = seat_windows(world, seat) else {
        warn!(
            event = "osuwari_descript_skipped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "no_ghost_windows",
            "席の窓の表が無いので descript のお座りを始めない"
        );
        return;
    };
    let pending: Vec<(usize, Entity)> = gw
        .scopes()
        .filter_map(|scope| Some((scope, gw.char_window(scope)?)))
        .filter(
            |&(_, window)| match world.get::<Anchored>(window).map(|a| a.0) {
                Some(Anchor::Osuwari) => world.get::<OsuwariSeat>(window).is_none(),
                Some(
                    Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free,
                )
                | None => false,
            },
        )
        .collect();
    if pending.is_empty() {
        return;
    }
    let config = seat_state::<DefaultPlacementBasis>(world, seat)
        .map(DefaultPlacementBasis::placement_config);
    for (scope, window) in pending {
        // スコープの番号は窓の上限の内なので u32 に収まる。
        let scope_no = scope as u32;
        let alignment = config
            .as_ref()
            .and_then(|c| c.scopes.get(&scope))
            .map(|s| &s.alignment);
        let (spec, notes) = match alignment {
            Some(Alignment::Osuwari(raw)) => parse_descript_osuwari(raw),
            Some(Alignment::Bottom | Alignment::Free | Alignment::Seam(_)) | None => {
                warn!(
                    event = "osuwari_descript_value_missing",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    scope,
                    "向きはお座りなのに descript のお座りの値が無いので既定のオプションで始める"
                );
                (OsuwariSpec::default(), Vec::new())
            }
        };
        if is_sticky_child(world, seat, scope_no) {
            attach_osuwari_unseated(world, seat, scope_no, window, spec, &notes);
        } else {
            begin_osuwari(world, seat, scope_no, window, spec, false, &notes);
        }
    }
}

fn warn_ignored_options(seat: GhostSeatId, ghost: &str, scope: u32, notes: &[OsuwariNote]) {
    for note in notes {
        warn!(
            event = "osuwari_option_ignored",
            seat = %seat,
            ghost,
            scope,
            option = %note.option,
            value = %note.value,
            reason = ?note.reason,
            "読めないお座りのオプションを捨てて既定の値で続ける"
        );
    }
}

/// お座りを止め、向きを `to` にする（窓は動かさない）。
pub fn end_osuwari(world: &mut World, window: Entity, to: Anchor, by_script: bool) {
    let descript = world.get::<AnchorSource>(window).map_or(to, |s| s.descript);
    world.entity_mut(window).remove::<OsuwariSeat>().insert((
        Anchored(to),
        AnchorSource {
            descript,
            by_script,
        },
    ));
    sync_drag_writer(world);
    let who = Who::of(world, window);
    info!(
        event = "osuwari_stopped",
        seat = who.seat_no(),
        ghost = who.ghost(world),
        scope = who.scope,
        to = ?to,
        "お座りを止めた"
    );
}

/// 今の大きさのまま座り直す。`clear_ratio` が真なら覚えた比率を消す。書いたら真。
pub fn resit_osuwari(
    world: &mut World,
    window: Entity,
    clear_ratio: bool,
    route: PlacementRoute,
) -> bool {
    if clear_ratio && let Some(mut seat) = world.get_mut::<OsuwariSeat>(window) {
        seat.ratio = AxisRatios::default();
    }
    resit_now(world, window, route)
}

/// descript のお座りのオプション（記録は出さない）。descript がお座りでなければ `None`。
pub fn descript_osuwari_spec(world: &World, seat: GhostSeatId, scope: u32) -> Option<OsuwariSpec> {
    let config = seat_state::<DefaultPlacementBasis>(world, seat)?.placement_config();
    match &config.scopes.get(&usize::try_from(scope).ok()?)?.alignment {
        Alignment::Osuwari(raw) => Some(parse_descript_osuwari(raw).0),
        Alignment::Bottom | Alignment::Free | Alignment::Seam(_) => None,
    }
}

fn resit_now(world: &mut World, window: Entity, route: PlacementRoute) -> bool {
    let who = Who::of(world, window);
    if is_char_dragging(world, window) {
        info!(
            event = "osuwari_seat_deferred",
            seat = who.seat_no(),
            ghost = who.ghost(world),
            scope = who.scope,
            reason = "dragging",
            "ドラッグ中なので今は座らせず、ドラッグの終わりに座らせる"
        );
        return false;
    }
    let Some(size) = world
        .get::<WindowPos>(window)
        .and_then(|wp| wp.size)
        .filter(|s| s.width > 0 && s.height > 0)
    else {
        warn!(
            event = "osuwari_seat_deferred",
            seat = who.seat_no(),
            ghost = who.ghost(world),
            scope = who.scope,
            reason = "char_size_unknown",
            "窓の大きさが読めないので今は座らせない"
        );
        return false;
    };
    let size = SizePx {
        w: size.width,
        h: size.height,
    };
    if world.get::<WindowHandle>(window).is_none() {
        return seat_unborn(world, window, size);
    }
    resize_window_to(world, window, size, route)
}

/// まだ作られていない窓を座らせる。キャラクターとバルーンの位置を、作る前の初期値として直に書く。
fn seat_unborn(world: &mut World, window: Entity, size: SizePx) -> bool {
    let Some(at) = world.get::<WindowPos>(window).and_then(|wp| wp.position) else {
        let who = Who::of(world, window);
        warn!(
            event = "osuwari_seat_deferred",
            seat = who.seat_no(),
            ghost = who.ghost(world),
            scope = who.scope,
            reason = "char_position_unknown",
            "作る前の窓の位置が読めないので今は座らせない"
        );
        return false;
    };
    let raw = PointPx { x: at.x, y: at.y };
    let to = place_osuwari(world, window, raw, size, PlaceCause::Resit).position;
    write_unborn_position(world, window, to);
    follow_sticky_children(world, window, raw, to, true);
    to != raw
}

/// まだ作られていない窓の位置を、作る前の初期値として直に書く。バルーンは今の追従のずれで付いて決まる。
pub(super) fn write_unborn_position(world: &mut World, window: Entity, to: PointPx) {
    if let Some(mut wp) = world.get_mut::<WindowPos>(window) {
        wp.position = Some(Point { x: to.x, y: to.y });
    }
    if let Some(follow) = world.get::<BalloonFollow>(window).copied()
        && let Some(mut wp) = world.get_mut::<WindowPos>(follow.balloon)
    {
        wp.position = Some(Point {
            x: to.x.saturating_add(follow.offset().x),
            y: to.y.saturating_add(follow.offset().y),
        });
    }
}

/// 組の子か（組の中でスコープ番号がいちばん小さい窓が親・組に入っていない窓は子でない）。
pub fn is_sticky_child(world: &World, seat: GhostSeatId, scope: u32) -> bool {
    sticky_parent(world, seat, scope).is_some()
}

/// 組の子なら、組の親のスコープ。
pub(super) fn sticky_parent(world: &World, seat: GhostSeatId, scope: u32) -> Option<u32> {
    let group = seat_state::<StickyGroupLedger>(world, seat)?.group_of(scope)?;
    group.members.first().copied().filter(|&p| p != scope)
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

    let at = window_rect(world, window, raw, size);
    let target = seat.target.map(|t| t.frame);
    let kept = match seat.monitor {
        Some(key) => MonitorChoice::Kept {
            key,
            center: center_of(at),
        },
        None => MonitorChoice::OfWindow(at),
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
    let input = SeatInput {
        frames: &frames,
        monitor: target.map_or(monitor, MonitorChoice::OfTarget),
        target,
        size,
        points: window_points(world, window, size),
        spec: &seat.spec,
        offset_px: PointPx {
            x: scale_signed(seat.spec.x, k),
            y: scale_signed(seat.spec.y, k),
        },
        ratio: seat.ratio,
        last_placed: seat.last_placed,
        clip: seat.clip,
        window_dpi: window_dpi(world, window).unwrap_or(0),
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
        MonitorPick::SameHandle
        | MonitorPick::SameBounds
        | MonitorPick::PointInside
        | MonitorPick::Overlaps
        | MonitorPick::OfTarget => false,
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
        size,
        target: seat.target,
        clip: Some(outcome.clip).filter(|&clip| {
            clip != seat.clip && (target.is_none() || drawn_at_current_dpi(world, window, &who))
        }),
        seated: outcome.seated,
    };
    if let Some(mut s) = world.get_mut::<OsuwariSeat>(window) {
        // 相手が無くなった次の計算は、窓が居るモニタから決め直す。
        s.monitor = target.is_none().then_some(outcome.monitor);
    }
    if !deferred {
        write_seat(world, window, commit);
    }
    Placed {
        position: outcome.position,
        guard: GuardPolicy::Skip,
        commit: deferred.then_some(commit),
    }
}

/// 窓の合わせる点。お座りの点は、表示中の面が書いた軸だけを今の大きさへ写し、残りの軸は基準位置と同じにする。
fn window_points(world: &World, window: Entity, size: SizePx) -> WindowPoints {
    let base = CanonDefaultBasepos.basepos(SizeI {
        width: size.w,
        height: size.h,
    });
    let osuwari = world
        .get::<ShownOsuwariPoint>(window)
        .map_or(base, |shown| {
            let axis = |native: Option<i32>, native_len: u32, len, mirrored, unwritten| {
                native
                    .filter(|_| native_len > 0)
                    .map_or(unwritten, |n| scale_point(n, native_len, len, mirrored))
            };
            PointPx {
                x: axis(shown.x, shown.native.0, size.w, shown.mirrored.0, base.x),
                y: axis(shown.y, shown.native.1, size.h, shown.mirrored.1, base.y),
            }
        });
    WindowPoints { base, osuwari }
}

/// 窓の今の位置に `size` で置いた矩形（位置が読めなければ `raw` に置く）。
fn window_rect(world: &World, window: Entity, raw: PointPx, size: SizePx) -> RectPx {
    let at = world
        .get::<WindowPos>(window)
        .and_then(|wp| wp.position)
        .map_or(raw, |p| PointPx { x: p.x, y: p.y });
    RectPx {
        left: at.x,
        top: at.y,
        right: at.x.saturating_add(size.w),
        bottom: at.y.saturating_add(size.h),
    }
}

/// `--x=`・`--y=` に掛ける k。部品が無い（まだ一度も着地していない）窓だけ、窓の DPI から導く。
fn shell_scale(world: &World, window: Entity, who: &Who) -> ScaleRatio {
    if let Some(shown) = world.get::<ShownShellScale>(window) {
        return shown.0;
    }
    scale_at_current_dpi(world, window, who).unwrap_or_else(|| {
        warn!(
            event = "osuwari_scale_unknown",
            seat = who.seat_no(),
            ghost = who.ghost(world),
            scope = who.scope,
            has_dpi = window_dpi(world, window).is_some(),
            has_basis = placement_basis(world, who).is_some(),
            "拡大率 k が分からないので等倍でずれを換算する"
        );
        ScaleRatio::ONE
    })
}

/// 窓の大きさと絵の拡大率が、今の窓の DPI のものか（偽の間は見切れの状態を進めない）。
///
/// DPI は大きさより先に、[`ShownShellScale`] は大きさの着地の後に届く。古い大きさか古い k で
/// 「収まった」と判じると、相手と基準の行き来を見落とす。k が合わないまま残るのは、描き直していない窓
/// （面を隠している・描き直しに失敗した）だけで、その間は DPI が変わっても大きさが変わらないので行き来は
/// 起きない。次に描けたときに k がそろう。k を比べられない窓は真。
fn drawn_at_current_dpi(world: &World, window: Entity, who: &Who) -> bool {
    if world.get::<DpiSyncHold>(window).is_some() {
        return false;
    }
    let Some(shown) = world.get::<ShownShellScale>(window) else {
        return true;
    };
    scale_at_current_dpi(world, window, who).is_none_or(|k| k == shown.0)
}

/// 窓の DPI・席の表示倍率・シェルの作者基準 DPI から導く k。材料が欠けていれば `None`。
fn scale_at_current_dpi(world: &World, window: Entity, who: &Who) -> Option<ScaleRatio> {
    let (seat, dpi) = (who.seat?, window_dpi(world, window)?);
    let scope = u32::try_from(who.scope?).ok()?;
    let basis = placement_basis(world, who)?;
    let author = AuthorDpi {
        shell: basis.source.shell_author_dpi(),
        balloon: basis.balloon.author_dpi,
    };
    Some(scope_scaling(dpi, author, seat_display_scaling(world, seat).zooms(scope)).shell)
}

fn window_dpi(world: &World, window: Entity) -> Option<u32> {
    world
        .get::<DPI>(window)
        .map(|dpi| u32::from(dpi.dpi_x))
        .filter(|&dpi| dpi > 0)
}

fn placement_basis<'w>(world: &'w World, who: &Who) -> Option<&'w DefaultPlacementBasis> {
    seat_state::<DefaultPlacementBasis>(world, who.seat?)
}
