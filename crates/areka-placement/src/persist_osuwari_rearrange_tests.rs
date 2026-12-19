//! 並べ直しでお座りの窓が座り直す決定論テスト。

use std::collections::HashMap;
use std::path::PathBuf;

use areka_sylphya::{Axis, PersistKey};
use bevy_ecs::prelude::*;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::window::monitor::Monitor;
use wintf::ecs::{Point, RectI, WindowPos};

use super::finalize_save_tests::Store;
use crate::diag::PlacementRoute;
use crate::follow::{
    AxisRatio, MonitorDpiEntry, MonitorDpiTable, MonitorSnapshot, OsuwariSeat, begin_osuwari,
    resit_osuwari,
};
use crate::osuwari_args::OsuwariSpec;
use crate::persist::persist_unremembered_char_positions;
use crate::reseed::BalloonPlacementInputs;
use crate::reset_pos::{DefaultPlacementBasis, reset_window_positions};
use crate::resolver::{Anchor, PointPx, RectPx, ScopePlacement, SizePx};
use crate::seat::GhostSeatId;
use crate::seat_windows::SeatStateForTest as _;
use crate::shared_test_support::placement_sized;
use crate::source::{DescriptSource, GhostTitles};
use crate::test_support::give_fake_handles;

const SIZE: SizePx = SizePx { w: 301, h: 501 };
const REMEMBERED: PointPx = PointPx { x: 111, y: 222 };
const DEFAULT_BOTTOM_RIGHT: Point = Point {
    x: 1920 - 301,
    y: 1040 - 501,
};

struct Rig {
    world: World,
    store: Store,
    char_window: Entity,
}

impl Rig {
    fn pos(&self) -> Point {
        self.world
            .get::<WindowPos>(self.char_window)
            .unwrap()
            .position
            .unwrap()
    }

    fn seat(&self) -> &OsuwariSeat {
        self.world.get::<OsuwariSeat>(self.char_window).unwrap()
    }

    fn memory(&self) -> HashMap<PersistKey, String> {
        self.store.load()
    }
}

fn rig() -> Rig {
    let store = Store::new();
    let mut world = World::new();
    let placement = ScopePlacement {
        anchor: Anchor::Bottom,
        ..placement_sized(
            0,
            REMEMBERED,
            PointPx { x: -200, y: 30 },
            false,
            SIZE,
            SizePx { w: 223, h: 158 },
        )
    };
    let windows = crate::test_support::spawn_first_seat_windows(
        &mut world,
        &[placement],
        &GhostTitles::from_scope_titles([(0, "s0".to_owned())]),
    );
    give_fake_handles(&mut world, &windows);
    world.spawn(Monitor {
        handle: 1,
        bounds: RectI {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        work_area: RectI {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        },
        dpi: 96,
        is_primary: true,
    });
    world.insert_resource(MonitorSnapshot {
        work_areas: vec![RectPx {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        }],
    });
    world.insert_resource(MonitorDpiTable {
        entries: vec![MonitorDpiEntry {
            bounds: RectPx {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            dpi: 96,
            handle: 1,
            is_primary: true,
        }],
    });
    store.wire(&mut world);
    world.put_first_seat_state(DefaultPlacementBasis {
        shiori_kv: Default::default(),
        source: DescriptSource {
            ghost_kv: Default::default(),
            shell_kv: Default::default(),
            shell_dir: PathBuf::new(),
            titles: GhostTitles::from_scope_titles(std::iter::empty()),
        },
        balloon: BalloonPlacementInputs {
            author_dpi: 96,
            windowpositions: Default::default(),
        },
    });
    let char_window = windows.char_window(0).unwrap();
    Rig {
        world,
        store,
        char_window,
    }
}

/// お座りの窓は並べ直しの位置へ書かれず、覚えた比率が消えて既定の位置に座り直る。前の記憶の立ち位置は残る。
#[test]
fn rearranging_clears_the_ratio_resits_and_keeps_the_remembered_position() {
    let mut rig = rig();
    persist_unremembered_char_positions(&rig.world, GhostSeatId::FIRST);
    let before = rig.memory();
    assert!(
        before.contains_key(&PersistKey::WindowPos {
            scope: 0,
            axis: Axis::X
        }),
        "前の記憶: {before:?}"
    );

    let spec = OsuwariSpec {
        xmove: true,
        ..OsuwariSpec::default()
    };
    assert!(begin_osuwari(
        &mut rig.world,
        GhostSeatId::FIRST,
        0,
        rig.char_window,
        spec,
        true,
        &[],
    ));
    let seated = rig.pos();
    assert_ne!(seated, DEFAULT_BOTTOM_RIGHT, "お座りは並べ直しの位置と違う");
    rig.world
        .get_mut::<OsuwariSeat>(rig.char_window)
        .unwrap()
        .ratio
        .x = Some(AxisRatio {
        offset: 1,
        range: 4,
    });
    assert!(resit_osuwari(
        &mut rig.world,
        rig.char_window,
        false,
        PlacementRoute::MoveCue,
    ));
    assert_ne!(rig.pos(), seated, "覚えた比率の位置へ動いた");

    assert!(reset_window_positions(&mut rig.world, GhostSeatId::FIRST));

    assert_eq!(rig.seat().ratio.x, None, "比率が消えた");
    assert_eq!(rig.pos(), seated, "既定の位置に座り直した");
    assert_ne!(rig.pos(), DEFAULT_BOTTOM_RIGHT);
    let after = rig.memory();
    assert_eq!(after, before, "前に記憶していた立ち位置が残る");
    let _residue = drain_window_pos_commands();
    rig.store.finish();
}
