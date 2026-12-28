use super::*;

#[test]
fn backslash_n_cr_and_crlf_become_line_breaks() {
    assert_eq!(display_text(r"a\nb"), "a\nb");
    assert_eq!(display_text("a\r\nb"), "a\nb");
    assert_eq!(display_text("a\rb"), "a\nb");
    assert_eq!(display_text("a\nb"), "a\nb");
    assert_eq!(display_text("a\r\r\n\\n"), "a\n\n\n");
}

#[test]
fn other_backslash_and_percent_notations_stay_as_written() {
    let raw = r"\w9 %username \\ \N \h\s[0] 100% \";
    assert_eq!(display_text(raw), raw);
}

#[test]
fn cursor_box_is_centred_on_a_point_at_negative_coordinates() {
    assert_eq!(
        cursor_box((-1500, -20), 32),
        TooltipRect {
            left: -1532,
            top: -52,
            right: -1468,
            bottom: 12,
        }
    );
}
