use super::*;
use crate::api::{
    Block, BlockBody, BlockImage, CellAlign, CopyButton, TabBody, TextRun, TextTab, TextWindowId,
};

fn description(body: &str) -> TextWindowDescription {
    TextWindowDescription {
        title: "題".to_string(),
        tabs: vec![
            TextTab {
                heading: "一".to_string(),
                body: TabBody::Plain("上".to_string()),
                status: None,
                copy: Some(CopyButton {
                    label: "写す".to_string(),
                    text: "areka 0.0.0 (x64)".to_string(),
                    done: "写せた".to_string(),
                    failed: "写せなかった".to_string(),
                }),
            },
            TextTab {
                heading: "二".to_string(),
                body: TabBody::Plain(body.to_string()),
                status: None,
                copy: None,
            },
        ],
    }
}

#[test]
fn only_escape_closes_the_window() {
    assert!(closes_on(VirtualKey::ESCAPE));
    for key in [
        VirtualKey::ENTER,
        VirtualKey::TAB,
        VirtualKey::BACK,
        VirtualKey(0x20),
        VirtualKey(0x26),
        VirtualKey(0x28),
        VirtualKey(0x43),
    ] {
        assert!(!closes_on(key), "{key:?}");
    }
}

#[test]
fn an_open_window_is_raised_otherwise_requested() {
    assert_eq!(show_log(true), ShowLog::Raised);
    assert_eq!(show_log(false), ShowLog::Requested);
}

#[test]
fn the_description_is_replaced_when_absent_or_different() {
    let current = description("本文");
    assert!(replaces(None, &current));
    assert!(replaces(Some(&current), &description("別の本文")));
    assert!(!replaces(Some(&current), &description("本文")));
}

#[test]
fn no_window_is_open_on_a_fresh_thread() {
    assert_eq!(open_hwnd(TextWindowId(0)), None);
    assert!(open_hwnds().is_empty());
}

#[test]
fn closing_one_key_keeps_the_other_keys_handle() {
    let (version, readme) = (TextWindowId(0), TextWindowId(1));
    let (first, second) = (1usize as HWND, 2usize as HWND);
    own(version, first);
    own(readme, second);
    assert_eq!(open_hwnds(), vec![first, second]);
    forget(version, Some(first));
    assert_eq!(open_hwnd(version), None);
    assert_eq!(open_hwnd(readme), Some(second));
    assert_eq!(open_hwnds(), vec![second]);
}

#[test]
fn a_window_does_not_clear_a_newer_handle_under_its_key() {
    let readme = TextWindowId(1);
    let (old, newer) = (1usize as HWND, 2usize as HWND);
    own(readme, newer);
    forget(readme, Some(old));
    forget(TextWindowId(0), Some(newer));
    assert_eq!(open_hwnd(readme), Some(newer));
}

#[test]
fn the_selected_tab_is_kept_while_within_the_new_tabs() {
    assert_eq!(selected_after(Some(1), 2), Some(1));
    assert_eq!(selected_after(Some(0), 1), Some(0));
    assert_eq!(selected_after(Some(2), 2), Some(0));
    assert_eq!(selected_after(Some(1), 1), Some(0));
    assert_eq!(selected_after(None, 3), Some(0));
}

#[test]
fn a_description_without_tabs_is_not_shown() {
    assert!(showable(&description("本文")));
    let empty = TextWindowDescription {
        title: "題".to_string(),
        tabs: Vec::new(),
    };
    assert!(!showable(&empty));
}

#[test]
fn a_window_clears_only_its_own_handle() {
    let own = Some(1usize as HWND);
    let newer = Some(2usize as HWND);
    assert!(clears(own, own));
    assert!(!clears(newer, own));
    assert!(!clears(None, own));
    assert!(!clears(newer, None));
    assert!(!clears(None, None));
}

#[test]
fn the_copy_status_follows_the_copy_result() {
    let copy = description("本文").tabs[0].copy.clone().unwrap();
    assert_eq!(copy_status(CopyState::Idle, &copy), "");
    assert_eq!(copy_status(CopyState::Done, &copy), "写せた");
    assert_eq!(copy_status(CopyState::Failed, &copy), "写せなかった");
}

#[test]
fn the_window_opens_at_720_by_640_dip() {
    assert_eq!((CLIENT_WIDTH, CLIENT_HEIGHT), (720.0, 640.0));
}

fn block(body: BlockBody) -> Block {
    Block {
        depth: 0,
        quoted: false,
        heading: 0,
        marker: String::new(),
        body,
    }
}

fn run(text: &str) -> TextRun {
    TextRun {
        text: text.to_string(),
        bold: false,
        italic: false,
    }
}

#[test]
fn a_block_tab_shows_only_its_text_as_one_text() {
    let cell = |text: &str| vec![block(BlockBody::Text(vec![run(text)]))];
    let body = TabBody::Blocks(vec![
        block(BlockBody::Text(vec![run("見"), run("出し")])),
        block(BlockBody::Rule),
        block(BlockBody::Image(BlockImage {
            bytes: Vec::new().into(),
            width: 1,
            name: "絵".to_string(),
            fallback: "代わり".to_string(),
            source: "a.png".to_string(),
        })),
        block(BlockBody::Code("code".to_string())),
        block(BlockBody::Table {
            aligns: vec![CellAlign::Left; 2],
            rows: vec![vec![cell("左"), cell("右")]],
        }),
        block(BlockBody::Link {
            text: "配布元".to_string(),
            url: "https://example.com/".to_string(),
        }),
    ]);
    assert_eq!(shown_text(&body), "見出し\ncode\n左\n右\n配布元");
}

#[test]
fn a_plain_tab_shows_its_text_as_is() {
    assert_eq!(shown_text(&TabBody::Plain("a\n\nb".to_string())), "a\n\nb");
}

fn with_status(statuses: [Option<&str>; 2]) -> TextWindowDescription {
    let mut window = description("本文");
    for (tab, status) in window.tabs.iter_mut().zip(statuses) {
        tab.status = status.map(str::to_string);
    }
    window
}

fn footer_shown(window: &TextWindowDescription, selected: Option<usize>) -> Option<String> {
    footer(&window.tabs, selected, 4, |_| {}).map(|view| format!("{view:?}"))
}

#[test]
fn the_zoom_steps_are_fixed_and_a_new_window_starts_at_100_percent() {
    assert_eq!(ZOOMS, [50, 75, 100, 125, 150, 200, 300, 400]);
    let window = TextWindow::new(TextWindowId(0), Instant::now());
    assert_eq!(ZOOMS[window.zoom], 100);
}

#[test]
fn the_zoom_survives_a_new_description() {
    let mut window = TextWindow::new(TextWindowId(0), Instant::now());
    window.zoom = 6;
    window.selected = Some(1);
    let mut shorter = with_status([Some("readme.txt"), None]);
    shorter.tabs.truncate(1);
    window.description_changed(&shorter);
    assert_eq!((window.zoom, window.selected), (6, Some(0)));
}

#[test]
fn the_footer_shows_the_zoom_list_and_the_selected_tabs_status() {
    let window = with_status([Some("README.md  UTF-8"), Some("readme.txt  Shift_JIS")]);
    let first = footer_shown(&window, Some(0)).expect("footer");
    for percent in ZOOMS {
        assert!(
            first.contains(&format!("\"{percent}%\"")),
            "{percent}: {first}"
        );
    }
    assert!(first.contains("\"拡大率\""), "{first}");
    assert!(first.contains("SelectionIndex(Some(4))"), "{first}");
    assert!(first.contains("README.md  UTF-8"), "{first}");
    assert!(!first.contains("Shift_JIS"), "{first}");
    let second = footer_shown(&window, Some(1)).expect("footer");
    assert!(second.contains("readme.txt  Shift_JIS"), "{second}");
    assert!(!second.contains("README.md"), "{second}");
}

#[test]
fn the_footer_is_absent_without_a_status_on_the_selected_tab() {
    let window = with_status([Some("readme.txt"), None]);
    assert!(footer_shown(&window, Some(0)).is_some());
    assert_eq!(footer_shown(&window, Some(1)), None);
    assert_eq!(footer_shown(&window, None), None);
    assert_eq!(footer_shown(&description("本文"), Some(0)), None);
}

#[test]
fn the_zoom_scales_the_text_only_where_it_can_be_chosen() {
    let window = with_status([Some("readme.txt"), None]);
    let size = |tab: usize, zoom| format!("{:?}", text_view(&window.tabs[tab], zoom));
    for (zoom, points) in [(0, "F64(7.0)"), (2, "F64(14.0)"), (7, "F64(56.0)")] {
        let zoomed = size(0, zoom);
        assert!(zoomed.contains(points), "{zoomed}");
        assert!(!size(1, zoom).contains("FontSize"));
    }
}
