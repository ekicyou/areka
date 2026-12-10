//! 同じ材料から、準備・並べ直し・会話の途中で初めて出るスコープの 3 つの場面が同じ位置を出す檻。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use wintf::ecs::RectI;
use wintf::ecs::WindowPos;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::window::monitor::Monitor;

use super::*;
use crate::balloon_lock::seed_balloon_lock;
use crate::follow::MonitorSnapshot;
use crate::persist::finalize_save_tests::Store;
use crate::reseed::BalloonPlacementInputs;
use crate::reset_pos::reset_window_positions;
use crate::resolver::{Anchor, RectPx, ScopePlacement, resolve_placement_in};
use crate::seat_windows::SeatStateForTest as _;
use crate::seat_windows::SeatWindowsForTest as _;
use crate::shared_test_support::placement_sized;
use crate::source::{DescriptSource, GhostTitles};
use crate::test_support::give_fake_handles;

const WORK: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};
const BALLOON: SizePx = SizePx { w: 223, h: 158 };
const SIZES: [SizePx; 2] = [SizePx { w: 300, h: 500 }, SizePx { w: 200, h: 400 }];

fn kv(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn basis(shell: &[(&str, &str)], shiori: &[(&str, &str)]) -> DefaultPlacementBasis {
    DefaultPlacementBasis {
        shiori_kv: kv(shiori),
        source: DescriptSource {
            ghost_kv: BTreeMap::new(),
            shell_kv: kv(shell),
            shell_dir: PathBuf::new(),
            titles: GhostTitles::from_scope_titles([(0, "s0".to_string()), (1, "s1".to_string())]),
        },
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: Default::default(),
        },
    }
}

fn areas() -> DesktopAreas {
    DesktopAreas {
        primary: WORK,
        monitors: MonitorSnapshot {
            work_areas: vec![WORK],
        },
    }
}

fn input(scope: usize) -> ScopeInput {
    ScopeInput {
        scope,
        char_size: SIZES[scope],
        balloon_size: BALLOON,
    }
}

fn prepared(basis: &DefaultPlacementBasis) -> Vec<PointPx> {
    let inputs = [input(0), input(1)];
    let placements: Vec<ScopePlacement> = resolve_placement_in(
        &basis.placement_config(),
        &areas(),
        &inputs,
        square_dpi(96),
        ChainSeed::default(),
    );
    placements.iter().map(|p| p.char_pos).collect()
}

struct Rig {
    world: World,
    store: Store,
}

impl Rig {
    /// `open` のスコープの窓を `from` の位置に持つ席。
    fn new(basis: DefaultPlacementBasis, open: &[usize], from: PointPx) -> Self {
        let store = Store::new();
        let mut world = World::new();
        let placements: Vec<ScopePlacement> = open
            .iter()
            .map(|&s| ScopePlacement {
                anchor: Anchor::Bottom,
                ..placement_sized(
                    s,
                    from,
                    PointPx { x: -200, y: 30 },
                    false,
                    SIZES[s],
                    BALLOON,
                )
            })
            .collect();
        let gw = crate::test_support::spawn_first_seat_windows(
            &mut world,
            &placements,
            &GhostTitles::from_scope_titles([]),
        );
        give_fake_handles(&mut world, &gw);
        let rect = RectI {
            left: WORK.left,
            top: WORK.top,
            right: WORK.right,
            bottom: WORK.bottom,
        };
        world.spawn(Monitor {
            handle: 1,
            bounds: rect,
            work_area: rect,
            dpi: 96,
            is_primary: true,
        });
        world.insert_resource(areas().monitors);
        store.wire(&mut world);
        world.put_first_seat_state(basis);
        seed_balloon_lock(&mut world, GhostSeatId::FIRST, &BTreeSet::new());
        Rig { world, store }
    }

    fn char_pos(&self, scope: usize) -> PointPx {
        let window = self.world.first_seat_windows().char_window(scope).unwrap();
        let p = self
            .world
            .get::<WindowPos>(window)
            .unwrap()
            .position
            .unwrap();
        PointPx { x: p.x, y: p.y }
    }

    fn finish(self) {
        let _residue = drain_window_pos_commands();
        self.store.finish();
    }
}

fn reset_positions(basis: &DefaultPlacementBasis) -> Vec<PointPx> {
    let mut rig = Rig::new(basis.clone(), &[0, 1], PointPx { x: 7, y: 9 });
    assert!(reset_window_positions(&mut rig.world, GhostSeatId::FIRST));
    let positions = vec![rig.char_pos(0), rig.char_pos(1)];
    rig.finish();
    positions
}

fn added_after_scope_zero(basis: &DefaultPlacementBasis, scope0_at: PointPx) -> PointPx {
    let mut rig = Rig::new(basis.clone(), &[0], scope0_at);
    add_scope_windows(
        &mut rig.world,
        GhostSeatId::FIRST,
        AddedScope {
            scope: 1,
            origin: ScopeOrigin::Named,
            sizes: input(1),
            windowposition: None,
            restored: Vec::new(),
        },
    )
    .expect("足せる");
    let p = rig.char_pos(1);
    rig.finish();
    p
}

fn assert_three_scenes_agree(basis: &DefaultPlacementBasis, want: [PointPx; 2]) {
    let prepared = prepared(basis);
    assert_eq!(prepared, want, "準備");
    assert_eq!(reset_positions(basis), want, "並べ直し");
    assert_eq!(
        added_after_scope_zero(basis, want[0]),
        want[1],
        "会話の途中で出るスコープ"
    );
}

#[test]
fn a_shell_defaultx_places_the_same_in_preparation_reset_and_a_late_scope() {
    let b = basis(&[("sakura.defaultx", "700")], &[]);
    assert_three_scenes_agree(
        &b,
        [
            PointPx {
                x: 700 - 150,
                y: 540,
            },
            PointPx {
                x: 700 - 150 - 200,
                y: 640,
            },
        ],
    );
}

#[test]
fn a_shiori_defaultx_places_the_same_in_the_three_scenes() {
    let b = basis(
        &[("sakura.defaultx", "700")],
        &[("sakura.defaultx", "1000")],
    );
    assert_three_scenes_agree(
        &b,
        [
            PointPx {
                x: 1000 - 150,
                y: 540,
            },
            PointPx {
                x: 1000 - 150 - 200,
                y: 640,
            },
        ],
    );
}

#[test]
fn no_keys_chain_from_the_right_edge_in_the_three_scenes() {
    let b = basis(&[], &[]);
    assert_three_scenes_agree(
        &b,
        [
            PointPx {
                x: 1920 - 300,
                y: 540,
            },
            PointPx {
                x: 1920 - 300 - 200,
                y: 640,
            },
        ],
    );
}
