use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::{Arc, OnceLock};

use super::*;
use crate::api::{HiddenWindow, Notice, NotifyIconSource, PictureSource, TraySource};
use crate::bridge::Event;
use crate::reactor_thread::{BODY, Body, EventSender};

fn install_body() -> mpsc::Receiver<Event> {
    let (_jobs_tx, jobs) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    BODY.set(Some(Body {
        jobs,
        events: EventSender(tx),
        stop: Arc::new(AtomicBool::new(false)),
        waker: Arc::new(OnceLock::new()),
        icon: NotifyIconSource {
            ico_bytes: &[],
            ico_path: Default::default(),
            tooltip: String::new(),
        },
        tray: TraySource {
            standard_icon: 0,
            decode: |_| Err(String::new()),
        },
        menu_pictures: PictureSource {
            resolve: |dir, file| Ok(dir.join(file)),
            decode: |_| Err(String::new()),
        },
        startup: None,
        ready: false,
        exiting: false,
        failure: None,
    }));
    rx
}

#[test]
fn a_close_request_becomes_one_notice_and_the_window_is_not_destroyed() {
    let rx = install_body();
    // SAFETY: WM_CLOSE is answered before the window handle is touched, so a null handle is never used.
    let result = unsafe { host_window_proc(null_mut(), WM_CLOSE as UINT, 0, 0) };
    assert_eq!(result, 0);
    assert_eq!(
        rx.try_recv().ok(),
        Some(Event::Notice(Notice::CloseRequested {
            window: HiddenWindow::Host
        }))
    );
    assert!(rx.try_recv().is_err());
    BODY.set(None);
}

#[test]
fn a_close_request_with_no_one_to_tell_only_leaves_a_record() {
    BODY.set(None);
    let (result, events) = log_capture_kit::capture(|| {
        // SAFETY: as above; the handle is never touched on the WM_CLOSE path.
        unsafe { host_window_proc(null_mut(), WM_CLOSE as UINT, 0, 0) }
    });
    assert_eq!(result, 0);
    let hit: Vec<_> = events
        .iter()
        .filter(|e| e.field_str("event") == Some("reactor_close_not_delivered"))
        .collect();
    assert_eq!(hit.len(), 1, "{events:?}");
    assert_eq!(hit[0].level, tracing::Level::WARN);
    assert_eq!(hit[0].field_str("window"), Some("host"));
    assert_eq!(hit[0].field_str("reason"), Some("reactor_thread_gone"));
}
