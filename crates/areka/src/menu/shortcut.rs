//! 位置初期化の 2 つの近道。
//!
//! Ctrl＋Shift＋F12 は「シェル位置初期化」、Ctrl＋Shift＋F10 は「バルーン位置初期化」と同じ働きをする。
//! 受け手はゴーストの窓に wintf の `OnKeyDown` として差すので、ゴーストの窓がキーの入力先のときだけ
//! 効き、ほかのアプリでの同じキーは横取りしない。全体の近道（`RegisterHotKey`）は使わない。
//! 近道に当たらない押下は [`key_press`](crate::key_press) へ渡す。

use std::sync::mpsc::Receiver;

use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedules;
use wintf::ecs::window::{KeyDown, OnKeyDown};

use crate::key_press;
use crate::menu::reset_balloon_pos_frame::reset_balloon_enabled;
use crate::menu::reset_pos_frame::{raise_reset_window_pos, reset_position_enabled};
use areka_placement::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use areka_placement::seat::{GhostSeatId, seat_scope};
use areka_placement::spawn::GhostWindowMarker;
use areka_runtime::layer_notice_drain::drain_layer_notices;

/// 仮想キー F10（`VK_F10`）。
const VK_F10: u16 = 0x79;
/// 仮想キー F12（`VK_F12`）。
const VK_F12: u16 = 0x7B;

/// 位置初期化の近道。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PositionShortcut {
    /// Ctrl＋Shift＋F12（シェル位置初期化）。
    ResetShellPosition,
    /// Ctrl＋Shift＋F10（バルーン位置初期化）。
    ResetBalloonPosition,
}

impl PositionShortcut {
    fn as_str(self) -> &'static str {
        match self {
            Self::ResetShellPosition => "reset_shell_position",
            Self::ResetBalloonPosition => "reset_balloon_position",
        }
    }
}

/// Ctrl と Shift が押され Alt が押されていない・繰り返しでない F12／F10 だけを拾う（純）。
pub(crate) fn shortcut_of(key: KeyDown) -> Option<PositionShortcut> {
    if !key.ctrl || !key.shift || key.alt || key.repeat {
        return None;
    }
    match key.vk {
        VK_F12 => Some(PositionShortcut::ResetShellPosition),
        VK_F10 => Some(PositionShortcut::ResetBalloonPosition),
        _ => None,
    }
}

/// 窓に差す受け手（`OnKeyDown` の署名）。組み合わせが合えば、選べない場面でも真を返して押下を消費する。
/// 合わなければ `OnKeyPress` を送る道へ渡し、偽を返して OS の既定の動きに任せる。
pub(crate) fn on_ghost_key_down(world: &mut World, entity: Entity, key: KeyDown) -> bool {
    let consumed = take_key(world, entity, key);
    drain_layer_notices(world);
    consumed
}

fn take_key(world: &mut World, entity: Entity, key: KeyDown) -> bool {
    let Some(shortcut) = shortcut_of(key) else {
        key_press::on_key_down(world, entity, key);
        return false;
    };
    key_press::end_hold(world);
    if areka_runtime::hold::is_held() {
        tracing::info!(
            event = "position_shortcut_ignored",
            shortcut = shortcut.as_str(),
            reason = "menu_open",
            "[shortcut] 位置初期化の近道を受けたが、メニューが開いている: 何もしない"
        );
        return true;
    }
    let Some((seat, _)) = seat_scope(world, entity) else {
        tracing::warn!(
            event = "position_shortcut_ignored",
            shortcut = shortcut.as_str(),
            reason = "no_seat",
            entity = ?entity,
            "[shortcut] 位置初期化の近道を受けた窓から席を引けない: 何もしない"
        );
        return true;
    };
    let selectable = match shortcut {
        PositionShortcut::ResetShellPosition => reset_position_enabled(world, seat),
        PositionShortcut::ResetBalloonPosition => reset_balloon_enabled(world, seat),
    };
    if !selectable {
        tracing::info!(
            event = "position_shortcut_ignored",
            shortcut = shortcut.as_str(),
            reason = "not_selectable",
            seat = %seat,
            "[shortcut] 位置初期化の近道を受けたが、今は選べない: 何もしない"
        );
        return true;
    }
    match shortcut {
        // メニューと同じ往復（`OnResetWindowPos` の答えで並べ直すかを決める）。
        PositionShortcut::ResetShellPosition => raise_reset_window_pos(world, seat),
        PositionShortcut::ResetBalloonPosition => {
            reset_balloon_positions(world, seat, BalloonResetTrigger::Shortcut);
        }
    }
    true
}

/// 近道の知らせの受信端。
struct ShortcutNotices(Receiver<LayerNotice>);

/// 知らせの受け手を登録する（`register_body` から、プロセスに 1 回）。
pub(crate) fn register_notices(world: &mut World) {
    let inbox = subscribe(world);
    world.insert_non_send(ShortcutNotices(inbox));
    world.get_resource_or_init::<Schedules>().add_systems(
        LayerNoticeDrain,
        take_notices.in_set(LayerNoticeOrder::Body),
    );
}

fn take_notices(world: &mut World) {
    let notices: Vec<_> = world.non_send::<ShortcutNotices>().0.try_iter().collect();
    for notice in notices {
        if let LayerNotice::SeatWindowsChanged { seat } = notice {
            attach_shortcut_receivers(world, seat);
        }
    }
}

/// 席の `GhostWindowMarker` を持つ全 entity（キャラクターの窓とバルーンの窓）へ受け手 [`on_ghost_key_down`]
/// を差す。席の窓が増減した知らせを受けるたびに呼ぶ。
pub(crate) fn attach_shortcut_receivers(world: &mut World, seat: GhostSeatId) {
    let ghost_windows =
        areka_placement::seat_windows::seat_window_entities::<GhostWindowMarker>(world, seat);
    for e in ghost_windows {
        world.entity_mut(e).insert(OnKeyDown(on_ghost_key_down));
    }
}

#[cfg(test)]
#[path = "shortcut_tests.rs"]
mod tests;
