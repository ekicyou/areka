//! 切替の待ちの続きが、閉じた後の席を起こさない門の決定論テスト。

use areka_kanade::ChangeHandoff;
use areka_placement::seat::{GhostSeatId, forget_seat};
use bevy_ecs::world::World;
use log_capture_kit::{CapturedEvent, capture};
use temp_path_kit::TempPath;

use super::between::BetweenHold;
use super::fallback_tests::{root_with, switching_world};
use super::*;
use crate::body_systems::NO_BODY;
use crate::boot_resolve::boot_resolve_tests::count_event;

const HOLDING: BodySystems = BodySystems {
    overwrite_between: hold_between,
    ..NO_BODY
};

/// 材料を預けて待っている World に `close` を当てて続きを起こし、続きの記録を返す。
fn resumed_after(name: &str, close: impl FnOnce(&mut World)) -> (World, Vec<CapturedEvent>) {
    let tmp = TempPath::new(name);
    let root = root_with(&tmp, &["A", "B"]);
    let mut world = switching_world(&root, "B");
    world.insert_resource(HOLDING);
    switch_to(
        &mut world,
        GhostSeatId::FIRST,
        ChangeHandoff { script: None },
    );
    assert!(
        world
            .get_non_send::<BetweenHold>()
            .is_some_and(|hold| hold.0.is_some()),
        "材料を預けて待っている"
    );
    close(&mut world);
    let ((), events) = capture(|| resume_between(&mut world));
    (world, events)
}

#[test]
fn resume_between_does_not_boot_after_the_seat_is_taken_down() {
    let (_world, events) = resumed_after("between-close-seat-gone", |world| {
        forget_seat(world, GhostSeatId::FIRST)
    });

    assert_eq!(
        (
            count_event(&events, "ghost_switch_boot_withheld_for_close"),
            count_event(&events, "ghost_switch_no_context"),
        ),
        (1, 0),
        "(起こさない記録・起こす試み): {events:?}"
    );
}

#[test]
fn resume_between_does_not_boot_while_the_app_is_ending() {
    let (_world, events) = resumed_after(
        "between-close-app-ending",
        crate::seat_closing::begin_app_ending,
    );

    assert_eq!(
        (
            count_event(&events, "ghost_switch_boot_withheld_for_close"),
            count_event(&events, "ghost_switch_no_context"),
        ),
        (1, 0),
        "(起こさない記録・起こす試み): {events:?}"
    );
}

#[test]
fn resume_between_boots_as_before_for_a_seat_that_is_not_closed() {
    let (_world, events) = resumed_after("between-close-open-seat", |_| {});

    assert_eq!(
        (
            count_event(&events, "ghost_switch_boot_withheld_for_close"),
            count_event(&events, "ghost_switch_no_context"),
        ),
        (0, 1),
        "(起こさない記録・起こす試み): {events:?}"
    );
}
