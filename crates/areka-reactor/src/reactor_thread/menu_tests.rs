use std::cell::RefCell;
use std::sync::Arc;

use log_capture_kit::capture;

use super::*;
use crate::api::PictureSource;
use crate::bindings::{ERROR_FILE_NOT_FOUND, ElementTheme};
use crate::reactor_thread::host::theme_from;
use crate::reactor_thread::tooltip;

#[test]
fn a_picked_item_is_selected_once_when_the_menu_closes() {
    let mut verdict = Verdict::default();
    verdict.begin(1);
    verdict.pick(1, ItemId(42));
    assert_eq!(verdict.closed(1), Some(PartEnd::Selected(ItemId(42))));
    assert_eq!(verdict.closed(1), None);
}

#[test]
fn a_menu_closed_without_a_pick_is_dismissed() {
    let mut verdict = Verdict::default();
    verdict.begin(1);
    assert_eq!(verdict.closed(1), Some(PartEnd::Dismissed));
}

#[test]
fn signals_for_another_ticket_leave_the_open_menu_alone() {
    let mut verdict = Verdict::default();
    verdict.begin(2);
    verdict.pick(1, ItemId(9));
    assert_eq!(verdict.closed(1), None);
    assert!(verdict.is_open(2));
    assert_eq!(verdict.closed(2), Some(PartEnd::Dismissed));
}

#[test]
fn a_retired_menu_gets_no_second_outcome_when_it_closes_later() {
    let mut verdict = Verdict::default();
    verdict.begin(1);
    verdict.pick(1, ItemId(3));
    assert_eq!(verdict.retire(), Some(1));
    assert_eq!(verdict.closed(1), None);
    assert_eq!(verdict.retire(), None);
}

#[test]
fn an_abandoned_menu_gets_no_outcome_when_it_closes() {
    let mut verdict = Verdict::default();
    verdict.begin(1);
    assert!(verdict.abandon(1));
    assert!(!verdict.abandon(1));
    assert_eq!(verdict.closed(1), None);
    assert!(!verdict.is_open(1));
}

#[test]
fn the_largest_popup_rectangle_is_taken_as_the_shown_menu() {
    let small = RECT {
        left: 0,
        top: 0,
        right: 10,
        bottom: 10,
    };
    let menu = RECT {
        left: 100,
        top: 200,
        right: 260,
        bottom: 248,
    };
    assert_eq!(largest(&[small, menu]), Some(menu));
    assert_eq!(largest(&[]), None);
}

thread_local! {
    static REPORTED: RefCell<Vec<(Ticket, PartEnd)>> = const { RefCell::new(Vec::new()) };
}

fn record(ticket: Ticket, end: PartEnd) {
    REPORTED.with_borrow_mut(|reported| reported.push((ticket, end)));
}

#[test]
fn a_failed_job_reports_failed_and_logs_one_error() {
    let source = PictureSource {
        resolve: |dir, file| Ok(dir.join(file)),
        decode: |_| Err("refused".to_string()),
    };
    let part = MenuPart::new(record, MenuPictures::new(source, Arc::default()));
    let ((), events) = capture(|| fail(7, "open", "the menu has no items".to_string()));
    assert_eq!(
        REPORTED.take(),
        vec![(
            7,
            PartEnd::Failed {
                detail: "the menu has no items".to_string()
            }
        )]
    );
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].field_str("event"), Some("reactor_job_failed"));
    drop(part);
    fail(8, "open", "after teardown".to_string());
    assert!(REPORTED.take().is_empty());
}

#[test]
fn a_menu_without_entries_is_refused() {
    let menu = MenuDescription {
        entries: vec![],
        bounds: crate::api::PopupBounds::WorkArea,
    };
    assert!(has_no_entries(&menu));
}

#[test]
fn a_menu_of_only_a_separator_is_not_refused() {
    let menu = MenuDescription {
        entries: vec![MenuEntry::Separator],
        bounds: crate::api::PopupBounds::WorkArea,
    };
    assert!(!has_no_entries(&menu));
}

#[test]
fn list_pictures_follow_the_dpi_of_the_monitor() {
    let (side, events) = capture(|| side_for(Some(144), ScreenPoint { x: 0, y: 0 }));
    assert_eq!(side, 24);
    assert!(events.is_empty(), "{events:?}");
}

#[test]
fn an_unknown_dpi_is_recorded_and_gives_the_side_at_100_percent() {
    let (side, events) = capture(|| side_for(None, ScreenPoint { x: -5, y: 7 }));
    assert_eq!(side, 16);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, tracing::Level::WARN);
    assert_eq!(
        events[0].field_str("event"),
        Some("menu_picture_dpi_unknown")
    );
    assert_eq!(
        (events[0].field("x"), events[0].field("y")),
        (Some("-5"), Some("7"))
    );
}

#[test]
fn app_mode_zero_means_dark() {
    assert_eq!(theme_from(0, 0), ElementTheme::Dark);
}

#[test]
fn app_mode_one_means_light() {
    assert_eq!(theme_from(0, 1), ElementTheme::Light);
}

#[test]
fn a_missing_app_mode_keeps_the_default_theme() {
    assert_eq!(theme_from(ERROR_FILE_NOT_FOUND, 0), ElementTheme::Default);
}

#[test]
fn an_unreadable_app_mode_keeps_the_default_theme() {
    assert_eq!(theme_from(5, 0), ElementTheme::Default);
}

#[test]
fn foreground_left_on_a_reactor_window_goes_back_to_the_window_before() {
    assert_eq!(restore_wanted(true, true), Ok(()));
}

#[test]
fn foreground_is_not_restored_when_there_was_no_window_before() {
    assert_eq!(restore_wanted(false, true), Err("no_window_before"));
}

#[test]
fn foreground_moved_to_another_app_is_not_taken_back() {
    assert_eq!(restore_wanted(true, false), Err("not_reactor_window"));
}

fn window(n: usize) -> HWND {
    n as HWND
}

#[test]
fn releasing_without_a_hold_restores_nothing() {
    let mut held = ForegroundHold::default();
    assert_eq!(held.release(), None);
}

#[test]
fn a_reactor_window_in_front_keeps_the_earlier_hold() {
    let mut held = ForegroundHold::default();
    held.hold(window(1), false);
    held.hold(window(2), true);
    assert_eq!(held.release(), Some(window(1)));
    assert_eq!(held.release(), None);
}

#[test]
fn a_held_window_is_the_restore_target_when_the_menu_opens() {
    let mut held = ForegroundHold::default();
    held.hold(window(1), false);
    assert_eq!(held.take_for_open(window(2)), window(1));
    assert_eq!(held.release(), None);
}

#[test]
fn without_a_hold_the_menu_restores_the_window_in_front_when_it_opens() {
    let mut held = ForegroundHold::default();
    assert_eq!(held.take_for_open(window(2)), window(2));
}

#[test]
fn the_open_text_window_is_not_counted_as_a_menu_window() {
    let (host, text, popup) = (window(1), window(3), window(5));
    assert!(!is_menu_window(text, host, &[text]));
    assert!(!is_menu_window(host, host, &[text]));
    assert!(is_menu_window(popup, host, &[text]));
}

#[test]
fn two_open_text_windows_are_both_left_out_of_the_menu_windows() {
    let (host, version, readme, popup) = (window(1), window(3), window(4), window(5));
    let texts = [version, readme];
    assert!(!is_menu_window(version, host, &texts));
    assert!(!is_menu_window(readme, host, &texts));
    assert!(is_menu_window(popup, host, &texts));
    assert!(!counts_as_reactor_window(true, version, &texts));
    assert!(!counts_as_reactor_window(true, readme, &texts));
    assert!(counts_as_reactor_window(true, host, &texts));
}

#[test]
fn a_tooltip_window_is_not_counted_as_a_menu_window_until_it_closes() {
    let (host, tip, popup) = (window(1), window(3), window(5));
    tooltip::tests::note_window(4, tip);
    assert!(!is_menu_window(tip, host, &left_out()));
    assert!(is_menu_window(popup, host, &left_out()));
    tooltip::tests::tell_closed(4);
    assert!(is_menu_window(tip, host, &left_out()));
}

#[test]
fn a_menu_is_open_until_its_outcome_is_decided() {
    assert!(!is_open());
    PARTS.with_borrow_mut(|parts| parts.verdict.begin(1));
    assert!(is_open());
    on_closed(1);
    assert!(!is_open());
}

#[test]
fn without_a_text_window_every_other_thread_window_counts_as_a_menu_window() {
    assert!(is_menu_window(window(3), window(1), &[]));
    assert!(!is_menu_window(window(1), window(1), &[]));
}

#[test]
fn the_text_window_in_front_is_held_before_the_menu() {
    let text = window(3);
    let mut held = ForegroundHold::default();
    held.hold(text, counts_as_reactor_window(true, text, &[text]));
    assert_eq!(held.take_for_open(window(1)), text);
}

#[test]
fn the_foreground_goes_back_to_the_text_window_after_the_menu_closes() {
    let (host, text) = (window(1), window(3));
    assert_eq!(
        restore_wanted(true, counts_as_reactor_window(true, host, &[text])),
        Ok(())
    );
    assert_eq!(
        restore_wanted(true, counts_as_reactor_window(true, text, &[text])),
        Err("not_reactor_window")
    );
}

#[test]
fn without_a_text_window_thread_windows_and_null_still_count_as_reactor_windows() {
    assert!(counts_as_reactor_window(true, window(3), &[]));
    assert!(counts_as_reactor_window(true, null_mut(), &[]));
    assert!(!counts_as_reactor_window(false, window(3), &[]));
}

#[test]
fn a_selection_keeps_the_foreground_until_its_action_is_done() {
    assert!(!restores_on_close(&PartEnd::Selected(ItemId(7))));
}

#[test]
fn a_menu_closed_without_a_pick_or_failed_restores_the_foreground_at_once() {
    assert!(restores_on_close(&PartEnd::Dismissed));
    assert!(restores_on_close(&PartEnd::Failed {
        detail: "x".to_string()
    }));
}

#[test]
fn the_window_kept_after_a_selection_is_restored_by_the_release() {
    let mut held = ForegroundHold::default();
    held.keep(window(1));
    assert_eq!(held.release(), Some(window(1)));
    assert_eq!(held.release(), None);
}

#[test]
fn a_selection_with_no_window_before_keeps_nothing() {
    let mut held = ForegroundHold::default();
    held.keep(null_mut());
    assert_eq!(held.release(), None);
}

#[test]
fn the_text_window_in_front_before_the_menu_gets_it_back_after_another_action() {
    let (host, text) = (window(1), window(3));
    let mut held = ForegroundHold::default();
    let before = held.take_for_open(text);
    held.keep(before);
    assert_eq!(held.release(), Some(text));
    assert_eq!(
        restore_wanted(true, counts_as_reactor_window(true, host, &[text])),
        Ok(())
    );
}
