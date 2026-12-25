use super::*;
use crate::api::{
    EditSerial, SettingControl, SettingId, SettingsBanner, SettingsItem, SettingsPageId,
    SettingsSection, SettingsSubject,
};

#[test]
fn compact_sizes_hold_only_the_five_keyed_values() {
    let entries: Vec<&str> = COMPACT_SIZES
        .lines()
        .map(str::trim)
        .filter(|line| line.contains("x:Key"))
        .collect();
    assert_eq!(
        entries,
        [
            r#"<x:Double x:Key="ComboBoxMinHeight">24</x:Double>"#,
            r#"<Thickness x:Key="ComboBoxPadding">8,1,0,3</Thickness>"#,
            r#"<x:Double x:Key="TextControlThemeMinHeight">24</x:Double>"#,
            r#"<Thickness x:Key="TextControlThemePadding">8,2,6,1</Thickness>"#,
            r#"<x:Double x:Key="NavigationViewItemOnLeftMinHeight">32</x:Double>"#,
        ]
    );
    // The dictionary applies to every WinUI3 window, so an implicit style would leak into all of them.
    assert_eq!(COMPACT_SIZES.lines().count(), entries.len() + 2);
    for banned in ["<Style", "TargetType", "Source"] {
        assert!(!COMPACT_SIZES.contains(banned), "{banned}");
    }
}

fn section(notes: usize, items: usize) -> SettingsSection {
    SettingsSection {
        heading: "見出し".to_string(),
        notes: vec!["注".to_string(); notes],
        items: (0..items)
            .map(|id| SettingsItem {
                id: SettingId(id as u32),
                label: "項目".to_string(),
                control: SettingControl::Integer {
                    value: 1,
                    unit: "日".to_string(),
                },
                enabled: true,
                notes: Vec::new(),
                hint: Some("1〜365 日".to_string()),
                acked: EditSerial(0),
            })
            .collect(),
    }
}

fn page(label: &str, subject: bool, sections: Vec<SettingsSection>) -> SettingsPage {
    SettingsPage {
        id: SettingsPageId(0),
        label: label.to_string(),
        subject: subject.then(|| SettingsSubject {
            label: "表示中のゴースト".to_string(),
            options: vec!["えも？？".to_string()],
            selected: 0,
            key: 1,
            acked: EditSerial(0),
        }),
        sections,
    }
}

fn window(pages: Vec<SettingsPage>) -> SettingsWindowDescription {
    SettingsWindowDescription {
        title: "設定".to_string(),
        pages,
        banner: None,
    }
}

fn banner() -> Option<SettingsBanner> {
    Some(SettingsBanner {
        title: "読み取りだけ".to_string(),
        message: "値は変えられません。".to_string(),
    })
}

fn two_pages() -> SettingsWindowDescription {
    window(vec![
        page("このゴースト", true, vec![section(0, 2)]),
        page("詳しい設定", false, vec![section(1, 3), section(1, 1)]),
    ])
}

#[test]
fn the_window_opens_as_large_as_its_longest_page() {
    let mut description = two_pages();
    assert_eq!(settings_client_size(&description, 1.0), (638.0, 288.0));

    description.banner = banner();
    description.pages[1].sections[0].items[0]
        .notes
        .push("環境変数の値".to_string());
    assert_eq!(settings_client_size(&description, 1.0), (638.0, 359.0));
}

#[test]
fn seven_pages_of_the_settings_map_fit_without_scrolling() {
    let description = window(vec![
        page(
            "このゴースト",
            true,
            vec![section(0, 2), section(0, 3), section(0, 2)],
        ),
        page("見た目", false, vec![section(0, 2), section(0, 2)]),
        page("会話", false, vec![section(0, 4), section(0, 4)]),
        page(
            "起動と常駐",
            false,
            vec![section(0, 2), section(0, 1), section(0, 2)],
        ),
        page("更新", false, vec![section(0, 2), section(0, 1)]),
        page(
            "通信とプライバシー",
            false,
            vec![section(0, 1), section(0, 1)],
        ),
        page("詳しい設定", false, vec![section(1, 3), section(1, 1)]),
    ]);
    let rows: usize = description
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .map(|section| section.items.len())
        .sum();
    assert_eq!(rows, 33);
    assert_eq!(settings_client_size(&description, 1.0), (682.0, 424.0));
}

#[test]
fn the_window_height_stays_between_its_limits() {
    let height = |description: &SettingsWindowDescription| settings_client_size(description, 1.0).1;

    assert_eq!(height(&window(vec![page("空", false, Vec::new())])), 240.0);

    let mut long = window(vec![page("長い", false, vec![section(0, 40)])]);
    assert_eq!(height(&long), 480.0);
    long.banner = banner();
    assert_eq!(height(&long), 531.0);

    let many = window(vec![page("短い", false, vec![section(0, 1)]); 8]);
    assert_eq!(height(&many), 32.0 + (36.0 * 8.0 + 13.0) + 2.0);
}

#[test]
fn the_pane_is_as_wide_as_the_longest_page_name() {
    for (characters, width) in [(6, 128.0), (9, 172.0), (1, 120.0), (20, 240.0)] {
        let pages = [
            page("あ", false, Vec::new()),
            page(&"あ".repeat(characters), false, Vec::new()),
        ];
        assert_eq!(pane_width(&pages), width, "{characters}");
    }
}

#[test]
fn a_larger_text_size_widens_the_window_but_keeps_its_height() {
    assert_eq!(text_width_scale(1.0), 1.0);
    let scale = text_width_scale(2.25);
    assert!((scale - 1.967).abs() < 0.001, "{scale}");

    let (width, height) = settings_client_size(&two_pages(), scale);
    assert!((width - 1255.0).abs() < 1.0, "{width}");
    assert_eq!(height, 288.0);
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn a_window_no_larger_than_the_work_area_is_left_alone() {
    let work = rect(0, 0, 1000, 700);
    for window in [
        rect(100, 100, 738, 386),
        rect(0, 0, 1000, 700),
        rect(-50, 600, 588, 886),
    ] {
        assert_eq!(fit_to_work_area(window, work), None, "{window:?}");
    }
}

#[test]
fn a_window_larger_than_the_work_area_is_moved_inside_it() {
    let work = rect(0, 0, 1000, 700);
    let left_of_primary = rect(-1707, -200, -707, 500);
    for (window, work, fitted) in [
        (rect(100, 50, 1300, 350), work, rect(0, 50, 1000, 350)),
        (rect(100, 600, 1300, 900), work, rect(0, 400, 1000, 700)),
        (rect(100, 50, 400, 850), work, rect(100, 0, 400, 700)),
        (rect(-30, 50, 270, 850), work, rect(0, 0, 300, 700)),
        (rect(100, 50, 1300, 850), work, work),
        (
            rect(-1000, -100, -700, 800),
            left_of_primary,
            rect(-1007, -200, -707, 500),
        ),
        (rect(-1800, -300, 0, 600), left_of_primary, left_of_primary),
    ] {
        assert_eq!(fit_to_work_area(window, work), Some(fitted), "{window:?}");
    }
}

#[test]
fn the_minimum_size_never_exceeds_the_opened_window() {
    assert_eq!(minimum_size(MIN_CLIENT, (1276, 572), 192), (480.0, 240.0));
    assert_eq!(minimum_size(MIN_CLIENT, (600, 300), 144), (400.0, 200.0));
    assert_eq!(
        minimum_size((960.0, 240.0), (1500, 300), 96),
        (960.0, 240.0)
    );
    assert_eq!(minimum_size((960.0, 240.0), (700, 300), 96), (700.0, 240.0));
}

#[test]
fn the_text_window_minimum_follows_its_own_base() {
    assert_eq!(
        minimum_size(MIN_TEXT_CLIENT, (1440, 1280), 192),
        (480.0, 320.0)
    );
    assert_eq!(
        minimum_size(MIN_TEXT_CLIENT, (600, 390), 144),
        (400.0, 260.0)
    );
}

#[test]
fn the_text_window_sizes() {
    assert_eq!(TEXT_CLIENT, (720.0, 640.0));
    assert_eq!(MIN_TEXT_CLIENT, (480.0, 320.0));
}

#[test]
fn the_minimum_track_adds_the_frame_at_each_scale() {
    for (dpi, border, text, settings) in [
        (96, 8, (496, 328), (496, 248)),
        (144, 11, (742, 491), (742, 371)),
        (192, 13, (986, 653), (986, 493)),
    ] {
        let track = |base| minimum_track(base, dpi, border, (3840, 2112));
        assert_eq!(track(MIN_TEXT_CLIENT), text, "{dpi}");
        assert_eq!(track(MIN_CLIENT), settings, "{dpi}");
    }
}

#[test]
fn the_minimum_track_stops_at_the_work_area() {
    let track = |work| minimum_track((944.0, 240.0), 288, 20, work);
    assert_eq!(track((2560, 1400)), (2560, 740));
    assert_eq!(track((3000, 700)), (2872, 700));
    assert_eq!(track((2560, 700)), (2560, 700));
}

#[test]
fn the_text_window_fits_a_small_work_area() {
    // 720×640 at 125%, with a frame of 9 pixels on the left, right and bottom.
    assert_eq!(
        fit_to_work_area(rect(100, 100, 1018, 909), rect(0, 0, 1366, 768)),
        Some(rect(100, 0, 1018, 768))
    );
}
