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
fn a_doubled_backslash_before_n_becomes_a_backslash_and_a_line_break() {
    assert_eq!(display_text(r"a\\nb"), "a\\\nb");
}

#[test]
fn an_unreadable_cursor_size_falls_back_to_the_standard_size_at_the_dpi() {
    assert_eq!(extent_or_standard(48, 144), 48);
    assert_eq!(extent_or_standard(0, 96), 32);
    assert_eq!(extent_or_standard(0, 144), 48);
}

#[test]
fn a_cursor_enlarged_in_the_settings_takes_its_size_at_the_dpi() {
    assert_eq!(size_with_setting(64, Some(64), 192), 128);
    assert_eq!(size_with_setting(48, Some(64), 144), 96);
    assert_eq!(size_with_setting(32, Some(33), 120), 42);
    assert_eq!(size_with_setting(32, Some(256), 96), 256);
}

#[test]
fn a_standard_missing_or_impossible_cursor_setting_keeps_the_size() {
    for base in [None, Some(0), Some(31), Some(32), Some(257), Some(u32::MAX)] {
        assert_eq!(size_with_setting(32, base, 120), 32, "{base:?}");
    }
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

#[test]
fn cursor_box_stops_at_the_ends_of_the_coordinates() {
    assert_eq!(
        cursor_box((i32::MIN, i32::MAX), 32),
        TooltipRect {
            left: i32::MIN,
            top: i32::MAX - 32,
            right: i32::MIN + 32,
            bottom: i32::MAX,
        }
    );
}
