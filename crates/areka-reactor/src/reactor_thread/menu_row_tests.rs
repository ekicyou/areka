use super::*;

#[test]
fn an_access_key_becomes_a_one_letter_string() {
    assert_eq!(access_key_text(Some('F')).as_deref(), Some("F"));
    assert_eq!(access_key_text(Some('設')).as_deref(), Some("設"));
}

#[test]
fn no_access_key_sets_nothing() {
    assert_eq!(access_key_text(None), None);
}
