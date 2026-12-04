use std::path::PathBuf;

use areka_placement::seat::{GhostSeatId, GhostSeatIndex, GhostSeatNames};
use areka_runtime::consumer_ledger::test_support::carrier_cue;
use bevy_ecs::world::World;

use super::*;
use crate::install::InstallOrigin;
use crate::update::TargetKind;

fn new_seat(world: &mut World) -> GhostSeatId {
    let names = GhostSeatNames {
        name: String::new(),
        sakura_name: String::new(),
    };
    GhostSeatIndex::allocate(world, names).0
}

#[test]
fn each_boot_binds_its_sinks_to_the_seat_seated_after_it() {
    let mut world = World::new();
    register(&mut world);
    let (a, b) = (new_seat(&mut world), new_seat(&mut world));
    let [mut a_install, _] = cue_sinks(&world);
    bind_pending(&mut world, a);
    let [_, mut b_update] = cue_sinks(&world);
    bind_pending(&mut world, b);

    a_install.emit(carrier_cue("execute", &["install", "path", r"C:\a.nar"]));
    b_update.emit(carrier_cue("updatebymyself", &[]));

    assert_eq!(
        take_install(&world),
        vec![(
            a,
            RawInstallRequest::Path {
                path: PathBuf::from(r"C:\a.nar"),
                origin: InstallOrigin::Script,
            }
        )],
        "A の受け口の要求は A の席で汲まれる"
    );
    assert_eq!(
        take_update(&world),
        vec![(
            b,
            RawUpdateRequest::Current(vec![
                TargetKind::Ghost,
                TargetKind::Shell,
                TargetKind::Balloon
            ])
        )],
        "B の受け口の要求は B の席で汲まれる"
    );
    assert!(take_install(&world).is_empty(), "汲んだ要求は残らない");
}

#[test]
fn a_forgotten_seat_has_no_inbox() {
    let mut world = World::new();
    register(&mut world);
    let a = new_seat(&mut world);
    let _sinks = cue_sinks(&world);
    bind_pending(&mut world, a);
    assert!(install_sender(&world, a).is_some());

    forget(&mut world, a);

    assert!(install_sender(&world, a).is_none());
}

/// A の受け端を据え直しても、B の受け口の要求は B の席で汲まれる。
#[test]
fn rebinding_a_leaves_b_requests_on_b() {
    let mut world = World::new();
    register(&mut world);
    let (a, b) = (new_seat(&mut world), new_seat(&mut world));
    let _a_sinks = cue_sinks(&world);
    bind_pending(&mut world, a);
    let [mut b_install, _] = cue_sinks(&world);
    bind_pending(&mut world, b);
    b_install.emit(carrier_cue("execute", &["install", "path", r"C:\b.nar"]));

    let _a_again = cue_sinks(&world);
    bind_pending(&mut world, a);

    assert_eq!(
        take_install(&world),
        vec![(
            b,
            RawInstallRequest::Path {
                path: PathBuf::from(r"C:\b.nar"),
                origin: InstallOrigin::Script,
            }
        )]
    );
}

/// 汲まれていない要求を持つ席の受け端を据え直すと、捨てた数が記録に残る。
#[test]
fn rebinding_a_seat_with_unread_requests_logs_what_it_drops() {
    let mut world = World::new();
    register(&mut world);
    let a = new_seat(&mut world);
    let [mut a_install, mut a_update] = cue_sinks(&world);
    bind_pending(&mut world, a);
    a_install.emit(carrier_cue("execute", &["install", "path", r"C:\a.nar"]));
    a_update.emit(carrier_cue("updatebymyself", &[]));

    let _a_again = cue_sinks(&world);
    let ((), events) = log_capture_kit::capture(|| bind_pending(&mut world, a));

    let dropped: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("seat_cue_requests_dropped"))
        .collect();
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].level, tracing::Level::WARN);
    assert_eq!(dropped[0].field("seat"), Some(a.to_string().as_str()));
    assert_eq!(dropped[0].field("install"), Some("1"));
    assert_eq!(dropped[0].field("update"), Some("1"));
    assert!(
        take_install(&world).is_empty(),
        "古い要求は新しい受け端へ移らない"
    );
}
