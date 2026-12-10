//! 表示位置の初期化の前の SHIORI の既定位置の照会と、並べ直しの預かりの口。
//!
//! 並べ直しは、その時点の SHIORI の値で既定位置を解き直す。台本の並べ直しは預かりの列で答えを待ち
//! （[`gate`]・[`ResetGate::ready`]・[`after_release`]）、メニューは [`request_reset`] で照会を送る。
//! 答えは UI スレッドで待たず、毎フレームの [`poll`] が覗いて材料へ入れる。期限は置かない
//! （kanade は受け取った照会に必ず答えるか、受け手を落とす）。

use std::collections::BTreeMap;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};

use areka_actor::{ReplyReceiver, reply_channel};
use areka_kanade::KanadeMsg;
use areka_kanade::resources::{ResourceId, ResourceOutcome};
use areka_placement::reset_pos::reset_window_positions;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{
    put_seat_state, seat_state, seat_state_mut, seat_windows, take_seat_state,
};
use areka_placement::shiori_defaults::{self, QueryKey, query_keys};
use bevy_ecs::prelude::Component;
use bevy_ecs::world::World;
use tracing::warn;
use wintf::ecs::world::TickWaker;

use crate::session_hooks::SessionHooks;

type QueryReply = Vec<(ResourceId, ResourceOutcome)>;

/// 席の照会の答え待ち（席ごとに高々 1 つ）。
#[derive(Component)]
struct DefaultPosQuery {
    // Component は Sync を要るが、受け手は Sync でないので包む。
    rx: Mutex<ReplyReceiver<QueryReply>>,
    for_hold: bool,
    reset_after: bool,
}

/// 預かった並べ直しのための答えが材料へ入った印。
#[derive(Component)]
struct DefaultPosAnswered;

/// 預かりの判定の 1 巡ぶんの口（[`gate`] で引き、判定に渡し、[`after_release`] へ返す）。
#[derive(Default)]
pub struct ResetGate {
    answered: bool,
    in_flight: bool,
    can_send: bool,
    consumed: bool,
    unsent: bool,
    wanted: bool,
}

impl ResetGate {
    /// 並べ直しを今当ててよいか。答えが入っていれば印を消費して真、照会を送れなければ真、
    /// それ以外は照会を望んで偽（並べ直しとその後の指令を預かる）。
    pub fn ready(&mut self) -> bool {
        if self.answered {
            self.answered = false;
            self.consumed = true;
            return true;
        }
        if !self.in_flight && !self.can_send {
            self.unsent = true;
            return true;
        }
        self.wanted = true;
        false
    }
}

/// 席の答えの印と照会の状態を引いた、この巡の口。
pub fn gate(world: &World, seat: GhostSeatId) -> ResetGate {
    let in_flight = seat_state::<DefaultPosQuery>(world, seat).is_some();
    ResetGate {
        answered: seat_state::<DefaultPosAnswered>(world, seat).is_some(),
        in_flight,
        can_send: !in_flight && kanade(world, seat).is_some(),
        ..ResetGate::default()
    }
}

/// 判定の後に、消費した印を外し、望まれた照会を送る。送れなければ答えが入ったのと同じ印を立てる
/// （次の巡で材料の今の値で並べ直す）。
pub fn after_release(world: &mut World, seat: GhostSeatId, gate: ResetGate) {
    if gate.consumed {
        take_seat_state::<DefaultPosAnswered>(world, seat);
    }
    if gate.unsent {
        failed(seat, "no_kanade");
    }
    if !gate.wanted {
        return;
    }
    if let Some(mut query) = seat_state_mut::<DefaultPosQuery>(world, seat) {
        query.for_hold = true;
        return;
    }
    if let Err(reason) = send(world, seat, true, false) {
        failed(seat, reason);
        put_seat_state(world, seat, DefaultPosAnswered);
        TickWaker::new().wake();
    }
}

/// メニューとショートカットの並べ直し: 照会を送り、答えの後で並べ直す。送れなければすぐ並べ直す。
pub fn request_reset(world: &mut World, seat: GhostSeatId) {
    if let Some(mut query) = seat_state_mut::<DefaultPosQuery>(world, seat) {
        query.reset_after = true;
        return;
    }
    if let Err(reason) = send(world, seat, false, true) {
        failed(seat, reason);
        reset_window_positions(world, seat);
    }
}

/// 毎フレーム、席の照会の答えを覗く。答えの `Value` の空でない値があれば材料の SHIORI の値を
/// それで置き換え（全部 `NoContent` なら今の値のまま）、待っていた並べ直しへ進める。
pub fn poll(world: &mut World, seat: GhostSeatId) {
    let Some(mut query) = seat_state_mut::<DefaultPosQuery>(world, seat) else {
        return;
    };
    let peeked = query
        .rx
        .get_mut()
        .unwrap_or_else(PoisonError::into_inner)
        .try_recv();
    let reply = match peeked {
        Ok(None) => return,
        Ok(Some(reply)) => reply,
        Err(_) => {
            failed(seat, "dropped");
            Vec::new()
        }
    };
    let Some(query) = take_seat_state::<DefaultPosQuery>(world, seat) else {
        return;
    };
    let values: BTreeMap<String, String> = reply
        .into_iter()
        .filter_map(|(id, outcome)| match outcome {
            ResourceOutcome::Value(v) if !v.is_empty() => Some((id.as_str().to_owned(), v)),
            _ => None,
        })
        .collect();
    if !values.is_empty() {
        shiori_defaults::replace(world, seat, values);
    }
    if query.for_hold {
        put_seat_state(world, seat, DefaultPosAnswered);
    }
    if query.reset_after {
        reset_window_positions(world, seat);
    }
}

fn kanade(world: &World, seat: GhostSeatId) -> Option<&Sender<KanadeMsg>> {
    world
        .get_resource::<SessionHooks>()
        .and_then(|hooks| (hooks.kanade)(world, seat))
}

fn send(
    world: &mut World,
    seat: GhostSeatId,
    for_hold: bool,
    reset_after: bool,
) -> Result<(), &'static str> {
    let ids: Vec<ResourceId> = seat_windows(world, seat)
        .map(|windows| query_keys(windows.scopes()))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|key| match key {
            QueryKey::Fixed(name) => Some(ResourceId::Fixed(name)),
            QueryKey::Numbered(scope, word) => {
                ResourceId::char_default_position(u32::try_from(scope).ok()?, word)
            }
        })
        .collect();
    let kanade = kanade(world, seat).ok_or("no_kanade")?;
    let (reply, rx) = reply_channel();
    kanade
        .send(KanadeMsg::ResourceQuery { ids, reply })
        .map_err(|_| "send_failed")?;
    put_seat_state(
        world,
        seat,
        DefaultPosQuery {
            rx: Mutex::new(rx),
            for_hold,
            reset_after,
        },
    );
    Ok(())
}

fn failed(seat: GhostSeatId, reason: &'static str) {
    warn!(
        event = "default_pos_query_failed",
        seat = %seat,
        reason,
        "SHIORI の既定位置を照会できないので、今ある値で並べ直す"
    );
}

#[cfg(test)]
#[path = "default_pos_query_tests.rs"]
mod tests;
