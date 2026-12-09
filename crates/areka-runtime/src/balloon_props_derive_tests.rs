use std::cell::RefCell;

use areka_emo_text::draw::ResolvedFont;
use areka_parsers::balloon::{
    BalloonModel, Font, FontColor, Origin, ValidRect, WindowPosition, WordWrapPoint,
};

use super::{char_width_of, fit_count};

fn font(height: u32) -> ResolvedFont {
    ResolvedFont::resolve(&BalloonModel::new(
        WindowPosition::new(None, None),
        Origin::new(None, None),
        WordWrapPoint::new(None, None),
        ValidRect::new(None, None, None, None),
        Font::new(None, Some(height), FontColor::new(None, None, None)),
        None,
        None,
    ))
}

fn letter_index(text: &str) -> usize {
    let mut chars = text.chars();
    let c = chars.next().expect("one letter");
    assert!(chars.next().is_none() && c.is_ascii_uppercase(), "{text:?}");
    (c as u8 - b'A') as usize
}

#[test]
fn equal_advances_answer_half_the_font_height() {
    let asked = RefCell::new(Vec::new());
    let measure = |_: &ResolvedFont, text: &str| {
        asked.borrow_mut().push(text.to_owned());
        Some(7.0)
    };
    assert_eq!(char_width_of(&font(20), &measure), Some(10));
    assert_eq!(char_width_of(&font(21), &measure), Some(11));
    let expected: Vec<String> = ('A'..='Z')
        .chain('A'..='Z')
        .map(|c| c.to_string())
        .collect();
    assert_eq!(*asked.borrow(), expected);
}

#[test]
fn varying_advances_answer_the_rounded_average() {
    // 13 字が 11・13 字が 12 で平均 11.5 → 12。
    let alternating = |_: &ResolvedFont, text: &str| {
        Some(if letter_index(text).is_multiple_of(2) {
            11.0
        } else {
            12.0
        })
    };
    assert_eq!(char_width_of(&font(20), &alternating), Some(12));
    // 25 字が 6・1 字が 32 で平均 7.0（字の高さの半分の 10 ではない）。
    let one_wide = |_: &ResolvedFont, text: &str| Some(if text == "W" { 32.0 } else { 6.0 });
    assert_eq!(char_width_of(&font(20), &one_wide), Some(7));
}

#[test]
fn an_unmeasurable_letter_answers_none() {
    let measure = |_: &ResolvedFont, text: &str| (text != "Q").then_some(10.0);
    assert_eq!(char_width_of(&font(20), &measure), None);
    let never = |_: &ResolvedFont, _: &str| None;
    assert_eq!(char_width_of(&font(20), &never), None);
}

#[test]
fn fit_count_is_zero_below_one_font_height() {
    assert_eq!(fit_count(0.0, 20.0, 22.0), 0);
    assert_eq!(fit_count(19.9, 20.0, 22.0), 0);
    assert_eq!(fit_count(20.0, 20.0, 22.0), 1);
    assert_eq!(fit_count(41.9, 20.0, 22.0), 1);
    assert_eq!(fit_count(42.0, 20.0, 22.0), 2);
}
