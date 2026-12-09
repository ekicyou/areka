//! 行の鍵の薄れている途中の字の欄のテスト。

use super::LineKey;
use super::fade::{LineFade, glyph_text_range};
use super::test_support::{glyph_resident, run_content};

fn key(text: &str) -> LineKey {
    LineKey::new(2, &glyph_resident(text, 12.0, &[]), 1.5)
}

fn faded(text: &str, glyphs: &[(usize, f32)]) -> LineKey {
    let mut key = key(text);
    key.set_fade(LineFade::new(glyphs));
    key
}

#[test]
fn a_line_without_fading_glyphs_keeps_todays_key() {
    assert_eq!(LineFade::new(&[]), None);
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
    let fade = LineFade::new(&[(4, 0.5), (0, 0.25), (2, 0.5), (1, 0.25)]).unwrap();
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
fn a_surrogate_pair_and_a_zwj_sequence_are_one_glyph_range() {
    let run = run_content("a😀👩\u{200D}💻b", &[]);
    assert_eq!(run.glyphs.len(), 4);
    assert_eq!(glyph_text_range(&run.glyphs, 0), (0, 1));
    assert_eq!(glyph_text_range(&run.glyphs, 1), (1, 2));
    assert_eq!(glyph_text_range(&run.glyphs, 2), (3, 5));
    assert_eq!(glyph_text_range(&run.glyphs, 3), (8, 1));
}
