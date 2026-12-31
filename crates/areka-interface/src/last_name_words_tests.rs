use super::LastNameWords;

#[test]
fn flat_lists_only_the_words_that_have_a_value() {
    assert!(LastNameWords::default().flat().is_empty());
    let words = LastNameWords {
        ghost: Some("g".into()),
        object: Some("o".into()),
    };
    assert_eq!(
        words.flat(),
        [
            ("lastghostname".to_string(), "g".to_string()),
            ("lastobjectname".to_string(), "o".to_string()),
        ]
    );
    let words = LastNameWords {
        ghost: None,
        ..words
    };
    assert_eq!(
        words.flat(),
        [("lastobjectname".to_string(), "o".to_string())]
    );
}
