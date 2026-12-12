//! 窓を隠す印の付け外しと、積まれる指令の対応。

use super::*;
use crate::bindings::{
    SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
};
use crate::ecs::window::{WindowHandle, drain_window_pos_commands};
use crate::ecs::world::{EcsWorld, UISetup};

const KEEP_REST: i32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
const HIDE: u32 = (SWP_HIDEWINDOW | KEEP_REST) as u32;
const SHOW: u32 = (SWP_SHOWWINDOW | KEEP_REST) as u32;

fn fake_handle(raw: usize) -> WindowHandle {
    WindowHandle::from_raw(raw as *mut _)
}

/// 窓の段を 1 回回し、積まれた指令を（窓・旗）で返す。挿入位置はいつも無し。
fn run(ecs: &mut EcsWorld) -> Vec<(usize, u32)> {
    ecs.world_mut().run_schedule(UISetup);
    ecs.world_mut().clear_trackers();
    drain_window_pos_commands()
        .into_iter()
        .map(|cmd| {
            assert!(cmd.hwnd_insert_after.is_none());
            (cmd.hwnd.as_raw() as usize, cmd.flags.0)
        })
        .collect()
}

/// 付けた窓にだけ隠す指令、外すと出す指令が 1 本ずつ。変わらない回は 0 本。
#[test]
fn marker_enqueues_hide_and_its_removal_enqueues_show() {
    let mut ecs = EcsWorld::new();
    let world = ecs.world_mut();
    let target = world.spawn(fake_handle(0xFFFF_FE11)).id();
    world.spawn(fake_handle(0xFFFF_FE13));
    assert_eq!(run(&mut ecs), []);

    ecs.world_mut().entity_mut(target).insert(WindowHidden);
    assert_eq!(run(&mut ecs), [(0xFFFF_FE11, HIDE)]);
    ecs.world_mut().entity_mut(target).insert(WindowHidden);
    assert_eq!(run(&mut ecs), [], "付いている窓へ付け直しても積まない");

    ecs.world_mut().entity_mut(target).remove::<WindowHidden>();
    assert_eq!(run(&mut ecs), [(0xFFFF_FE11, SHOW)]);
    assert_eq!(run(&mut ecs), []);
}

/// 同じ回のうちに外して付け直した窓は隠れたまま（出す指令を積まない）。
#[test]
fn marker_removed_and_reinserted_in_one_round_never_shows() {
    let mut ecs = EcsWorld::new();
    let target = ecs
        .world_mut()
        .spawn((fake_handle(0xFFFF_FE11), WindowHidden))
        .id();
    run(&mut ecs);

    ecs.world_mut()
        .entity_mut(target)
        .remove::<WindowHidden>()
        .insert(WindowHidden);
    assert_eq!(run(&mut ecs), [(0xFFFF_FE11, HIDE)]);
}

/// まだ窓の無い実体の付け外しと、印つきの実体の片付けは指令を積まない。
#[test]
fn entities_without_a_window_enqueue_nothing() {
    let mut ecs = EcsWorld::new();
    let pending = ecs.world_mut().spawn(WindowHidden).id();
    let closing = ecs
        .world_mut()
        .spawn((fake_handle(0xFFFF_FE11), WindowHidden))
        .id();
    run(&mut ecs);

    ecs.world_mut().entity_mut(pending).remove::<WindowHidden>();
    ecs.world_mut().despawn(closing);
    assert_eq!(run(&mut ecs), []);
}
