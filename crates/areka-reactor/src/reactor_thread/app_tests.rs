use log_capture_kit::capture;

use super::*;

const README: TextWindowId = TextWindowId(1);
const VERSION: TextWindowId = TextWindowId(2);

fn app() -> ReactorApp {
    let text = || {
        Rc::new(TextWindowDescription {
            title: "題".to_string(),
            tabs: Vec::new(),
        })
    };
    ReactorApp {
        texts: [(README, text()), (VERSION, text())].into(),
        settings: None,
    }
}

#[test]
fn a_closed_window_gives_up_only_its_own_description() {
    let mut app = app();
    let held = Rc::downgrade(&app.texts[&README]);
    let ((), events) = capture(|| app.text_window_closed(README));
    assert!(held.upgrade().is_none());
    assert!(app.texts.keys().eq([&VERSION]));
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].level, tracing::Level::DEBUG);
    assert_eq!(
        events[0].field_str("event"),
        Some("reactor_text_window_released")
    );
    assert_eq!(events[0].field("window"), Some("1"));
}

#[test]
fn a_description_with_a_waiting_show_outlives_the_closed_window() {
    let mut app = app();
    assert_eq!(window::ask_text_window(README), ShowLog::Requested);
    let ((), events) = capture(|| app.text_window_closed(README));
    assert!(app.texts.contains_key(&README));
    assert!(events.is_empty(), "{events:?}");
}
