use std::sync::mpsc;

use areka_placement::seat::{
    GhostSeatIndex, GhostSeatNames, forget_seat, in_seat_map, put_in_seat_map,
};
use bevy_ecs::world::World;

use super::super::RuntimeWiring;
use super::super::test_support::{headless_wiring_with, zero_clock};
use super::for_each_wired_seat;
use crate::source_text_test_support::code_only;

/// 相の間に席が降りたら結線を戻さず、降りなければ同じ席へ戻す。
#[test]
fn a_seat_forgotten_during_its_phases_does_not_get_its_wiring_back() {
    let mut world = World::new();
    let names = || GhostSeatNames {
        name: String::new(),
        sakura_name: String::new(),
    };
    let (kept, _) = GhostSeatIndex::allocate(&mut world, names());
    let (gone, _) = GhostSeatIndex::allocate(&mut world, names());
    for seat in [kept, gone] {
        put_in_seat_map(
            &mut world,
            seat,
            headless_wiring_with(mpsc::channel().1, zero_clock()),
        );
    }

    let mut visited = Vec::new();
    for_each_wired_seat(&mut world, |_, seat, world| {
        visited.push(seat);
        if seat == gone {
            forget_seat(world, seat);
        }
    });

    assert_eq!(
        (
            visited,
            in_seat_map::<RuntimeWiring>(&world, kept).is_some(),
            in_seat_map::<RuntimeWiring>(&world, gone).is_some(),
        ),
        (vec![kept, gone], true, false)
    );
}

/// 毎フレームの相と本体への口の宣言は、席を引数で受け、「ただ 1 つの席」を引かない。
#[test]
fn no_phase_or_hook_declaration_reaches_for_the_only_seat() {
    let sources = [
        ("frame.rs", include_str!("../frame.rs")),
        ("seat_loop.rs", include_str!("seat_loop.rs")),
        ("attach.rs", include_str!("attach.rs")),
        ("balloon_face.rs", include_str!("balloon_face.rs")),
        (
            "balloon_offset_follow.rs",
            include_str!("balloon_offset_follow.rs"),
        ),
        ("dpi.rs", include_str!("dpi.rs")),
        ("drain_resnap.rs", include_str!("drain_resnap.rs")),
        (
            "drain_resnap_defer.rs",
            include_str!("drain_resnap_defer.rs"),
        ),
        ("move_hold.rs", include_str!("move_hold.rs")),
        ("move_shift.rs", include_str!("move_shift.rs")),
        ("scale_notice.rs", include_str!("scale_notice.rs")),
        ("scale_text.rs", include_str!("scale_text.rs")),
        ("status_report.rs", include_str!("status_report.rs")),
        ("switch.rs", include_str!("switch.rs")),
        ("window_state.rs", include_str!("window_state.rs")),
        ("wiring.rs", include_str!("wiring.rs")),
        ("work_area_sync.rs", include_str!("work_area_sync.rs")),
        ("zorder_descript.rs", include_str!("zorder_descript.rs")),
        ("zorder_drain.rs", include_str!("zorder_drain.rs")),
        (
            "balloon_visibility_phase.rs",
            include_str!("../balloon_visibility_phase.rs"),
        ),
        ("session_hooks.rs", include_str!("../session_hooks.rs")),
    ];
    let found: Vec<&str> = sources
        .iter()
        .filter(|(_, source)| code_only(source).contains("only_seat"))
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        found,
        Vec::<&str>::new(),
        "「ただ 1 つの席」を引く相・口のファイル"
    );
}
