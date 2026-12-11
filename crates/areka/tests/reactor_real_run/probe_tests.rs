//! 測りの読みと答えの決めの純粋な関数の試験（子を起こさない・常時のテストで走る）。

use super::*;

const REG_DARK: &str = "\r
HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\r
    AppsUseLightTheme    REG_DWORD    0x0\r
\r
";

#[test]
fn reg_output_reads_the_apps_theme_value() {
    assert_eq!(parse_apps_light(REG_DARK), Some(0));
    assert_eq!(
        parse_apps_light("    AppsUseLightTheme    REG_DWORD    0x1"),
        Some(1)
    );
    assert_eq!(
        parse_apps_light("ERROR: The system was unable to find the specified registry key"),
        None
    );
    assert_eq!(
        parse_apps_light("    SystemUsesLightTheme    REG_DWORD    0x1"),
        None
    );
}

#[test]
fn luma_black_reads_only_the_middle_half() {
    let mut img = image::RgbImage::from_pixel(8, 8, image::Rgb([255, 255, 255]));
    for y in 2..6 {
        for x in 2..6 {
            img.put_pixel(x, y, image::Rgb([0, 0, 0]));
        }
    }
    assert_eq!(luma_black(&img), (0.0, 1.0), "縁の白は数えない");
    let grey = image::RgbImage::from_pixel(4, 4, image::Rgb([44, 44, 44]));
    let (luma, black) = luma_black(&grey);
    assert!((luma - 44.0).abs() < 0.01, "{luma}");
    assert_eq!(black, 0.0, "暗いテーマの地は黒と数えない");
    assert_eq!(luma_black(&image::RgbImage::new(0, 0)), (0.0, 0.0));
}

#[test]
fn inside_needs_every_edge_within_the_work_area() {
    let work = [0, 0, 1920, 1040];
    assert!(inside([100, 100, 300, 400], work));
    assert!(inside(work, work));
    assert!(!inside([1800, 900, 1930, 1000], work));
    assert!(!inside([100, 900, 300, 1041], work));
    assert!(!inside([-1, 100, 300, 400], work));
}

#[test]
fn logical_size_and_scale_match_within_a_tenth() {
    assert_eq!(logical([0, 0, 400, 300], 192), (200, 150));
    assert_eq!(logical([0, 0, 200, 150], 96), (200, 150));
    assert_eq!(logical([0, 0, 200, 150], 0), (19200, 14400));
    assert!(same_scale((200, 150), (210, 140)));
    assert!(!same_scale((200, 150), (400, 300)));
    assert!(!same_scale((200, 150), (200, 100)));
}

#[test]
fn menus_above_needs_every_menu_before_every_other_window() {
    let order = [10, 20, 30, 40];
    assert_eq!(menus_above(&order, &[10, 20], &[30, 40]), Some(true));
    assert_eq!(menus_above(&order, &[10, 30], &[20, 40]), Some(false));
    assert_eq!(menus_above(&order, &[40], &[10]), Some(false));
    assert_eq!(menus_above(&order, &[], &[10]), None);
    assert_eq!(menus_above(&order, &[10], &[]), None);
    assert_eq!(menus_above(&order, &[99], &[10]), None, "並びに無い窓");
}

#[test]
fn outcome_word_reads_the_trial_outcome_line() {
    let selected = "INFO areka::reactor::trial: [reactor::trial] item selected \
                    event=\"reactor_trial_outcome\" outcome=\"selected\" id=4";
    assert_eq!(outcome_word(Some(selected)), "selected:4");
    let dismissed = "event=\"reactor_trial_outcome\" outcome=\"dismissed\"";
    assert_eq!(outcome_word(Some(dismissed)), "dismissed");
    assert_eq!(
        outcome_word(Some("event=\"reactor_trial_outcome\"")),
        "unknown"
    );
    assert_eq!(outcome_word(None), "none");
}

#[test]
fn field_text_reads_up_to_the_next_space() {
    let line = "event=\"reactor_part_closed\" ticket=1 outcome=Dismissed \
                foreground_restored=\"restored\" x";
    assert_eq!(
        field_text(line, "foreground_restored"),
        Some("\"restored\"")
    );
    assert_eq!(field_text(line, "missing"), None);
}

#[test]
fn verdict_names_the_two_answers() {
    assert_eq!(verdict(true), "met");
    assert_eq!(verdict(false), "not_met");
}

#[test]
fn submenu_bands_group_runs_of_the_same_submenu_window() {
    let a = [300, 100, 500, 200];
    let b = [300, 80, 500, 120];
    assert!(submenu_bands(&[(10, None), (20, None)]).is_empty());
    assert_eq!(
        submenu_bands(&[(10, None), (20, Some(a)), (30, Some(a)), (40, None)]),
        vec![(20, 30, a)]
    );
    assert_eq!(
        submenu_bands(&[(10, Some(b)), (20, Some(a)), (30, Some(a))]),
        vec![(10, 10, b), (20, 30, a)],
        "隣り合っても別の窓は別の帯"
    );
    assert_eq!(
        submenu_bands(&[(10, Some(a)), (20, None), (30, Some(a))]),
        vec![(10, 10, a), (30, 30, a)]
    );
}

#[test]
fn the_empty_heading_answer_needs_exactly_one_band_and_a_look() {
    assert_eq!(heading_stays_shut(0), "unmeasured(no_submenu_by_hover)");
    assert_eq!(heading_stays_shut(1), "met");
    assert_eq!(heading_stays_shut(2), "not_met");
    assert_eq!(heading_answer("met"), "visual", "薄さは写しを見る");
    assert_eq!(heading_answer("not_met"), "not_met");
    assert_eq!(
        heading_answer("unmeasured(no_submenu_by_hover)"),
        "unmeasured(no_submenu_by_hover)"
    );
}

#[test]
fn shade_tells_dark_and_light_menus_from_the_grey_backdrop() {
    assert_eq!(shade(44.0), "dark");
    assert_eq!(shade(160.0), "neither", "背の灰色");
    assert_eq!(shade(245.0), "light");
}

#[test]
fn body_bounds_frame_only_the_pixels_of_the_menu_colour() {
    let mut img = image::RgbImage::from_pixel(10, 8, image::Rgb([160, 160, 160]));
    for y in 2..5 {
        for x in 3..7 {
            img.put_pixel(x, y, image::Rgb([249, 249, 249]));
        }
    }
    img.put_pixel(4, 5, image::Rgb([110, 110, 110]));
    assert_eq!(body_bounds(&img, 249.0), Some([3, 2, 7, 5]), "影と背は外す");
    assert_eq!(body_bounds(&img, 20.0), None);
}

#[test]
fn pixel_and_screen_coordinates_map_both_ways() {
    let region = [1000, 500, 1200, 600];
    assert_eq!(to_screen([0, 0, 200, 100], region, (200, 100)), region);
    assert_eq!(
        to_screen([10, 20, 30, 40], region, (100, 50)),
        [1020, 540, 1060, 580]
    );
    assert_eq!(to_pixels([1100, 550], region, (200, 100)), [100, 50]);
    assert_eq!(
        to_pixels([900, 700], region, (200, 100)),
        [0, 99],
        "外は縁へ寄せる"
    );
}

#[test]
fn patch_median_ignores_sparse_text_pixels() {
    let mut img = image::RgbImage::from_pixel(20, 20, image::Rgb([249, 249, 249]));
    for x in 5..15 {
        img.put_pixel(x, 10, image::Rgb([0, 0, 0]));
    }
    assert!((patch_median(&img, [10, 10]) - 249.0).abs() < 0.01);
    assert!(
        (patch_median(&img, [0, 0]) - 249.0).abs() < 0.01,
        "縁でも読める"
    );
}
