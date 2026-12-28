use super::*;

fn refs(app: Option<&str>, texts: &[&str]) -> Vec<String> {
    references(&Content {
        family: None,
        app: app.map(str::to_owned),
        texts: texts.iter().map(|t| t.to_string()).collect(),
    })
}

#[test]
fn event_name() {
    assert_eq!(EVENT_ID, "OnOSNotification");
}

#[test]
fn backslash_and_percent_are_escaped() {
    assert_eq!(
        refs(Some(r"a\b"), &["100%", r"\h\s[0]%username", r"\%"]),
        [r"a\\b", r"100\%", "\\\\h\\\\s[0]\\%username\u{1}\\\\\\%"],
    );
}

#[test]
fn line_breaks_tabs_and_byte_1_become_one_space_each() {
    assert_eq!(
        refs(
            Some("a\r\nb"),
            &["c\rd\ne\tf\u{1}g", "h\r\n\r\ni", "j\n\rk"],
        ),
        ["a b", "c d e f g", "h  i\u{1}j  k"],
    );
}

#[test]
fn missing_values_keep_their_positions() {
    assert_eq!(refs(Some("app"), &[]), ["app", "", ""]);
    assert_eq!(refs(Some("app"), &["title"]), ["app", "title", ""]);
    assert_eq!(
        refs(None, &["title", "one", "two"]),
        ["", "title", "one\u{1}two"]
    );
    assert_eq!(refs(None, &[]), ["", "", ""]);
}
