//! `BalloonSyncScaleState` の檻: 基準を入れ直すと前の指定が消え、
//! 入れ直さない巡は読まない。

use std::collections::BTreeMap;
use std::path::PathBuf;

use wintf::ecs::Update;

use super::*;
use crate::reseed::BalloonPlacementInputs;
use crate::seat_windows::SeatStateForTest as _;
use crate::source::{DescriptSource, GhostTitles};
use crate::test_support::kv;

fn basis(ghost_kv: &[(&str, &str)], shell_kv: &[(&str, &str)]) -> DefaultPlacementBasis {
    DefaultPlacementBasis {
        shiori_kv: Default::default(),
        source: DescriptSource {
            ghost_kv: kv(ghost_kv),
            shell_kv: kv(shell_kv),
            shell_dir: PathBuf::from("shell/master"),
            titles: GhostTitles::from_scope_titles([(0, "s".to_string())]),
        },
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: BTreeMap::new(),
        },
    }
}

fn world() -> World {
    let mut world = World::new();
    world.init_resource::<Schedules>();
    register(&mut world);
    world
}

fn synced(world: &World, scope: u32) -> bool {
    world
        .first_seat_state::<BalloonSyncScaleState>()
        .expect("席に指定がある")
        .0
        .is_synced(scope)
}

/// 基準を入れ直すと、前の基準から読んだ指定は残らず新しい基準の指定に置き換わる。
#[test]
fn reinserting_the_basis_replaces_the_whole_state() {
    let mut world = world();
    world.put_first_seat_state(basis(&[("balloon.syncscale", "true")], &[]));
    world.run_schedule(Update);
    assert!(synced(&world, 0) && synced(&world, 1));

    world.put_first_seat_state(basis(&[], &[("sakura.balloon.syncscale", "true")]));
    world.run_schedule(Update);
    assert!(synced(&world, 0));
    assert!(!synced(&world, 1), "前のゴーストの段の指定が残っている");
}

/// 基準を入れ直さない巡は読まない（指定を手で書き換えても上書きされない）。
#[test]
fn ticks_without_reinsertion_do_not_read() {
    let mut world = world();
    world.put_first_seat_state(basis(&[("balloon.syncscale", "true")], &[]));
    world.run_schedule(Update);
    assert!(synced(&world, 0));

    world.put_first_seat_state(BalloonSyncScaleState::default());
    world.run_schedule(Update);
    world.run_schedule(Update);
    assert!(!synced(&world, 0), "入れ直していない巡で読み直した");
}

/// 基準が無い間は指定を作らない。
#[test]
fn no_basis_no_state() {
    let mut world = world();
    world.run_schedule(Update);
    assert!(world.first_seat_state::<BalloonSyncScaleState>().is_none());
}
