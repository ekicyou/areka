use super::*;

use std::cell::RefCell;
use std::sync::Once;

use areka_shiori_host_ipc::read_copydata;
use core::ptr::null_mut;
use shiori4_host::{Host, SHIORI_500_INTERNAL_SERVER_ERROR};
use windows_core::{PCWSTR, w};

use crate::bindings::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND, HWND_MESSAGE, MSG, PM_REMOVE,
    PeekMessageW, RegisterClassW, WM_COPYDATA, WM_NULL, WNDCLASSW,
};
use crate::log::take_helper_log;

const CLASS: PCWSTR = w!("areka-shiori-host-relay-host-tests");
const TIMEOUT: Duration = Duration::from_secs(5);

/// 受信窓の役の答え方: 届いた番号に `seq_offset` を足した番号で答える（`None` は答えない）。
struct Answerer {
    slot: Arc<QuerySlot>,
    seq_offset: Option<u32>,
    seen: Vec<(u32, u64, String)>,
}

std::thread_local! {
    static ANSWERER: RefCell<Option<Answerer>> = const { RefCell::new(None) };
}

unsafe extern "system" fn inbox_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    if msg != WM_COPYDATA as u32 {
        // SAFETY: Win32 境界。既定の手続きへ委譲する。
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    // SAFETY: WM_COPYDATA の配送中に OS が渡した lparam をその中で読む。
    let Some((dw_data, _, payload)) = (unsafe { read_copydata(lparam) }) else {
        return 0;
    };
    assert_eq!(dw_data, MsgTag::HostRequest.as_u32() as usize);
    let (seq, deadline, text) = frames::decode_host_query(&payload).expect("HostRequest の枠");
    ANSWERER.with(|a| {
        let mut a = a.borrow_mut();
        let a = a.as_mut().expect("答え手");
        a.seen.push((seq, deadline, text.to_string()));
        if let Some(offset) = a.seq_offset {
            a.slot
                .deliver(seq.wrapping_add(offset), 200, "Value: answered\r\n");
        }
    });
    1
}

/// 同じスレッドの message-only 窓（送りは手続きの直接の呼び出しになり、時間の揺れが無い）。
fn create_window() -> HWND {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(inbox_wnd_proc),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: Win32 境界。静的な手続きと名前でクラスを 1 度だけ登録する。
        assert_ne!(unsafe { RegisterClassW(&wc) }, 0, "RegisterClassW");
    });
    // SAFETY: Win32 境界。登録済みのクラスで message-only 窓を作る。
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            CLASS,
            w!(""),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    assert!(!hwnd.is_null(), "CreateWindowExW");
    hwnd
}

fn destroy(hwnd: HWND) {
    // SAFETY: Win32 境界。このスレッドで作った窓を壊す。
    unsafe { DestroyWindow(hwnd) }.ok().expect("DestroyWindow");
}

fn u32_of(hwnd: HWND) -> u32 {
    hwnd as usize as u32
}

fn install(slot: &Arc<QuerySlot>, seq_offset: Option<u32>) {
    ANSWERER.with(|a| {
        *a.borrow_mut() = Some(Answerer {
            slot: Arc::clone(slot),
            seq_offset,
            seen: Vec::new(),
        });
    });
}

fn seen() -> Vec<(u32, u64, String)> {
    ANSWERER.with(|a| a.borrow().as_ref().expect("答え手").seen.clone())
}

fn relay_to(inbox: Option<u32>, self_hwnd: u32, slot: &Arc<QuerySlot>) -> RelayHost {
    RelayHost::new(self_hwnd, inbox, Arc::clone(slot), None, TIMEOUT)
}

#[test]
fn query_slot_discards_answer_with_other_number() {
    let slot = QuerySlot::default();
    slot.wait_for(7);
    assert!(!slot.deliver(8, 200, "x"));
    assert!(slot.deliver(7, 204, ""));
    assert!(!slot.deliver(7, 200, "second"));
    assert_eq!(slot.take(7), Some((204, String::new())));
    assert!(!slot.deliver(7, 200, "late"));
    assert_eq!(slot.take(7), None);
}

#[test]
fn query_slot_take_for_other_number_does_not_return_answer() {
    let slot = QuerySlot::default();
    slot.wait_for(1);
    assert!(slot.deliver(1, 200, "a"));
    assert_eq!(slot.take(2), None);
}

#[test]
fn request_returns_answer_with_matching_number_and_deadline() {
    let slot = Arc::new(QuerySlot::default());
    let inbox = create_window();
    install(&slot, Some(0));
    let relay = relay_to(Some(u32_of(inbox)), u32_of(inbox), &slot);
    assert_eq!(relay.name(), "areka");

    // SAFETY: Win32 境界。時刻を読むだけ。
    let before = unsafe { GetTickCount64() };
    let r = relay.request("ID: getproperty\r\nReference0: baseware.name\r\n");
    assert_eq!(r.status, 200);
    assert_eq!(r.body.as_str().unwrap(), "Value: answered\r\n");
    let r2 = relay.request("ID: second\r\n");
    assert_eq!(r2.status, 200);

    let seen = seen();
    assert_eq!(seen.len(), 2);
    assert_ne!(seen[0].0, seen[1].0, "番号は問い合わせごとに進む");
    assert_eq!(
        seen[0].2,
        "ID: getproperty\r\nReference0: baseware.name\r\n"
    );
    assert!(seen[0].1 >= frames::query_deadline(before, TIMEOUT));
    destroy(inbox);
}

#[test]
fn request_discards_answer_with_other_number_and_returns_500() {
    let slot = Arc::new(QuerySlot::default());
    let inbox = create_window();
    install(&slot, Some(1));
    let relay = relay_to(Some(u32_of(inbox)), u32_of(inbox), &slot);
    take_helper_log();

    let r = relay.request("ID: x\r\n");
    assert_eq!(r.status, SHIORI_500_INTERNAL_SERVER_ERROR);
    assert!(r.body.is_empty());
    let log = take_helper_log();
    assert!(log.iter().any(|l| l.starts_with("[helper]")), "{log:?}");
    destroy(inbox);
}

#[test]
fn request_without_answer_returns_500_and_logs() {
    let slot = Arc::new(QuerySlot::default());
    let inbox = create_window();
    install(&slot, None);
    let relay = relay_to(Some(u32_of(inbox)), u32_of(inbox), &slot);
    take_helper_log();

    let r = relay.request("ID: x\r\n");
    assert_eq!(r.status, SHIORI_500_INTERNAL_SERVER_ERROR);
    assert!(r.body.is_empty());
    assert_eq!(seen().len(), 1);
    let log = take_helper_log();
    assert!(log.iter().any(|l| l.starts_with("[helper]")), "{log:?}");
    destroy(inbox);
}

#[test]
fn request_to_gone_inbox_returns_500_and_logs() {
    let slot = Arc::new(QuerySlot::default());
    let inbox = create_window();
    let me = create_window();
    destroy(inbox);
    let relay = relay_to(Some(u32_of(inbox)), u32_of(me), &slot);
    take_helper_log();

    let r = relay.request("ID: x\r\n");
    assert_eq!(r.status, SHIORI_500_INTERNAL_SERVER_ERROR);
    let log = take_helper_log();
    assert!(log.iter().any(|l| l.starts_with("[helper]")), "{log:?}");
    destroy(me);
}

#[test]
fn without_inbox_request_is_500_and_post_log_are_written_to_helper_line() {
    let slot = Arc::new(QuerySlot::default());
    let me = create_window();
    let relay = relay_to(None, u32_of(me), &slot);
    take_helper_log();

    let r = relay.request("ID: x\r\n");
    assert_eq!(r.status, SHIORI_500_INTERNAL_SERVER_ERROR);
    assert!(r.body.is_empty());
    relay.log(2, "log-text");
    relay.enqueue(Outbound::Post("post-text".to_string()));

    let log = take_helper_log();
    assert_eq!(log.len(), 3, "{log:?}");
    assert!(log.iter().all(|l| l.starts_with("[helper]")), "{log:?}");
    assert!(log[1].contains("log-text"), "{log:?}");
    assert!(log[2].contains("post-text"), "{log:?}");
    destroy(me);
}

#[test]
fn wake_posts_null_message_to_own_window() {
    let slot = Arc::new(QuerySlot::default());
    let me = create_window();
    let relay = relay_to(None, u32_of(me), &slot);

    relay.wake();
    let mut msg = MSG::default();
    // SAFETY: Win32 境界。自スレッドの窓宛ての WM_NULL を取り出すだけ。
    let got = unsafe {
        PeekMessageW(
            &mut msg,
            me,
            WM_NULL as u32,
            WM_NULL as u32,
            PM_REMOVE as u32,
        )
    };
    assert!(got.as_bool());
    assert_eq!(msg.message, WM_NULL as u32);
    destroy(me);
}
