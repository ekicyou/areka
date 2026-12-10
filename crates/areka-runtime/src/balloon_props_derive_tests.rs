use std::cell::RefCell;

use areka_emo_text::draw::ResolvedFont;
use areka_emo_text::state::TextLayerConfig;
use areka_parsers::balloon::{
    BalloonModel, Font, FontColor, Origin, ValidRect, WindowPosition, WordWrapPoint,
};

use super::{char_width_of, derive_face_props, fit_count, round_px};
use crate::balloon_face_facts::FaceFact;
use crate::balloon_props::FaceProps;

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

/// `validrect` は descript の並び（左, 上, 右, 下）。
fn balloon(
    validrect: (i32, i32, i32, i32),
    wordwrappoint: (Option<i32>, Option<i32>),
    origin: (i32, i32),
    writing_mode: Option<&str>,
) -> BalloonModel {
    let (left, top, right, bottom) = validrect;
    BalloonModel::new(
        WindowPosition::new(None, None),
        Origin::new(Some(origin.0), Some(origin.1)),
        WordWrapPoint::new(wordwrappoint.0, wordwrappoint.1),
        ValidRect::new(Some(top), Some(bottom), Some(left), Some(right)),
        Font::new(None, Some(20), FontColor::new(None, None, None)),
        writing_mode.map(str::to_owned),
        None,
    )
}

fn derive(model: &BalloonModel) -> FaceProps {
    let fact = FaceFact {
        extent: (436, 450),
        dominant_color: Some((1, 2, 3)),
    };
    derive_face_props(model, &fact, &TextLayerConfig::default(), &|_, _| Some(7.0))
}

#[test]
fn vertical_columns_leftward_measure_from_the_start_point() {
    let model = balloon((0, 0, 436, 450), (None, Some(404)), (431, 4), None)
        .with_vertical_raw(Some("1".to_owned()));
    assert_eq!(
        derive(&model),
        FaceProps {
            validwidth: 436,
            validwidth_initial: 431,
            validheight: 404,
            validheight_initial: 400,
            lines: 19,
            lines_initial: 19,
            basepos: (431, 4),
            char_width: Some(10),
            background: Some((1, 2, 3)),
            vertical: true,
        }
    );
}

#[test]
fn horizontal_cuts_the_width_at_the_wordwrap_point() {
    let model = balloon((10, 20, 210, 220), (Some(150), None), (30, 50), None);
    let props = derive(&model);
    assert_eq!(
        (props.validwidth, props.validwidth_initial),
        (140, 120),
        "{props:?}"
    );
    assert_eq!(
        (props.validheight, props.validheight_initial),
        (200, 170),
        "{props:?}"
    );
    // (170 - 20) / 22 = 6.8 → 7 行。
    assert_eq!((props.lines, props.lines_initial), (7, 7));
    assert_eq!(props.basepos, (30, 50));
    assert!(!props.vertical);
}

#[test]
fn vertical_columns_rightward_measure_to_the_right_edge() {
    let model = balloon(
        (10, 20, 210, 220),
        (None, Some(150)),
        (30, 50),
        Some("vertical_lr"),
    );
    let props = derive(&model);
    assert_eq!(
        (props.validwidth, props.validwidth_initial),
        (200, 180),
        "{props:?}"
    );
    assert_eq!(
        (props.validheight, props.validheight_initial),
        (130, 100),
        "{props:?}"
    );
    // (180 - 20) / 22 = 7.3 → 8 列。
    assert_eq!((props.lines, props.lines_initial), (8, 8));
    assert_eq!(props.basepos, (30, 50));
    assert!(props.vertical);
}

#[test]
fn an_origin_outside_the_range_starts_at_the_writing_corner() {
    let vertical = balloon(
        (0, 0, 436, 450),
        (None, Some(404)),
        (440, 460),
        Some("vertical_rl"),
    );
    let props = derive(&vertical);
    assert_eq!(props.basepos, (436, 0));
    assert_eq!(
        (props.validwidth_initial, props.validheight_initial),
        (436, 404)
    );
    let horizontal = balloon((10, 20, 210, 220), (None, None), (5, 300), None);
    let props = derive(&horizontal);
    assert_eq!(props.basepos, (10, 20));
    assert_eq!(
        (props.validwidth_initial, props.validheight_initial),
        (200, 200)
    );
}

#[test]
fn the_far_end_is_the_nearer_of_wordwrap_and_the_range_edge() {
    // 折り返しの位置が範囲の外 → 範囲の遠い辺で切る。
    let beyond = derive(&balloon(
        (10, 20, 210, 220),
        (Some(400), None),
        (30, 50),
        None,
    ));
    assert_eq!((beyond.validwidth, beyond.validwidth_initial), (200, 180));
    // 折り返しの位置が書き始めより手前 → `.initial` は 0 で止まる。
    let before_start = derive(&balloon(
        (10, 20, 210, 220),
        (Some(20), None),
        (30, 50),
        None,
    ));
    assert_eq!(
        (before_start.validwidth, before_start.validwidth_initial),
        (10, 0)
    );
    // 折り返しの位置が手前の辺より前 → 遠い端は手前の辺に止まる。
    let before_near = derive(&balloon(
        (10, 20, 210, 220),
        (None, Some(5)),
        (30, 50),
        Some("vertical_rl"),
    ));
    assert_eq!(
        (before_near.validheight, before_near.validheight_initial),
        (0, 0)
    );
    assert_eq!((before_near.lines, before_near.lines_initial), (1, 1));
}

#[test]
fn initial_never_exceeds_the_total_and_no_length_is_negative() {
    for mode in [None, Some("vertical_rl"), Some("vertical_lr")] {
        for wrap in [-500, -30, 0, 5, 15, 30, 100, 205, 215, 400] {
            for origin in [(0, 0), (10, 20), (100, 120), (210, 220), (300, 300)] {
                let model = balloon((10, 20, 210, 220), (Some(wrap), Some(wrap)), origin, mode);
                let p = derive(&model);
                let lengths = [
                    p.validwidth,
                    p.validwidth_initial,
                    p.validheight,
                    p.validheight_initial,
                ];
                assert!(lengths.iter().all(|&v| v >= 0), "{mode:?} {wrap} {p:?}");
                assert!(
                    p.validwidth_initial <= p.validwidth,
                    "{mode:?} {wrap} {p:?}"
                );
                assert!(
                    p.validheight_initial <= p.validheight,
                    "{mode:?} {wrap} {p:?}"
                );
                assert!(p.lines_initial <= p.lines, "{mode:?} {wrap} {p:?}");
            }
        }
    }
}

#[test]
fn fractions_round_half_away_from_zero_when_emitted() {
    assert_eq!(round_px(2.5), 3);
    assert_eq!(round_px(2.49), 2);
    assert_eq!(round_px(403.6), 404);
    assert_eq!(round_px(0.0), 0);
}
