use crate::ghost_session::ghost_seats::take_seat_session_for_test;
use areka_interface::seat_ghost::seat_ghost;
use std::path::{Path, PathBuf};

use areka_placement::seat::{GhostSeat, GhostSeatIndex, GhostSeatNames};
use bevy_ecs::world::World;

use super::*;
use crate::ghost_session::GhostSession;
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostDecision, GhostRoute};
use areka_interface::seat_current::{ConfigInputs, CurrentGhost};

fn current(dir: &Path) -> CurrentGhost {
    CurrentGhost {
        cfg: ConfigInputs {
            ghost_root: dir.to_path_buf(),
            balloon_root: dir.join("balloon"),
        },
        ghost: GhostDecision {
            route: GhostRoute::Memory,
            dir: dir.to_path_buf(),
            folder: dir.file_name().map(|n| n.to_string_lossy().into_owned()),
        },
        balloon: BalloonDecision {
            route: BalloonRoute::Memory,
            dir: dir.join("balloon"),
            folder: Some("balloon".to_owned()),
        },
    }
}

fn seat(world: &mut World, dir: &str, origin: GhostSeatOrigin) -> GhostSeatId {
    let dir = PathBuf::from(dir);
    let session = GhostSession::for_test(None, dir.clone());
    seat_session(world, session, current(&dir), origin)
}

#[test]
fn unseating_one_of_two_seats_leaves_the_other_seated() {
    let mut world = World::new();
    let a = seat(&mut world, r"C:\ghosts\a", GhostSeatOrigin::Startup);
    let b = seat(&mut world, r"C:\ghosts\b", GhostSeatOrigin::TestEntry);
    assert_ne!(a, b);
    let b_entity = world.resource::<GhostSeatIndex>().entity(b).unwrap();

    let down = unseat(&mut world, b).expect("降ろした席のゴーストが返る");

    assert_eq!(down.ghost.ghost_dir(), Path::new(r"C:\ghosts\b"));
    let index = world.resource::<GhostSeatIndex>();
    assert_eq!(index.in_boot_order().collect::<Vec<_>>(), vec![a]);
    assert!(
        world.get_entity(b_entity).is_err(),
        "降ろした席の entity が残っている"
    );
    let seats = world.non_send::<GhostSeats>();
    assert!(seats.get(b).is_none());
    assert_eq!(
        seat_ghost(&world, a).map(|s| s.ghost_dir().to_path_buf()),
        Some(PathBuf::from(r"C:\ghosts\a"))
    );
}

#[test]
fn seating_puts_names_origin_and_current_on_the_seat_entity() {
    let mut world = World::new();
    let a = seat(&mut world, r"C:\ghosts\a", GhostSeatOrigin::TestEntry);

    let entity = world.resource::<GhostSeatIndex>().entity(a).unwrap();
    let e = world.entity(entity);
    assert_eq!(e.get::<GhostSeat>().map(|s| s.id), Some(a));
    assert_eq!(
        e.get::<GhostSeatNames>().map(|n| n.name.as_str()),
        Some("a"),
        "名前の無いゴーストはフォルダ名を席の名前にする"
    );
    assert_eq!(
        e.get::<GhostSeatOrigin>(),
        Some(&GhostSeatOrigin::TestEntry)
    );
    assert_eq!(
        e.get::<GhostSeatCurrent>().map(|c| c.0.ghost.dir.clone()),
        Some(PathBuf::from(r"C:\ghosts\a"))
    );
}

#[test]
fn seat_running_matches_folder_names_case_insensitively() {
    let mut world = World::new();
    let _a = seat(&mut world, r"C:\ghosts\a", GhostSeatOrigin::Startup);
    let b = seat(&mut world, r"C:\ghosts\Emily", GhostSeatOrigin::TestEntry);

    assert_eq!(seat_running(&world, "EMILY", None), Some(b));
    assert_eq!(seat_running(&world, "other", None), None);
}

#[test]
fn startup_and_called_seats_write_app_scope_and_test_entry_does_not() {
    assert_eq!(
        [
            GhostSeatOrigin::Startup,
            GhostSeatOrigin::TestEntry,
            GhostSeatOrigin::Called
        ]
        .map(GhostSeatOrigin::writes_app_scope),
        [true, false, true]
    );
}

#[test]
fn seat_running_compares_folder_names_and_skips_the_excepted_seat() {
    let mut world = World::new();
    let a = seat(&mut world, r"C:\ghosts\a", GhostSeatOrigin::Startup);
    assert_eq!(seat_running(&world, "a", Some(a)), None, "ほかの席が無い");
    assert_eq!(seat_running(&world, "a", None), Some(a));

    let b = seat(
        &mut world,
        r"D:\copy\ghost\Emily",
        GhostSeatOrigin::TestEntry,
    );
    assert_eq!(
        seat_running(&world, "emily", Some(a)),
        Some(b),
        "置き場が違ってもフォルダ名が同じなら同じゴースト"
    );
    assert_eq!(seat_running(&world, "emily", Some(b)), None);
    assert_eq!(seat_running(&world, "other", None), None);

    let taken = take_seat_session_for_test(&mut world, b);
    assert!(taken.is_some());
    assert_eq!(
        seat_running(&world, "emily", Some(a)),
        None,
        "セッションの外れた席は動いていない"
    );
}

#[test]
fn latest_is_the_last_seated_seat() {
    let mut world = World::new();
    let a = seat(&mut world, r"C:\ghosts\a", GhostSeatOrigin::Startup);
    let b = seat(&mut world, r"C:\ghosts\b", GhostSeatOrigin::TestEntry);
    {
        let index = world.resource::<GhostSeatIndex>();
        let seats = world.non_send::<GhostSeats>();
        assert_eq!(seats.latest(index), Some(b));
        assert_eq!(
            seats
                .in_boot_order(index)
                .map(|(s, _)| s)
                .collect::<Vec<_>>(),
            vec![a, b]
        );
    }

    let _ = unseat(&mut world, b);

    let index = world.resource::<GhostSeatIndex>();
    assert_eq!(world.non_send::<GhostSeats>().latest(index), Some(a));
}

#[test]
fn forgetting_a_seat_directly_also_clears_its_session() {
    let mut world = World::new();
    install(&mut world);
    let a = seat(&mut world, r"C:\ghosts\a", GhostSeatOrigin::Startup);

    areka_placement::seat::forget_seat(&mut world, a);

    assert!(world.non_send::<GhostSeats>().get(a).is_none());
}

/// バルーンの決めの書き込みと今のゴーストの読みは席の決めを通り、起動の決めは起動したときのまま残る。
#[test]
fn balloon_choice_and_ghost_folder_go_through_the_seat_not_the_startup_choice() {
    let mut world = World::new();
    world.insert_resource(areka_interface::boot_context::BootContext {
        roots: areka_ghost::BasewareRoots::single(PathBuf::from(r"C:\root")),
        roots_origin: areka_interface::boot_context::RootsOrigin::EnvVar,
        app_profile_dir: PathBuf::from(r"C:\profile"),
        helper_dir: PathBuf::from(r"C:\helper"),
        argv_session: false,
        modules: areka_interface::boot_context::ModulePolicy::Load,
        startup: current(Path::new(r"C:\ghosts\boot")),
    });
    let a = seat(&mut world, r"C:\ghosts\a", GhostSeatOrigin::Startup);
    let next = areka_interface::skin::SkinCandidate {
        dir: PathBuf::from(r"C:\balloons\next"),
        folder: "next".to_owned(),
        name: None,
        hidden: false,
        shared: false,
    };

    assert!(areka_runtime::frame::set_current_balloon(
        &mut world, a, &next
    ));

    let seat_balloon = seat_current(&world, a).map(|c| (c.balloon.route, c.balloon.dir.clone()));
    let startup = &world
        .resource::<areka_interface::boot_context::BootContext>()
        .startup;
    assert_eq!(
        (
            seat_balloon,
            startup.balloon.dir.clone(),
            seat_current(&world, a).and_then(|c| c.ghost.folder.clone()),
        ),
        (
            Some((BalloonRoute::Memory, PathBuf::from(r"C:\balloons\next"))),
            PathBuf::from(r"C:\ghosts\boot\balloon"),
            Some("a".to_owned()),
        ),
        "(席のバルーン・起動の決めのバルーン・今のゴーストのフォルダ)"
    );
}

#[test]
fn orderless_target_is_the_earliest_remaining_seat_whatever_its_origin() {
    let mut world = World::new();
    let a = seat(&mut world, r"C:\ghosts\a", GhostSeatOrigin::Startup);
    let b = seat(&mut world, r"C:\ghosts\b", GhostSeatOrigin::TestEntry);
    assert_eq!(orderless_target_seat(&world), Some(a));

    let _ = unseat(&mut world, a);

    assert_eq!(orderless_target_seat(&world), Some(b));
    assert_eq!(app_scope_writer_seat(&world), None);
}

#[test]
fn writer_seat_is_the_earliest_startup_seat() {
    let mut world = World::new();
    let _t = seat(&mut world, r"C:\ghosts\t", GhostSeatOrigin::TestEntry);
    let s = seat(&mut world, r"C:\ghosts\s", GhostSeatOrigin::Startup);
    assert_eq!(app_scope_writer_seat(&world), Some(s));
}
