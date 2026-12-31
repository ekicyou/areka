//! 値の範囲で写した矩形を、数と、実際に動かした絵の角で確かめるテスト。

use std::f64::consts::FRAC_1_SQRT_2;

use super::*;
use crate::keyframe::{Length, LengthUnit};
use crate::motion::place::center_of;

const INF: f64 = f64::INFINITY;

const RECT: [f64; 4] = [0.0, 0.0, 100.0, 50.0];

/// `RECT` の真ん中。
const MIDDLE: [(f64, f64); 2] = [(50.0, 25.0); 2];

/// 動かさない値から、`change` で最小と最大を書き換えた範囲。
fn span(change: impl FnOnce(&mut Layers, &mut Layers)) -> Span {
    let still = Layers::new(&ELEMENT);
    let mut span = Span {
        least: still.clone(),
        most: still,
    };
    change(&mut span.least, &mut span.most);
    span
}

fn rotation(least: f64, most: f64) -> Span {
    span(|a, b| (a.rotate, b.rotate) = (least, most))
}

fn skew(axis: usize, least: f64, most: f64) -> Span {
    span(|a, b| (a.skew[axis], b.skew[axis]) = (least, most))
}

#[track_caller]
fn assert_rect(got: [f64; 4], expected: [f64; 4]) {
    let mut pairs = got.iter().zip(expected);
    let near = pairs.all(|(&a, b)| a == b || (a - b).abs() < 1e-4);
    assert!(near, "got: {got:?}\nwant: {expected:?}");
}

/// 真ん中から左右と上下へ同じだけ届く矩形。
#[track_caller]
fn assert_around_middle(span: &Span, half: (f64, f64)) {
    let expected = [50.0 - half.0, 25.0 - half.1, 50.0 + half.0, 25.0 + half.1];
    assert_rect(span.enclose(RECT, &MIDDLE), expected);
}

#[test]
fn a_translation_moves_only_the_edges_it_reaches() {
    let still = span(|_, _| {});
    let centers = [(33.3, 0.1), (77.7, 49.9)];
    assert_eq!(still.enclose(RECT, &centers), RECT, "1 画素も足さない");

    let shifted = span(|least, most| {
        least.translate = [-5.0, -7.0];
        most.translate = [30.0, 4.0];
    });
    assert_eq!(shifted.enclose(RECT, &centers), [-5.0, -7.0, 130.0, 54.0]);
}

#[test]
fn a_translation_in_percent_uses_the_size_of_the_target() {
    let small = Basis {
        size: (40.0, 100.0),
        ..ELEMENT
    };
    let large = Basis {
        size: (200.0, 300.0),
        ..ELEMENT
    };
    let motion = "target,translate\ntime,1s\neasing,linear\nframe,0%,50% -1em\nframe,100%,10 -10%";
    let span = span_of(&[motion], &[small, large]);
    let centers = [(20.0, 50.0), (100.0, 150.0)];
    let got = span.enclose([0.0, 0.0, 200.0, 300.0], &centers);
    assert_rect(got, [0.0, -30.0, 300.0, 300.0]);
}

#[test]
fn a_scale_grows_from_the_center_and_a_negative_one_flips() {
    let scale = |least, most| span(|a, b| (a.scale, b.scale) = (least, most));
    assert_around_middle(&scale([1.5, 0.5], [1.5, 1.0]), (75.0, 25.0));
    let corner = [(0.0, 50.0); 2];
    let flipped = scale([-1.0, -2.0], [-1.0, -2.0]);
    assert_rect(flipped.enclose(RECT, &corner), [-100.0, 50.0, 0.0, 150.0]);
    let flipping = scale([-1.5, 1.0], [1.0, 1.0]);
    assert_rect(flipping.enclose(RECT, &corner), [-150.0, 0.0, 100.0, 50.0]);
}

#[test]
fn a_fixed_rotation_gives_the_exact_rectangle() {
    assert_around_middle(&rotation(90.0, 90.0), (25.0, 50.0));
    assert_around_middle(&rotation(30.0, 30.0), (55.801_270, 46.650_635));
    let half = 75.0 * FRAC_1_SQRT_2;
    assert_around_middle(&rotation(-45.0, -45.0), (half, half));
}

#[test]
fn a_rotation_counts_the_extremes_inside_its_range() {
    // cos 80° = 0.173648。範囲の端の sin は 0.984808 で、間の 1 より小さい。
    let (upright, flat) = ((33.682_409, 54.341_204), (54.341_204, 33.682_409));
    for (least, most, half) in [
        (80.0, 100.0, upright),
        (260.0, 280.0, upright),
        (-100.0, -80.0, upright),
        (-10.0, 10.0, flat),
        (170.0, 190.0, flat),
        (350.0, 370.0, flat),
        (0.0, 360.0, (75.0, 75.0)),
        (10.0, 400.0, (75.0, 75.0)),
        (-1e300, 1e300, (75.0, 75.0)),
    ] {
        println!("{least}〜{most}");
        assert_around_middle(&rotation(least, most), half);
    }
}

#[test]
fn a_skew_that_crosses_a_right_angle_has_no_limit_on_its_own_axis() {
    assert_around_middle(&skew(0, 0.0, 45.0), (75.0, 25.0));
    assert_around_middle(&skew(1, -45.0, 0.0), (50.0, 75.0));
    for (least, most) in [
        (0.0, 120.0),
        (0.0, 90.0),
        (-90.0, 0.0),
        (260.0, 280.0),
        (0.0, 400.0),
    ] {
        println!("{least}〜{most}");
        assert_around_middle(&skew(0, least, most), (INF, 25.0));
        assert_around_middle(&skew(1, least, most), (50.0, INF));
    }
    // tan 100° = -5.671282、tan 260° = 5.671282。間に 90° も 270° も無い。
    assert_around_middle(&skew(0, 100.0, 260.0), (191.782_046, 25.0));

    let turned = span(|least, most| {
        (least.skew[0], most.skew[0]) = (0.0, 120.0);
        most.rotate = 10.0;
    });
    assert_around_middle(&turned, (INF, INF));
}

#[test]
fn a_side_that_is_not_there_stays_put_under_an_unlimited_skew() {
    let line = [0.0, 25.0, 100.0, 25.0];
    assert_rect(skew(0, 0.0, 120.0).enclose(line, &MIDDLE), line);

    let flat = span(|least, most| {
        (least.scale[1], most.scale[1]) = (0.0, 0.0);
        most.skew[0] = 120.0;
    });
    assert_rect(flat.enclose(RECT, &MIDDLE), line);
}

#[test]
fn an_unlimited_rectangle_stays_unlimited() {
    let open = [-INF, 0.0, 100.0, 50.0];
    let half = rotation(-10.0, 10.0).enclose(open, &MIDDLE);
    assert_rect(half, [-INF, -INF, 104.341_204, INF]);
    let flipped = span(|least, _| least.scale[0] = -1.0);
    let got = flipped.enclose(open, &MIDDLE);
    assert_rect(got, [-INF, 0.0, INF, 50.0]);
}

#[test]
fn numbers_too_large_to_draw_never_become_nan() {
    let edges = |values: [f64; 7]| {
        let mut layers = Layers::new(&ELEMENT);
        let [tx, ty, sx, sy, kx, ky, turn] = values;
        layers.translate = [tx, ty];
        layers.scale = [sx, sy];
        layers.skew = [kx, ky];
        layers.rotate = turn;
        layers
    };
    let rest = [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0];
    for bits in 0..1 << 14_u32 {
        let pick = |huge: f64, from: usize| {
            from_fn(|i| match bits >> (from + i) & 1 {
                1 => huge,
                _ => rest[i],
            })
        };
        let span = Span {
            least: edges(pick(-1e300, 0)),
            most: edges(pick(1e300, 7)),
        };
        for rect in [RECT, [-INF, -INF, INF, INF], [50.0, 25.0, 50.0, 25.0]] {
            let got = span.enclose(rect, &MIDDLE);
            assert!(
                got[0] <= got[2] && got[1] <= got[3],
                "{span:?} {rect:?}: {got:?}"
            );
        }
    }
}

#[test]
fn a_moving_center_widens_the_rectangle() {
    let double = span(|least, most| (least.scale[0], most.scale[0]) = (2.0, 2.0));
    let (near, far) = ((50.0, 25.0), (150.0, 25.0));
    for centers in [[near, far], [far, near]] {
        assert_rect(double.enclose(RECT, &centers), [-150.0, 0.0, 150.0, 50.0]);
    }
    let (upper, lower) = ((50.0, 25.0), (50.0, 75.0));
    for centers in [[upper, lower], [lower, upper]] {
        let got = rotation(90.0, 90.0).enclose(RECT, &centers);
        assert_rect(got, [25.0, -25.0, 125.0, 125.0]);
    }
}

/// `rect` の 4 つの角を、本物の行列で写した点。描かれないなら `None`。
fn corners(
    layers: &Layers,
    center: (f64, f64),
    size: (u32, u32),
    rect: [f64; 4],
) -> Option<[(f64, f64); 4]> {
    let turn = layers.clone().look(center).matrix(size).ok()?;
    let [left, top, right, bottom] = rect.map(|edge| edge as f32);
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
    Some(corners.map(|corner| {
        let (x, y) = turn.map(corner);
        (x.into(), y.into())
    }))
}

#[test]
fn values_without_a_width_give_the_bounds_of_the_real_matrix() {
    let mut dice = Dice(0x0DD5_EED5_1234_ABCD);
    for _ in 0..200 {
        let mut layers = Layers::new(&ELEMENT);
        layers.translate = [(); 2].map(|()| dice.between(-50.0, 50.0));
        layers.scale = [(); 2].map(|()| dice.between(-2.0, 2.0));
        layers.skew = [(); 2].map(|()| dice.between(-60.0, 60.0));
        layers.rotate = dice.between(-400.0, 400.0);
        let center = (dice.between(-20.0, 120.0), dice.between(-20.0, 70.0));
        let Some(corners) = corners(&layers, center, (100, 50), RECT) else {
            continue;
        };
        let (x, y) = (corners.map(|(x, _)| x), corners.map(|(_, y)| y));
        let least = |values: [f64; 4]| values.into_iter().fold(INF, f64::min);
        let most = |values: [f64; 4]| values.into_iter().fold(-INF, f64::max);
        let expected = [least(x), least(y), most(x), most(y)];
        let span = Span {
            least: layers.clone(),
            most: layers.clone(),
        };
        let got = span.enclose(RECT, &[center; 2]);
        let near = got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-3);
        assert!(near, "{layers:?}\ngot: {got:?}\nwant: {expected:?}");
    }
}

/// 裏返し・大きな回転・90 度に近いせん断を含む動き。
fn wide_motion(dice: &mut Dice) -> String {
    let (target, unit, most) = [
        ("rotate", "deg", 500.0),
        ("scaling", "%", 250.0),
        ("scaling-x", "%", 250.0),
        ("skew-x", "deg", 89.0),
    ][(dice.unit() * 4.0) as usize];
    let mut frame = |offset| {
        let value = dice.between(-most, most);
        format!("\nframe,{offset}%,{value:.2}{unit}")
    };
    let frames = [frame(0), frame(60), frame(100)].concat();
    format!("target,{target}\ntime,1700ms\neasing,ease-in-out{frames}")
}

/// 大きさの変わる相手に当てた動きを本物の再生で細かく刻み、描かれる角が全部中に在ることを見る。
#[test]
fn random_groups_stay_inside_at_every_instant() {
    const START: TimePoint = TimePoint::from_ticks(50_000_000);
    const SMALL: (u32, u32) = (40, 60);
    const LARGE: (u32, u32) = (300, 90);
    const STEP_MILLIS: i64 = 20;

    let basis = |(width, height): (u32, u32)| {
        let size = (f64::from(width), f64::from(height));
        Basis {
            size,
            source: size,
            shown: [0.0, 0.0, size.0, size.1],
            ..ELEMENT
        }
    };
    let ratio = |value| Length {
        value,
        unit: LengthUnit::Ratio,
    };
    let places = [
        (TargetKind::Animation, None),
        (TargetKind::PlacedSurface, None),
        (TargetKind::Animation, Some([ratio(1.2), ratio(-0.3)])),
        (TargetKind::Animation, Some([ratio(-0.5), ratio(0.333)])),
    ];

    let mut dice = Dice(0x2CE5_7A11_B0A7_0001);
    let groups: Vec<Vec<_>> = (0..200)
        .map(|_| {
            let count = 1 + (dice.unit() * 3.0) as usize;
            let mut motions: Vec<_> = (0..count).map(|_| dice.motion()).collect();
            if dice.unit() < 0.5 {
                let at = (dice.unit() * (count + 1) as f64) as usize;
                motions.insert(at, wide_motion(&mut dice));
            }
            motions
        })
        .collect();
    let scene = scene_of(&groups);
    let mut spans = Spans::default();
    let (mut limited, mut drawn) = (0, 0);
    for (number, motions) in (0..).zip(&groups) {
        let keyframes = applied_to(&scene, number);
        let (kind, origin) = &places[number as usize % places.len()];
        let center = |size| center_of(*kind, origin.as_ref(), size);
        let (left, top) = (dice.between(-50.0, 0.0), dice.between(-50.0, 0.0));
        let rect = |(width, height): (u32, u32)| [left, top, width.into(), height.into()];

        let span = spans.get(TargetKind::Animation, keyframes, &[SMALL, LARGE].map(basis));
        let around = span.enclose(rect(LARGE), &[SMALL, LARGE].map(center));
        assert!(around.iter().all(|edge| !edge.is_nan()), "{motions:#?}");
        limited += u32::from(around.iter().all(|edge| edge.is_finite()));

        let mut playbacks: Vec<_> = keyframes
            .applied
            .iter()
            .map(|applied| {
                let playback = Playback::start(applied, 7, START).expect("始められる");
                (applied.def(), playback)
            })
            .collect();
        for step in 0..=2_600 / STEP_MILLIS {
            let at = dice.unit();
            let between = |a: u32, b: u32| a + (f64::from(b - a) * at).round() as u32;
            let size = (between(SMALL.0, LARGE.0), between(SMALL.1, LARGE.1));
            let basis = basis(size);
            let now = START + TimeDelta::from_millis_saturating(step * STEP_MILLIS);
            let mut layers = Layers::new(&basis);
            for (def, playback) in &mut playbacks {
                playback.tick(now);
                if let Some(value) = playback.sample() {
                    layers.put(&def.target, def.composition, &value, &basis);
                }
            }
            layers.clipped = false;
            let Some(corners) = corners(&layers, center(size), size, rect(size)) else {
                continue;
            };
            drawn += 1;
            for (x, y) in corners {
                for (value, least, most) in [(x, around[0], around[2]), (y, around[1], around[3])] {
                    let slack = 1e-3 + 1e-6 * value.abs();
                    assert!(
                        (least - slack..=most + slack).contains(&value),
                        "{number}: {step} 刻み目の {value} が {least}〜{most} の外: {motions:#?}"
                    );
                }
            }
        }
    }
    assert!(limited >= 150, "無限にならない組が少ない: {limited}");
    assert!(drawn > 20_000, "描かれた回数が少ない: {drawn}");
}
