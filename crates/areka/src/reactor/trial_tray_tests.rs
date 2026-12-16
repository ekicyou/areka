//! `reactor::trial_tray` の決定論テスト。土台は起こさず、状態機械と記録と据え方だけを見る。

use std::time::Duration;

use super::*;
use areka_reactor::HiddenWindow;
use log_capture_kit::capture;
use tracing::Level;

const DELAY: Duration = Duration::from_millis(1500);
const AT: ScreenPoint = ScreenPoint { x: 1800, y: 1030 };

fn script(open: bool) -> TrayScript {
    TrayScript::new(TrayTrialSpec { delay: DELAY, open })
}

#[test]
fn a_menu_notice_waits_for_the_delay_then_opens_at_its_point() {
    let now = Instant::now();
    let mut s = script(true);
    assert!(s.on_menu(AT, now));
    assert_eq!(s.poll(now + DELAY - Duration::from_millis(1)), None);
    assert_eq!(s.wake_at(), Some(now + DELAY));
    assert_eq!(s.poll(now + DELAY), Some((Act::Open, AT)));
    assert_eq!(s.wake_at(), None);
}

#[test]
fn release_answers_after_the_delay_without_opening_and_accepts_the_next_click() {
    let now = Instant::now();
    let mut s = script(false);
    assert!(s.on_menu(AT, now));
    assert_eq!(s.poll(now + DELAY), Some((Act::Release, AT)));
    assert!(s.on_menu(AT, now + DELAY));
}

#[test]
fn clicks_while_waiting_or_while_the_menu_is_open_are_not_taken() {
    let now = Instant::now();
    let other = ScreenPoint { x: 10, y: 20 };
    let mut s = script(true);
    assert!(s.on_menu(AT, now));
    assert!(!s.on_menu(other, now), "while waiting");
    assert_eq!(s.poll(now + DELAY), Some((Act::Open, AT)));
    assert!(!s.on_menu(other, now + DELAY), "while open");
    assert_eq!(s.poll(now + DELAY * 3), None);
    s.closed();
    assert!(s.on_menu(other, now + DELAY * 3));
    assert_eq!(s.poll(now + DELAY * 4), Some((Act::Open, other)));
}

#[test]
fn nothing_is_due_without_a_notice() {
    let mut s = script(true);
    assert_eq!(s.poll(Instant::now() + DELAY * 10), None);
    assert_eq!(s.wake_at(), None);
}

#[test]
fn each_notice_is_recorded_once_with_its_kind() {
    let id = TRAY_ICON;
    for (notice, kind) in [
        (Notice::IconMenu { id, at: AT }, "menu"),
        (Notice::IconActivated { id }, "activate"),
        (
            Notice::CloseRequested {
                window: HiddenWindow::IconReceiver,
            },
            "close",
        ),
    ] {
        let ((), events) = capture(|| record_notice(&notice, true));
        assert_eq!(events.len(), 1, "{notice:?}");
        assert_eq!(events[0].level, Level::INFO, "{notice:?}");
        assert_eq!(events[0].field_str("event"), Some(NOTICE_EVENT));
        assert_eq!(events[0].field_str("kind"), Some(kind), "{notice:?}");
    }
    let ((), events) = capture(|| record_notice(&Notice::IconMenu { id, at: AT }, false));
    assert_eq!(events[0].field("accepted"), Some("false"));
    assert_eq!(events[0].field("x"), Some("1800"));
}

#[test]
fn the_due_answer_is_recorded_with_its_action() {
    for (act, word) in [(Act::Open, "open"), (Act::Release, "release")] {
        let ((), events) = capture(|| record_due(act, AT));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].field_str("event"), Some("reactor_trial_tray_due"));
        assert_eq!(events[0].field_str("action"), Some(word));
    }
}

#[test]
fn without_a_tray_spec_nothing_is_added() {
    let mut world = World::new();
    install(&mut world, None);
    assert!(world.get_non_send::<TrayRun>().is_none());
}
