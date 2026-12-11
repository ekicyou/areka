//! 切り替えの答えの決めの試験（子を起こさない・常時のテストで走る）。

use super::*;

#[test]
fn the_switch_is_met_by_a_dark_menu_and_broken_by_a_light_one() {
    assert_eq!(switch_answer(&["neither", "dark"]), "met");
    assert_eq!(switch_answer(&["dark", "light"]), "not_met");
    assert_eq!(switch_answer(&["neither"]), "unmeasured(menu_not_caught)");
    assert_eq!(switch_answer(&[]), "unmeasured(menu_not_caught)");
}

#[test]
fn the_first_open_and_the_whole_point_read_the_shades() {
    assert_eq!(first_open_answer("dark"), "met");
    assert_eq!(first_open_answer("light"), "not_met");
    assert_eq!(first_open_answer("neither"), "unmeasured(neither)");
    assert_eq!(overall(["met", "met"]), "met");
    assert_eq!(overall(["met", "not_met"]), "not_met");
    assert_eq!(
        overall(["met", "unmeasured(menu_not_caught)"]),
        "unmeasured(partial)"
    );
}

#[test]
fn only_a_readable_key_without_the_value_counts_as_absent() {
    let key = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\r\n";
    let with_value = format!("{key}    AppsUseLightTheme    REG_DWORD    0x1\r\n");
    let without_value = format!("{key}    SystemUsesLightTheme    REG_DWORD    0x0\r\n");
    let unparsable = format!("{key}    AppsUseLightTheme    REG_SZ    dark\r\n");
    assert_eq!(original_from(true, &with_value), Some(Original::Value(1)));
    assert_eq!(original_from(true, &without_value), Some(Original::Absent));
    assert_eq!(original_from(true, &unparsable), None);
    assert_eq!(original_from(false, &without_value), None);
    assert_eq!(original_from(true, ""), None);
}
