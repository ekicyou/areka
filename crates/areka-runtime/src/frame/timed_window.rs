//! 席ごとの時間つきの窓の状態と、それを 1 フレームに 1 回進める相。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::ScaleRatio;
use areka_kanade::talk::FlowId;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use areka_sakura::TalkId;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use dola::{TimePoint, TimeSpan};
use tracing::{debug, error, info, warn};
use wintf::ecs::world::TickWaker;

use super::super::look_cue_args::{AlphaDirective, LookValue, ScalingDirective};
use super::super::move_cue::{CueStamp, MotionSpec, MoveDirective, MoveMode, ReleaseToken};
use super::timed_core::{Channel, TimedCore, Transition};
use super::timed_look::{self, LookSink};
use super::timed_move::{self, MoveEnded, MoveFlight};
use super::{RuntimeWiring, move_complete, resolve_frame_now};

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

/// 1 回の進みの結果。
pub(crate) struct Advanced {
    /// 変化が残っている。
    pub(crate) running: bool,
    /// 席に整合待ちの窓があり、見え方を書かなかった。
    pub(crate) deferred: bool,
    pub(crate) ended: Vec<MoveEnded>,
}

/// 席の時間つきの変化（ゴーストが降りると結線と一緒に落ちる）。
#[derive(Default)]
pub(crate) struct TimedWindows {
    core: TimedCore,
    inbox: Vec<TimedRequest>,
    moves: BTreeMap<u32, MoveFlight>,
    looks: BTreeMap<u32, LookState>,
    running_looks: BTreeSet<(u32, Channel)>,
    /// 倍率の指令を受けてから、上限の記録をまだ見ていないスコープ。
    cap_watch: BTreeSet<u32>,
    /// 相 15 とスコープの取り外しで終わった移動の種（次の相 15b が返す）。
    ended: Vec<MoveEnded>,
    /// 終わりへ飛ばすトークの番号（中断と先へ進める働き・次の相 15b が飛ばす）。
    breaks: Vec<TalkId>,
    /// 相 15b が最後に進めたフレームの時刻。
    observed: TimePoint,
}

impl TimedWindows {
    /// フレームの時刻。無ければ最後に進めたフレームの時刻を使い（壁の時計を差し込みの時刻へ混ぜない）、
    /// 走っている変化があれば `error!` を残す。
    pub(crate) fn frame_now(
        &self,
        world: &World,
        seat: GhostSeatId,
        site: &'static str,
    ) -> TimePoint {
        resolve_frame_now(None, world).unwrap_or_else(|| {
            // 走っている変化が無ければ時刻は何にも使われない。
            if self.moves.is_empty() && self.running_looks.is_empty() {
                return self.observed;
            }
            error!(
                event = "timed_frame_time_missing",
                seat = %seat,
                site,
                observed = ?self.observed,
                "フレームの時刻が無い——最後に進めたフレームの時刻で止める"
            );
            self.observed
        })
    }

    pub(crate) fn accept(&mut self, request: TimedRequest) {
        self.inbox.push(request);
    }

    /// 実行系だけを降ろして止まったパラレルの流れの、同期の移動の知らせと区切りの札を外す（動きは続く）。
    pub(super) fn silence_stopped_flows(&mut self) {
        for flight in self.moves.values_mut() {
            flight.silence_stopped_flow();
        }
        for request in &mut self.inbox {
            if let TimedRequest::Move {
                mode,
                stamp,
                release,
                ..
            } = request
            {
                timed_move::silence_stopped_flow(stamp, mode, release);
            }
        }
        for ended in &mut self.ended {
            timed_move::silence_stopped_flow(&ended.stamp, &mut ended.mode, &mut ended.release);
        }
    }

    /// 利用者の中断のとき出ていた台詞のトークの番号を預け、次の相 15b がその変化を終わりへ飛ばす。
    /// 番号の無いトークは飛ばさない。
    pub(crate) fn note_user_break(&mut self, talk: Option<TalkId>) {
        if let Some(talk) = talk {
            self.conclude_talk(talk);
        }
    }

    /// 先へ進める働きが呼ぶ口: そのトークの変化を、次の相 15b で終わりの値へ飛ばす。
    pub(crate) fn conclude_talk(&mut self, talk: TalkId) {
        self.breaks.push(talk);
    }

    /// シェルの切り替えの終わり: 移動は窓へ書かずに止めて知らせの種を作らず、倍率と透明度の変化は
    /// 終わりの値にして保つ（次の相 15b が新しい目標へ書く）。
    /// `at` までに着いていた移動は着いたとして確定する。
    pub(crate) fn on_shell_switched(
        &mut self,
        world: &mut World,
        seat: GhostSeatId,
        at: TimePoint,
    ) {
        for (_, flight) in std::mem::take(&mut self.moves) {
            if timed_move::arrived(&self.core, &flight, at) {
                let landed = timed_move::arrive(world, seat, &self.core, flight);
                self.ended.push(landed);
            } else {
                timed_move::drop_for_shell_switch(world, seat, &mut self.core, flight, at);
            }
        }
        for (scope, channel) in std::mem::take(&mut self.running_looks) {
            let Some(to) = self.core.conclude(scope, channel, at) else {
                continue;
            };
            self.looks.entry(scope).or_default().set(channel, to);
            info!(
                event = "timed_look_finished",
                seat = %seat,
                scope,
                ?channel,
                value = to,
                reason = "shell_switch",
                "シェルが切り替わったので時間つきの倍率・透明度を終わりの値にした"
            );
        }
    }

    /// スコープが消えた: その変化を捨て、移動は窓が無い種で終える（次の相 15b が返す）。
    pub(crate) fn remove_scope(&mut self, scope: u32, at: TimePoint) {
        if let Some(flight) = self.moves.remove(&scope) {
            self.ended.push(timed_move::drop_for_removed_scope(
                &mut self.core,
                flight,
                at,
            ));
        }
        for channel in [Channel::ScaleX, Channel::ScaleY, Channel::Alpha] {
            self.core.stop(scope, channel, at);
            self.running_looks.remove(&(scope, channel));
        }
        self.looks.remove(&scope);
        self.cap_watch.remove(&scope);
    }

    /// 列を発火時刻の順に変化へ直して `now` まで刻み、見え方を `looks` へ書いて窓の大きさをそろえてから、
    /// 移動の途中と着いた位置を書いて終わった変化を確定する。
    pub(crate) fn advance_with<S: LookSink>(
        &mut self,
        world: &mut World,
        seat: GhostSeatId,
        now: TimePoint,
        looks: Option<&mut S>,
    ) -> Advanced {
        self.observed = self.observed.max(now);
        let mut ended = std::mem::take(&mut self.ended);
        let mut inbox = std::mem::take(&mut self.inbox);
        inbox.sort_by_key(TimedRequest::fire_time);
        for request in inbox.drain(..) {
            self.begin(world, seat, request, &mut ended);
        }
        self.inbox = inbox;
        for talk in std::mem::take(&mut self.breaks) {
            let concluded = self.core.conclude_talk(talk, now);
            if concluded == 0 {
                continue;
            }
            info!(
                event = "timed_talk_concluded",
                seat = %seat,
                talk = talk.0,
                concluded,
                "トークの時間つきの変化を終わりの値へ飛ばした"
            );
        }
        self.stop_dragged(world, seat, now, &mut ended);
        self.core.tick(now);
        self.settle_looks(seat, now);
        // 大きさをそろえる道は下の中央を保つよう左上を動かす。同じ窓の移動の位置はその後に書いて勝たせる。
        let deferred = looks.is_some_and(|sink| self.write_looks(sink, seat, world));
        self.settle_moves(world, seat, now, &mut ended);
        Advanced {
            running: self.core.running(),
            deferred,
            ended,
        }
    }

    /// 見え方を書かずに進める。
    #[cfg(test)]
    pub(crate) fn advance(
        &mut self,
        world: &mut World,
        seat: GhostSeatId,
        now: TimePoint,
    ) -> Advanced {
        self.advance_with(
            world,
            seat,
            now,
            None::<&mut areka_emo_present::EmoPresenter>,
        )
    }

    fn begin(
        &mut self,
        world: &mut World,
        seat: GhostSeatId,
        request: TimedRequest,
        ended: &mut Vec<MoveEnded>,
    ) {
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
            let TimedRequest::Move {
                mode,
                stamp,
                release,
                ..
            } = request
            else {
                return;
            };
            ended.push(MoveEnded::missing(
                scope,
                mode,
                stamp,
                TimeSpan::ZERO,
                release,
            ));
            return;
        }
        match request {
            TimedRequest::Move {
                directive,
                motion,
                mode,
                stamp,
                release,
                k,
            } => timed_move::start_move(
                world,
                seat,
                &mut self.core,
                &mut self.moves,
                &directive,
                &motion,
                mode,
                stamp,
                release,
                k,
                ended,
            ),
            TimedRequest::MoveCancel { scope, stamp } => {
                ended.extend(self.cancel_move(world, seat, scope, stamp.fire_time));
            }
            TimedRequest::SetScaling {
                directive,
                motion,
                stamp,
            } => {
                self.change_look(seat, scope, Channel::ScaleX, directive.x, &motion, stamp);
                self.change_look(seat, scope, Channel::ScaleY, directive.y, &motion, stamp);
            }
            TimedRequest::SetAlpha {
                directive,
                motion,
                stamp,
            } => {
                self.change_look(seat, scope, Channel::Alpha, directive.value, &motion, stamp);
            }
        }
    }

    /// 時間なしはその値の変化を止めてすぐ置き、時間つきは今の値から変化を始める。
    fn change_look(
        &mut self,
        seat: GhostSeatId,
        scope: u32,
        channel: Channel,
        value: LookValue,
        motion: &MotionSpec,
        stamp: CueStamp,
    ) {
        let LookValue::Percent(to) = value else {
            return;
        };
        if channel != Channel::Alpha {
            self.cap_watch.insert(scope);
        }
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
            talk: stamp.flow.and_then(FlowId::main_talk),
        };
        let from = state.get(channel);
        if self.core.start(transition, from).is_err() {
            // 断られた変化は終わりの値へすぐ置く（記録は中心が残した）。
            state.set(channel, to);
            return;
        }
        info!(
            event = "timed_look_started",
            seat = %seat,
            scope,
            ?channel,
            from,
            to,
            duration = ?motion.duration,
            "時間つきの倍率・透明度の変化を始めた"
        );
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

    /// 動いている窓の両方の軸を `at` で止め、その位置で確定する。動いていなければ何もしない。
    fn cancel_move(
        &mut self,
        world: &mut World,
        seat: GhostSeatId,
        scope: u32,
        at: TimePoint,
    ) -> Option<MoveEnded> {
        let Some(flight) = self.moves.remove(&scope) else {
            debug!(
                event = "move_cancel_idle",
                seat = %seat,
                scope,
                "動いていない窓への \\![moveasync,cancel] は何もしない"
            );
            return None;
        };
        Some(timed_move::cancel_move(
            world,
            seat,
            &mut self.core,
            flight,
            at,
        ))
    }

    /// ドラッグの始まった窓の移動を、窓へ書かずに今の位置で止める。
    fn stop_dragged(
        &mut self,
        world: &World,
        seat: GhostSeatId,
        now: TimePoint,
        ended: &mut Vec<MoveEnded>,
    ) {
        let dragged: Vec<u32> = self
            .moves
            .iter()
            .filter(|(_, flight)| timed_move::dragged(world, flight))
            .map(|(&scope, _)| scope)
            .collect();
        for scope in dragged {
            if let Some(flight) = self.moves.remove(&scope) {
                ended.push(timed_move::drop_for_drag(
                    world,
                    seat,
                    &mut self.core,
                    flight,
                    now,
                ));
            }
        }
    }

    /// 着いた移動を確定し、ほかは途中の位置を書く。
    fn settle_moves(
        &mut self,
        world: &mut World,
        seat: GhostSeatId,
        now: TimePoint,
        ended: &mut Vec<MoveEnded>,
    ) {
        let core = &self.core;
        let arrived: Vec<u32> = self
            .moves
            .iter()
            .filter(|(_, flight)| {
                !timed_move::held(world, flight) && timed_move::arrived(core, flight, now)
            })
            .map(|(&scope, _)| scope)
            .collect();
        for scope in arrived {
            if let Some(flight) = self.moves.remove(&scope) {
                ended.push(timed_move::arrive(world, seat, core, flight));
            }
        }
        for flight in self.moves.values_mut() {
            if !timed_move::held(world, flight) {
                timed_move::step_move(world, seat, core, flight);
            }
        }
    }

    /// 相 15 の瞬時の移動。
    #[allow(clippy::too_many_arguments)] // 合図の欄をそのまま受ける
    pub(crate) fn instant_move(
        &mut self,
        world: &mut World,
        seat: GhostSeatId,
        directive: &MoveDirective,
        mode: MoveMode,
        stamp: CueStamp,
        release: Option<ReleaseToken>,
        k: ScaleRatio,
    ) {
        self.begin_due(world, seat, stamp.fire_time);
        timed_move::land_instant(
            world,
            seat,
            &mut self.core,
            &mut self.moves,
            directive,
            mode,
            stamp,
            release,
            k,
            &mut self.ended,
        );
    }

    /// 発火時刻が `until` 以下の合図を発火時刻の順に変化へ直す（同じ時刻は届いた順）。
    fn begin_due(&mut self, world: &mut World, seat: GhostSeatId, until: TimePoint) {
        if !self.inbox.iter().any(|r| r.fire_time() <= until) {
            return;
        }
        let mut due = std::mem::take(&mut self.inbox);
        due.sort_by_key(TimedRequest::fire_time);
        self.inbox = due.split_off(due.partition_point(|r| r.fire_time() <= until));
        let mut ended = std::mem::take(&mut self.ended);
        for request in due {
            self.begin(world, seat, request, &mut ended);
        }
        self.ended = ended;
    }

    /// 見え方を表示層へ書き、描く倍率の変わった窓をそろえる。整合待ちで書かなかったら `true`。
    fn write_looks<S: LookSink>(
        &mut self,
        source: &mut S,
        seat: GhostSeatId,
        world: &mut World,
    ) -> bool {
        let scaling: BTreeSet<u32> = self
            .running_looks
            .iter()
            .filter(|(_, channel)| *channel != Channel::Alpha)
            .map(|&(scope, _)| scope)
            .collect();
        timed_look::write_looks(
            source,
            &self.looks,
            &mut self.cap_watch,
            &scaling,
            seat,
            world,
            &mut |window| timed_move::defer_resnap(&mut self.moves, window),
        )
    }

    /// 作業領域の沿わせ直しとお座りの相手の座り直しが `window` を飛ばすか。動いている窓は飛ばし、着いた後に沿わせ直す。
    pub(crate) fn defer_resnap(&mut self, window: Entity) -> bool {
        timed_move::defer_resnap(&mut self.moves, window)
    }

    #[cfg(test)]
    pub(crate) fn look(&self, scope: u32) -> LookState {
        self.looks.get(&scope).copied().unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn breaks(&self) -> &[TalkId] {
        &self.breaks
    }

    #[cfg(test)]
    pub(crate) fn moving(&self, scope: u32) -> bool {
        self.moves.contains_key(&scope)
    }
}

/// 相 15b: 受け付けた時間つきの指令を変化に直し、フレームの時刻まで進める。変化が残っていれば次の
/// フレームを起こす。
pub fn run_timed_window_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World) {
    let Some(now) = resolve_frame_now(None, world) else {
        return;
    };
    let RuntimeWiring {
        timed,
        presenter,
        attached,
        ..
    } = wiring;
    let looks = attached.then_some(presenter);
    let advanced = timed.get_mut().advance_with(world, seat, now, looks);
    let wake = advanced.running || advanced.deferred;
    for ended in advanced.ended {
        debug!(
            event = "timed_move_ended",
            seat = %seat,
            scope = ended.scope,
            kind = ?ended.kind,
            mode = ?ended.mode,
            talk = ?ended.stamp.flow.and_then(FlowId::main_talk),
            position = ?ended.position,
            remaining = ?ended.remaining,
            elapsed = ?ended.elapsed,
            flow = ended.stamp.flow.and_then(FlowId::parallel).map(tracing::field::debug),
            "時間つきの移動が終わった"
        );
        move_complete::send_move_finished(world, seat, ended, now);
    }
    if wake {
        TickWaker::new().wake();
    }
}

#[cfg(test)]
#[path = "timed_window_tests.rs"]
mod tests;
