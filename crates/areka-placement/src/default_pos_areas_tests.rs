use wintf::ecs::RectI;
use wintf::ecs::window::monitor::Monitor;

use super::*;
use crate::follow::MonitorSnapshot;

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RectPx {
    RectPx {
        left,
        top,
        right,
        bottom,
    }
}

fn monitor(work: RectPx, is_primary: bool) -> Monitor {
    Monitor {
        handle: 0,
        bounds: RectI {
            left: work.left,
            top: work.top,
            right: work.right,
            bottom: work.bottom + 40,
        },
        work_area: RectI {
            left: work.left,
            top: work.top,
            right: work.right,
            bottom: work.bottom,
        },
        dpi: 96,
        is_primary,
    }
}

const PRIMARY: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};
const LEFT: RectPx = RectPx {
    left: -1920,
    top: 0,
    right: 0,
    bottom: 1040,
};
const RIGHT: RectPx = RectPx {
    left: 1920,
    top: 0,
    right: 3840,
    bottom: 1040,
};

fn areas(list: &[RectPx]) -> DesktopAreas {
    DesktopAreas {
        primary: PRIMARY,
        monitors: MonitorSnapshot {
            work_areas: list.to_vec(),
        },
    }
}

#[test]
fn single_work_area_is_both_primary_and_only_monitor() {
    let a = DesktopAreas::single(PRIMARY);
    assert_eq!(a.primary, PRIMARY);
    assert_eq!(a.monitors.work_areas, vec![PRIMARY]);
    assert_eq!(
        a.area_for(rect(-5000, 0, -4800, 300), (false, false)),
        PRIMARY
    );
}

#[test]
fn from_monitors_takes_the_primary_flag_then_the_first_then_none() {
    let flagged =
        DesktopAreas::from_monitors(&[monitor(LEFT, false), monitor(PRIMARY, true)]).expect("2 台");
    assert_eq!(flagged.primary, PRIMARY);
    assert_eq!(flagged.monitors.work_areas, vec![LEFT, PRIMARY]);

    let unflagged = DesktopAreas::from_monitors(&[monitor(LEFT, false), monitor(PRIMARY, false)])
        .expect("2 台");
    assert_eq!(unflagged.primary, LEFT);

    assert_eq!(DesktopAreas::from_monitors(&[]), None);
}

#[test]
fn only_the_primary_monitor_takes_every_window() {
    let a = areas(&[PRIMARY]);
    assert_eq!(
        a.area_for(rect(100, 100, 300, 400), (false, false)),
        PRIMARY
    );
    assert_eq!(a.area_for(rect(1900, 0, 2100, 300), (true, false)), PRIMARY);
}

#[test]
fn negative_screen_coordinate_lands_on_the_left_monitor() {
    let a = areas(&[PRIMARY, LEFT]);
    assert_eq!(
        a.area_for(rect(-1000, 500, -800, 800), (false, false)),
        LEFT
    );
}

#[test]
fn point_on_no_monitor_goes_to_the_nearest_one() {
    let a = areas(&[PRIMARY, RIGHT]);
    assert_eq!(
        a.area_for(rect(3000, 5000, 3200, 5300), (false, false)),
        RIGHT
    );
    assert_eq!(
        a.area_for(rect(-900, -900, -700, -600), (false, false)),
        PRIMARY
    );
}

#[test]
fn zero_from_far_edge_stays_on_primary_despite_a_right_monitor() {
    let a = areas(&[PRIMARY, RIGHT]);
    // `defaultx,-0` with width 200: left = 1920 - 0 - 100, centre exactly on the shared edge.
    let window = rect(1820, 700, 2020, 1040);
    assert_eq!(a.area_for(window, (false, false)), RIGHT);
    assert_eq!(a.area_for(window, (true, false)), PRIMARY);

    let below = areas(&[PRIMARY, rect(0, 1040, 1920, 2080)]);
    assert_eq!(
        below.area_for(rect(100, 840, 300, 1240), (false, true)),
        PRIMARY
    );
}

#[test]
fn primary_with_taskbar_on_the_left_takes_a_window_left_of_its_work_area() {
    let primary = rect(60, 0, 1920, 1080);
    let a = DesktopAreas {
        primary,
        monitors: MonitorSnapshot {
            work_areas: vec![primary, RIGHT],
        },
    };
    // `defaultx,0` with width 200: left = -100, centre 0 lies in the taskbar.
    assert_eq!(
        a.area_for(rect(-100, 700, 100, 1080), (false, false)),
        primary
    );
}
