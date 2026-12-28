use super::*;

const WORK: ScreenRect = rect(0, 0, 1920, 1040);
const SIZE: (i32, i32) = (200, 40);

const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRect {
    ScreenRect {
        left,
        top,
        right,
        bottom,
    }
}

/// カーソルの点と、その絵が占める範囲（右下へ `extent`）。
fn cursor(x: i32, y: i32, extent: i32) -> (ScreenPoint, ScreenRect) {
    (
        ScreenPoint { x, y },
        rect(x, y, x.saturating_add(extent), y.saturating_add(extent)),
    )
}

/// 置いた後の矩形。作業域の中に在り、避ける範囲と重ならないことを確かめる。
fn placed(
    (at, avoid): (ScreenPoint, ScreenRect),
    size: (i32, i32),
    work: ScreenRect,
) -> (Placement, ScreenRect) {
    let p = place(at, avoid, size, work)
        .unwrap_or_else(|| panic!("no room: {at:?} {avoid:?} {size:?} {work:?}"));
    let height = size.1.min(p.max_height);
    let (top, bottom) = match p.side {
        Side::Below => (p.edge_y, p.edge_y + height),
        Side::Above => (p.edge_y - height, p.edge_y),
    };
    let shown = rect(p.left, top, p.left + size.0, bottom);
    assert!(height > 0, "{p:?}");
    assert!(
        shown.left >= work.left
            && shown.top >= work.top
            && shown.right <= work.right
            && shown.bottom <= work.bottom,
        "{shown:?} is outside {work:?}"
    );
    assert!(
        shown.right <= avoid.left
            || shown.left >= avoid.right
            || shown.bottom <= avoid.top
            || shown.top >= avoid.bottom,
        "{shown:?} overlaps {avoid:?}"
    );
    (p, shown)
}

#[test]
fn it_goes_below_the_avoided_area_when_it_fits() {
    let (p, _) = placed(cursor(500, 300, 32), SIZE, WORK);
    assert_eq!(
        p,
        Placement {
            left: 500,
            edge_y: 332,
            side: Side::Below,
            max_height: 708,
        }
    );
}

#[test]
fn an_exact_fit_below_stays_below_and_one_pixel_less_goes_above() {
    let (p, shown) = placed(cursor(500, 968, 32), SIZE, WORK);
    assert_eq!((p.side, shown.bottom), (Side::Below, 1040));

    let (p, shown) = placed(cursor(500, 969, 32), SIZE, WORK);
    assert_eq!((p.side, p.max_height), (Side::Above, 969));
    assert_eq!(shown, rect(500, 929, 700, 969));
}

#[test]
fn it_takes_the_wider_side_with_a_limited_height_when_neither_fits() {
    let tall = (200, 2000);
    let (p, _) = placed(cursor(500, 300, 32), tall, WORK);
    assert_eq!((p.side, p.max_height), (Side::Below, 708));

    let (p, _) = placed(cursor(500, 800, 32), tall, WORK);
    assert_eq!((p.side, p.max_height), (Side::Above, 800));
}

#[test]
fn it_is_pushed_inside_at_the_left_and_right_edges() {
    let (p, shown) = placed(cursor(1900, 300, 32), SIZE, WORK);
    assert_eq!((p.left, shown.right), (1720, 1920));

    let (p, _) = placed(cursor(10, 300, 32), SIZE, rect(80, 0, 1920, 1080));
    assert_eq!(p.left, 80);
}

#[test]
fn negative_coordinates_are_kept_signed() {
    let left_screen = rect(-1920, 0, 0, 1040);
    let (p, _) = placed(cursor(-30, 300, 32), SIZE, left_screen);
    assert_eq!((p.left, p.edge_y), (-200, 332));

    let upper_screen = rect(0, -1080, 1920, -40);
    let (p, _) = placed(cursor(500, -700, 32), SIZE, upper_screen);
    assert_eq!((p.side, p.edge_y, p.max_height), (Side::Below, -668, 628));
    let (p, _) = placed(cursor(500, -60, 32), SIZE, upper_screen);
    assert_eq!((p.side, p.edge_y, p.max_height), (Side::Above, -60, 1020));
}

#[test]
fn a_screen_at_150_percent_beside_the_primary_one_is_placed_in_its_own_pixels() {
    let work = rect(-2880, -400, 0, 1160);
    let size = (480, 60);
    let (p, shown) = placed(cursor(-100, 1100, 48), size, work);
    assert_eq!((p.left, p.side), (-480, Side::Above));
    assert_eq!(shown, rect(-480, 1040, 0, 1100));
}

#[test]
fn a_cursor_outside_the_work_area_still_gives_a_place_inside_it() {
    for (x, y) in [(500, 1060), (500, -100), (-50, 300), (2000, 300)] {
        placed(cursor(x, y, 32), SIZE, WORK);
    }
}

#[test]
fn there_is_no_place_without_room() {
    let at = ScreenPoint { x: 500, y: 300 };
    assert_eq!(
        place(at, WORK, SIZE, WORK),
        None,
        "covered from top to bottom"
    );
    assert_eq!(
        place(at, rect(500, 300, 532, 332), (1921, 40), WORK),
        None,
        "wider than the work area"
    );
}
