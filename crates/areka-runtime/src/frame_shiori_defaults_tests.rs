//! SHIORI の既定位置の預かりを、取り出しの相の前に出ている絵の有無で置き直しへ分ける檻。

use areka_placement::resolver::PointPx;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatStateForTest as _, SeatWindowsForTest as _};
use areka_placement::shiori_defaults::stash;
use wintf::ecs::RectI;
use wintf::ecs::window::drain_window_pos_commands;
use wintf::ecs::window::monitor::Monitor;

use super::drain_resnap::first_show::merge_shiori_defaults;
use super::test_support::{PerTargetSizes, placement_basis, pos_of, resnap_world};
use super::*;

const SEAT: GhostSeatId = GhostSeatId::FIRST;

fn world() -> World {
    let (mut world, _) = resnap_world();
    let rect = RectI {
        left: 31,
        top: 17,
        right: 2574,
        bottom: 1444,
    };
    world.spawn(Monitor {
        handle: 1,
        bounds: rect,
        work_area: rect,
        dpi: 96,
        is_primary: true,
    });
    world.put_first_seat_state(placement_basis(Default::default(), 2));
    world
}

fn positions(world: &World) -> Vec<PointPx> {
    (0..2)
        .map(|scope| {
            let window = world.first_seat_windows().char_window(scope).unwrap();
            let p = pos_of(world, window).unwrap();
            PointPx { x: p.x, y: p.y }
        })
        .collect()
}

fn deposit(world: &mut World) {
    stash(
        world,
        SEAT,
        vec![("sakura.defaultx".to_owned(), "500".to_owned())],
    );
}

#[test]
fn a_value_deposited_before_the_first_show_places_the_windows_again() {
    let mut w = world();
    let before = positions(&w);
    deposit(&mut w);
    merge_shiori_defaults(&PerTargetSizes::new([(0, None), (1, None)]), SEAT, &mut w);
    assert_ne!(positions(&w), before);
    let _ = drain_window_pos_commands();
}

#[test]
fn a_value_deposited_after_the_show_leaves_the_windows_where_they_are() {
    let mut w = world();
    let before = positions(&w);
    deposit(&mut w);
    merge_shiori_defaults(
        &PerTargetSizes::new([(0, Some((434, 687))), (1, None)]),
        SEAT,
        &mut w,
    );
    assert_eq!(positions(&w), before);
    let _ = drain_window_pos_commands();
}

#[test]
fn a_deposited_defaultx_places_the_first_window_on_that_base_point_and_chains_the_next_beside_it() {
    let mut w = world();
    stash(
        &mut w,
        SEAT,
        vec![("sakura.defaultx".to_owned(), "2000".to_owned())],
    );
    merge_shiori_defaults(&PerTargetSizes::new([(0, None), (1, None)]), SEAT, &mut w);

    let width = |scope: usize| {
        let window = w.first_seat_windows().char_window(scope).unwrap();
        w.get::<wintf::ecs::WindowPos>(window)
            .unwrap()
            .size
            .unwrap()
            .width
    };
    let got = positions(&w);
    assert_eq!(got[0].x, 2000 - width(0) / 2);
    assert_eq!(got[1].x, got[0].x - width(1));
    let _ = drain_window_pos_commands();
}
