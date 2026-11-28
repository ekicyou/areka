use super::*;

fn sound_key(selector: &str, leaf: &str) -> PropPath {
    PropPath {
        segs: vec![
            PathSeg {
                name: "currentghost".into(),
                selector: None,
            },
            PathSeg {
                name: "sound".into(),
                selector: Some(Selector::ByName(selector.into())),
            },
            PathSeg {
                name: leaf.into(),
                selector: None,
            },
        ],
    }
}

#[test]
fn dot_inside_paren_is_part_of_the_selector() {
    assert_eq!(
        parse_dotted("currentghost.sound(bgm.wav).pause"),
        Ok(sound_key("bgm.wav", "pause"))
    );
}

#[test]
fn url_inside_paren_is_one_selector() {
    assert_eq!(
        parse_dotted("currentghost.sound(https://example.com/a.mp3).playing"),
        Ok(sound_key("https://example.com/a.mp3", "playing"))
    );
}

#[test]
fn selector_with_dot_is_ascii_folded_and_round_trips() {
    let p = parse_dotted("CurrentGhost.Sound(BGM.Wav).Pause").unwrap();
    assert_eq!(p, sound_key("bgm.wav", "pause"));
    assert_eq!(p.to_canonical_string(), "currentghost.sound(bgm.wav).pause");
}

#[test]
fn unclosed_paren_with_dot_inside_is_an_error() {
    assert_eq!(
        parse_dotted("currentghost.sound(bgm.wav"),
        Err(KeyParseError::UnclosedParen { at: 1 })
    );
}

#[test]
fn text_after_paren_with_dot_inside_is_an_error() {
    assert_eq!(
        parse_dotted("currentghost.sound(bgm.wav)x.pause"),
        Err(KeyParseError::TextAfterParen { at: 1 })
    );
}

#[test]
fn nested_paren_with_dot_stays_in_one_selector() {
    assert_eq!(
        parse_dotted("currentghost.sound(bgm (1).wav).pause"),
        Ok(sound_key("bgm (1).wav", "pause"))
    );
}
