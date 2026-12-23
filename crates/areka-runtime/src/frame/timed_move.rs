//! 時間つきの移動の始まり・途中・終わりを、配置の口で窓へ書く。

use std::collections::BTreeMap;

use areka_emo_compose::ScaleRatio;
use areka_kanade::talk::FlowId;
use areka_placement::chain_finalize::ScriptPlaced;
use areka_placement::diag::PlacementRoute;
use areka_placement::dpi_sync::{self, DpiSyncHold, HoldSite};
use areka_placement::follow::{
    PlaceCause, StickyStep, follow_sticky_move, move_window_to, place_anchored,
};
use areka_placement::resolver::{Anchor, PointPx};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use dola::{TimePoint, TimeSpan};
use tracing::{debug, info};
use wintf::ecs::{WindowDragging, WindowPos};

use super::dpi::reproject_char_window_at_current_size;
use super::timed_core::{Channel, TimedCore, Transition};
use crate::move_cue::{
    CueStamp, MotionSpec, MoveDestination, MoveDirective, MoveMode, ReleaseToken, land_move,
    resolve_move_destination,
};

/// 移動の終わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveEndKind {
    Arrived,
    Canceled,
    Replaced,
    Dragged,
    /// 相手の窓が無い（位置と残りは意味を持たない）。
    Missing,
}

impl MoveEndKind {
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::Arrived => "arrived",
            Self::Canceled => "canceled",
            Self::Replaced => "replaced",
            Self::Dragged => "dragged",
            Self::Missing => "target_missing",
        }
    }
}

/// 終わった移動の知らせの種。
#[derive(Debug, PartialEq)]
pub(crate) struct MoveEnded {
    pub(crate) scope: u32,
    pub(crate) kind: MoveEndKind,
    pub(crate) mode: MoveMode,
    pub(crate) stamp: CueStamp,
    /// 終わったときの窓の左上（窓が無ければ `None`）。
    pub(crate) position: Option<PointPx>,
    /// 始まりに決めた行き先 − `position`（窓が無ければ `None`）。
    pub(crate) remaining: Option<PointPx>,
    /// 終わった時刻 − 発火時刻。
    pub(crate) elapsed: TimeSpan,
    /// 同期の移動の区切りを解く札（知らせを送る側が使う）。
    pub(crate) release: Option<ReleaseToken>,
}

impl MoveEnded {
    /// 相手の窓が無かった移動の種（経過は `elapsed`）。
    pub(crate) fn missing(
        scope: u32,
        mode: MoveMode,
        stamp: CueStamp,
        elapsed: TimeSpan,
        release: Option<ReleaseToken>,
    ) -> Self {
        Self {
            scope,
            kind: MoveEndKind::Missing,
            mode,
            stamp,
            position: None,
            remaining: None,
            elapsed,
            release,
        }
    }
}

/// 止まったパラレルの流れの同期の移動から、終わりの知らせと区切りの札を外す（動きは続く）。非同期の移動の知らせは、
/// どの流れから動かしたかを問わないふだんのイベントなので残す。
pub(super) fn silence_stopped_flow(
    stamp: &CueStamp,
    mode: &mut MoveMode,
    release: &mut Option<ReleaseToken>,
) {
    let MoveMode::Sync { event } = mode else {
        return;
    };
    if stamp.flow.and_then(FlowId::parallel).is_none() {
        return;
    }
    *event = None;
    if let Some(token) = release.take() {
        token.discard_stopped();
    }
}

/// 1 つの窓の移動。`dest.to` は軸ごとの行き先（前の移動から続く軸はその行き先）。
pub(super) struct MoveFlight {
    dest: MoveDestination,
    /// `dest.commit` を求めた位置。
    commit_at: PointPx,
    /// 変化が走っている軸。
    axes: (bool, bool),
    last_written: PointPx,
    stamp: CueStamp,
    mode: MoveMode,
    release: Option<ReleaseToken>,
    /// 移動の間に作業領域かお座りの相手が変わり、沿わせ直しを着いた後へ回した。
    resnap_after_arrival: bool,
}

impl MoveFlight {
    pub(super) fn silence_stopped_flow(&mut self) {
        silence_stopped_flow(&self.stamp, &mut self.mode, &mut self.release);
    }
}

const AXES: [Channel; 2] = [Channel::MoveX, Channel::MoveY];

fn pick(p: PointPx, channel: Channel) -> i32 {
    match channel {
        Channel::MoveX => p.x,
        _ => p.y,
    }
}

fn running(axes: (bool, bool), channel: Channel) -> bool {
    match channel {
        Channel::MoveX => axes.0,
        _ => axes.1,
    }
}

fn sub(a: PointPx, b: PointPx) -> PointPx {
    PointPx {
        x: a.x.saturating_sub(b.x),
        y: a.y.saturating_sub(b.y),
    }
}

fn window_position(world: &World, flight: &MoveFlight) -> PointPx {
    world
        .get::<WindowPos>(flight.dest.window)
        .and_then(|wp| wp.position)
        .map_or(flight.last_written, |p| PointPx { x: p.x, y: p.y })
}

/// 時間つきの移動を始める。行き先を 1 回だけ求め、書いた軸の変化を始め直し、書いていない軸は前の
/// 移動の行き先へ続ける。前の移動の終わり（発火時刻までに着いていれば着いた、ほかは置き換えた）を返す。
#[allow(clippy::too_many_arguments)] // 合図の欄をそのまま受ける
pub(super) fn start_move(
    world: &mut World,
    seat: GhostSeatId,
    core: &mut TimedCore,
    moves: &mut BTreeMap<u32, MoveFlight>,
    directive: &MoveDirective,
    motion: &MotionSpec,
    mode: MoveMode,
    stamp: CueStamp,
    release: Option<ReleaseToken>,
    k: ScaleRatio,
    ended: &mut Vec<MoveEnded>,
) {
    let scope = directive.scope;
    let previous = match moves.remove(&scope) {
        Some(p) if arrived(core, &p, stamp.fire_time) => {
            ended.push(arrive(world, seat, core, p));
            None
        }
        other => other,
    };
    let mut dest = match resolve_move_destination(world, seat, directive, k) {
        Ok(dest) => dest,
        Err(_) => {
            if let Some(p) = previous {
                moves.insert(scope, p);
            }
            ended.push(MoveEnded::missing(
                scope,
                mode,
                stamp,
                TimeSpan::ZERO,
                release,
            ));
            return;
        }
    };
    dest.log.timed = true;
    let commit_at = dest.to;
    // 起動の確定や連鎖の規則が、途中の窓を引き戻さないための印。
    world.entity_mut(dest.window).insert(ScriptPlaced);
    let mut axes = (false, false);
    for channel in AXES {
        let on = if running(dest.written_axes, channel) {
            let transition = Transition {
                scope,
                channel,
                to: pick(dest.to, channel).into(),
                motion: motion.clone(),
                start: stamp.fire_time,
                talk: stamp.flow.and_then(FlowId::main_talk),
            };
            // 断られた軸は走らず、途中も終わりも行き先の値へ置かれる（記録は中心が残した）。
            core.start(transition, pick(dest.from, channel).into())
                .is_ok()
        } else if let Some(p) = previous.as_ref().filter(|p| running(p.axes, channel)) {
            match channel {
                Channel::MoveX => {
                    dest.to.x = p.dest.to.x;
                    dest.absolute_axes.0 = p.dest.absolute_axes.0;
                }
                _ => {
                    dest.to.y = p.dest.to.y;
                    dest.absolute_axes.1 = p.dest.absolute_axes.1;
                }
            }
            !core.finished(scope, channel, stamp.fire_time)
        } else {
            false
        };
        match channel {
            Channel::MoveX => axes.0 = on,
            _ => axes.1 = on,
        }
    }
    info!(
        event = "timed_move_started",
        seat = %seat,
        scope,
        from_x = dest.from.x,
        from_y = dest.from.y,
        to_x = dest.to.x,
        to_y = dest.to.y,
        duration = ?motion.duration,
        "時間つきの移動を始めた"
    );
    let last_written = dest.from;
    let resnap_after_arrival = previous.as_ref().is_some_and(|p| p.resnap_after_arrival);
    moves.insert(
        scope,
        MoveFlight {
            dest,
            commit_at,
            axes,
            last_written,
            stamp,
            mode,
            release,
            resnap_after_arrival,
        },
    );
    if let Some(p) = previous {
        let position = window_position(world, &p);
        ended.push(end(p, MoveEndKind::Replaced, position, stamp.fire_time));
    }
}

/// 途中: 刻んだ値を四捨五入した画素で窓へ書き、前に書いた位置との差を組の相方へ「途中」の段で渡す。
/// 走っていない軸は行き先の値に置く。
pub(super) fn step_move(
    world: &mut World,
    seat: GhostSeatId,
    core: &TimedCore,
    flight: &mut MoveFlight,
) {
    let scope = flight.dest.scope;
    let value = |channel| {
        running(flight.axes, channel)
            .then(|| core.value(scope, channel))
            .flatten()
            .map_or(pick(flight.dest.to, channel), |v| v.round() as i32)
    };
    let to = PointPx {
        x: value(Channel::MoveX),
        y: value(Channel::MoveY),
    };
    // 同じフレームに大きさをそろえる道が左上を動かしていれば、値が変わらなくても書き直す。
    if to == flight.last_written && window_position(world, flight) == to {
        return;
    }
    if !move_window_to(world, flight.dest.window, to.x, to.y) {
        debug!(
            event = "timed_move_step_refused",
            seat = %seat,
            scope,
            "窓の書込口が途中の位置を受けなかった（着いたときに書き直す）"
        );
        return;
    }
    let delta = sub(to, flight.last_written);
    flight.last_written = to;
    if delta != (PointPx { x: 0, y: 0 }) && !flight.dest.ignore_sticky_window {
        follow_sticky_move(world, seat, scope, delta, StickyStep::Intermediate);
    }
}

/// 終わり: `to` へ書いてお座りを確定し、ずれの当て直し・記録・相方の「最後」の段を行う。
///
/// お座りの窓が始まりに求めた位置と違う所で終わる（止めた・前の移動の軸が続いた）か、沿わせ直しを
/// 回したまま止めたときは、終わる位置でお座りを求め直し、その位置と確定の種を使う。
pub(super) fn finish_move(
    world: &mut World,
    seat: GhostSeatId,
    mut flight: MoveFlight,
    to: PointPx,
    kind: MoveEndKind,
    at: TimePoint,
) -> MoveEnded {
    let planned = flight.dest.to;
    flight.dest.to = to;
    // 止めた移動には、着いた後の沿わせ直しが来ない。
    let missed_resnap = kind == MoveEndKind::Canceled && flight.resnap_after_arrival;
    if flight.dest.commit.is_some() && (to != flight.commit_at || missed_resnap) {
        let placed = place_anchored(
            world,
            flight.dest.window,
            Anchor::Osuwari,
            to,
            flight.dest.size,
            PlaceCause::Script,
        );
        flight.dest.to = placed.position;
        flight.dest.commit = placed.commit;
    }
    land_move(world, seat, &flight.dest, StickyStep::Final);
    flight.dest.to = planned;
    let position = window_position(world, &flight);
    end(flight, kind, position, at)
}

/// 止める: 両方の軸を `at` で止め、その時刻の値で確定する。`at` までに着いていれば着いたで確定する。
pub(super) fn cancel_move(
    world: &mut World,
    seat: GhostSeatId,
    core: &mut TimedCore,
    flight: MoveFlight,
    at: TimePoint,
) -> MoveEnded {
    if arrived(core, &flight, at) {
        return arrive(world, seat, core, flight);
    }
    let scope = flight.dest.scope;
    let mut stopped = |channel| {
        running(flight.axes, channel)
            .then(|| core.stop(scope, channel, at))
            .flatten()
            .map_or(pick(flight.dest.to, channel), |v| v.round() as i32)
    };
    let to = PointPx {
        x: stopped(Channel::MoveX),
        y: stopped(Channel::MoveY),
    };
    finish_move(world, seat, flight, to, MoveEndKind::Canceled, at)
}

/// ドラッグの始まった窓か。
pub(super) fn dragged(world: &World, flight: &MoveFlight) -> bool {
    world.get::<WindowDragging>(flight.dest.window).is_some()
}

/// ドラッグ: 両方の軸を `now` で止め、窓へは書かずに今の位置で終える。
pub(super) fn drop_for_drag(
    world: &World,
    seat: GhostSeatId,
    core: &mut TimedCore,
    flight: MoveFlight,
    now: TimePoint,
) -> MoveEnded {
    let scope = flight.dest.scope;
    for channel in AXES {
        core.stop(scope, channel, now);
    }
    let position = window_position(world, &flight);
    info!(
        event = "timed_move_dragged",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        x = position.x,
        y = position.y,
        "ドラッグが始まったので時間つきの移動を今の位置で止めた"
    );
    end(flight, MoveEndKind::Dragged, position, now)
}

/// 窓へ書かずに両方の軸を `at` で止める。
fn stop_axes(core: &mut TimedCore, flight: &MoveFlight, at: TimePoint) {
    for channel in AXES {
        core.stop(flight.dest.scope, channel, at);
    }
}

/// シェルの切り替え: 窓へ書かずに止め、知らせの種を作らずに区切りを解く。
pub(super) fn drop_for_shell_switch(
    world: &World,
    seat: GhostSeatId,
    core: &mut TimedCore,
    flight: MoveFlight,
    at: TimePoint,
) {
    let (scope, position) = (flight.dest.scope, window_position(world, &flight));
    stop_axes(core, &flight, at);
    if let Some(token) = flight.release {
        token.discard("shell_switched");
    }
    info!(
        event = "timed_move_discarded",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scope,
        reason = "shell_switch",
        x = position.x,
        y = position.y,
        "シェルが切り替わったので時間つきの移動を今の位置で止めた（知らせは送らない）"
    );
}

/// スコープが消えた: 窓へ書かずに止め、窓が無い種で終える。
pub(super) fn drop_for_removed_scope(
    core: &mut TimedCore,
    flight: MoveFlight,
    at: TimePoint,
) -> MoveEnded {
    stop_axes(core, &flight, at);
    let MoveFlight {
        dest,
        stamp,
        mode,
        release,
        ..
    } = flight;
    let elapsed = (at - stamp.fire_time).to_span().unwrap_or(TimeSpan::ZERO);
    MoveEnded::missing(dest.scope, mode, stamp, elapsed, release)
}

/// 着いたか: 走っている軸がどれも `now` に終わっている。
pub(super) fn arrived(core: &TimedCore, flight: &MoveFlight, now: TimePoint) -> bool {
    AXES.iter()
        .all(|&c| !running(flight.axes, c) || core.finished(flight.dest.scope, c, now))
}

/// 瞬時の移動: 書く軸の変化を発火時刻で止めてから今の道で置き、前の移動を置き換えた種で終える。
/// 書かない軸が走っていれば、その軸だけ知らせを持たない移動として前の行き先へ続ける。ID があれば
/// 着いた種（経過 0・残り 0）を足す。
#[allow(clippy::too_many_arguments)] // 合図の欄をそのまま受ける
pub(super) fn land_instant(
    world: &mut World,
    seat: GhostSeatId,
    core: &mut TimedCore,
    moves: &mut BTreeMap<u32, MoveFlight>,
    directive: &MoveDirective,
    mode: MoveMode,
    stamp: CueStamp,
    release: Option<ReleaseToken>,
    k: ScaleRatio,
    ended: &mut Vec<MoveEnded>,
) {
    let scope = directive.scope;
    let previous = match moves.remove(&scope) {
        Some(p) if arrived(core, &p, stamp.fire_time) => {
            ended.push(arrive(world, seat, core, p));
            None
        }
        other => other,
    };
    let dest = match resolve_move_destination(world, seat, directive, k) {
        Ok(dest) => dest,
        Err(_) => {
            if let Some(p) = previous {
                moves.insert(scope, p);
            }
            ended.push(MoveEnded::missing(
                scope,
                mode,
                stamp,
                TimeSpan::ZERO,
                release,
            ));
            return;
        }
    };
    if let Some(p) = previous.as_ref() {
        for channel in AXES {
            if running(dest.written_axes, channel) && running(p.axes, channel) {
                core.stop(scope, channel, stamp.fire_time);
            }
        }
    }
    let placed = land_move(world, seat, &dest, StickyStep::Final);
    let position = world
        .get::<WindowPos>(dest.window)
        .and_then(|wp| wp.position)
        .map_or(dest.to, |p| PointPx { x: p.x, y: p.y });
    if let Some(p) = previous {
        if let Some(carrier) = carry_unwritten_axes(&p, dest.written_axes, position) {
            moves.insert(scope, carrier);
        }
        ended.push(end(p, MoveEndKind::Replaced, position, stamp.fire_time));
    }
    let has_event = match &mode {
        MoveMode::Sync { event } | MoveMode::Async { event } => event.is_some(),
    };
    if !has_event {
        return;
    }
    // 書けなかった窓は、窓が無いときと同じに終える。
    ended.push(if placed {
        MoveEnded {
            scope,
            kind: MoveEndKind::Arrived,
            mode,
            stamp,
            position: Some(position),
            remaining: Some(PointPx { x: 0, y: 0 }),
            elapsed: TimeSpan::ZERO,
            release,
        }
    } else {
        MoveEnded::missing(scope, mode, stamp, TimeSpan::ZERO, release)
    });
}

/// 置き換えた移動の書かない軸のうち走っている軸を、知らせも札も持たない移動として続ける。書いた軸は
/// 置いた位置に留める。続ける軸が無ければ `None`。
fn carry_unwritten_axes(
    previous: &MoveFlight,
    written_axes: (bool, bool),
    position: PointPx,
) -> Option<MoveFlight> {
    let axes = (
        previous.axes.0 && !written_axes.0,
        previous.axes.1 && !written_axes.1,
    );
    if axes == (false, false) {
        return None;
    }
    let mut dest = previous.dest.clone();
    if written_axes.0 {
        dest.to.x = position.x;
        dest.absolute_axes.0 = false;
    }
    if written_axes.1 {
        dest.to.y = position.y;
        dest.absolute_axes.1 = false;
    }
    Some(MoveFlight {
        dest,
        commit_at: previous.commit_at,
        axes,
        last_written: position,
        stamp: previous.stamp,
        mode: MoveMode::Async { event: None },
        release: None,
        resnap_after_arrival: previous.resnap_after_arrival,
    })
}

/// `window` が動いていれば、沿わせ直しを着いた後へ回す印を付けて真を返す。
pub(super) fn defer_resnap(moves: &mut BTreeMap<u32, MoveFlight>, window: Entity) -> bool {
    moves
        .values_mut()
        .find(|flight| flight.dest.window == window)
        .map(|flight| flight.resnap_after_arrival = true)
        .is_some()
}

/// 整合待ちの付いた窓か（書かずに時計だけ進める）。
pub(super) fn held(world: &World, flight: &MoveFlight) -> bool {
    world.get::<DpiSyncHold>(flight.dest.window).is_some()
}

/// 着いた: 行き先へ書いて確定する。経過は走っていた軸の終わりの時刻まで。移動の間に沿わせ直しを回したか
/// 窓の大きさが始まりと違えば、着いた位置から今の大きさで 1 回沿わせ直す。
pub(super) fn arrive(
    world: &mut World,
    seat: GhostSeatId,
    core: &TimedCore,
    flight: MoveFlight,
) -> MoveEnded {
    let scope = flight.dest.scope;
    let at = AXES
        .iter()
        .filter(|&&c| running(flight.axes, c))
        .filter_map(|&c| core.end(scope, c))
        .max()
        .unwrap_or(flight.stamp.fire_time);
    let to = flight.dest.to;
    let (window, size_at_start) = (flight.dest.window, flight.dest.size);
    let resnap = flight.resnap_after_arrival;
    let mut ended = finish_move(world, seat, flight, to, MoveEndKind::Arrived, at);
    ended.remaining = Some(PointPx { x: 0, y: 0 });
    let resized = world
        .get::<WindowPos>(window)
        .and_then(|wp| wp.size)
        .is_some_and(|s| (s.width, s.height) != (size_at_start.w, size_at_start.h));
    // 整合待ちの窓は、待ちが外れるフレームの拡大率の相が今の作業領域で置き直す。
    if (resnap || resized)
        && !dpi_sync::defers_window_write(world, window, HoldSite::WorkAreaResnap)
        && reproject_char_window_at_current_size(world, window, PlacementRoute::WorkAreaResnap)
        && let Some(p) = world.get::<WindowPos>(window).and_then(|wp| wp.position)
    {
        ended.position = Some(PointPx { x: p.x, y: p.y });
    }
    ended
}

/// 種を作る。区切りの札は種に移す。
fn end(flight: MoveFlight, kind: MoveEndKind, position: PointPx, at: TimePoint) -> MoveEnded {
    let MoveFlight {
        dest,
        stamp,
        mode,
        release,
        ..
    } = flight;
    MoveEnded {
        scope: dest.scope,
        kind,
        mode,
        stamp,
        position: Some(position),
        remaining: Some(sub(dest.to, position)),
        elapsed: (at - stamp.fire_time).to_span().unwrap_or(TimeSpan::ZERO),
        release,
    }
}

#[cfg(test)]
#[path = "timed_move_tests.rs"]
mod tests;
