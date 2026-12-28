use std::ptr::null_mut;

use log_capture_kit::capture;

use super::*;
use crate::api::{Block, BlockBody, CopyButton, TabBody, TextRun, TextTab, TextWindowId};
use crate::bindings::RECT;
use crate::reactor_thread::window::tests::Hidden;
use crate::reactor_thread::window::{ask_text_window, releases_text_window};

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
fn a_window_that_cannot_be_read_is_recorded_and_gets_the_standard_minimum() {
    let (minimum, events) = capture(|| fit_open_window(TextWindowId(1), null_mut()));
    assert_eq!(minimum, (480.0, 320.0));
    assert_eq!(events.len(), 1, "{events:?}");
    let failed = &events[0];
    assert_eq!(failed.level, tracing::Level::WARN);
    assert_eq!(
        failed.field_str("event"),
        Some("reactor_text_window_failed")
    );
    assert_eq!(failed.field_str("step"), Some("fit"));
    assert_eq!(failed.field("window"), Some("1"));
    assert!(failed.field_str("error").is_some(), "{events:?}");
}

fn body_shown(tab: &TextTab, zoom: usize) -> String {
    let drawing = Drawing {
        tab: 0,
        zoom,
        bold: false,
        failed: &FailedImages::new(),
        message: &|_| Callback::new(|()| {}),
    };
    format!("{:?}", body_view(tab, drawing))
}

fn block_tab(text: &str) -> TextTab {
    TextTab {
        heading: "塊".to_string(),
        body: TabBody::Blocks(vec![Block {
            depth: 0,
            quoted: false,
            heading: 1,
            marker: String::new(),
            body: BlockBody::Text(vec![TextRun {
                text: text.to_string(),
                bold: false,
                italic: false,
            }]),
        }]),
        status: Some("README.md".to_string()),
        copy: None,
    }
}

#[test]
fn a_block_tab_is_built_from_its_blocks_at_the_chosen_zoom() {
    let view = body_shown(&block_tab("題名"), 5);
    for part in ["RichTextBlock", "題名", "F64(56.0)"] {
        assert!(view.contains(part), "{part}: {view}");
    }
}

#[test]
fn a_plain_tab_shows_its_text_as_is() {
    let text = "# a\n\n**b**";
    let view = body_shown(&description(text).tabs[1], DEFAULT_ZOOM);
    assert!(view.contains(&format!("{text:?}")), "{view}");
    assert!(!view.contains("RichTextBlock"), "{view}");
}

#[test]
fn the_logged_size_is_the_length_of_the_text() {
    assert_eq!(body_bytes(&TabBody::Plain("字a".to_string())), 4);
    assert_eq!(body_bytes(&block_tab("題名").body), 6);
}

fn with_status(statuses: [Option<&str>; 2]) -> TextWindowDescription {
    let mut window = description("本文");
    for (tab, status) in window.tabs.iter_mut().zip(statuses) {
        tab.status = status.map(str::to_string);
        if status.is_some() {
            tab.copy = None;
        }
    }
    window
}

fn footer_shown(window: &TextWindowDescription, selected: Option<usize>) -> Option<String> {
    footer_in(window, selected, CopyState::Idle)
}

fn footer_in(
    window: &TextWindowDescription,
    selected: Option<usize>,
    copy: CopyState,
) -> Option<String> {
    let message = |_| Callback::new(|()| {});
    footer(&window.tabs, selected, 4, copy, |_| {}, &message)
        .map(|footer| format!("{:?}", View::from(footer)))
}

fn thickness(id: &str, [left, top, right, bottom]: [f64; 4]) -> String {
    format!(
        "id: {id}, value: Thickness(Thickness {{ left: {left:?}, top: {top:?}, \
         right: {right:?}, bottom: {bottom:?} }})"
    )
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
fn the_footer_is_absent_without_a_copy_button_or_a_status_on_the_selected_tab() {
    let window = description("本文");
    assert!(footer_shown(&window, Some(0)).is_some());
    assert_eq!(footer_shown(&window, Some(1)), None);
    assert_eq!(footer_shown(&window, Some(2)), None);
    assert_eq!(footer_shown(&window, None), None);
}

#[test]
fn the_footer_shows_the_copy_button_and_the_copy_result() {
    let window = description("本文");
    for (copy, result) in [
        (CopyState::Idle, "\"\""),
        (CopyState::Done, "\"写せた\""),
        (CopyState::Failed, "\"写せなかった\""),
    ] {
        let shown = footer_in(&window, Some(0), copy).expect("footer");
        for part in ["kind: Button", "\"写す\"", "id: Click"] {
            assert!(shown.contains(part), "{part}: {shown}");
        }
        assert!(
            shown.contains(&format!("id: Text, value: String({result})")),
            "{shown}"
        );
        assert!(!shown.contains("ComboBox"), "{shown}");
    }
}

#[test]
fn the_footer_is_a_low_row_that_grows_with_its_text() {
    let window = with_status([None, Some("README.md  UTF-8")]);
    let copy = footer_shown(&window, Some(0)).expect("footer");
    let zoom = footer_shown(&window, Some(1)).expect("footer");
    for shown in [&copy, &zoom] {
        for part in [
            thickness("BorderThickness", [0.0, 1.0, 0.0, 0.0]),
            thickness("Padding", [16.0, 4.0, 16.0, 4.0]),
            "CardStroke".to_string(),
            "size: Auto, min: None, max: None }, GridLength { size: Star(1.0)".to_string(),
            "id: ColumnSpacing, value: F64(8.0)".to_string(),
            "id: GridColumn, value: I32(1)".to_string(),
            "variant: \"Wrap\"".to_string(),
        ] {
            assert!(shown.contains(&part), "{part}: {shown}");
        }
        assert_eq!(shown.matches("variant: \"Center\"").count(), 2, "{shown}");
        assert!(!shown.contains("id: Height"), "{shown}");
    }
    let minimum = "id: MinHeight, value: F64(24.0)";
    assert_eq!(copy.matches(minimum).count(), 2, "{copy}");
    assert!(
        copy.contains(&thickness("Padding", [11.0, 1.0, 11.0, 3.0])),
        "{copy}"
    );
    assert_eq!(zoom.matches(minimum).count(), 1, "{zoom}");
    for part in [
        "id: MinWidth, value: F64(96.0)",
        "id: MaxWidth, value: F64(224.0)",
    ] {
        assert!(zoom.contains(part), "{part}: {zoom}");
    }
}

#[test]
fn a_tab_holds_only_its_text_inside_the_outer_margin() {
    let drawing = Drawing {
        tab: 0,
        zoom: DEFAULT_ZOOM,
        bold: false,
        failed: &FailedImages::new(),
        message: &|_| Callback::new(|()| {}),
    };
    let tab = &description("本文").tabs[0];
    let shown = format!("{:?}", View::from(tab_content(tab, drawing)));
    assert!(
        shown.contains(&thickness("Padding", [16.0, 12.0, 16.0, 12.0])),
        "{shown}"
    );
    assert!(shown.contains("\"上\""), "{shown}");
    for absent in ["Button", "写す", "StackPanel"] {
        assert!(!shown.contains(absent), "{absent}: {shown}");
    }
}

#[test]
fn the_zoom_scales_the_text_only_where_it_can_be_chosen() {
    let window = with_status([Some("readme.txt"), None]);
    let size = |tab: usize, zoom| body_shown(&window.tabs[tab], zoom);
    for (zoom, points) in [(0, "F64(7.0)"), (2, "F64(14.0)"), (7, "F64(56.0)")] {
        let zoomed = size(0, zoom);
        assert!(zoomed.contains(points), "{zoomed}");
        assert!(!size(1, zoom).contains("FontSize"));
    }
}

#[test]
fn a_failed_image_is_kept_and_logged_once_until_the_content_changes() {
    let mut window = TextWindow::new(TextWindowId(1), Instant::now());
    let ((), events) = capture(|| {
        window.image_failed(0, "a.png".to_string());
        window.image_failed(0, "a.png".to_string());
        window.image_failed(2, "a.png".to_string());
    });
    let kept = |tab: usize| (tab, "a.png".to_string());
    assert_eq!(window.failed, [kept(0), kept(2)].into());
    assert_eq!(events.len(), 2, "{events:?}");
    for event in &events {
        assert_eq!(event.level, tracing::Level::ERROR);
        assert_eq!(
            event.field_str("event"),
            Some("reactor_text_window_image_failed")
        );
        assert_eq!(event.field("window"), Some("1"));
        assert_eq!(event.field_str("source"), Some("a.png"));
    }
    window.description_changed(&description("本文"));
    assert!(window.failed.is_empty());
}

#[test]
fn the_scroll_position_belongs_to_the_window_title() {
    let shown = |title| format!("{:?}", scroller(title, TextBlock::new().text("本文")));
    assert_eq!(shown("甲 の説明書"), shown("甲 の説明書"));
    assert_ne!(shown("甲 の説明書"), shown("乙 の説明書"));
}

#[test]
fn a_press_on_an_empty_part_belongs_to_the_window() {
    let footer = || Border::new().content(TextBlock::new().text("下の端"));
    for footer in [None, Some(footer())] {
        let shown = format!("{:?}", tabs_over_footer(TabView::new(), footer));
        assert!(
            shown.contains(&format!("{:?}", Color::transparent())),
            "{shown}"
        );
    }
}

#[test]
fn a_refused_focus_is_asked_again_a_limited_number_of_times() {
    assert!(asks_again(0));
    assert!(asks_again(FOCUS_TRIES - 2));
    assert!(!asks_again(FOCUS_TRIES - 1));
}

#[test]
fn a_show_waits_unless_an_open_window_takes_it() {
    let readme = TextWindowId(1);
    let window = Hidden::at(RECT {
        left: 0,
        top: 0,
        right: 320,
        bottom: 320,
    });
    assert_eq!(ask_text_window(readme), ShowLog::Requested);
    assert!(!releases_text_window(readme));

    assert_eq!(
        bounds::keep_minimum("text", window.0, MIN_TEXT_CLIENT),
        None
    );
    opened(readme, window.0);
    assert_eq!(ask_text_window(readme), ShowLog::Raised);
    assert!(!releases_text_window(readme), "the window is open");

    // The handle stays recorded until the window's parts are dropped.
    drop(window);
    assert!(open_hwnd(readme).is_some());
    assert!(releases_text_window(readme));
    assert_eq!(ask_text_window(readme), ShowLog::Requested);
    assert!(!releases_text_window(readme));
}

#[test]
fn a_closed_window_that_cannot_reach_the_application_is_only_logged() {
    let ((), events) = capture(|| drop(TextWindow::new(TextWindowId(1), Instant::now())));
    let shown: Vec<_> = events
        .iter()
        .map(|e| (e.level, e.field_str("event"), e.field("window")))
        .collect();
    assert_eq!(
        shown,
        [
            (
                tracing::Level::INFO,
                Some("reactor_text_window_closed"),
                Some("1")
            ),
            (
                tracing::Level::DEBUG,
                Some("reactor_text_window_release_skipped"),
                Some("1")
            ),
        ]
    );
}
