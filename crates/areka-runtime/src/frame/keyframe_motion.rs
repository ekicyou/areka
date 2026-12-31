//! シェルに書かれたキーフレームの動きの相。席の台帳を持ち、動きの在るスコープを集める。

use std::collections::HashMap;

use areka_emo_compose::motion::{Presence, ShellMotions};
use areka_emo_present::EmoPresenter;
use areka_emo_present::balloon_definitions::ScopeBalloonDefinitions;
use areka_emo_text::draw::DEFAULT_FONT_HEIGHT;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use dola::TimePoint;
use wintf::ecs::{WindowHandle, WindowHidden};

use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::seat_windows;
use areka_placement::spawn::GhostWindows;

use super::{RuntimeWiring, balloon_target, resolve_frame_now, shell_target};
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

/// 作者の DPI が `shell_dpi` のシェルの絵での、スコープの 1em の画素の数。
/// バルーンの面 0 の定義だけから決め、台本が変えた面や文字の大きさは見ない。
#[cfg_attr(not(test), expect(dead_code))]
fn em_px(
    presenter: &EmoPresenter,
    definitions: &HashMap<u32, ScopeBalloonDefinitions>,
    scope: u32,
    shell_dpi: u16,
) -> f64 {
    let Some(definitions) = definitions.get(&scope) else {
        return f64::from(DEFAULT_FONT_HEIGHT);
    };
    let height = match definitions.face0().model.font().height() {
        None | Some(0) => f64::from(DEFAULT_FONT_HEIGHT),
        Some(height) => f64::from(height),
    };
    let balloon = presenter.motion_subject(balloon_target(scope));
    let balloon_dpi = balloon.map_or(shell_dpi, |balloon| balloon.author_dpi);
    height * f64::from(shell_dpi) / f64::from(balloon_dpi)
}

/// 装着先の窓の今の様子から、スコープの絵が見えているかを決める。`shown` は面が出ているか。
/// まだ作られていない窓は、隠す印が無ければこのフレームの後の段で見えるので、見えていると数える。
#[cfg_attr(not(test), expect(dead_code))]
fn window_presence(world: &World, window: Entity, shown: bool) -> Presence {
    let hidden = world.get::<WindowHidden>(window).is_some();
    let handle = world.get::<WindowHandle>(window);
    presence(
        shown,
        hidden,
        handle.is_some_and(WindowHandle::is_minimized),
    )
}

fn presence(shown: bool, hidden: bool, minimized: bool) -> Presence {
    if !shown {
        Presence::Gone
    } else if hidden || minimized {
        Presence::Covered
    } else {
        Presence::Seen
    }
}

#[cfg(test)]
#[path = "keyframe_motion_tests.rs"]
mod tests;
