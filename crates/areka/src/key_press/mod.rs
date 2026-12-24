//! ゴーストの窓が受けたキーの押下を知らせる（OnKeyPress）。
//!
//! 打ったキーの列がふだんの記録に残らないよう、キーは送れたときの `debug!` にだけ載せる。

mod names;
mod run;

use areka_actor::{ReplyReceiver, reply_channel};
use areka_kanade::{KanadeMsg, RaiseOutcome, ShioriMethod};
use areka_placement::seat::seat_scope;
use areka_session::ghost_session::GhostSeats;
use areka_session::ghost_swap::{is_booting, withhold_event};
use bevy_ecs::prelude::{Entity, World};
use tracing::{debug, info, warn};
use wintf::ecs::window::{KeyDown, key_run};

use run::{Hold, HoldKey, RepeatStep, ReplyState, repeat_step, reply_state};

const EVENT_ID: &str = "OnKeyPress";
/// 仮想キー F4（`VK_F4`）。
const VK_F4: u16 = 0x73;

/// 押しっぱなしの 1 続き（NonSend。最初の送信で World に置く）。
struct KeyPressState(Option<Hold>);

/// 近道に当たらなかった押下を受ける。何も返さない（受け手は常に OS の既定の動きへ渡す）。
pub(crate) fn on_key_down(world: &mut World, window: Entity, key: KeyDown) {
    let skipped = if areka_input::hold::is_held() {
        Some("menu_open")
    } else if is_os_close(key) {
        Some("os_close")
    } else {
        None
    };
    if let Some(reason) = skipped {
        end_hold(world);
        if !key.repeat {
            debug!(
                event = "key_press_skipped",
                reason, "[key_press] OnKeyPress の対象でない押下: 送らない"
            );
        }
        return;
    }

    let now = HoldKey {
        window,
        vk: names::normalize_vk(key.vk),
        run: key_run(),
    };
    if !key.repeat {
        end_hold(world);
        send_and_hold(world, key, now, 1);
        return;
    }
    match step_of_repeat(world, now) {
        RepeatStep::Ignore => {}
        RepeatStep::Send(count) => {
            take_hold(world);
            send_and_hold(world, key, now, count);
        }
        RepeatStep::End { gone } => {
            take_hold(world);
            if gone {
                log_kanade_stopped();
            }
        }
    }
}

/// 押しっぱなしの 1 続きを終える。送った押下が処理されずに終わっていれば記録する。
pub(crate) fn end_hold(world: &mut World) {
    if take_hold(world).is_some_and(|hold| reply_state(hold.reply.try_recv()) == ReplyState::Gone) {
        log_kanade_stopped();
    }
}

fn take_hold(world: &mut World) -> Option<Hold> {
    world.get_non_send_mut::<KeyPressState>()?.0.take()
}

fn step_of_repeat(world: &World, now: HoldKey) -> RepeatStep {
    let state = world.get_non_send::<KeyPressState>();
    let Some(hold) = state.as_ref().and_then(|state| state.0.as_ref()) else {
        return RepeatStep::Ignore;
    };
    repeat_step(Some((hold.key, hold.count)), now, || {
        reply_state(hold.reply.try_recv())
    })
}

/// 送り、送れたときだけ 1 続きを置く。前の 1 続きは呼ぶ側が先に外す。
fn send_and_hold(world: &mut World, key: KeyDown, now: HoldKey, count: u32) {
    if let Some(reply) = send(world, key, now, count) {
        world.insert_non_send(KeyPressState(Some(Hold {
            key: now,
            count,
            reply,
        })));
    }
}

/// 受けた窓のゴーストへ送り、返事の受け口を返す。送れなければ理由を 1 行残す。
fn send(
    world: &World,
    key: KeyDown,
    now: HoldKey,
    count: u32,
) -> Option<ReplyReceiver<RaiseOutcome>> {
    let Some((seat, scope)) = seat_scope(world, now.window) else {
        warn!(
            event = "key_press_not_sent",
            reason = "no_seat",
            entity = ?now.window,
            "[key_press] 押下を受けた窓から席を引けない: 送らない"
        );
        return None;
    };
    let seats = world.get_non_send::<GhostSeats>();
    let Some(session) = seats.as_ref().and_then(|seats| seats.get(seat)) else {
        info!(
            event = "key_press_not_sent",
            reason = "switching",
            seat = %seat,
            "[key_press] ゴーストの切り替えの間に押下を受けた: 送らない"
        );
        return None;
    };
    if is_booting(world, seat) {
        info!(
            event = "key_press_not_sent",
            reason = "booting",
            seat = %seat,
            "[key_press] ゴーストの起動の途中に押下を受けた: 送らない"
        );
        return None;
    }
    if withhold_event(world, seat, EVENT_ID) {
        return None;
    }
    let Some(kanade) = session.kanade() else {
        warn!(
            event = "key_press_not_sent",
            reason = "no_kanade",
            seat = %seat,
            "[key_press] kanade の送り口が無い: 送らない"
        );
        return None;
    };
    let (tx, rx) = reply_channel();
    let message = KanadeMsg::RaiseEvent {
        id: EVENT_ID.to_owned(),
        references: references(key, scope, count),
        method: ShioriMethod::Get,
        reply: Some(tx),
    };
    if kanade.send(message).is_err() {
        warn!(
            event = "key_press_not_sent",
            reason = "send_failed",
            seat = %seat,
            "[key_press] kanade が止まっていて送れなかった"
        );
        return None;
    }
    debug!(
        event = "key_press_sent",
        seat = %seat,
        scope,
        vk = now.vk,
        count,
        "[key_press] OnKeyPress を送った"
    );
    Some(rx)
}

fn log_kanade_stopped() {
    info!(
        event = "key_press_not_sent",
        reason = "kanade_stopped",
        "[key_press] 前に送った押下を処理しないまま kanade が止まった"
    );
}

/// Alt+F4 か。Ctrl も押されていれば、OS は窓を閉じない。
fn is_os_close(key: KeyDown) -> bool {
    key.vk == VK_F4 && key.alt && !key.ctrl
}

fn references(key: KeyDown, scope: usize, count: u32) -> Vec<String> {
    vec![
        names::reference0(key.vk),
        names::normalize_vk(key.vk).to_string(),
        count.to_string(),
        scope.to_string(),
        modifiers(key),
    ]
}

fn modifiers(key: KeyDown) -> String {
    [(key.shift, "shift"), (key.ctrl, "ctrl"), (key.alt, "alt")]
        .into_iter()
        .filter_map(|(down, name)| down.then_some(name))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
#[path = "key_press_tests.rs"]
mod tests;
