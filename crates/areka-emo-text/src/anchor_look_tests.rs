use super::*;
use crate::color::{
    CursorText, REASON_TEXT_COLOR_WORD, REASON_UNKNOWN_METHOD, REASON_UNKNOWN_SHAPE,
    REASON_VALUE_COUNT,
};

pub(super) const WORDS: ColorWords = ColorWords {
    default: (1, 1, 1),
    disable: (2, 2, 2),
    cursor: CursorText {
        selected: (3, 3, 3),
        not_selected: (4, 4, 4),
    },
    anchor: AnchorText {
        selected: (5, 5, 5),
        not_selected: (6, 6, 6),
        visited: (7, 7, 7),
    },
};
pub(super) const RED: Rgb = (255, 0, 0);

pub(super) type Field = fn(&mut AnchorMarkerOverride) -> &mut MarkerOverride;

/// 状態の接頭辞と、その状態の欄。
pub(super) const STATES: [(&str, Field); 3] = [
    ("anchor", |a| &mut a.selected),
    ("anchornotselect", |a| &mut a.not_selected),
    ("anchorvisited", |a| &mut a.visited),
];

/// キーの残り・値・入る値。
fn items() -> [(&'static str, &'static str, MarkerOverride); 6] {
    let none = MarkerOverride::default();
    let brush = MarkerOverride {
        brush: Some(RED),
        ..none
    };
    [
        (
            "style",
            "square",
            MarkerOverride {
                shape: Some(MarkerShape::Square),
                ..none
            },
        ),
        ("color", "red", brush),
        ("brushcolor", "red", brush),
        (
            "fontcolor",
            "red",
            MarkerOverride {
                font: Some(RED),
                ..none
            },
        ),
        (
            "pencolor",
            "red",
            MarkerOverride {
                pen: Some(RED),
                ..none
            },
        ),
        (
            "method",
            "black",
            MarkerOverride {
                method: Some(MarkerMethod::Black),
                ..none
            },
        ),
    ]
}

/// 19 個のキー（`anchor.font.color` を含む）と、それだけを入れた結果。
fn all_keys() -> Vec<(String, &'static str, MarkerOverrides)> {
    let mut rows = Vec::new();
    for (prefix, field) in STATES {
        for (suffix, value, item) in items() {
            let mut expected = MarkerOverrides::default();
            *field(&mut expected.anchor) = item;
            rows.push((format!("{prefix}{suffix}"), value, expected));
        }
    }
    let mut font = MarkerOverrides::default();
    font.anchor.font = Some(RED);
    rows.push(("anchor.font.color".to_string(), "red", font));
    assert_eq!(rows.len(), 19);
    rows
}

#[test]
fn each_key_writes_only_its_item_and_default_erases_it() {
    for (key, value, expected) in all_keys() {
        let mut over = MarkerOverrides::default();
        let result = over.apply(&key, &[value], &WORDS);
        assert_eq!(result, Some(Ok(MarkerSet::Done)), "{key}");
        assert_eq!(over, expected, "{key}");

        let result = over.apply(&key, &["default"], &WORDS);
        assert_eq!(result, Some(Ok(MarkerSet::Done)), "{key}");
        assert_eq!(over, MarkerOverrides::default(), "{key}");
    }
}

#[test]
fn the_later_of_the_color_aliases_wins() {
    for (prefix, field) in STATES {
        for (first, later) in [("color", "brushcolor"), ("brushcolor", "color")] {
            let mut over = MarkerOverrides::default();
            over.apply(&format!("{prefix}{first}"), &["red"], &WORDS);
            over.apply(&format!("{prefix}{later}"), &["0", "0", "255"], &WORDS);
            assert_eq!(field(&mut over.anchor).brush, Some((0, 0, 255)), "{prefix}");
        }
    }
}

#[test]
fn a_bad_value_keeps_the_item_and_gives_the_same_reason_as_cursor() {
    let mut set = MarkerOverrides::default();
    for (key, value, _) in all_keys() {
        set.apply(&key, &[value], &WORDS);
    }

    let bad: [&[&str]; 4] = [&[], &["1", "2"], &["nosuchword"], &["default", "default"]];
    for (key, _, _) in all_keys() {
        let cursor_key = match key.as_str() {
            "anchor.font.color" => "cursorfontcolor".to_string(),
            _ => key
                .replacen("anchorvisited", "cursor", 1)
                .replacen("anchor", "cursor", 1),
        };
        for values in bad {
            let mut over = set;
            let result = over.apply(&key, values, &WORDS);
            let expected = ChoiceMarkerOverride::default().apply(&cursor_key, values, &WORDS);
            assert!(matches!(result, Some(Err(_))), "{key} {values:?}");
            assert_eq!(result, expected, "{key} {values:?}");
            assert_eq!(over, set, "{key} {values:?}");
        }
    }
}

#[test]
fn reasons_and_words_follow_the_item() {
    let mut over = MarkerOverrides::default();
    let mut apply = |key: &str, values: &[&str]| over.apply(key, values, &WORDS);
    let err = |reason| Some(Err(reason));
    assert_eq!(apply("anchorstyle", &["box"]), err(REASON_UNKNOWN_SHAPE));
    assert_eq!(apply("anchormethod", &["x"]), err(REASON_UNKNOWN_METHOD));
    assert_eq!(apply("anchorstyle", &[]), err(REASON_VALUE_COUNT));
    for word in ["default.plain", "default.cursor", "default.cursornotselect"] {
        for key in ["anchorbrushcolor", "anchorvisitedpencolor"] {
            assert_eq!(apply(key, &[word]), err(REASON_TEXT_COLOR_WORD), "{key}");
        }
        assert_eq!(
            apply("anchor.font.color", &[word]),
            Some(Ok(MarkerSet::Done))
        );
    }
    assert_eq!(
        apply("anchorvisitedmethod", &["xorpen"]),
        Some(Ok(MarkerSet::MethodFallback))
    );
    assert_eq!(over.anchor.font, Some((4, 4, 4)));
}

#[test]
fn other_keys_are_not_taken() {
    for key in [
        "anchor",
        "anchorfoo",
        "anchornotselect",
        "anchorvisited",
        "anchorshadowcolor",
        "anchorshadowstyle",
        "anchor.font",
        "anchor.font.color.r",
        "anchor.font.shadowcolor",
        "cursor",
        "color",
        "bold",
    ] {
        let mut over = MarkerOverrides::default();
        assert_eq!(over.apply(key, &["red"], &WORDS), None, "{key}");
        assert_eq!(over, MarkerOverrides::default(), "{key}");
    }
}

#[test]
fn cursor_keys_fill_only_the_choice_side() {
    let mut over = MarkerOverrides::default();
    let mut choice = ChoiceMarkerOverride::default();
    for key in ["cursorfontcolor", "cursornotselectbrushcolor"] {
        let result = over.apply(key, &["red"], &WORDS);
        assert_eq!(result, choice.apply(key, &["red"], &WORDS), "{key}");
    }
    assert_eq!(over.choice, choice);
    assert_eq!(over.anchor, AnchorMarkerOverride::default());
}
