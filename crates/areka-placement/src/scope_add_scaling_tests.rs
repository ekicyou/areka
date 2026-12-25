//! 後から足す窓が、席の今の表示倍率で、起動のときから居た窓と同じ大きさと相対の位置に出る檻。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use areka_emo_present::DisplayZoom;
use areka_emo_present::presenter::NativeExtent;
use wintf::ecs::RectI;
use wintf::ecs::WindowPos;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::window::monitor::Monitor;

use super::*;
use crate::balloon_lock::seed_balloon_lock;
use crate::display_scaling::{DisplayScaling, StandardSizes};
use crate::follow::{BalloonFollow, MonitorSnapshot};
use crate::measure::{MeasuredSizes, scale_scope_input};
use crate::persist::finalize_save_tests::Store;
use crate::reseed::BalloonPlacementInputs;
use crate::resolver::{RectPx, ScopePlacement};
use crate::seat_windows::SeatStateForTest as _;
use crate::source::{DescriptSource, GhostTitles};
use crate::test_support::give_fake_handles;
use crate::{DefaultSurfaces, PreparedStages};

const WORK: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};
const AUTHOR: AuthorDpi = AuthorDpi {
    shell: 96,
    balloon: 96,
};

fn native(scope: usize) -> ScopeInput {
    let char_size = [SizePx { w: 200, h: 300 }, SizePx { w: 160, h: 240 }][scope];
    ScopeInput {
        scope,
        char_size,
        balloon_size: SizePx { w: 223, h: 158 },
    }
}

fn windowposition() -> (WindowPosition, WindowPositionRaw) {
    (
        WindowPosition::new(Some(0), Some(30)),
        WindowPositionRaw::default(),
    )
}

fn basis(scopes_with_windowposition: &[usize]) -> DefaultPlacementBasis {
    let shell_kv = [
        ("kero.balloon.offsetx", "20"),
        ("kero.balloon.offsety", "10"),
    ]
    .iter()
    .map(|&(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    DefaultPlacementBasis {
        shiori_kv: BTreeMap::new(),
        source: DescriptSource {
            ghost_kv: BTreeMap::new(),
            shell_kv,
            shell_dir: PathBuf::new(),
            titles: GhostTitles::from_scope_titles([(0, "s0".to_string()), (1, "s1".to_string())]),
        },
        balloon: BalloonPlacementInputs {
            author_dpi: AUTHOR.balloon,
            windowpositions: scopes_with_windowposition
                .iter()
                .map(|&s| (s, windowposition()))
                .collect(),
        },
    }
}

fn scaling_at(zoom: DisplayZoom) -> DisplayScaling {
    DisplayScaling {
        shell: zoom,
        ..DisplayScaling::default()
    }
}

/// 起動の準備の採寸の後の段（倍率を掛けた大きさ・作者のずれ・解き・ずれの基準の表示倍率）で 2 スコープを置く。
fn boot(dpi: u32, zoom: DisplayZoom) -> Vec<ScopePlacement> {
    let basis = basis(&[0, 1]);
    let display_scaling = scaling_at(zoom);
    let of = |scope: usize| scope_scaling(dpi, AUTHOR, display_scaling.zooms(scope as u32));
    let ids = [0, 1];
    let mut cfg = basis.placement_config();
    for s in ids {
        cfg.scopes.entry(s).or_default();
    }
    scale_then_merge(&mut cfg, &basis.balloon.windowpositions, &ids, &of);
    let scopes = ids
        .iter()
        .map(|&s| scale_scope_input(native(s), &of(s)).expect("倍率を掛けられる"))
        .collect();
    PreparedStages {
        cfg,
        sizes: MeasuredSizes {
            scopes,
            natives: BTreeMap::new(),
        },
        titles: basis.source.titles.clone(),
        author_dpi: AUTHOR,
        measure_dpi: square_dpi(dpi),
        default_basis: basis,
        default_surfaces: DefaultSurfaces::builtin(),
        balloon_dontmove: BTreeSet::new(),
        display_scaling,
        raise_on_talk: true,
    }
    .resolve(WORK)
    .placements
}

struct Rig {
    world: World,
    store: Store,
}

impl Rig {
    /// 起動で置いたスコープ 0 だけを持つ、`zoom` の席（主モニタの DPI は `dpi`）。
    fn new(dpi: u32, zoom: DisplayZoom, scope0: &ScopePlacement) -> Self {
        let store = Store::new();
        let mut world = World::new();
        let gw = crate::test_support::spawn_first_seat_windows(
            &mut world,
            std::slice::from_ref(scope0),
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
            dpi,
            is_primary: true,
        });
        world.insert_resource(MonitorSnapshot {
            work_areas: vec![WORK],
        });
        store.wire(&mut world);
        world.put_first_seat_state(basis(&[0]));
        world.put_first_seat_state(scaling_at(zoom));
        seed_balloon_lock(&mut world, GhostSeatId::FIRST, &BTreeSet::new());
        Rig { world, store }
    }

    fn add_scope1(&mut self) -> ScopeWindows {
        add_scope_windows(
            &mut self.world,
            GhostSeatId::FIRST,
            AddedScope {
                scope: 1,
                origin: ScopeOrigin::Named,
                sizes: native(1),
                windowposition: Some(windowposition()),
                restored: Vec::new(),
            },
        )
        .expect("足せる")
    }

    fn rect(&self, entity: Entity) -> (PointPx, SizePx) {
        let wp = self.world.get::<WindowPos>(entity).expect("窓の位置");
        let (p, s) = (wp.position.expect("位置"), wp.size.expect("大きさ"));
        (
            PointPx { x: p.x, y: p.y },
            SizePx {
                w: s.width,
                h: s.height,
            },
        )
    }

    fn finish(self) {
        let _residue = drain_window_pos_commands();
        self.store.finish();
    }
}

fn extent(size: SizePx) -> NativeExtent {
    NativeExtent {
        w: size.w as u32,
        h: size.h as u32,
    }
}

fn added_matches_boot(dpi: u32, want_char: SizePx, want_balloon: SizePx) {
    let zoom = DisplayZoom::new(150).expect("150%");
    let boot = boot(dpi, zoom);
    assert_eq!(
        (boot[1].char_size, boot[1].balloon_size),
        (want_char, want_balloon),
        "前提: 起動の大きさは元の大きさ × DPI の倍率 × 150%"
    );
    let mut rig = Rig::new(dpi, zoom, &boot[0]);
    let windows = rig.add_scope1();

    let (char_pos, char_size) = rig.rect(windows.char_window);
    let (balloon_pos, balloon_size) = rig.rect(windows.balloon_window);
    assert_eq!(
        (char_pos, char_size, balloon_size),
        (boot[1].char_pos, boot[1].char_size, boot[1].balloon_size),
        "足した窓の位置と大きさは起動のときから居た場合と同じ"
    );
    assert_eq!(
        PointPx {
            x: balloon_pos.x - char_pos.x,
            y: balloon_pos.y - char_pos.y,
        },
        PointPx {
            x: boot[1].balloon_pos.x - boot[1].char_pos.x,
            y: boot[1].balloon_pos.y - boot[1].char_pos.y,
        },
        "バルーンの相対の位置も同じ"
    );
    let follow = rig
        .world
        .get::<BalloonFollow>(windows.char_window)
        .expect("追従");
    assert_eq!(
        (follow.base(), follow.offset()),
        (boot[1].balloon_offset_base, boot[1].balloon_offset),
        "ずれの基準に席の表示倍率が刻まれる"
    );
    assert_eq!(follow.base().zoom, zoom);

    let natives = native(1);
    assert_eq!(
        rig.world.get::<NativeExtent>(windows.char_window).copied(),
        Some(extent(natives.char_size))
    );
    assert_eq!(
        rig.world
            .get::<NativeExtent>(windows.balloon_window)
            .copied(),
        Some(extent(natives.balloon_size))
    );
    assert_eq!(
        rig.world.get::<StandardSizes>(windows.char_window).copied(),
        Some(StandardSizes {
            char: extent(natives.char_size),
            balloon: extent(natives.balloon_size),
        }),
        "標準の位置の材料は元の大きさ"
    );
    rig.finish();
}

#[test]
fn an_added_scope_at_150_percent_dpi_96_matches_the_boot_size_and_relative_position() {
    added_matches_boot(96, SizePx { w: 240, h: 360 }, SizePx { w: 335, h: 237 });
}

#[test]
fn an_added_scope_at_150_percent_dpi_144_matches_the_boot_size_and_relative_position() {
    added_matches_boot(144, SizePx { w: 360, h: 540 }, SizePx { w: 502, h: 356 });
}

#[test]
fn a_negative_native_size_is_refused_without_a_window() {
    let zoom = DisplayZoom::new(150).expect("150%");
    let boot = boot(96, zoom);
    let mut rig = Rig::new(96, zoom, &boot[0]);
    let mut sizes = native(1);
    sizes.char_size.w = -1;

    let got = add_scope_windows(
        &mut rig.world,
        GhostSeatId::FIRST,
        AddedScope {
            scope: 1,
            origin: ScopeOrigin::Named,
            sizes,
            windowposition: None,
            restored: Vec::new(),
        },
    );

    assert_eq!(got.err(), Some(ScopeAddError::Unscalable));
    assert!(
        crate::seat_windows::seat_windows(&rig.world, GhostSeatId::FIRST)
            .is_some_and(|gw| gw.char_window(1).is_none())
    );
    rig.finish();
}
