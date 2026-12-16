use std::io;
use std::path::Path;

use super::*;
use crate::api::IconPixels;
use crate::bindings::{
    ERROR_FILE_NOT_FOUND, HWND, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_STATE, NIF_TIP, NIS_HIDDEN,
    NOTIFYICON_VERSION_4,
};
use crate::reactor_thread::tray_picture::create_icon;

const WINDOW: HWND = 0x1234 as HWND;
const SHOWN: u32 = (NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP) as u32;

fn picture() -> OwnedIcon {
    create_icon(&[0; 16 * 16 * 4], 16).unwrap()
}

fn built(
    op: ShellOp,
    uid: u32,
    message: u32,
    picture: Option<&OwnedIcon>,
    tip: &str,
) -> NOTIFYICONDATAW {
    let tip = tip_units(tip);
    notify_data(
        WINDOW,
        op,
        &Entry {
            uid,
            message,
            picture,
            tip: &tip,
        },
    )
}

#[test]
fn add_carries_message_icon_and_tip_shown_as_the_standard_tip() {
    let icon = picture();
    let data = built(ShellOp::Add, 3, 0x8005, Some(&icon), "emo2");
    assert_eq!(data.cbSize as usize, size_of::<NOTIFYICONDATAW>());
    assert_eq!({ data.hWnd }, WINDOW);
    assert_eq!({ data.uID }, 3);
    assert_eq!({ data.uFlags }, SHOWN);
    assert_eq!({ data.uCallbackMessage }, 0x8005);
    assert_eq!({ data.hIcon }, icon.handle());
    assert_eq!({ data.szTip }, tip_units("emo2"));
}

#[test]
fn modify_always_retargets_the_callback_message() {
    let icon = picture();
    let data = built(ShellOp::Modify, 2, 0x8011, Some(&icon), "ぱすたさん");
    assert_eq!({ data.uID }, 2);
    assert_eq!({ data.uFlags }, SHOWN);
    assert_eq!({ data.uCallbackMessage }, 0x8011);
    assert_eq!({ data.hIcon }, icon.handle());
    assert_eq!({ data.szTip }, tip_units("ぱすたさん"));
}

#[test]
fn delete_names_only_the_window_and_number() {
    let data = built(ShellOp::Delete, 4, 0x8002, None, "");
    assert_eq!({ data.hWnd }, WINDOW);
    assert_eq!({ data.uID }, 4);
    assert_eq!({ data.uFlags }, 0);
    assert_eq!({ data.uCallbackMessage }, 0);
    assert!(data.hIcon.is_null());
}

#[test]
fn hide_sets_only_the_hidden_state() {
    let data = built(ShellOp::Hide, 1, 0, None, "");
    assert_eq!({ data.uID }, 1);
    assert_eq!({ data.uFlags }, NIF_STATE as u32);
    assert_eq!({ data.dwState }, NIS_HIDDEN as u32);
    assert_eq!({ data.dwStateMask }, NIS_HIDDEN as u32);
    assert_eq!({ data.uCallbackMessage }, 0);
}

#[test]
fn set_version_asks_for_version_4() {
    let icon = picture();
    let data = built(ShellOp::SetVersion, 2, 0x8001, Some(&icon), "emo2");
    assert_eq!({ data.uID }, 2);
    assert_eq!({ data.uFlags }, 0);
    // SAFETY: notify_data writes the uVersion arm of the union.
    assert_eq!(
        unsafe { data.Anonymous.uVersion },
        NOTIFYICON_VERSION_4 as u32
    );
}

#[test]
fn only_error_timeout_reads_as_timed_out() {
    let timeout = refusal(io::Error::from_raw_os_error(ERROR_TIMEOUT));
    assert!(timeout.timed_out);
    assert!(timeout.error.contains("1460"), "{}", timeout.error);
    for code in [0, ERROR_FILE_NOT_FOUND, 5, 1400] {
        let other = refusal(io::Error::from_raw_os_error(code));
        assert!(!other.timed_out, "{code}");
        assert!(other.error.contains(&code.to_string()), "{}", other.error);
    }
}

fn decode_marks(_: &Path) -> Result<IconPixels, String> {
    Err("picture reader asked".into())
}

#[test]
fn file_pictures_go_through_the_given_reader_and_the_rest_to_the_standard_group() {
    let mut shell = OsShell::new(
        null_mut(),
        TraySource {
            standard_icon: 9999,
            decode: decode_marks,
        },
    );
    let file = shell
        .load(Some(Path::new("target/no-such-tray-icon.ico")), 16)
        .err()
        .unwrap();
    assert!(file.contains("picture reader asked"), "{file}");
    let standard = shell.load(None, 16).err().unwrap();
    assert!(standard.contains("standard icon group 9999"), "{standard}");
}
