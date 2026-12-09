use std::cell::Cell;
use std::fs;

use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::*;

#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    reason = "生成した束縛をそのまま読むため"
)]
#[path = "../../tests/support/bindings.rs"]
mod dev_bindings;

use dev_bindings::{
    IDI_APPLICATION, LoadIconW, NIF_ICON, NOTIFYICONIDENTIFIER, RECT, Shell_NotifyIconGetRect,
};

const REAL_RUN_ENV: &str = "AREKA_REACTOR_REAL_RUN";
const TRAY_ICO: &[u8] = include_bytes!("../../../areka/icon/tray.ico");

fn source(path: PathBuf) -> NotifyIconSource {
    NotifyIconSource {
        ico_bytes: TRAY_ICO,
        ico_path: path,
        tooltip: "areka".to_string(),
    }
}

struct FakeTray {
    area: bool,
    accept_on: Option<u32>,
    owner_fails: bool,
    attempts: u32,
    pauses: u32,
}

impl FakeTray {
    fn new(area: bool, accept_on: Option<u32>) -> Self {
        FakeTray {
            area,
            accept_on,
            owner_fails: false,
            attempts: 0,
            pauses: 0,
        }
    }
}

impl TrayPort for FakeTray {
    fn area_exists(&mut self) -> bool {
        self.area
    }

    fn try_register_hidden(&mut self) -> Result<bool, String> {
        if self.owner_fails {
            return Err("no owner window".to_string());
        }
        self.attempts += 1;
        Ok(self.accept_on == Some(self.attempts))
    }

    fn pause(&mut self) {
        self.pauses += 1;
    }
}

#[test]
fn missing_tray_window_is_refused_without_trying_to_register() {
    let mut tray = FakeTray::new(false, Some(1));
    let (result, events) = capture(|| check_area(&mut tray, &|| false));
    assert_eq!(result, Err(StartFailure::NotificationAreaMissing));
    assert_eq!(tray.attempts, 0);
    assert!(events.iter().any(|e| e.level == tracing::Level::ERROR));
}

#[test]
fn registration_that_passes_at_once_is_accepted() {
    let mut tray = FakeTray::new(true, Some(1));
    assert_eq!(check_area(&mut tray, &|| false), Ok(()));
    assert_eq!((tray.attempts, tray.pauses), (1, 0));
}

#[test]
fn registration_that_passes_on_a_later_attempt_is_accepted() {
    let mut tray = FakeTray::new(true, Some(4));
    assert_eq!(check_area(&mut tray, &|| false), Ok(()));
    assert_eq!((tray.attempts, tray.pauses), (4, 3));
}

#[test]
fn refused_registration_stops_when_the_start_limit_is_reached() {
    let mut tray = FakeTray::new(true, None);
    let checks = Cell::new(0u32);
    let limit_after_five = || {
        checks.set(checks.get() + 1);
        checks.get() >= 5
    };
    let (result, events) = capture(|| check_area(&mut tray, &limit_after_five));
    assert_eq!(result, Err(StartFailure::NotificationAreaMissing));
    assert_eq!((tray.attempts, tray.pauses), (5, 4));
    let hit = events
        .iter()
        .find(|e| e.level == tracing::Level::ERROR)
        .expect("refusal must be logged");
    assert_eq!(hit.field("attempts"), Some("5"));
}

#[test]
fn refused_registration_stops_when_the_stop_flag_is_raised() {
    let mut tray = FakeTray::new(true, None);
    let stop_flag = Cell::new(false);
    let give_up = || stop_flag.replace(true);
    assert_eq!(
        check_area(&mut tray, &give_up),
        Err(StartFailure::NotificationAreaMissing)
    );
    assert_eq!((tray.attempts, tray.pauses), (2, 1));
}

#[test]
fn owner_window_failure_is_refused_at_once() {
    let mut tray = FakeTray::new(true, Some(1));
    tray.owner_fails = true;
    let (result, events) = capture(|| check_area(&mut tray, &|| false));
    assert_eq!(result, Err(StartFailure::NotificationAreaMissing));
    assert_eq!(tray.pauses, 0);
    assert!(events.iter().any(|e| e.level == tracing::Level::ERROR));
}

#[test]
fn icon_is_written_and_loads_like_upstream() {
    let dir = TempPath::under_target("notify-icon-write");
    let path = dir.child("sub").join("tray.ico");
    assert_eq!(prepare_icon(&source(path.clone())), Ok(()));
    assert_eq!(fs::read(&path).unwrap(), TRAY_ICO);
    assert!(!temp_name(&path).exists());
}

#[test]
fn old_file_with_other_content_is_replaced() {
    let dir = TempPath::under_target("notify-icon-replace");
    let path = dir.child("tray.ico");
    fs::write(&path, b"old bytes that are not an icon").unwrap();
    assert_eq!(prepare_icon(&source(path.clone())), Ok(()));
    assert_eq!(fs::read(&path).unwrap(), TRAY_ICO);
}

#[test]
fn destination_that_cannot_be_created_is_refused() {
    let dir = TempPath::under_target("notify-icon-blocked");
    let blocker = dir.child("blocker");
    fs::write(&blocker, b"a file, not a folder").unwrap();
    let path = blocker.join("tray.ico");
    let (result, events) = capture(|| prepare_icon(&source(path.clone())));
    assert_eq!(result, Err(StartFailure::NotifyIconUnavailable));
    let hit = events
        .iter()
        .find(|e| e.level == tracing::Level::ERROR)
        .expect("failure must be logged");
    assert_eq!(
        hit.field_str("event"),
        Some("reactor_notify_icon_unavailable")
    );
}

#[test]
fn bytes_that_are_not_an_icon_are_refused() {
    let dir = TempPath::under_target("notify-icon-unreadable");
    let path = dir.child("tray.ico");
    let mut bad = source(path);
    bad.ico_bytes = b"not an icon";
    let (result, events) = capture(|| prepare_icon(&bad));
    assert_eq!(result, Err(StartFailure::NotifyIconUnavailable));
    assert!(events.iter().any(|e| e.level == tracing::Level::ERROR));
}

#[test]
fn discard_removes_the_file() {
    let dir = TempPath::under_target("notify-icon-discard");
    let path = dir.child("tray.ico");
    fs::write(&path, TRAY_ICO).unwrap();
    discard(&source(path.clone()));
    assert!(!path.exists());
}

#[test]
fn discard_of_a_file_that_cannot_be_removed_only_logs() {
    let dir = TempPath::under_target("notify-icon-discard-dir");
    let path = dir.child("tray.ico");
    fs::create_dir(&path).unwrap();
    let ((), events) = capture(|| discard(&source(path.clone())));
    assert!(path.exists());
    assert!(events.iter().any(|e| e.level == tracing::Level::WARN));
}

fn real_run_gate_closed() -> bool {
    let closed = std::env::var(REAL_RUN_ENV)
        .map(|v| v.trim().is_empty())
        .unwrap_or(true);
    if closed {
        eprintln!("skip: {REAL_RUN_ENV} が無いので実機の確かめを飛ばす");
    }
    closed
}

/// 通知領域への登録を持ち続け、落とすときに取り消す。
struct Held(NOTIFYICONDATAW);

impl Held {
    fn add(mut data: NOTIFYICONDATAW, label: &str) -> Held {
        // SAFETY: `data` is a fully initialised NOTIFYICONDATAW with the right cbSize and a
        // live owner window; the shell only reads it during the call.
        let added = unsafe { Shell_NotifyIconW(NIM_ADD as u32, &mut data) }.as_bool();
        assert!(added, "{label}: NIM_ADD was refused");
        Held(data)
    }

    fn rect(&self) -> (windows_core::HRESULT, RECT) {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.0.hWnd.cast(),
            uID: self.0.uID,
            ..Default::default()
        };
        let mut rect = RECT::default();
        // SAFETY: `id` and `rect` are live, initialised locals the shell reads and writes
        // only during the call.
        let hr = unsafe { Shell_NotifyIconGetRect(&id, &mut rect) };
        (hr, rect)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: same data as the accepted NIM_ADD, so this removes that registration.
        if !unsafe { Shell_NotifyIconW(NIM_DELETE as u32, &mut self.0) }.as_bool() {
            eprintln!("NIM_DELETE failed: an icon may be left in the notification area");
        }
    }
}

#[test]
fn hidden_registration_has_no_place_in_the_notification_area() {
    if real_run_gate_closed() {
        return;
    }
    let mut tray = OsTray { owner: null_mut() };
    let owner = tray.owner().expect("owner window");
    // SAFETY: a null module with a predefined icon id returns a shared system icon that is
    // never destroyed.
    let icon = unsafe { LoadIconW(null_mut(), PCWSTR(IDI_APPLICATION.0.cast())) };
    assert!(!icon.is_null(), "LoadIconW(IDI_APPLICATION) failed");
    let mut visible = hidden_registration(owner);
    visible.uID = 2;
    visible.uFlags |= NIF_ICON as u32;
    visible.dwState = 0;
    visible.hIcon = icon.cast();

    let hidden = Held::add(hidden_registration(owner), "hidden");
    let control = Held::add(visible, "control");
    let (control_hr, control_rect) = control.rect();
    let (hidden_hr, hidden_rect) = hidden.rect();
    println!("control (visible, icon): hr={control_hr:?} rect={control_rect:?}");
    println!("hidden (NIS_HIDDEN, no icon): hr={hidden_hr:?} rect={hidden_rect:?}");

    assert!(
        has_place(control_hr, control_rect),
        "control: a visible registration got no rect, so the hidden result proves nothing"
    );
    assert!(
        !has_place(hidden_hr, hidden_rect),
        "hidden registration has a place in the notification area"
    );
}

/// S_FALSE with an empty rect is the shell's "no place" too, so only S_OK counts.
fn has_place(hr: windows_core::HRESULT, rect: RECT) -> bool {
    hr == windows_core::HRESULT(0) && rect.right > rect.left && rect.bottom > rect.top
}
