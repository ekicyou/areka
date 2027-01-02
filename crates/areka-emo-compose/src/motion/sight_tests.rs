//! 最後に描いた姿からの変わり方の見積もりのテスト。

use super::*;
use crate::look::Crop;

/// 幅 20・高さ 30 の絵。切り抜きも拡大も無い。
fn picture() -> Basis {
    Basis {
        em: 16.0,
        size: (20.0, 30.0),
        source: (20.0, 30.0),
        shown: [0.0, 0.0, 20.0, 30.0],
    }
}

fn look(change: impl FnOnce(&mut Look)) -> Look {
    let mut look = Look {
        center: Some((10.0, 30.0)),
        ..Look::default()
    };
    change(&mut look);
    look
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn the_same_look_has_not_moved() {
    let seen = look(|look| look.rotate = 30.0);
    let shift = Shift::between(&picture(), 1.0, &seen, &seen);
    assert_eq!((shift.moved, shift.turn, shift.fade), (0.0, 0.0, 0.0));
    assert!(close(shift.stretch, 1.0));
    // 足元の真ん中を中心に 30 度回した上の隅は、元の場所から離れている。
    assert!(shift.reach > 15.0);
}

#[test]
fn a_shift_moves_every_corner_by_its_length() {
    let (before, after) = (look(|_| {}), look(|look| look.translate = (3.0, 4.0)));
    let shift = Shift::between(&picture(), 1.0, &before, &after);
    assert!(close(shift.moved, 5.0));
    assert!(close(shift.reach, 5.0));
    assert_eq!(shift.turn, 0.0);
}

#[test]
fn a_turn_and_a_stretch_move_the_corner_farthest_from_the_center() {
    let (before, turned) = (look(|_| {}), look(|look| look.rotate = 2.0));
    let shift = Shift::between(&picture(), 1.0, &before, &turned);
    let far = 10.0_f64.hypot(30.0);
    assert!(close(shift.moved, 2.0 * far * 1.0_f64.to_radians().sin()));
    assert!(shift.turn > 0.0);

    // 呼吸: 足元を中心に、縦へ 2% 伸ばす。
    let breathed = look(|look| look.scale = (1.0, 1.02));
    let shift = Shift::between(&picture(), 1.0, &before, &breathed);
    assert!(close(shift.moved, 0.6));
    assert!(close(shift.stretch, 1.02));
    assert!(close(shift.turn, 0.02));
}

#[test]
fn opacity_is_measured_apart_from_the_corners() {
    let (before, faded) = (look(|_| {}), look(|look| look.opacity = 0.75));
    let shift = Shift::between(&picture(), 1.0, &before, &faded);
    assert_eq!((shift.moved, shift.fade), (0.0, 0.25));
}

#[test]
fn a_clip_edge_counts_by_how_far_it_moved_on_the_target() {
    let crop = |top: f32| {
        look(|look| {
            look.crop = Some(Crop {
                left: 0.0,
                top,
                right: 20.0,
                bottom: 30.0,
            })
        })
    };
    // 切り抜いていない姿は、全部を見せる矩形で切った姿と同じ。
    let shift = Shift::between(&picture(), 1.0, &look(|_| {}), &crop(0.0));
    assert_eq!(shift.moved, 0.0);
    let shift = Shift::between(&picture(), 1.0, &crop(1.0), &crop(3.5));
    assert!(close(shift.moved, 2.5));
    // 2 倍に拡大して置いた相手を、さらに 3 倍に伸ばしている。
    let tripled = |top: f32| Look {
        scale: (3.0, 3.0),
        ..crop(top)
    };
    let shift = Shift::between(&picture(), 2.0, &tripled(1.0), &tripled(3.5));
    assert!(close(shift.moved, 2.5 * 2.0 * 3.0));
}

#[test]
fn a_picture_that_appears_or_vanishes_has_moved_without_bound() {
    let (whole, flat) = (look(|_| {}), look(|look| look.scale = (1.0, 0.0)));
    for (before, after) in [(&whole, &flat), (&flat, &whole)] {
        let shift = Shift::between(&picture(), 1.0, before, after);
        assert_eq!(shift.moved, f64::INFINITY);
    }
    assert_eq!(Shift::between(&picture(), 1.0, &flat, &flat).moved, 0.0);
}

#[test]
fn pictures_drawn_outside_the_range_are_measured_at_their_corners() {
    // 範囲の左へ 40 はみ出した絵を持つまとまり。足元の真ん中を中心に回すと、はみ出した隅が一番動く。
    let group = Basis {
        shown: [-40.0, 0.0, 20.0, 30.0],
        ..picture()
    };
    let (before, turned) = (look(|_| {}), look(|look| look.rotate = 2.0));
    let shift = Shift::between(&group, 1.0, &before, &turned);
    let far = 50.0_f64.hypot(30.0);
    assert!(close(shift.moved, 2.0 * far * 1.0_f64.to_radians().sin()));

    // 元の絵の一部だけを見せる画像は、範囲がそのまま見せている矩形になる。
    let cut = Basis {
        source: (100.0, 100.0),
        shown: [60.0, 40.0, 80.0, 70.0],
        ..picture()
    };
    let shift = Shift::between(&cut, 1.0, &before, &turned);
    let far = 10.0_f64.hypot(30.0);
    assert!(close(shift.moved, 2.0 * far * 1.0_f64.to_radians().sin()));
}

#[test]
fn a_target_placed_larger_counts_its_inner_lengths_larger() {
    let placed = |size, source| Basis {
        size,
        source,
        ..picture()
    };
    assert_eq!(grow_of(&placed((40.0, 30.0), (20.0, 30.0))), 2.0);
    assert_eq!(grow_of(&placed((20.0, 90.0), (20.0, 30.0))), 3.0);
    assert_eq!(grow_of(&placed((10.0, 15.0), (20.0, 30.0))), 1.0);
    assert_eq!(grow_of(&placed((20.0, 30.0), (0.0, 0.0))), 1.0);
}

#[test]
fn only_a_change_known_to_be_below_both_widths_is_hidden() {
    let widths = Widths::DEFAULT;
    assert!(widths.hides(0.2, 0.003));
    assert!(!widths.hides(0.25, 0.0));
    assert!(!widths.hides(0.0, 1.0 / 255.0));
    assert!(!widths.hides(f64::NAN, 0.0));
    assert!(!widths.hides(f64::INFINITY, 0.0));
    assert!(!Widths::EVERY_CHANGE.hides(0.0, 0.0));
}
