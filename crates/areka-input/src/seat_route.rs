//! 窓の entity から席と席の入力の結線を引く口と、席を据えるまでの入力の結線の預かり。

use std::collections::HashSet;
use std::sync::mpsc::Receiver;

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;

use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_placement::seat::{
    GhostSeatId, forget_in_seat_map, in_seat_map, in_seat_map_mut, put_in_seat_map,
    seat_ghost_name, seat_scope, take_from_seat_map,
};

use areka_runtime::balloon_hover::BalloonHover;

use super::MouseWiring;
use super::balloon::{BalloonWiring, ChoiceSelectionInbox};
use super::choice_drain::ChoiceForwarder;
use super::shell_box::ShellBoxHover;
use super::user_break::UserBreakWiring;

/// 窓の（席・スコープ・席の結線）。窓に席の印が無い・席に結線が無いときは記録して `None`。
pub fn seat_wiring<T: 'static>(world: &World, entity: Entity) -> Option<(GhostSeatId, usize, &T)> {
    let Some((seat, scope)) = seat_scope(world, entity) else {
        warn_unresolved::<T>(None, entity);
        return None;
    };
    let Some(wiring) = in_seat_map::<T>(world, seat) else {
        warn_unresolved::<T>(Some(seat), entity);
        return None;
    };
    Some((seat, scope, wiring))
}

fn warn_unresolved<T>(seat: Option<GhostSeatId>, entity: Entity) {
    tracing::warn!(
        event = "input_seat_unresolved",
        seat = ?seat,
        entity = ?entity,
        wiring = std::any::type_name::<T>(),
        "窓から席の入力の結線を引けない: 入力を捨てる"
    );
}

/// 窓ごとに 1 度だけ記録した窓（移動のたび・毎フレームに同じ警告を出さない）。
#[derive(Default)]
struct WarnedWindows(HashSet<Entity>);

/// 窓の席に `T` の結線が無いことを、窓ごとに 1 度だけ記録する。
pub(crate) fn warn_unresolved_once<T>(world: &mut World, entity: Entity) {
    if !world.contains_non_send::<WarnedWindows>() {
        world.insert_non_send(WarnedWindows::default());
    }
    if world.non_send_mut::<WarnedWindows>().0.insert(entity) {
        warn_unresolved::<T>(seat_scope(world, entity).map(|(seat, _)| seat), entity);
    }
}

/// 起動は席を据えるより先に走るので、起動で作った入力の結線は席を据えるまでここで預かる。
#[derive(Default)]
pub(crate) struct PendingSeatInput {
    pub(crate) mouse: Option<MouseWiring>,
    pub(crate) balloon: Option<(BalloonWiring, ChoiceSelectionInbox)>,
    pub(crate) forwarder: Option<ChoiceForwarder>,
    pub(crate) user_break: Option<UserBreakWiring>,
}

pub(crate) fn pending(world: &mut World) -> Mut<'_, PendingSeatInput> {
    if !world.contains_non_send::<PendingSeatInput>() {
        world.insert_non_send(PendingSeatInput::default());
    }
    world.non_send_mut::<PendingSeatInput>()
}

/// 預かった入力の結線をその席の表へ移す（ほかの席の結線には触らない）。
pub fn bind_pending_input(world: &mut World, seat: GhostSeatId) {
    let Some(pending) = world.remove_non_send::<PendingSeatInput>() else {
        return;
    };
    warn_dropped_input(world, seat, &pending);
    if let Some(mouse) = pending.mouse {
        put_in_seat_map(world, seat, mouse);
    }
    if let Some((balloon, inbox)) = pending.balloon {
        put_in_seat_map(world, seat, balloon);
        put_in_seat_map(world, seat, inbox);
        put_in_seat_map(world, seat, BalloonHover::default());
        put_in_seat_map(world, seat, ShellBoxHover::default());
    }
    if let Some(forwarder) = pending.forwarder {
        put_in_seat_map(world, seat, forwarder);
    }
    if let Some(user_break) = pending.user_break {
        put_in_seat_map(world, seat, user_break);
    }
}

/// 据え直す結線の受信端に汲んでいない知らせが残っていれば、捨てる数を記録する。
///
/// 古い知らせは新しい受信端へ移せない（送出端は古いゴーストの側だけが持つ）。
fn warn_dropped_input(world: &mut World, seat: GhostSeatId, pending: &PendingSeatInput) {
    let choice = if pending.balloon.is_some() {
        take_from_seat_map::<ChoiceSelectionInbox>(world, seat)
            .map_or(0, |inbox| inbox.0.try_iter().count())
    } else {
        0
    };
    let user_break = if pending.user_break.is_some() {
        take_from_seat_map::<UserBreakWiring>(world, seat).map_or(0, |w| w.unread_signals())
    } else {
        0
    };
    if choice + user_break > 0 {
        tracing::warn!(
            event = "seat_input_requests_dropped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            choice,
            user_break,
            "据え直す席の入力の受信端に汲んでいない知らせが残っていたので捨てました"
        );
    }
}

/// 席の入力の結線を全部消す（席の消し方として登録する）。
pub fn forget_seat_input(world: &mut World, seat: GhostSeatId) {
    forget_in_seat_map::<MouseWiring>(world, seat);
    forget_in_seat_map::<BalloonWiring>(world, seat);
    forget_in_seat_map::<ChoiceSelectionInbox>(world, seat);
    forget_in_seat_map::<BalloonHover>(world, seat);
    forget_in_seat_map::<ShellBoxHover>(world, seat);
    forget_in_seat_map::<ChoiceForwarder>(world, seat);
    forget_in_seat_map::<UserBreakWiring>(world, seat);
}

/// 席の窓に今は無いスコープと窓の入力の覚え（バルーンのホバー・マウスの間引き・キャラクターの
/// カーソル）を消す。席の窓が増減した後に呼ぶ（何度呼んでも同じ）。窓の entity を鍵にするマウスの
/// 覚えは見張り（`char_watch`）が毎フレーム刈る。
pub fn forget_gone_windows(world: &mut World, seat: GhostSeatId) {
    let scopes: HashSet<usize> = areka_placement::seat_windows::seat_windows(world, seat)
        .map(|gw| gw.scopes().collect())
        .unwrap_or_default();
    let keep = |scope: usize| scopes.contains(&scope);
    if let Some(mouse) = in_seat_map_mut::<MouseWiring>(world, seat) {
        mouse.throttle.retain(|&scope, _| keep(scope as usize));
    }
    if let Some(balloon) = in_seat_map_mut::<BalloonWiring>(world, seat) {
        balloon.retain_hover(keep);
    }
    if let Some(hover) = in_seat_map_mut::<BalloonHover>(world, seat) {
        hover.retain_scopes(keep);
    }
    if let Some(hover) = in_seat_map_mut::<ShellBoxHover>(world, seat) {
        hover.retain_scopes(keep);
    }
    super::char_watch::cursor_answer::forget_dead_windows(world);
}

struct InputNotices(Receiver<LayerNotice>);

/// 層の間の知らせの、入力の受け手を登録する（プロセスに 1 回）。
pub fn register_notice_receiver(world: &mut World) {
    let inbox = subscribe(world);
    world.insert_non_send(InputNotices(inbox));
    world.get_resource_or_init::<Schedules>().add_systems(
        LayerNoticeDrain,
        drain_input_notices.in_set(LayerNoticeOrder::Input),
    );
}

fn drain_input_notices(world: &mut World) {
    let notices: Vec<_> = world.non_send::<InputNotices>().0.try_iter().collect();
    for notice in notices {
        if let LayerNotice::SeatWindowsChanged { seat } = notice {
            super::attach_char_pointer_handlers(world, seat);
            super::balloon::attach_balloon_pointer_handlers(world, seat);
            forget_gone_windows(world, seat);
        }
    }
}

#[cfg(test)]
#[path = "seat_route_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "seat_route_forget_tests.rs"]
mod forget_tests;

#[cfg(test)]
#[path = "seat_route_pair_tests.rs"]
mod pair_tests;
