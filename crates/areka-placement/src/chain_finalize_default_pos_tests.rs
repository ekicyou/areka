use super::*;
use crate::default_pos::{DefaultCoord, DefaultPos, DesktopAreas, Mark};
use crate::follow::MonitorSnapshot;
use crate::resolver::{PointPx, RectPx, SizePx};

const PRIMARY: RectPx = RectPx {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};
const LEFT: RectPx = RectPx {
    left: -1280,
    top: 0,
    right: 0,
    bottom: 984,
};

fn pos(mark: Mark, coord: DefaultCoord) -> DefaultPos {
    DefaultPos { mark, coord }
}

const SIZE: SizePx = SizePx { w: 330, h: 400 };
const NOW: PointPx = PointPx { x: 700, y: 640 };

#[test]
fn base_point_x_keeps_the_centre_at_the_shown_width() {
    let x = pos(Mark::BasePoint, DefaultCoord::Screen(1500));
    let at = resolve_default_position(x, None, NOW, SIZE, &DesktopAreas::single(PRIMARY));
    assert_eq!(
        at,
        PointPx { x: 1335, y: 640 },
        "Y の既定位置が無ければ今の Y"
    );
}

#[test]
fn far_edge_distance_is_kept_from_the_primary_right_edge() {
    let x = pos(Mark::Edge, DefaultCoord::FromFarEdge(100));
    let at = resolve_default_position(x, None, NOW, SIZE, &DesktopAreas::single(PRIMARY));
    assert_eq!(at.x, 1920 - 100 - 330);
}

#[test]
fn y_default_is_resolved_from_the_shown_height() {
    let x = pos(Mark::Edge, DefaultCoord::Screen(100));
    let y = pos(Mark::BasePoint, DefaultCoord::FromFarEdge(40));
    let at = resolve_default_position(x, Some(y), NOW, SIZE, &DesktopAreas::single(PRIMARY));
    assert_eq!(
        at,
        PointPx {
            x: 100,
            y: 1040 - 40 - 400
        }
    );
}

#[test]
fn the_shown_size_is_clamped_into_the_chosen_monitor() {
    let areas = DesktopAreas {
        primary: PRIMARY,
        monitors: MonitorSnapshot {
            work_areas: vec![PRIMARY, LEFT],
        },
    };
    let x = pos(Mark::Edge, DefaultCoord::Screen(-300));
    let at = resolve_default_position(x, None, NOW, SIZE, &areas);
    assert_eq!(at.x, -330, "左のモニタへ収める");
    let y = pos(Mark::Edge, DefaultCoord::Screen(700));
    let at = resolve_default_position(x, Some(y), NOW, SIZE, &areas);
    assert_eq!(at.y, 984 - 400, "左のモニタの下端へ収める");

    let x = pos(Mark::Edge, DefaultCoord::Screen(1800));
    let at = resolve_default_position(x, None, NOW, SIZE, &DesktopAreas::single(PRIMARY));
    assert_eq!(at.x, 1920 - 330, "主の右端へ収める");
}
