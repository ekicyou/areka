//! 表示の絵が替わった知らせ（`ShownPictureChanged`）を出す時点の検証。

use super::*;

use std::sync::{Arc, Mutex};

use bevy_ecs::prelude::On;

use super::test_support::{
    build_assets_with_valid_and_empty, build_two_face_assets, hide_ok, make_world_with_gpu,
    pattern_overlay_at, show_ok, show_with, show_with_ok, spawn_window_with_dpi,
};

type Seen = Arc<Mutex<Vec<Entity>>>;

fn listen(world: &mut World) -> Seen {
    let seen: Seen = Arc::default();
    let sink = seen.clone();
    world.add_observer(move |on: On<ShownPictureChanged>| {
        sink.lock().expect("知らせの記録の Mutex").push(on.window);
    });
    seen
}

fn take(seen: &Seen) -> Vec<Entity> {
    std::mem::take(&mut *seen.lock().expect("知らせの記録の Mutex"))
}

fn attached(world: &mut World, assets: (EmoWorld, AtlasTable)) -> (EmoPresenter, Entity) {
    let window = spawn_window_with_dpi(world, 96);
    let mut presenter = EmoPresenter::new();
    presenter.attach_target(TargetId(0), window, assets.0, assets.1, 96);
    (presenter, window)
}

fn two_faces() -> (EmoWorld, AtlasTable) {
    let (world, atlas, _, _) = build_two_face_assets(4, 3);
    (world, atlas)
}

#[test]
fn established_show_notifies_once_with_the_window() {
    let mut world = make_world_with_gpu();
    let seen = listen(&mut world);
    let (mut presenter, window) = attached(&mut world, two_faces());

    show_ok(&mut presenter, &mut world, TargetId(0), 1000);
    assert_eq!(take(&seen), vec![window]);

    show_ok(&mut presenter, &mut world, TargetId(0), 3000);
    assert_eq!(take(&seen), vec![window], "面の替わり");
}

#[test]
fn frame_step_only_apply_notifies_once() {
    let mut world = make_world_with_gpu();
    let seen = listen(&mut world);
    let (mut presenter, window) = attached(&mut world, two_faces());
    show_ok(&mut presenter, &mut world, TargetId(0), 1000);
    take(&seen);

    for x in [0, 1] {
        show_with_ok(
            &mut presenter,
            &mut world,
            TargetId(0),
            1000,
            BindSet::default(),
            pattern_overlay_at(2000, 3000, x, 0),
        );
        assert_eq!(take(&seen), vec![window], "コマ x={x}");
    }
}

#[test]
fn hide_notifies_once_with_the_window() {
    let mut world = make_world_with_gpu();
    let seen = listen(&mut world);
    let (mut presenter, window) = attached(&mut world, two_faces());
    show_ok(&mut presenter, &mut world, TargetId(0), 1000);
    take(&seen);

    hide_ok(&mut presenter, &mut world, TargetId(0));
    assert_eq!(take(&seen), vec![window]);
}

#[test]
fn empty_composition_degrade_notifies_once_with_the_window() {
    let mut world = make_world_with_gpu();
    let seen = listen(&mut world);
    let (mut presenter, window) =
        attached(&mut world, build_assets_with_valid_and_empty(4, 3, 0x51));
    show_ok(&mut presenter, &mut world, TargetId(0), 1000);
    take(&seen);

    show_ok(&mut presenter, &mut world, TargetId(0), 7000);
    assert_eq!(take(&seen), vec![window]);
}

#[test]
fn unresolvable_surface_failure_does_not_notify() {
    let mut world = make_world_with_gpu();
    let seen = listen(&mut world);
    let (mut presenter, _) = attached(&mut world, two_faces());
    show_ok(&mut presenter, &mut world, TargetId(0), 1000);
    take(&seen);

    let outcome = show_with(
        &mut presenter,
        &mut world,
        TargetId(0),
        4242,
        BindSet::default(),
        PatternState::default(),
    );
    assert!(
        matches!(
            outcome,
            Err(PresentError::Compose(ComposeError::SurfaceNotFound(4242)))
        ),
        "{outcome:?}"
    );
    assert_eq!(take(&seen), Vec::<Entity>::new());
}
