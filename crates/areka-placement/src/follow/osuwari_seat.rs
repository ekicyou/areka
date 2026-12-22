//! お座りの状態の部品と、位置を書く道の振り分け口。
//!
//! 部品 [`OsuwariSeat`] を書くのはこのモジュールだけ。不変条件: 窓の `Anchored` が
//! `Anchor::Osuwari` のとき、かつそのときだけ [`OsuwariSeat`] が付く。

use areka_emo_compose::ScaleRatio;
use bevy_ecs::prelude::*;
use tracing::{info, warn};
use wintf::ecs::{DPI, Point, SizeI, WindowHandle, WindowPos};

use super::super::basepos::{BaseposResolver, CanonDefaultBasepos};
use super::super::config::Alignment;
use super::super::display_scaling::seat_display_scaling;
use super::super::osuwari_args::{OsuwariNote, OsuwariSpec, OsuwariTarget, parse_descript_osuwari};
use super::super::reset_pos::DefaultPlacementBasis;
use super::super::seat::{GhostSeatId, seat_ghost_name};
use super::super::seat_windows::{seat_state, seat_windows};
use super::super::spawn::GhostWindowMarker;
use super::super::sticky_group_ledger::StickyGroupLedger;
use super::super::windowposition::scale_signed;
use super::super::{AuthorDpi, scope_scaling};
use super::sticky_follow::follow_sticky_seat_unborn;
use super::{
    Anchor, AnchorSource, Anchored, AxisRatios, BalloonFollow, BalloonFollowTrigger,
    CharWindowMarker, ClipState, MonitorChoice, MonitorDpiTable, MonitorKey, MonitorPick,
    MonitorSnapshot, PlacementRoute, PointPx, RectPx, SeatCause, SeatInput, SizePx, StickyStep,
    WindowPoints, apply_visibility_guard, clamp_grown_free_default, follow_balloon,
    follow_sticky_move, is_char_dragging, monitor_frames, project_anchor, resize_window_to,
    seat_position, sync_drag_writer,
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

/// お座りを始める。組の子なら当てずに偽。指定し直しは前の比率を引き継がない。
///
/// 今の大きさのまま大きさの変化の一本道で座らせる。大きさが読めないかドラッグ中なら向きだけ変え、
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
    match spec.target {
        OsuwariTarget::Fix => {}
        OsuwariTarget::Active | OsuwariTarget::Title(_) | OsuwariTarget::Handle(_) => info!(
            event = "osuwari_no_target_search",
            seat = %seat,
            ghost,
            scope,
            target = ?spec.target,
            "相手の窓は探さず、基準の矩形に座る"
        ),
    }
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
    world.entity_mut(window).insert((
        Anchored(Anchor::Osuwari),
        AnchorSource {
            descript,
            by_script,
        },
        OsuwariSeat::new(spec),
    ));
    sync_drag_writer(world);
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
        target: None,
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
        clip: ClipState::default(),
        window_dpi: world
            .get::<DPI>(window)
            .map_or(0, |dpi| u32::from(dpi.dpi_x)),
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
