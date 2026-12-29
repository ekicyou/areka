use std::cell::Cell;

use log_capture_kit::capture;

use super::*;
use crate::bindings::{
    GWL_EXSTYLE, GetWindowLongPtrW, RECT, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};
use crate::bridge::PartEnd;
use crate::reactor_thread::window::tests::Hidden;

thread_local! {
    static REPORTED: RefCell<Vec<(Ticket, PartEnd)>> = const { RefCell::new(Vec::new()) };
}

fn record(ticket: Ticket, end: PartEnd) {
    REPORTED.with_borrow_mut(|reported| reported.push((ticket, end)));
}

#[derive(Default)]
struct Fake {
    hidden: Cell<u32>,
    refuses: bool,
}

impl Widget for Fake {
    fn hide(&self) -> windows_core::Result<()> {
        self.hidden.set(self.hidden.get() + 1);
        if self.refuses {
            return Err(windows_core::Error::new(
                windows_core::HRESULT(0x8000_FFFF_u32 as i32),
                "no",
            ));
        }
        Ok(())
    }
}

fn put(ticket: Ticket, widget: Fake) -> Rc<Fake> {
    let widget = Rc::new(widget);
    TIP.with_borrow_mut(|tip| {
        tip.shown = Some(Shown {
            ticket,
            widget: widget.clone(),
            before: Vec::new(),
            host: std::ptr::null_mut(),
            at: ScreenPoint { x: 0, y: 0 },
            size: (0, 0),
            started: Instant::now(),
        });
    });
    widget
}

#[test]
fn only_the_matching_ticket_closes_the_tooltip_and_it_is_answered_once() {
    let part = TooltipPart::new(record);
    let widget = put(2, Fake::default());
    part.close(1);
    assert_eq!((widget.hidden.get(), REPORTED.take()), (0, vec![]));

    part.close(2);
    part.close(2);
    on_closed(2);
    part.retire();
    assert_eq!(widget.hidden.get(), 1);
    assert_eq!(REPORTED.take(), vec![(2, PartEnd::Dismissed)]);
}

#[test]
fn a_tooltip_that_goes_away_by_itself_is_answered_once_without_hiding_it() {
    let part = TooltipPart::new(record);
    let widget = put(3, Fake::default());
    on_closed(9);
    assert!(REPORTED.take().is_empty());
    on_closed(3);
    part.close(3);
    assert_eq!(widget.hidden.get(), 0);
    assert_eq!(REPORTED.take(), vec![(3, PartEnd::Dismissed)]);
}

#[test]
fn making_room_for_the_next_part_dismisses_the_one_on_screen() {
    let part = TooltipPart::new(record);
    let widget = put(4, Fake::default());
    part.retire();
    part.retire();
    assert_eq!(widget.hidden.get(), 1);
    assert_eq!(REPORTED.take(), vec![(4, PartEnd::Dismissed)]);
}

#[test]
fn a_tooltip_that_refuses_to_hide_is_answered_as_failed() {
    let part = TooltipPart::new(record);
    put(
        5,
        Fake {
            refuses: true,
            ..Fake::default()
        },
    );
    let ((), events) = capture(|| part.close(5));
    let reported = REPORTED.take();
    assert!(
        matches!(&reported[..], [(5, PartEnd::Failed { detail })] if detail.starts_with("Hide")),
        "{reported:?}"
    );
    let errors: Vec<_> = events
        .iter()
        .filter(|e| e.level == tracing::Level::ERROR)
        .collect();
    assert_eq!(errors.len(), 1, "{events:?}");
    assert_eq!(errors[0].field_str("event"), Some("reactor_job_failed"));
}

#[test]
fn dropping_the_part_hides_the_tooltip_without_an_answer() {
    let part = TooltipPart::new(record);
    let widget = put(6, Fake::default());
    drop(part);
    on_closed(6);
    assert_eq!(widget.hidden.get(), 1);
    assert!(REPORTED.take().is_empty());
}

#[test]
fn a_tooltip_whose_window_cannot_be_found_is_hidden_and_failed() {
    let _part = TooltipPart::new(record);
    let widget = put(7, Fake::default());
    on_opened(8, None);
    assert!(REPORTED.take().is_empty());
    let ((), _) = capture(|| on_opened(7, None));
    on_closed(7);
    assert_eq!(widget.hidden.get(), 1);
    let reported = REPORTED.take();
    assert!(
        matches!(&reported[..], [(7, PartEnd::Failed { detail })] if detail.contains("window")),
        "{reported:?}"
    );
}

#[test]
fn a_tooltip_closed_before_it_opened_is_stopped_when_it_starts_to_open() {
    let part = TooltipPart::new(record);
    let widget = put(8, Fake::default());
    on_opening(8, &*widget);
    assert_eq!(widget.hidden.get(), 0);
    part.close(8);
    assert_eq!(widget.hidden.get(), 1);
    on_opening(8, &*widget);
    assert_eq!(widget.hidden.get(), 2);
    assert_eq!(REPORTED.take(), vec![(8, PartEnd::Dismissed)]);
}

#[test]
fn a_tooltip_closed_before_it_opened_is_hidden_again_if_it_opens_anyway() {
    let part = TooltipPart::new(record);
    let widget = put(8, Fake::default());
    part.close(8);
    on_opened(8, Some(&*widget));
    assert_eq!(widget.hidden.get(), 2);
    assert_eq!(REPORTED.take(), vec![(8, PartEnd::Dismissed)]);
}

/// 開いたツールチップの窓として控えさせる。
pub(in crate::reactor_thread) fn note_window(ticket: Ticket, hwnd: HWND) {
    TIP.with_borrow_mut(|tip| tip.note(ticket, &[hwnd]));
}

/// 閉じた知らせを届ける。
pub(in crate::reactor_thread) fn tell_closed(ticket: Ticket) {
    on_closed(ticket);
}

#[test]
fn a_dismissed_tooltip_keeps_only_the_windows_still_on_the_screen() {
    let (lingering, gone) = (1 as HWND, 2 as HWND);
    note_window(1, lingering);
    note_window(1, gone);
    TIP.with_borrow_mut(|tip| tip.keep(|_, hwnd| hwnd == lingering));
    assert_eq!(open_hwnds(), [lingering]);
}

#[test]
fn hiding_a_tooltip_frees_its_window_for_the_next_part_at_once() {
    let part = TooltipPart::new(record);
    let window = Hidden::at(RECT::default());
    put(1, Fake::default());
    note_window(1, window.0);
    part.retire();
    assert!(open_hwnds().is_empty());
}

#[test]
fn a_tooltip_that_refuses_to_hide_keeps_its_window_until_it_closes() {
    let part = TooltipPart::new(record);
    let window = Hidden::at(RECT::default());
    put(
        1,
        Fake {
            refuses: true,
            ..Fake::default()
        },
    );
    note_window(1, window.0);
    let ((), _) = capture(|| part.retire());
    assert_eq!(open_hwnds(), [window.0]);
    on_closed(1);
    assert!(open_hwnds().is_empty());
}

#[test]
fn a_late_close_of_the_previous_tooltip_keeps_the_window_of_the_next_one() {
    let reused = 5 as HWND;
    note_window(2, reused);
    on_closed(1);
    assert_eq!(open_hwnds(), [reused]);
}

fn published() -> HWND {
    TIP.with_borrow(|tip| tip.published.load(Ordering::SeqCst).cast())
}

#[test]
fn the_window_is_told_to_other_threads_before_it_is_brought_to_the_top() {
    let gone = [3 as HWND, 4 as HWND];
    assert!(published().is_null());
    // Both windows are gone, so the marking stops at the first and HWND_TOPMOST is never reached.
    bring_to_front(1, &gone).unwrap_err();
    assert_eq!(published(), gone[0]);
}

#[test]
fn the_lowest_window_of_the_newest_tooltip_is_the_one_told() {
    let window = |n: usize| n as HWND;
    TIP.with_borrow_mut(|tip| tip.note(1, &[window(1), window(2)]));
    assert_eq!(published(), window(1));
    TIP.with_borrow_mut(|tip| tip.note(2, &[window(3), window(4)]));
    assert_eq!(published(), window(3));
    on_closed(1);
    assert_eq!(published(), window(3));
    on_closed(2);
    assert!(published().is_null());
}

#[test]
fn the_window_is_told_until_the_tooltip_has_left_the_screen() {
    struct Watch(RefCell<Vec<HWND>>);
    impl Widget for Watch {
        fn hide(&self) -> windows_core::Result<()> {
            self.0.borrow_mut().push(published());
            Ok(())
        }
    }
    for teardown in [false, true] {
        let part = TooltipPart::new(record);
        let window = Hidden::at(RECT::default());
        put(1, Fake::default());
        let watch = Rc::new(Watch(RefCell::default()));
        TIP.with_borrow_mut(|tip| tip.shown.as_mut().unwrap().widget = watch.clone());
        note_window(1, window.0);
        if teardown {
            drop(part);
        } else {
            part.close(1);
        }
        assert_eq!(watch.0.take(), [window.0], "{teardown}");
        assert!(published().is_null(), "{teardown}");
    }
}

#[test]
fn only_windows_that_were_not_there_before_belong_to_the_tooltip() {
    let window = |n: usize| (n as HWND, RECT::default());
    assert_eq!(
        appeared(vec![window(1), window(2), window(3)], &[window(2).0]),
        [window(1), window(3)]
    );
}

fn style_of(window: &Hidden) -> i32 {
    // SAFETY: the window is alive.
    unsafe { GetWindowLongPtrW(window.0, GWL_EXSTYLE) as i32 }
}

#[test]
fn the_marks_that_pass_the_mouse_are_added_to_the_ones_already_there() {
    let window = Hidden::at(RECT::default());
    let_mouse_through(window.0).unwrap();
    let marks = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
    let wanted = marks | WS_EX_TOOLWINDOW;
    assert_eq!(style_of(&window) & wanted, wanted);
}

#[test]
fn a_gone_window_cannot_be_marked() {
    let gone = {
        let window = Hidden::at(RECT::default());
        window.0
    };
    let detail = let_mouse_through(gone).unwrap_err();
    assert!(detail.contains("style 0x0"), "{detail}");
}

#[test]
fn the_text_is_as_wide_as_the_standard_tooltip_allows_or_the_work_area_if_narrower() {
    assert_eq!(text_width_limit(1920, 1.0), 300.0);
    assert_eq!(text_width_limit(3840, 2.0), 300.0);
    let narrow = text_width_limit(300, 1.5);
    assert!(needed_size((narrow, 10.0), 1.5).0 <= 300, "{narrow}");
    assert!(narrow > 150.0, "{narrow}");
    assert_eq!(text_width_limit(10, 1.0), 0.0);
}

#[test]
fn text_that_fits_the_chosen_side_is_not_cut() {
    for scale in [1.0, 1.25, 1.5, 2.25] {
        for height in [16.0, 47.88, 480.3] {
            let (_, needed) = needed_size((100.0, height), scale);
            let limit = text_height_limit(needed, scale).unwrap();
            assert!(limit >= height, "{scale} {height} {limit}");
        }
    }
}

#[test]
fn text_taller_than_the_room_is_cut_to_stay_inside_it() {
    for scale in [1.0, 1.5] {
        let limit = text_height_limit(200, scale).unwrap();
        assert!(needed_size((100.0, limit), scale).1 <= 200, "{scale}");
        assert!(limit > 200.0 / scale - 30.0, "{scale} {limit}");
    }
}

#[test]
fn a_room_smaller_than_the_frame_holds_no_text() {
    assert_eq!(text_height_limit(10, 1.0), None);
}

#[test]
fn only_the_lines_that_fit_whole_are_kept() {
    let kept = |height: f64, line: fn(i32) -> f64| lines_within(height, |n| Ok(line(n))).unwrap();
    for height in [48.0, 60.0, 63.9] {
        assert_eq!(kept(height, |n| f64::from(n) * 16.0), 3, "{height}");
    }
    assert_eq!(kept(64.0, |n| f64::from(n) * 16.0), 4);
    assert_eq!(kept(60.0, |n| f64::from(n) * 16.0 + 10.0), 3);
    assert_eq!(kept(10.0, |n| f64::from(n) * 16.0), 1);
}
