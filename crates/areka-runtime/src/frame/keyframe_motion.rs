//! シェルに書かれたキーフレームの動きの相。席の台帳を持ち、動きの在るスコープを集める。

use areka_emo_compose::motion::ShellMotions;
use bevy_ecs::world::World;
use dola::TimePoint;

use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::GhostWindows;

use super::{RuntimeWiring, resolve_frame_now, shell_target};
use crate::target_map::window_scope;

/// 席 1 つの動きの台帳と、相がフレームをまたいで使い回す入れ物。
pub(super) struct KeyframeMotionPhase {
    motions: ShellMotions,
    /// 動きの在るスコープ（番号の順）。
    scopes: Vec<u32>,
}

impl KeyframeMotionPhase {
    pub(super) fn new(seed: u64) -> Self {
        Self {
            motions: ShellMotions::new(seed),
            scopes: Vec::new(),
        }
    }
}

/// 動きの相（席ごとに 1 フレーム 1 回）。シェルの動きが 1 つも無い席では、表示の層への書き込みも起床も無い。
/// 確保は、台帳を初めて作るフレームだけ。
pub(super) fn run_keyframe_motion_phase(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
    frame_now_override: Option<TimePoint>,
) {
    if !wiring.attached {
        return;
    }
    let RuntimeWiring {
        presenter,
        present_drain,
        keyframe_motion: KeyframeMotionPhase { motions, scopes },
        ..
    } = wiring;
    let windows = seat_windows(world, seat);
    // フレームの時刻が無くても先に捨てる。スコープが外れると窓の余白は 0 に戻るので、台帳が残ると、
    // 同じシェルのまま付け直したスコープへ余白を渡し直せない。
    motions.retain_scopes(|scope| {
        windows.is_some_and(|windows| windows.char_window(scope as usize).is_some())
    });
    if resolve_frame_now(frame_now_override, world).is_none() {
        return;
    }
    scopes.clear();
    let present = windows.into_iter().flat_map(GhostWindows::scopes);
    scopes.extend(present.filter_map(window_scope).filter(|&scope| {
        presenter
            .motion_subject(shell_target(scope))
            .is_some_and(|subject| motions.has_motion(scope, subject.world.keyframes()))
    }));
    if scopes.is_empty() {
        drop(present_drain.take_reappeared());
    }
}

#[cfg(test)]
#[path = "keyframe_motion_tests.rs"]
mod tests;
