use super::*;

fn applied(num: u32, den: u32, dpi_x: Option<u16>) -> AppliedScale {
    AppliedScale {
        ratio: ScaleRatio::new(num, den).unwrap(),
        dpi_x,
        tag: areka_emo_present::TagScale::ONE,
    }
}

#[test]
fn set_then_get_returns_the_same_value_per_window() {
    let cells = ScopeScaleCells::default();
    cells.set(3, TargetWindow::Shell, applied(144, 96, Some(144)));
    cells.set(3, TargetWindow::Balloon, applied(120, 144, None));
    assert_eq!(
        cells.get(3, TargetWindow::Shell),
        Some(applied(144, 96, Some(144)))
    );
    assert_eq!(
        cells.get(3, TargetWindow::Balloon),
        Some(applied(120, 144, None))
    );
    assert_eq!(cells.get(2, TargetWindow::Shell), None);
}

#[test]
fn clones_share_one_place_and_rewrites_replace() {
    let cells = ScopeScaleCells::default();
    let other = cells.clone();
    cells.set(0, TargetWindow::Shell, applied(144, 96, Some(144)));
    other.set(0, TargetWindow::Shell, applied(192, 96, None));
    assert_eq!(
        cells.get(0, TargetWindow::Shell),
        Some(applied(192, 96, None))
    );
    assert_eq!(cells.dpi(0, TargetWindow::Shell), None);
}

#[test]
fn extreme_values_round_trip_and_never_map_to_zero() {
    for (num, den) in [
        (1, 1),
        (u32::MAX, 1),
        (1, u32::MAX),
        (u32::MAX - 1, u32::MAX),
    ] {
        let ratio = ScaleRatio::new(num, den).unwrap();
        let bits = RatioBits(ratio).to_bits();
        assert_ne!(bits, 0);
        assert_eq!(RatioBits::from_bits(bits).0, ratio);
    }
    for dpi in [0, 96, u16::MAX] {
        let bits = DpiBits(dpi).to_bits();
        assert_ne!(bits, 0);
        assert_eq!(DpiBits::from_bits(bits).0, dpi);
    }
}

#[test]
fn clear_empties_every_table() {
    let cells = ScopeScaleCells::default();
    cells.set(0, TargetWindow::Shell, applied(144, 96, Some(144)));
    cells.set(0, TargetWindow::Balloon, applied(144, 96, Some(144)));
    cells.clear();
    assert_eq!(cells.get(0, TargetWindow::Shell), None);
    assert_eq!(cells.get(0, TargetWindow::Balloon), None);
    assert_eq!(cells.dpi(0, TargetWindow::Balloon), None);
}

fn tagged(x: f64, y: f64) -> AppliedScale {
    AppliedScale {
        tag: areka_emo_present::TagScale::from_percent(x, y).unwrap(),
        ..applied(144, 96, Some(144))
    }
}

#[test]
fn tag_scale_round_trips_per_window_including_zero_and_negative() {
    let cells = ScopeScaleCells::default();
    for (x, y) in [(50.0, 200.0), (-100.0, 100.0), (0.0, 0.0), (100.0, 100.0)] {
        cells.set(1, TargetWindow::Shell, tagged(x, y));
        assert_eq!(cells.get(1, TargetWindow::Shell), Some(tagged(x, y)));
    }
    assert_eq!(
        cells.get(1, TargetWindow::Balloon),
        None,
        "シェルのタグの倍率はバルーンの行へ漏れない"
    );
}

#[test]
fn scaling_text_is_identity_same_as_before_and_per_axis_signed() {
    let one = areka_emo_present::TagScale::ONE;
    assert_eq!(scaling_text(applied(144, 96, None).ratio, one), "150,150");
    let t = areka_emo_present::TagScale::from_percent(-50.0, 200.0).unwrap();
    assert_eq!(scaling_text(applied(144, 96, None).ratio, t), "-75,300");
}
