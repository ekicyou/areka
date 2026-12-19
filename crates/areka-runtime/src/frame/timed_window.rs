//! 席ごとの時間つきの窓の状態と、それを 1 フレームに 1 回進める相。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::ScaleRatio;
use areka_placement::follow::StickyStep;
use areka_placement::resolver::PointPx;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use bevy_ecs::world::World;
use dola::{TimePoint, TimeSpan};
use tracing::{debug, info, warn};
use wintf::ecs::world::TickWaker;

use super::super::look_cue_args::{AlphaDirective, LookValue, ScalingDirective};
use super::super::move_cue::{
    CueStamp, MotionSpec, MoveDestination, MoveDirective, MoveMode, ReleaseToken, land_move,
    resolve_move_destination,
};
use super::timed_core::{Channel, TimedCore, Transition};
use super::{RuntimeWiring, resolve_frame_now};

/// 相 15 が受け付けの列へ入れる指令。
#[derive(Debug)]
pub(crate) enum TimedRequest {
    Move {
        directive: MoveDirective,
        motion: MotionSpec,
        mode: MoveMode,
        stamp: CueStamp,
        release: Option<ReleaseToken>,
        k: ScaleRatio,
    },
    MoveCancel {
        scope: u32,
        stamp: CueStamp,
    },
    SetScaling {
        directive: ScalingDirective,
        motion: MotionSpec,
        stamp: CueStamp,
    },
    SetAlpha {
        directive: AlphaDirective,
        motion: MotionSpec,
        stamp: CueStamp,
    },
}

impl TimedRequest {
    fn fire_time(&self) -> TimePoint {
        match self {
            Self::Move { stamp, .. }
            | Self::MoveCancel { stamp, .. }
            | Self::SetScaling { stamp, .. }
            | Self::SetAlpha { stamp, .. } => stamp.fire_time,
        }
    }

    fn scope(&self) -> u32 {
        match self {
            Self::Move { directive, .. } => directive.scope,
            Self::MoveCancel { scope, .. } => *scope,
            Self::SetScaling { directive, .. } => directive.scope,
            Self::SetAlpha { directive, .. } => directive.scope,
        }
    }

    fn command(&self) -> &'static str {
        match self {
            Self::Move {
                mode: MoveMode::Sync { .. },
                ..
            } => "move",
            Self::Move {
                mode: MoveMode::Async { .. },
                ..
            } => "moveasync",
            Self::MoveCancel { .. } => "moveasync,cancel",
            Self::SetScaling { .. } => "set,scaling",
            Self::SetAlpha { .. } => "set,alpha",
        }
    }
}

/// スコープのタグの倍率（横・縦の %）と透明度（%）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LookState {
    pub(crate) tag: (f64, f64),
    pub(crate) alpha: f64,
}

impl Default for LookState {
    fn default() -> Self {
        Self {
            tag: (100.0, 100.0),
            alpha: 100.0,
        }
    }
}

impl LookState {
    fn get(&self, channel: Channel) -> f64 {
        match channel {
            Channel::ScaleX => self.tag.0,
            Channel::ScaleY => self.tag.1,
            _ => self.alpha,
        }
    }

    fn set(&mut self, channel: Channel, value: f64) {
        match channel {
            Channel::ScaleX => self.tag.0 = value,
            Channel::ScaleY => self.tag.1 = value,
            _ => self.alpha = value,
        }
    }
}

struct MoveFlight {
    dest: MoveDestination,
    release: Option<ReleaseToken>,
}

/// 席の時間つきの変化（ゴーストが降りると結線と一緒に落ちる）。
#[derive(Default)]
pub(crate) struct TimedWindows {
    core: TimedCore,
    inbox: Vec<TimedRequest>,
    moves: BTreeMap<u32, MoveFlight>,
    looks: BTreeMap<u32, LookState>,
    running_looks: BTreeSet<(u32, Channel)>,
}

impl TimedWindows {
    pub(crate) fn accept(&mut self, request: TimedRequest) {
        self.inbox.push(request);
    }

    /// 列を発火時刻の順に変化へ直し、`now` まで刻み、終わった変化を確定する。変化が残っていれば真。
    pub(crate) fn advance(&mut self, world: &mut World, seat: GhostSeatId, now: TimePoint) -> bool {
        let mut inbox = std::mem::take(&mut self.inbox);
        inbox.sort_by_key(TimedRequest::fire_time);
        for request in inbox.drain(..) {
            self.begin(world, seat, request);
        }
        self.inbox = inbox;
        self.core.tick(now);
        self.settle_looks(seat, now);
        self.settle_moves(world, seat, now);
        self.core.running()
    }

    fn begin(&mut self, world: &mut World, seat: GhostSeatId, request: TimedRequest) {
        let scope = request.scope();
        let has_window = seat_windows(world, seat)
            .and_then(|w| w.char_window(scope as usize))
            .is_some();
        if !has_window {
            warn!(
                event = "timed_target_missing",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                command = request.command(),
                "相手のキャラクターの窓が無いので何も変えない"
            );
            if let TimedRequest::Move {
                release: Some(token),
                ..
            } = request
            {
                token.discard("target_missing");
            }
            return;
        }
        match request {
            TimedRequest::Move {
                directive,
                motion,
                stamp,
                release,
                k,
                ..
            } => self.start_move(world, seat, &directive, &motion, stamp, release, k),
            TimedRequest::MoveCancel { scope, stamp } => {
                self.cancel_move(world, seat, scope, stamp.fire_time)
            }
            TimedRequest::SetScaling {
                directive,
                motion,
                stamp,
            } => {
                self.change_look(scope, Channel::ScaleX, directive.x, &motion, stamp);
                self.change_look(scope, Channel::ScaleY, directive.y, &motion, stamp);
            }
            TimedRequest::SetAlpha {
                directive,
                motion,
                stamp,
            } => self.change_look(scope, Channel::Alpha, directive.value, &motion, stamp),
        }
    }

    /// 時間なしはその値の変化を止めてすぐ置き、時間つきは今の値から変化を始める。
    fn change_look(
        &mut self,
        scope: u32,
        channel: Channel,
        value: LookValue,
        motion: &MotionSpec,
        stamp: CueStamp,
    ) {
        let LookValue::Percent(to) = value else {
            return;
        };
        let state = self.looks.entry(scope).or_default();
        if motion.duration <= TimeSpan::ZERO {
            self.core.stop(scope, channel, stamp.fire_time);
            self.running_looks.remove(&(scope, channel));
            state.set(channel, to);
            return;
        }
        let transition = Transition {
            scope,
            channel,
            to,
            motion: motion.clone(),
            start: stamp.fire_time,
            talk: stamp.talk,
        };
        if self.core.start(transition, state.get(channel)).is_err() {
            // 断られた変化は終わりの値へすぐ置く（記録は中心が残した）。
            state.set(channel, to);
            return;
        }
        self.running_looks.insert((scope, channel));
    }

    fn settle_looks(&mut self, seat: GhostSeatId, now: TimePoint) {
        let (core, looks) = (&self.core, &mut self.looks);
        self.running_looks.retain(|&(scope, channel)| {
            let state = looks.entry(scope).or_default();
            if let Some(value) = core.value(scope, channel) {
                state.set(channel, value);
            }
            let done = core.finished(scope, channel, now);
            if done {
                info!(
                    event = "timed_look_finished",
                    seat = %seat,
                    scope,
                    ?channel,
                    tag_x = state.tag.0,
                    tag_y = state.tag.1,
                    alpha = state.alpha,
                    "時間つきの倍率・透明度の変化が終わった"
                );
            }
            !done
        });
    }

    /// 行き先を始まりに 1 回だけ求め、台本が書いた軸の変化を始める。
    #[allow(clippy::too_many_arguments)] // 合図の欄をそのまま受ける
    fn start_move(
        &mut self,
        world: &mut World,
        seat: GhostSeatId,
        directive: &MoveDirective,
        motion: &MotionSpec,
        stamp: CueStamp,
        release: Option<ReleaseToken>,
        k: ScaleRatio,
    ) {
        let dest = match resolve_move_destination(world, seat, directive, k) {
            Ok(dest) => dest,
            Err(skip) => {
                if let Some(token) = release {
                    token.discard(skip.reason());
                }
                return;
            }
        };
        let scope = directive.scope;
        let axes = [
            (Channel::MoveX, dest.written_axes.0, dest.from.x, dest.to.x),
            (Channel::MoveY, dest.written_axes.1, dest.from.y, dest.to.y),
        ];
        for (channel, written, from, to) in axes {
            if !written {
                continue;
            }
            let transition = Transition {
                scope,
                channel,
                to: to.into(),
                motion: motion.clone(),
                start: stamp.fire_time,
                talk: stamp.talk,
            };
            // 断られた軸は走らないので、着いたときに行き先の値へ置かれる（記録は中心が残した）。
            let _ = self.core.start(transition, from.into());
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
        if let Some(MoveFlight {
            release: Some(token),
            ..
        }) = self.moves.insert(scope, MoveFlight { dest, release })
        {
            token.discard("replaced");
        }
    }

    /// 動いている窓の両方の軸を `at` で止め、その位置で確定する。動いていなければ何もしない。
    fn cancel_move(&mut self, world: &mut World, seat: GhostSeatId, scope: u32, at: TimePoint) {
        let Some(flight) = self.moves.remove(&scope) else {
            debug!(
                event = "move_cancel_idle",
                seat = %seat,
                scope,
                "動いていない窓への \\![moveasync,cancel] は何もしない"
            );
            return;
        };
        let mut stopped = |channel, end: i32| {
            self.core
                .stop(scope, channel, at)
                .map_or(end, |v| v.round() as i32)
        };
        let to = PointPx {
            x: stopped(Channel::MoveX, flight.dest.to.x),
            y: stopped(Channel::MoveY, flight.dest.to.y),
        };
        land(world, seat, flight, to, "canceled");
    }

    fn settle_moves(&mut self, world: &mut World, seat: GhostSeatId, now: TimePoint) {
        let core = &self.core;
        let arrived: Vec<u32> = self
            .moves
            .keys()
            .copied()
            .filter(|&scope| {
                core.finished(scope, Channel::MoveX, now)
                    && core.finished(scope, Channel::MoveY, now)
            })
            .collect();
        for scope in arrived {
            if let Some(flight) = self.moves.remove(&scope) {
                let to = flight.dest.to;
                land(world, seat, flight, to, "arrived");
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn look(&self, scope: u32) -> LookState {
        self.looks.get(&scope).copied().unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn moving(&self, scope: u32) -> bool {
        self.moves.contains_key(&scope)
    }
}

/// 着いた（止めた）位置へ書いて確定し、区切りを解く。
fn land(
    world: &mut World,
    seat: GhostSeatId,
    flight: MoveFlight,
    to: PointPx,
    reason: &'static str,
) {
    let MoveFlight { mut dest, release } = flight;
    dest.to = to;
    land_move(world, seat, &dest, StickyStep::Final);
    if let Some(token) = release {
        token.discard(reason);
    }
}

/// 相 15b: 受け付けた時間つきの指令を変化に直し、フレームの時刻まで進める。変化が残っていれば次の
/// フレームを起こす。
pub(super) fn run_timed_window_phase(wiring: &RuntimeWiring, seat: GhostSeatId, world: &mut World) {
    let Some(now) = resolve_frame_now(None, world) else {
        return;
    };
    if wiring.timed.borrow_mut().advance(world, seat, now) {
        TickWaker::new().wake();
    }
}

#[cfg(test)]
#[path = "timed_window_tests.rs"]
mod tests;
