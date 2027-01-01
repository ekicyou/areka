//! OS のセッションの終了の受け手（後始末の順を組み、ゴーストの窓へ差す）。

use std::time::Instant;

use areka_kanade::WaitBudget;
use areka_placement::spawn::GhostWindowMarker;
use areka_runtime::layer_notice_drain::drain_layer_notices;
use areka_session::session_end::{SESSION_END_SHIORI_LIMIT, end_session_from};
use bevy_ecs::prelude::{Added, Commands, Entity, Query, With, World};
use bevy_ecs::schedule::Schedules;
use wintf::ecs::window::OnSessionEnd;
use wintf::ecs::{FrameFinalize, WindowHandle};

use crate::reactor;

/// ゴーストの窓へ受け手を差す系を登録する（`register_body` から、プロセスに 1 回）。
pub(crate) fn register(world: &mut World) {
    world
        .resource_mut::<Schedules>()
        .add_systems(FrameFinalize, attach_session_end);
}

/// wintf の `OnSessionEnd` に差す関数（ゴーストの窓とタスクバーの窓で共通）。
pub(crate) fn on_os_session_end(world: &mut World, _entity: Entity) {
    let budget = WaitBudget {
        started: Instant::now(),
        limit: SESSION_END_SHIORI_LIMIT,
    };
    end_session(world, budget, reactor::stop);
}

/// 後始末 → 残った知らせの取り出し → 土台の停止 → 終わりの記録を、同じ予算で行う（2 通目以降は何もしない）。
fn end_session(
    world: &mut World,
    budget: WaitBudget,
    stop_reactor: impl FnOnce(&mut World, WaitBudget),
) {
    let Some(end) = end_session_from(world, budget) else {
        return;
    };
    drain_layer_notices(world);
    stop_reactor(world, budget);
    end.done();
}

/// HWND が付いた瞬間のゴーストの窓へ [`on_os_session_end`] を差す系。
fn attach_session_end(
    mut commands: Commands,
    new_windows: Query<Entity, (With<GhostWindowMarker>, Added<WindowHandle>)>,
) {
    for window in &new_windows {
        commands
            .entity(window)
            .insert(OnSessionEnd(on_os_session_end));
    }
}

#[cfg(test)]
#[path = "session_end_body_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "session_end_body_flow_tests.rs"]
mod flow_tests;
