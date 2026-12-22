use super::{Crop, Look, LookField, NoPicture};

const SIZE: (u32, u32) = (40, 20);

/// 40x20 の範囲の 4 隅（左上・右上・左下・右下）が、`expected` へ写る。
#[track_caller]
fn assert_corners(look: Look, expected: [(f32, f32); 4]) {
    let m = look.matrix(SIZE).expect("描ける値");
    let actual = [(0.0, 0.0), (40.0, 0.0), (0.0, 20.0), (40.0, 20.0)].map(|p| m.map(p));
    for (a, e) in actual.iter().zip(&expected) {
        assert!(
            (a.0 - e.0).abs() < 1e-3 && (a.1 - e.1).abs() < 1e-3,
            "{actual:?} != {expected:?}"
        );
    }
}

fn crop(left: f32, top: f32, right: f32, bottom: f32) -> Option<Crop> {
    Some(Crop {
        left,
        top,
        right,
        bottom,
    })
}

// 中心 (20,10) からの隅 (±20,±10) を手で追う。倍率で (±40,±10)、せん断で x に y·tan30°＝±5.7735、
// 時計回りの 90 度で (x,y)→(-y,x)、最後に中心とずれの和 (27,7) を足す。
#[test]
fn applies_scale_skew_rotation_then_offset_around_the_middle() {
    assert_corners(
        Look {
            translate: (7.0, -3.0),
            scale: (2.0, 1.0),
            skew: (30.0, 0.0),
            rotate: 90.0,
            ..Look::default()
        },
        [
            (37.0, -38.7735),
            (37.0, 41.2265),
            (17.0, -27.2265),
            (17.0, 52.7735),
        ],
    );
}

#[test]
fn given_center_is_shared_by_scale_skew_and_rotation() {
    // 中心 (40,0) からの隅は x が -40 か 0、y が 0 か 20。縦のせん断 45 度は y に x を足す。
    assert_corners(
        Look {
            scale: (0.5, 2.0),
            skew: (0.0, 45.0),
            rotate: 90.0,
            center: Some((40.0, 0.0)),
            ..Look::default()
        },
        [(60.0, -20.0), (40.0, 0.0), (20.0, -20.0), (0.0, 0.0)],
    );
}

#[test]
fn negative_scale_mirrors_its_axis_in_place() {
    let scaled = |scale| Look {
        scale,
        ..Look::default()
    };
    assert_corners(
        scaled((-1.0, 1.0)),
        [(40.0, 0.0), (0.0, 0.0), (40.0, 20.0), (0.0, 20.0)],
    );
    assert_corners(
        scaled((1.0, -1.0)),
        [(0.0, 20.0), (40.0, 20.0), (0.0, 0.0), (40.0, 0.0)],
    );
}

#[test]
fn middle_of_an_odd_size_falls_between_pixels() {
    let look = Look {
        scale: (-1.0, 1.0),
        ..Look::default()
    };
    let m = look.matrix((3, 1)).expect("描ける値");
    assert_eq!(m.map((0.0, 0.0)), (3.0, 0.0));
}

#[test]
fn side_scaled_below_the_visible_limit_is_empty() {
    let shape = |scale| {
        Look {
            scale,
            ..Look::default()
        }
        .matrix((1, 1))
        .map(|_| ())
    };
    assert_eq!(shape((0.0, 1.0)), Err(NoPicture::Empty));
    assert_eq!(shape((1.0, 0.0)), Err(NoPicture::Empty));
    assert_eq!(shape((-1.0 / 1024.0, 1.0)), Err(NoPicture::Empty));
    assert_eq!(shape((1.0, 1.0 / 1024.0)), Err(NoPicture::Empty));
    assert_eq!(shape((1.0 / 512.0, 1.0)), Ok(()));
    assert_eq!(shape((1.0, -1.0 / 512.0)), Ok(()));
}

#[test]
fn crop_without_width_or_height_is_empty() {
    let shape = |crop| {
        Look {
            crop,
            ..Look::default()
        }
        .matrix(SIZE)
        .map(|_| ())
    };
    assert_eq!(shape(crop(5.0, 0.0, 5.0, 9.0)), Err(NoPicture::Empty));
    assert_eq!(shape(crop(0.0, 9.0, 5.0, 3.0)), Err(NoPicture::Empty));
    assert_eq!(shape(crop(0.0, 0.0, 5.0, 9.0)), Ok(()));
}

#[test]
fn picture_squeezed_into_a_line_is_collapsed() {
    let sized = |size, scale, skew| {
        Look {
            scale,
            skew,
            ..Look::default()
        }
        .matrix(size)
        .map(|_| ())
    };
    let shape = |skew| sized((1, 1), (1.0, 1.0), skew);
    assert_eq!(shape((90.0, 0.0)), Err(NoPicture::Collapsed));
    assert_eq!(shape((0.0, -90.0)), Err(NoPicture::Collapsed));
    assert_eq!(shape((45.0, 45.0)), Err(NoPicture::Collapsed));
    // 厚みは 1/√(1+tan²)。tan は 89.88 度で約 477、89.89 度で約 521。
    assert_eq!(shape((89.88, 0.0)), Ok(()));
    assert_eq!(shape((89.89, 0.0)), Err(NoPicture::Collapsed));
    // 縦長の絵の厚みは 100/(100·521)、横へ 4 倍の絵の厚みは 4/521。
    assert_eq!(
        sized((1, 100), (1.0, 1.0), (89.89, 0.0)),
        Err(NoPicture::Collapsed)
    );
    assert_eq!(sized((1, 1), (4.0, 1.0), (89.89, 0.0)), Ok(()));
}

#[test]
fn matrix_out_of_number_range_is_collapsed() {
    let look = Look {
        scale: (f32::MAX, f32::MAX),
        ..Look::default()
    };
    assert_eq!(look.matrix(SIZE), Err(NoPicture::Collapsed));
}

#[test]
fn empty_wins_over_collapsed() {
    let look = Look {
        scale: (0.0, 1.0),
        skew: (90.0, 0.0),
        ..Look::default()
    };
    assert_eq!(look.matrix(SIZE), Err(NoPicture::Empty));
}

#[test]
fn only_values_with_non_finite_numbers_are_dropped_and_named() {
    let good = Look {
        translate: (1.0, 2.0),
        scale: (3.0, 4.0),
        skew: (5.0, 6.0),
        rotate: 7.0,
        opacity: 0.5,
        center: Some((8.0, 9.0)),
        crop: crop(1.0, 2.0, 3.0, 4.0),
    };
    assert_eq!(good.finite(), (good, vec![]));

    let (nan, inf, plain) = (f32::NAN, f32::INFINITY, Look::default());
    let mut cases = Vec::new();
    for translate in [(nan, 2.0), (1.0, inf)] {
        let (bad, kept) = (Look { translate, ..good }, plain.translate);
        let fixed = Look {
            translate: kept,
            ..good
        };
        cases.push((bad, fixed, LookField::Translate));
    }
    for scale in [(inf, 4.0), (3.0, nan)] {
        let (bad, kept) = (Look { scale, ..good }, plain.scale);
        cases.push((
            bad,
            Look {
                scale: kept,
                ..good
            },
            LookField::Scale,
        ));
    }
    for skew in [(nan, 6.0), (5.0, -inf)] {
        let (bad, kept) = (Look { skew, ..good }, plain.skew);
        cases.push((bad, Look { skew: kept, ..good }, LookField::Skew));
    }
    for rotate in [nan, inf] {
        let bad = Look { rotate, ..good };
        cases.push((
            bad,
            Look {
                rotate: 0.0,
                ..good
            },
            LookField::Rotate,
        ));
    }
    for opacity in [nan, -inf] {
        let bad = Look { opacity, ..good };
        cases.push((
            bad,
            Look {
                opacity: 1.0,
                ..good
            },
            LookField::Opacity,
        ));
    }
    for center in [Some((nan, 9.0)), Some((8.0, inf))] {
        let bad = Look { center, ..good };
        cases.push((
            bad,
            Look {
                center: None,
                ..good
            },
            LookField::Center,
        ));
    }
    for crop in [
        crop(nan, 2.0, 3.0, 4.0),
        crop(1.0, -inf, 3.0, 4.0),
        crop(1.0, 2.0, inf, 4.0),
        crop(1.0, 2.0, 3.0, nan),
    ] {
        let bad = Look { crop, ..good };
        cases.push((bad, Look { crop: None, ..good }, LookField::Crop));
    }
    for (bad, fixed, field) in cases {
        assert_eq!(bad.finite(), (fixed, vec![field]), "{bad:?}");
    }

    let several = Look {
        translate: (nan, nan),
        opacity: nan,
        ..good
    };
    assert_eq!(
        several.finite().1,
        [LookField::Translate, LookField::Opacity]
    );
}

#[test]
fn only_the_value_that_changes_nothing_is_identity() {
    let plain = Look::default();
    assert!(plain.is_identity());
    assert!(
        Look {
            center: Some((3.0, 4.0)),
            ..plain
        }
        .is_identity()
    );
    for changed in [
        Look {
            translate: (0.0, 1.0),
            ..plain
        },
        Look {
            scale: (1.0, -1.0),
            ..plain
        },
        Look {
            skew: (1.0, 0.0),
            ..plain
        },
        Look {
            rotate: 1.0,
            ..plain
        },
        Look {
            opacity: 0.5,
            ..plain
        },
        Look {
            crop: crop(0.0, 0.0, 40.0, 20.0),
            ..plain
        },
    ] {
        assert!(!changed.is_identity(), "{changed:?}");
    }
}
