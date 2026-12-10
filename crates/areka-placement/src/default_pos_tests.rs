use super::*;

#[test]
fn parse_reads_the_format_table() {
    let cases: &[(&str, Option<DefaultCoord>)] = &[
        ("120", Some(DefaultCoord::Screen(120))),
        ("+5", Some(DefaultCoord::Screen(5))),
        ("-36", Some(DefaultCoord::FromFarEdge(36))),
        ("-0", Some(DefaultCoord::FromFarEdge(0))),
        ("--100", Some(DefaultCoord::Screen(-100))),
        ("--0", Some(DefaultCoord::Screen(0))),
        ("abc", None),
        ("---1", None),
        ("", None),
        ("99999999999", None),
        ("-99999999999", None),
        ("--99999999999", None),
        ("-", None),
        ("--", None),
        ("-+5", None),
        ("-abc", None),
    ];
    for (raw, want) in cases {
        assert_eq!(parse_default_coord(raw), *want, "raw = {raw:?}");
    }
}

fn pos(mark: Mark, coord: DefaultCoord) -> DefaultPos {
    DefaultPos { mark, coord }
}

#[test]
fn resolve_axis_follows_the_formula_table() {
    let (s, far) = (101, 1920);
    let cases = [
        (
            Axis::X,
            Mark::BasePoint,
            DefaultCoord::Screen(300),
            300 - 50,
        ),
        (
            Axis::X,
            Mark::BasePoint,
            DefaultCoord::FromFarEdge(10),
            1920 - 10 - 50,
        ),
        (Axis::X, Mark::Edge, DefaultCoord::Screen(300), 300),
        (
            Axis::X,
            Mark::Edge,
            DefaultCoord::FromFarEdge(10),
            1920 - 10 - 101,
        ),
        (
            Axis::Y,
            Mark::BasePoint,
            DefaultCoord::Screen(900),
            900 - 101,
        ),
        (
            Axis::Y,
            Mark::BasePoint,
            DefaultCoord::FromFarEdge(10),
            1920 - 10 - 101,
        ),
        (Axis::Y, Mark::Edge, DefaultCoord::Screen(900), 900),
        (
            Axis::Y,
            Mark::Edge,
            DefaultCoord::FromFarEdge(10),
            1920 - 10 - 101,
        ),
    ];
    for (axis, mark, coord, want) in cases {
        assert_eq!(
            resolve_axis(axis, pos(mark, coord), s, far),
            want,
            "{axis:?} {mark:?} {coord:?}"
        );
    }
}

#[test]
fn zero_distance_sits_flush_on_the_far_edge_for_window_edge() {
    let far = 1920;
    for axis in [Axis::X, Axis::Y] {
        let left = resolve_axis(
            axis,
            pos(Mark::Edge, DefaultCoord::FromFarEdge(0)),
            200,
            far,
        );
        assert_eq!(left + 200, far);
    }
}

#[test]
fn negative_screen_coordinate_is_kept_and_half_width_truncates_toward_zero() {
    assert_eq!(
        resolve_axis(
            Axis::X,
            pos(Mark::Edge, DefaultCoord::Screen(-300)),
            200,
            1920
        ),
        -300
    );
    assert_eq!(
        resolve_axis(
            Axis::X,
            pos(Mark::BasePoint, DefaultCoord::Screen(0)),
            5,
            1920
        ),
        -2
    );
}

#[test]
fn integer_arithmetic_saturates() {
    assert_eq!(
        resolve_axis(
            Axis::X,
            pos(Mark::Edge, DefaultCoord::FromFarEdge(i32::MAX)),
            100,
            i32::MIN
        ),
        i32::MIN
    );
    assert_eq!(
        resolve_axis(
            Axis::Y,
            pos(Mark::BasePoint, DefaultCoord::Screen(i32::MIN)),
            100,
            0
        ),
        i32::MIN
    );
}
