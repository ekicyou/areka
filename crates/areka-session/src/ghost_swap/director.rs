//! 交代モードの番を、席の窓と dispatcher へ写す進行役（UI スレッドの系）。

use areka_interface::seat_ghost::seat_ghost;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use areka_ghost::dispatcher::DispatcherMsg;
use areka_placement::follow::CharDragSession;
use areka_placement::seat::{GhostSeatId, in_seat_map, seat_ghost_name};
use areka_runtime::frame::frame_system;
use areka_runtime::layer_notice_drain::drain_before_frame;
use areka_runtime::seat_hidden::window_entities;
use areka_runtime::skin_switch::SkinSwitchInFlight;
use areka_talk::{StartKind, TalkId};
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;
use wintf::ecs::Update;
use wintf::ecs::drag::DraggingState;
use wintf::ecs::world::TickWaker;

use super::windows::sync_seat;
use super::{GhostSwap, drop_own_held, seats};
use crate::ghost_call::CallInFlight;
use crate::ghost_quit::ghost_quit_system;
use crate::ghost_switch::{BUSY_INSTALL, BUSY_UPDATE, switch_in_flight};
use crate::seat_closing::is_closing;
use areka_interface::marks::is_busy;
use areka_interface::reload_in_flight::ReloadInFlight;
use areka_interface::swap_board::board::{Board, Mode, Turn};
use areka_interface::swap_board::{SwapBoard, lock};
use areka_interface::switch_in_flight::SwitchStage;

/// 番が来ているのに塞がっている間、解けたかを見直す間隔。
const BLOCKED_RECHECK: Duration = Duration::from_millis(100);

/// 進行役を `Update` の終了の相と知らせの取り出しの後・毎フレームの相の前へ登録する。
///
/// 隠す印は同じ刻みの `UISetup` が、バルーンの畳みは同じ刻みの毎フレームの相が拾う。
pub(super) fn register(world: &mut World) {
    world.get_resource_or_init::<Schedules>().add_systems(
        Update,
        advance
            .after(ghost_quit_system)
            .after(drain_before_frame)
            .before(frame_system),
    );
}

/// 番が来ていて塞がりが無ければ、確定して窓と dispatcher へ写す。待つなら次に起きる時刻を預ける。
fn advance(world: &mut World, mut blocked_by: Local<Option<&'static str>>) {
    let (Some(swap), Some(GhostSwap { clock, .. })) = (
        world.get_resource::<SwapBoard>(),
        world.get_resource::<GhostSwap>(),
    ) else {
        return;
    };
    let (mode, displayed) = {
        let board = lock(&swap.0);
        (board.mode(), board.displayed_seat())
    };
    if mode != Mode::On {
        *blocked_by = None;
        return;
    }
    let (board, clock) = (Arc::clone(&swap.0), clock.clone());

    if displayed.is_none() {
        let mut seats = seats(world);
        seats.retain(|&seat| !is_closing(world, seat));
        take(world, &board, |board| {
            let boot_order: Vec<_> = seats.iter().filter_map(|&s| board.key_at(s)).collect();
            board.fill_vacancy(boot_order, clock.now())
        });
    }

    drop_held_by_operations(world, &board);

    // 確定した後の番も読む（台本の無い予約の相手の占有の終わりを、この回で預けるため）。
    let block = loop {
        let (turn, displayed) = {
            let board = lock(&board);
            (board.turn_due(clock.now()), board.displayed_seat())
        };
        match turn {
            Turn::Idle | Turn::Playing => break None,
            Turn::Until(end) => {
                TickWaker::new().wake_at(end);
                break None;
            }
            Turn::Switch { .. } | Turn::PlayOwn { .. } => {}
        }
        if let Some((seat, reason)) = displayed.and_then(|seat| Some((seat, blocked(world, seat)?)))
        {
            TickWaker::new().wake_after(BLOCKED_RECHECK);
            break Some((seat, reason));
        }
        take(world, &board, |board| board.take_turn(clock.now()));
    };

    let reason = block.map(|(_, reason)| reason);
    if let Some((seat, reason)) = block.filter(|_| *blocked_by != reason) {
        tracing::debug!(
            event = "ghost_swap_turn_blocked",
            seat = seat.get(),
            ghost = seat_ghost_name(world, seat),
            reason,
            "[ghost_swap] 番が来ているが、済むまで表示も再生も替えない"
        );
    }
    *blocked_by = reason;
}

/// 操作を受け付けた後に持たれ、その操作と待ち合う開始を捨てる。
///
/// 切り替えの送り出しの段に在る席は種類を問わない（隠れている席も、更新・インストールが番を塞ぐので待ち合う）。
/// ほかの段と操作は、表示中の席の「話していないときだけ」の開始だけ（迎え入れの間に持たれた起動の台本は残す）。
fn drop_held_by_operations(world: &World, board: &Mutex<Board>) {
    for seat in seats(world) {
        let Some(operation) = operation(world, seat) else {
            continue;
        };
        let sending_off = switch_in_flight(world, seat)
            .is_some_and(|flight| flight.stage == SwitchStage::SendOff);
        let stuck = {
            let board = lock(board);
            let held = board.key_at(seat).and_then(|key| board.held_by(key));
            held.is_some_and(|held| {
                sending_off
                    || (held.kind == StartKind::WhenIdle && board.displayed_seat() == Some(seat))
            })
        };
        if stuck {
            drop_own_held(world, seat, operation);
        }
    }
}

/// 表示中の席の、表示の切り替えを待たせる理由。
fn blocked(world: &World, seat: GhostSeatId) -> Option<&'static str> {
    if areka_runtime::hold::is_held() {
        return Some("menu");
    }
    if dragging(world, seat) {
        return Some("drag");
    }
    operation(world, seat)
        .or_else(|| is_busy(world, BUSY_INSTALL).then_some(BUSY_INSTALL))
        .or_else(|| is_busy(world, BUSY_UPDATE).then_some(BUSY_UPDATE))
}

/// 席で進んでいる、トークの完了を待つ操作。
pub(crate) fn operation(world: &World, seat: GhostSeatId) -> Option<&'static str> {
    [
        in_seat_map::<SkinSwitchInFlight>(world, seat).map(|_| "skin_switch"),
        in_seat_map::<ReloadInFlight>(world, seat).map(|_| "reload"),
        switch_in_flight(world, seat).map(|_| "ghost_switch"),
        in_seat_map::<CallInFlight>(world, seat).map(|flight| flight.purpose.operation()),
    ]
    .into_iter()
    .flatten()
    .next()
}

/// 席の窓をドラッグしているか（キャラクターの窓は控え、バルーンの窓は wintf の印で見る）。
fn dragging(world: &World, seat: GhostSeatId) -> bool {
    world
        .get_resource::<CharDragSession>()
        .is_some_and(|drag| drag.seat() == Some(seat))
        || window_entities(world, seat).any(|window| world.get::<DraggingState>(window).is_some())
}

/// `decide` の番を 1 つの錠の中で確定し、錠を放してから、隠す側と出す側の窓を替えて台本を放す。
fn take(world: &mut World, board: &Mutex<Board>, decide: impl FnOnce(&mut Board) -> Turn) {
    let (from, to, release, cause) = {
        let mut board = lock(board);
        let waiting = board.waiting();
        let from = board.displayed_seat();
        let (key, talk_id, cause) = match decide(&mut board) {
            Turn::Switch {
                to, release, cause, ..
            } => (to, release, Some(cause)),
            Turn::PlayOwn { key, talk_id } => (key, Some(talk_id), None),
            Turn::Idle | Turn::Playing | Turn::Until(_) => return,
        };
        let Some(to) = board.displayed_seat() else {
            return;
        };
        let position = waiting
            .iter()
            .position(|held| held.key == key)
            .map(|i| i + 1);
        (from, to, talk_id.zip(position), cause)
    };

    if let Some(cause) = cause {
        if let Some(from) = from {
            sync_seat(world, from);
        }
        sync_seat(world, to);
        tracing::info!(
            event = "ghost_swap_switched",
            from_seat = from.map(GhostSeatId::get),
            from_ghost = from.map_or("", |from| seat_ghost_name(world, from)),
            to_seat = to.get(),
            to_ghost = seat_ghost_name(world, to),
            cause = ?cause,
            "[ghost_swap] 表示を替えた"
        );
    }
    if let Some((talk_id, position)) = release {
        release_held(world, Some(to), talk_id, position);
    }
}

/// 席の dispatcher へ指示を送る（席か実行系が無ければ偽）。
pub(super) fn send(world: &World, seat: Option<GhostSeatId>, msg: DispatcherMsg) -> bool {
    seat.and_then(|seat| seat_ghost(world, seat)?.runtime())
        .is_some_and(|runtime| runtime.dispatcher().send(msg).is_ok())
}

/// 席の dispatcher へ、持っている台本を放させる（送れたら真）。
pub(super) fn release_held(
    world: &World,
    seat: Option<GhostSeatId>,
    talk_id: TalkId,
    position: usize,
) -> bool {
    let sent = send(world, seat, DispatcherMsg::ReleaseHeld { talk_id });
    let ghost = seat.map_or("", |seat| seat_ghost_name(world, seat));
    let seat = seat.map(GhostSeatId::get);
    if sent {
        tracing::info!(
            event = "ghost_swap_released",
            seat,
            ghost,
            talk_id = talk_id.0,
            position,
            "[ghost_swap] 待っていた台本を待ち行列から出して再生する"
        );
    } else {
        tracing::warn!(
            event = "ghost_swap_release_undelivered",
            seat,
            ghost,
            talk_id = talk_id.0,
            position,
            reason = "dispatcher_gone",
            "[ghost_swap] 席の実行系が止まっているので、待っていた台本を再生できない"
        );
    }
    sent
}

#[cfg(test)]
#[path = "director_tests.rs"]
pub(super) mod tests;
