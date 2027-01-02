//! 長さの単位と切り抜きの値を、相手の大きさで画素に直すテスト。

use dola::{TimeDelta, TimePoint};

use super::*;
use crate::keyframe::Axes::{Both, X, Y};
use crate::keyframe::ElementKey;
use crate::look::Crop;
use crate::motion::playback::Playback;
use crate::motion::test_support::Scene;
use Composition::{Add, Replace};
use KeyframeTarget::{Clipping, Scaling, Translate};

const NONE: [f64; 4] = [0.0; 4];

const START: TimePoint = TimePoint::from_ticks(50_000_000);

/// 100×80 の画像を `--clipping,10,20,50,60` で切り、横を半分にした element。
const ELEMENT: Basis = Basis {
    em: 20.0,
    size: (20.0, 40.0),
    source: (100.0, 80.0),
    shown: [10.0, 20.0, 50.0, 60.0],
};

/// 200×50 のまとまり。
const GROUP: Basis = Basis {
    em: 20.0,
    size: (200.0, 50.0),
    source: (200.0, 50.0),
    shown: [0.0, 0.0, 200.0, 50.0],
};

fn put(layers: &mut Layers, target: KeyframeTarget, rows: [[f64; 4]; 2], basis: &Basis) {
    let value = Sampled { rows, weight: 1.0 };
    layers.put(&target, Add, &value, basis);
}

fn clipped(basis: &Basis, motions: &[([[f64; 4]; 2], f64)]) -> Option<[f64; 4]> {
    let mut layers = Layers::new(basis);
    for &(rows, weight) in motions {
        layers.put(&Clipping, Replace, &Sampled { rows, weight }, basis);
    }
    let crop = layers.look((0.0, 0.0)).crop;
    crop.map(|crop| [crop.left, crop.top, crop.right, crop.bottom].map(f64::from))
}

#[track_caller]
fn assert_near<const N: usize>(got: [f64; N], expected: [f64; N]) {
    let near = got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-4);
    assert!(near, "got: {got:?}\nwant: {expected:?}");
}

/// 定義 1 つを当てた element の動きを始める。
fn started(rows: &str) -> Playback {
    let scene = Scene::new(
        &format!(
            "keyframe.動き\n{{\n{rows}\n}}\n\
             surface0\n{{\nelement0,overlay,body.png,0,0,--keyframe,動き\n}}\n"
        ),
        &[("body.png", (20, 40))],
    );
    assert_eq!(scene.issues, [], "{rows}");
    let surface = scene.world.keyframes().surface(0).expect("surface0");
    let element = &surface.elements[&ElementKey { number: 0, nth: 0 }];
    Playback::start(&element.target.applied[0], 7, START).expect(rows)
}

fn look_at(
    playback: &mut Playback,
    (target, composition): (KeyframeTarget, Composition),
    ms: i64,
    basis: &Basis,
) -> Look {
    playback.tick(START + TimeDelta::from_millis_saturating(ms));
    let mut layers = Layers::new(basis);
    let value = playback.sample().expect("値を当てている");
    layers.put(&target, composition, &value, basis);
    layers.look((0.0, 0.0))
}

fn translate_at(playback: &mut Playback, ms: i64, basis: &Basis) -> [f64; 2] {
    let (x, y) = look_at(playback, (Translate(Both), Add), ms, basis).translate;
    [x, y].map(f64::from)
}

fn crop_at(playback: &mut Playback, ms: i64, basis: &Basis) -> [f64; 4] {
    let look = look_at(playback, (Clipping, Replace), ms, basis);
    let Crop {
        left,
        top,
        right,
        bottom,
    } = look.crop.expect("切り抜きを当てた");
    [left, top, right, bottom].map(f64::from)
}

#[test]
fn each_unit_is_converted_on_the_axis_it_moves() {
    let px = [3.0, 0.0, 0.0, 0.0];
    let em = [0.0, -0.5, 0.0, 0.0];
    let ratio = [0.0, 0.0, 0.25, 0.0];
    for (axes, rows, expected) in [
        (Both, [px, em], (3.0, -10.0)),
        (Both, [em, px], (-10.0, 3.0)),
        (Both, [ratio, ratio], (5.0, 10.0)),
        (X, [ratio, NONE], (5.0, 0.0)),
        (Y, [ratio, NONE], (0.0, 10.0)),
        (Y, [em, NONE], (0.0, -10.0)),
        (X, [[3.0, -0.5, 0.25, 0.0], NONE], (-2.0, 0.0)),
    ] {
        let mut layers = Layers::new(&ELEMENT);
        put(&mut layers, Translate(axes), rows, &ELEMENT);
        assert_eq!(layers.look((0.0, 0.0)).translate, expected, "{rows:?}");
    }
}

#[test]
fn points_of_mixed_units_move_between_their_converted_values() {
    let mut moving = started(
        "target,translate\ntime,1s\neasing,linear\nframe,0%,0 100%\nframe,100%,-0.3em 10px",
    );
    for (ms, expected) in [
        (0, [0.0, 40.0]),
        (250, [-1.5, 32.5]),
        (500, [-3.0, 25.0]),
        (750, [-4.5, 17.5]),
    ] {
        assert_near(translate_at(&mut moving, ms, &ELEMENT), expected);
    }
}

/// 100% の点だけを書いた動きは、当てていない所から始まる。
#[test]
fn mixed_units_match_the_same_motion_written_in_px_even_when_overshooting() {
    let head = "target,translate\ntime,1s\neasing,cubic-bezier(0.5,-1,0.5,2)";
    let mut mixed = started(&format!("{head}\nframe,40%,1em 50%\nframe,100%,-4 0.5em"));
    let mut plain = started(&format!("{head}\nframe,40%,20 20\nframe,100%,-4 10"));
    let mut lowest = 0.0_f64;
    for ms in (50..1000).step_by(50) {
        let got = translate_at(&mut mixed, ms, &ELEMENT);
        assert_near(got, translate_at(&mut plain, ms, &ELEMENT));
        lowest = lowest.min(got[0]);
    }
    assert!(lowest < -4.5, "行き過ぎていない: {lowest}");
}

#[test]
fn a_changed_basis_is_used_from_the_next_computation() {
    let mut moving =
        started("target,translate\ntime,1s\neasing,linear\nframe,0%,0 0\nframe,100%,2em 50%");
    assert_near(translate_at(&mut moving, 250, &ELEMENT), [10.0, 5.0]);
    let larger = Basis {
        em: 40.0,
        size: (20.0, 80.0),
        ..ELEMENT
    };
    assert_near(translate_at(&mut moving, 500, &larger), [40.0, 20.0]);
    assert_near(translate_at(&mut moving, 500, &ELEMENT), [20.0, 10.0]);

    let mut cutting = started(
        "target,clipping\ntime,1s\neasing,linear\nframe,0%,0 0 0 0\nframe,100%,0 0 100% 100%",
    );
    assert_near(crop_at(&mut cutting, 250, &GROUP), [0.0, 0.0, 50.0, 12.5]);
    let wider = Basis {
        source: (400.0, 60.0),
        ..GROUP
    };
    assert_near(crop_at(&mut cutting, 500, &wider), [0.0, 0.0, 200.0, 30.0]);
}

#[test]
fn clipping_is_read_in_the_coordinates_of_the_picture_before_cutting() {
    let rows = [[5.0, 0.0, 0.0, 70.0], [0.0, 0.25, 0.5, 0.0]];
    let element = clipped(&ELEMENT, &[(rows, 1.0)]).expect("element");
    assert_near(element, [5.0, 20.0, 50.0, 70.0]);
    let group = clipped(&GROUP, &[(rows, 1.0)]).expect("まとまり");
    assert_near(group, [5.0, 12.5, 100.0, 70.0]);

    let quarters = [NONE, [0.25; 4]];
    let element = clipped(&ELEMENT, &[(quarters, 1.0)]).expect("element");
    assert_near(element, [25.0, 20.0, 25.0, 20.0]);
}

#[test]
fn a_partial_clipping_blends_from_the_static_rectangle() {
    let rows = [[30.0, 40.0, 0.0, 0.0], [0.0, 0.0, 1.0, 1.0]];
    let element = clipped(&ELEMENT, &[(rows, 0.25)]).expect("element");
    assert_near(element, [15.0, 25.0, 62.5, 65.0]);
    let group = clipped(&GROUP, &[(rows, 0.25)]).expect("まとまり");
    assert_near(group, [7.5, 10.0, 200.0, 50.0]);

    let twice = clipped(&ELEMENT, &[(rows, 1.0), ([NONE, NONE], 0.5)]).expect("2 つ");
    assert_near(twice, [15.0, 20.0, 50.0, 40.0]);

    let mut opening = started(
        "target,clipping\ntime,1s\neasing,linear\nframe,0%,30 40 100% 100%\nframe,100%,default",
    );
    assert_near(
        crop_at(&mut opening, 750, &ELEMENT),
        [15.0, 25.0, 62.5, 65.0],
    );
}

#[test]
fn clipping_that_was_never_put_is_left_to_the_static_one() {
    assert_eq!(clipped(&ELEMENT, &[]), None);
    let mut layers = Layers::new(&ELEMENT);
    put(&mut layers, Translate(Both), [[1.0; 4]; 2], &ELEMENT);
    put(&mut layers, Scaling(Both), [[2.0; 4]; 2], &ELEMENT);
    assert_eq!(layers.look((0.0, 0.0)).crop, None);
}

#[test]
fn clipping_of_no_weight_is_the_same_as_never_put() {
    assert_eq!(clipped(&ELEMENT, &[([NONE, NONE], 0.0)]), None);

    // 前に当てた切り抜きは残る。
    let rows = [[30.0, 40.0, 45.0, 55.0], NONE];
    let kept = clipped(&ELEMENT, &[(rows, 1.0), ([NONE, NONE], 0.0)]).expect("前の切り抜き");
    assert_near(kept, rows[0]);
}
