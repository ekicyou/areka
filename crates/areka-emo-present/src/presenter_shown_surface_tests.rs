//! 表示の成立で面の番号を窓へ書き、次の刻みを起こす檻（GPU）。
//!
//! 起こした跡はプロセスで 1 つで、同じ crate の他の表示のテストも立てうるので、「起きていない」は主張しない。

use bevy_ecs::query::Changed;
use wintf::ecs::world::tick_waker::testing;

use super::test_support::{
    build_two_face_assets, make_world_with_gpu, show_ok, spawn_window_with_dpi,
};
use super::*;

const T: TargetId = TargetId(0);

fn attached(world: &mut World, presenter: &mut EmoPresenter) -> Entity {
    let window = spawn_window_with_dpi(world, 96);
    let (emo_world, atlas, _, _) = build_two_face_assets(3, 2);
    presenter.attach_target(T, window, emo_world, atlas, 96);
    window
}

fn changed_windows(world: &mut World) -> Vec<Entity> {
    let mut q = world.query_filtered::<Entity, Changed<ShownSurface>>();
    q.iter(world).collect()
}

#[test]
fn shell_writes_surface_and_wakes_only_when_surface_changes() {
    let _lock = testing::lock();
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = attached(&mut world, &mut presenter);
    world.clear_trackers();
    testing::clear();

    show_ok(&mut presenter, &mut world, T, 1000);
    assert_eq!(world.get::<ShownSurface>(window), Some(&ShownSurface(1000)));
    assert_eq!(
        changed_windows(&mut world),
        vec![window],
        "前が無いときも書く"
    );
    assert!(testing::woken(), "書いたら刻みを起こす");

    world.clear_trackers();
    show_ok(&mut presenter, &mut world, T, 1000);
    assert!(changed_windows(&mut world).is_empty(), "同じ面では書かない");

    world.clear_trackers();
    show_ok(&mut presenter, &mut world, T, 3000);
    assert_eq!(world.get::<ShownSurface>(window), Some(&ShownSurface(3000)));
    assert_eq!(changed_windows(&mut world), vec![window]);
    assert!(testing::woken());
}

#[test]
fn balloon_window_gets_no_surface_mark() {
    let mut world = make_world_with_gpu();
    let mut presenter = EmoPresenter::new();
    let window = attached(&mut world, &mut presenter);
    presenter
        .set_visibility_ownership(T, VisibilityOwnership::External)
        .expect("装着済み");

    show_ok(&mut presenter, &mut world, T, 1000);
    show_ok(&mut presenter, &mut world, T, 3000);
    assert_eq!(world.get::<ShownSurface>(window), None);
}
