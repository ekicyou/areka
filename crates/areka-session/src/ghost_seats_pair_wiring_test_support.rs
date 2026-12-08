//! 2 体の World の席ごとに、毎フレームの相の偽の結線を据えるテストの支え。

use std::sync::mpsc::{self, Sender};

use areka_emo_present::PresentCommand;
use areka_placement::seat::{GhostSeatId, put_in_seat_map};
use areka_runtime::frame::test_support::{headless_wiring_with, zero_clock};
use areka_runtime::frame::wiring::test_support::attached_mut;
use areka_runtime::window_state_cue::WindowStateDirective;
use bevy_ecs::world::World;

/// 席の偽の結線へ送る口（受け端は結線が持つ）。
pub struct FakeWiringEnds {
    /// 表示の指令（SERIKO の刻みが送るのと同じ口）。
    pub present: areka_actor::RetainedSender<PresentCommand>,
    /// 常に手前の指令。
    pub window_state: Sender<WindowStateDirective>,
}

/// 席に GPU の無い毎フレームの相の結線を装着済みとして据え、送り口を返す。
///
/// 装着済みにするのは、表示の指令を取り出す相が装着の前は指令に触らないため。
pub fn put_fake_wiring_for_test(world: &mut World, seat: GhostSeatId) -> FakeWiringEnds {
    let (present, present_rx) = areka_actor::retained_channel();
    let mut wiring = headless_wiring_with(present_rx, zero_clock());
    *attached_mut(&mut wiring) = true;
    let (window_state, window_state_rx) = mpsc::channel();
    wiring.attach_window_state_rx(window_state_rx);
    put_in_seat_map(world, seat, wiring);
    FakeWiringEnds {
        present,
        window_state,
    }
}

#[cfg(test)]
#[path = "ghost_seats_pair_frame_tests.rs"]
mod tests;
