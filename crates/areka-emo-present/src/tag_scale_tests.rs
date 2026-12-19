use super::*;
use crate::scale::DisplayZoom;

fn k(num: u32, den: u32) -> ScaleRatio {
    ScaleRatio::new(num, den).unwrap()
}

fn tag(x: f64, y: f64) -> TagScale {
    TagScale::from_percent(x, y).unwrap()
}

#[test]
fn identity_matches_scale_ratio() {
    for ratio in [ScaleRatio::ONE, k(5, 4), k(3, 7), k(7, 6)] {
        let t = TagScale::ONE;
        assert!(t.is_identity());
        assert_eq!(t.extent(ratio, (27, 41)), ratio.scaled_extent(27, 41));
        let physical = ratio.scaled_extent(27, 41);
        for p in [-3_i64, 0, 1, 13, 31] {
            assert_eq!(
                t.unscale_point(ratio, physical, (p, p + 2)),
                (ratio.unscale_coord(p), ratio.unscale_coord(p + 2))
            );
        }
        let (tx, ty) = t.percent_texts(ratio);
        assert_eq!(tx, ty);
    }
    assert_eq!(TagScale::ONE.percent_texts(k(5, 4)).0, "125");
    assert_eq!(TagScale::ONE.percent_texts(k(7, 6)).0, "116.67");
    assert_eq!(TagScale::ONE.percent_texts(k(3, 2)).0, "150");
    assert_eq!(TagScale::ONE.layout_scale(k(5, 4)), (1.25, 1.25));
}

#[test]
fn extent_scales_each_axis_separately() {
    let t = tag(200.0, 50.0);
    assert!(!t.is_identity());
    assert_eq!(t.extent(ScaleRatio::ONE, (100, 80)), (200, 40));
    assert_eq!(t.extent(k(3, 2), (100, 80)), (300, 60));
    assert_eq!(t.layout_scale(ScaleRatio::ONE), (2.0, 0.5));
    assert_eq!(tag(0.1, 100.0).extent(ScaleRatio::ONE, (100, 80)), (1, 80));
}

#[test]
fn negative_axis_extent_uses_magnitude_and_keeps_sign_in_layout() {
    let t = tag(-100.0, 200.0);
    assert_eq!(t.extent(ScaleRatio::ONE, (100, 80)), (100, 160));
    assert_eq!(t.layout_scale(ScaleRatio::ONE), (-1.0, 2.0));
}

#[test]
fn negative_axis_unscale_flips_before_shrinking() {
    let t = tag(-100.0, 100.0);
    assert_eq!(t.unscale_point(ScaleRatio::ONE, (100, 80), (0, 5)), (99, 5));
    assert_eq!(t.unscale_point(ScaleRatio::ONE, (100, 80), (99, 5)), (0, 5));
    let t = tag(-200.0, -200.0);
    let physical = (200, 160);
    assert_eq!(
        t.unscale_point(ScaleRatio::ONE, physical, (199, 159)),
        (0, 0)
    );
    assert_eq!(t.unscale_point(ScaleRatio::ONE, physical, (0, 0)), (99, 79));
    let t = tag(200.0, 50.0);
    assert_eq!(
        t.unscale_point(ScaleRatio::ONE, (200, 40), (101, 11)),
        (50, 23)
    );
}

#[test]
fn zero_axis_has_one_pixel_extent_and_flag() {
    let t = tag(0.0, 100.0);
    assert!(t.has_zero_axis());
    assert!(!t.is_identity());
    assert_eq!(t.extent(k(5, 4), (100, 80)), (1, 100));
    assert_eq!(tag(100.0, 0.0).extent(ScaleRatio::ONE, (100, 80)), (100, 1));
    assert_eq!(tag(0.0, 0.0).extent(ScaleRatio::ONE, (100, 80)), (1, 1));
    assert!(!tag(-100.0, 100.0).has_zero_axis());
    assert_eq!(t.percent_texts(ScaleRatio::ONE), ("0".into(), "100".into()));
}

#[test]
fn capped_lowers_axes_over_the_total_and_keeps_sign() {
    let (t, lowered) = tag(300.0, -300.0).capped(2.0);
    assert!(lowered);
    assert_eq!(t, tag(200.0, -200.0));
    let (t, lowered) = tag(200.0, -100.0).capped(2.0);
    assert!(!lowered);
    assert_eq!(t, tag(200.0, -100.0));
    let (t, lowered) = tag(1000.0, 100.0).capped(1.0);
    assert!(lowered);
    assert_eq!(t, tag(400.0, 100.0));
    assert_eq!(TagScale::ONE.capped(4.0), (TagScale::ONE, false));
}

#[test]
fn cap_includes_display_zoom_and_dpi() {
    let zoom = DisplayZoom::new(200).unwrap();
    assert_eq!(zoom.display_factor(96), 2.0);
    let (t, lowered) = zoom.cap_tag(96, tag(300.0, 100.0));
    assert!(lowered);
    assert_eq!(t, tag(200.0, 100.0));
    assert_eq!(DisplayZoom::FULL.display_factor(192), 2.0);
    assert!(!DisplayZoom::FULL.cap_tag(96, tag(400.0, -400.0)).1);
}

#[test]
fn cap_never_lowers_below_the_dpi_factor_alone() {
    assert_eq!(DisplayZoom::FULL.display_factor(480), 5.0);
    assert_eq!(
        DisplayZoom::FULL.cap_tag(480, TagScale::ONE),
        (TagScale::ONE, false)
    );
    let (t, lowered) = DisplayZoom::FULL.cap_tag(480, tag(200.0, 100.0));
    assert!(lowered);
    assert_eq!(t, TagScale::ONE);
    let (t, lowered) = DisplayZoom::FULL.cap_tag(480, tag(-200.0, 50.0));
    assert!(lowered);
    assert_eq!(t, tag(-100.0, 50.0));
}

#[test]
fn exactly_the_cap_is_not_lowered() {
    let zoom = DisplayZoom::new(125).unwrap();
    for (dpi, t) in [(96, 320.0), (120, 256.0), (144, 213.33333333333334)] {
        assert!(!zoom.cap_tag(dpi, tag(t, -t)).1, "dpi {dpi} tag {t}");
    }
    let zoom = DisplayZoom::new(300).unwrap();
    assert!(!zoom.cap_tag(96, tag(133.33333333333334, 100.0)).1);
    let zoom = DisplayZoom::new(107).unwrap();
    assert!(!zoom.cap_tag(96, tag(373.8317757009346, 100.0)).1);
    let zoom = DisplayZoom::new(102).unwrap();
    assert!(!zoom.cap_tag(120, tag(313.72549019607845, 100.0)).1);
}

#[test]
fn percent_texts_carry_the_sign() {
    let (x, y) = tag(-100.0, 100.0).percent_texts(ScaleRatio::ONE);
    assert_eq!((x.as_str(), y.as_str()), ("-100", "100"));
    let (x, y) = tag(-50.0, 200.0).percent_texts(k(5, 4));
    assert_eq!((x.as_str(), y.as_str()), ("-62.5", "250"));
}

#[test]
fn from_percent_rejects_non_finite() {
    assert!(TagScale::from_percent(f64::NAN, 100.0).is_none());
    assert!(TagScale::from_percent(100.0, f64::INFINITY).is_none());
}

#[test]
fn balloon_takes_the_smaller_magnitude_on_both_axes_without_flipping() {
    assert_eq!(tag(-200.0, 150.0).balloon(), tag(150.0, 150.0));
    assert_eq!(tag(50.0, -300.0).balloon(), tag(50.0, 50.0));
    assert_eq!(tag(0.0, 200.0).balloon(), tag(0.0, 0.0));
    assert_eq!(TagScale::ONE.balloon(), TagScale::ONE);
}

#[test]
fn percent_reads_back_each_axis_with_its_sign() {
    assert_eq!(tag(-200.0, 37.5).percent(), (-200.0, 37.5));
    assert_eq!(TagScale::ONE.percent(), (100.0, 100.0));
}
