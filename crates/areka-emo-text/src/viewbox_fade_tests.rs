//! 行の鍵の途中の字と切り抜きの欄のテスト。

use super::fade::{GlyphPose, LineFade, PosedGlyph, glyph_text_range};
use super::test_support::{glyph_resident, run_content};
use super::{LineKey, PxRect};

fn key(text: &str) -> LineKey {
    LineKey::new(2, &glyph_resident(text, 12.0, &[]), 1.5)
}

fn faded(text: &str, glyphs: &[(usize, f32)]) -> LineKey {
    let mut key = key(text);
    key.set_fade(LineFade::new(glyphs, &[]));
    key
}

fn posed(glyph: u32, opacity: f32, dy: f32, tilt: f32) -> PosedGlyph {
    PosedGlyph {
        glyph,
        opacity,
        pose: GlyphPose {
            offset: (0.0, dy),
            tilt,
            center: (6.0, 6.0),
        },
    }
}

/// 字 0 が薄れているだけで、`moving` が動いている行の鍵。
fn moved(moving: &[PosedGlyph]) -> LineKey {
    let mut key = key("あいう");
    key.set_fade(LineFade::new(&[(0, 0.5)], moving));
    key
}

#[test]
fn a_line_without_fading_glyphs_keeps_todays_key() {
    assert_eq!(LineFade::new(&[], &[]), None);
    assert_eq!(faded("あいう", &[]), key("あいう"));
    assert_eq!(key("あいう").fade(), None);
    assert!(faded("あいう", &[]).same_pictures(&key("あいう")));
}

#[test]
fn only_the_opacity_differs_so_the_key_differs_but_the_pictures_are_shared() {
    let a = faded("あいう", &[(1, 0.25), (2, 0.5)]);
    let b = faded("あいう", &[(1, 0.5), (2, 0.75)]);
    assert_ne!(a, b);
    assert!(a.same_pictures(&b));
    assert!(a.same_content(&b));
    assert_ne!(a, key("あいう"));
    assert!(!a.same_pictures(&key("あいう")));
    assert!(a.same_content(&key("あいう")));
}

#[test]
fn glyphs_with_the_same_opacity_bits_form_one_group_in_glyph_order() {
    let fade = LineFade::new(&[(4, 0.5), (0, 0.25), (2, 0.5), (1, 0.25)], &[]).unwrap();
    assert_eq!(
        fade.groups(),
        &[
            (0.25f32.to_bits(), vec![0, 1]),
            (0.5f32.to_bits(), vec![2, 4])
        ]
    );
}

#[test]
fn a_different_grouping_needs_other_pictures_but_keeps_the_content() {
    let together = faded("あいう", &[(1, 0.5), (2, 0.5)]);
    let apart = faded("あいう", &[(1, 0.25), (2, 0.5)]);
    assert!(!together.same_pictures(&apart));
    assert!(together.same_content(&apart));
    assert!(!together.same_content(&faded("あいえ", &[(1, 0.5), (2, 0.5)])));
}

#[test]
fn moving_glyphs_are_kept_one_by_one_in_glyph_order_beside_the_groups() {
    let (a, b) = (posed(1, 1.0, -3.0, 0.0), posed(2, 1.0, -1.0, 5.0));
    let fade = LineFade::new(&[(0, 0.5)], &[b, a]).unwrap();
    assert_eq!(fade.groups(), &[(0.5f32.to_bits(), vec![0])]);
    assert_eq!(fade.moving(), &[a, b]);

    let only_moving = LineFade::new(&[], &[a]).expect("動いている字だけの行");
    assert!(only_moving.groups().is_empty());
    assert_eq!(only_moving.moving(), &[a]);
}

#[test]
fn only_the_pose_or_opacity_of_moving_glyphs_differs_so_the_pictures_are_shared() {
    let base = moved(&[posed(1, 0.5, -3.0, 0.0), posed(2, 0.5, -1.0, 0.0)]);
    for (what, other) in [
        ("ずれ", [posed(1, 0.5, -2.0, 0.0), posed(2, 0.5, -1.0, 0.0)]),
        ("傾き", [posed(1, 0.5, -3.0, 0.0), posed(2, 0.5, -1.0, 9.0)]),
        (
            "濃さ",
            [posed(1, 0.75, -3.0, 0.0), posed(2, 0.5, -1.0, 0.0)],
        ),
    ] {
        let other = moved(&other);
        assert_ne!(base, other, "{what}");
        assert!(base.same_pictures(&other), "{what}");
    }
}

#[test]
fn different_moving_glyph_numbers_need_other_pictures() {
    let base = moved(&[posed(1, 1.0, -3.0, 0.0)]);
    for (what, other) in [
        ("別の番号", moved(&[posed(2, 1.0, -3.0, 0.0)])),
        (
            "足された",
            moved(&[posed(1, 1.0, -3.0, 0.0), posed(2, 1.0, -3.0, 0.0)]),
        ),
        ("無い", moved(&[])),
    ] {
        assert_ne!(base, other, "{what}");
        assert!(!base.same_pictures(&other), "{what}");
        assert!(!other.same_pictures(&base), "{what}");
        assert!(base.same_content(&other), "{what}");
    }
}

#[test]
fn only_the_clip_differs_so_the_key_differs_but_the_pictures_are_shared() {
    let clip = |bottom| {
        Some(PxRect {
            left: 0,
            top: 0,
            right: 36,
            bottom,
        })
    };
    for plain in [key("あいう"), moved(&[posed(1, 1.0, -3.0, 0.0)])] {
        let (mut a, mut b) = (plain.clone(), plain.clone());
        a.set_clip(clip(10));
        b.set_clip(clip(12));
        assert_ne!(a, plain);
        assert_ne!(a, b);
        assert!(a.same_pictures(&plain));
        assert!(a.same_pictures(&b));
        a.set_clip(None);
        assert_eq!(a, plain);
    }
}

#[test]
fn a_surrogate_pair_and_a_zwj_sequence_are_one_glyph_range() {
    let run = run_content("a😀👩\u{200D}💻b", &[]);
    assert_eq!(run.glyphs.len(), 4);
    assert_eq!(glyph_text_range(&run.glyphs, 0), (0, 1));
    assert_eq!(glyph_text_range(&run.glyphs, 1), (1, 2));
    assert_eq!(glyph_text_range(&run.glyphs, 2), (3, 5));
    assert_eq!(glyph_text_range(&run.glyphs, 3), (8, 1));
}
