use super::loopback_tests::stand_in_parent;
use super::*;
use crate::bindings::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW};
use crate::proxy_test_support::{TestRoot, v4_copy};
use areka_shiori_host_ipc::frames::{
    LoadAck, QUERY_TIMEOUT, V4Method, decode_v4_reply, encode_host_reply, encode_v4_call,
    encode_v4_reply,
};
use std::rc::Rc;

/// 試験用の v4 DLL を読んだ helper の窓（受信窓なし）と、親に届いた全部の返事。
/// 落ちる順は helper → 親 → 根。
struct Loaded {
    helper: HelperMessageWindow,
    parent: Window<()>,
    all: Rc<RefCell<Vec<Vec<u8>>>>,
    _root: TestRoot,
}

impl Loaded {
    fn new(tag: &str) -> Self {
        let (root, ..) = v4_copy(tag, shiori_v4::DLL_FILE_NAME);
        let (parent, (_, _, _, all)) = stand_in_parent();
        let helper = HelperMessageWindow::create(
            u32::from_le_bytes(encode_hwnd_le(parent.hwnd())),
            root.path().to_path_buf(),
            shiori_v4::DLL_FILE_NAME.to_string(),
            QUERY_TIMEOUT,
        )
        .expect("HelperMessageWindow 生成に失敗");
        let loaded = Self {
            helper,
            parent,
            all,
            _root: root,
        };
        loaded.send(MsgTag::Load, &[]);
        assert_eq!(loaded.last(), [LoadAck::V4.as_byte()]);
        loaded
    }

    fn send(&self, tag: MsgTag, payload: &[u8]) {
        send_copydata(
            self.helper.hwnd(),
            self.parent.hwnd(),
            tag,
            payload,
            REPLY_TIMEOUT,
        )
        .unwrap_or_else(|e| panic!("{tag:?} の送出に失敗: {e:?}"));
    }

    fn last(&self) -> Vec<u8> {
        self.all.borrow().last().cloned().expect("返事が無い")
    }

    fn call(&self, headers: &str) -> (i32, Vec<u8>) {
        self.send(MsgTag::Request, &encode_v4_call(V4Method::Request, headers));
        let reply = self.last();
        let (status, body) = decode_v4_reply(&reply).expect("v4 の応答の枠");
        (status, body.to_vec())
    }
}

fn greeting() -> (i32, Vec<u8>) {
    (
        200,
        format!("Value: {}\r\n", shiori_v4::GREETING).into_bytes(),
    )
}

fn assert_logged(log: &[String], needle: &str) {
    assert!(
        log.iter()
            .any(|l| l.starts_with("[helper]") && l.contains(needle)),
        "`{needle}` を含む [helper] の行が無い: {log:?}"
    );
}

#[test]
fn a_host_response_nobody_waits_for_is_dropped_and_the_round_trip_goes_on() {
    let h = Loaded::new("win-v4-stray-reply");
    let sent = h.all.borrow().len();
    take_helper_log();

    h.send(
        MsgTag::HostResponse,
        &encode_host_reply(99, 200, "Value: stray\r\n"),
    );
    h.send(MsgTag::HostResponse, &[1, 2]);

    assert_eq!(h.all.borrow().len(), sent, "相手へは何も送らない");
    let log = take_helper_log();
    assert_logged(&log, "99");
    assert_logged(&log, "HostResponse");
    assert_eq!(h.call("ID: OnBoot\r\n"), greeting());
}

#[test]
fn a_panicking_shiori_answers_then_is_released_with_exit_code_3() {
    let h = Loaded::new("win-v4-panic");
    assert_eq!(h.helper.exit_code(), 0);

    assert_eq!(
        h.call("ID: OnTestPanic\r\n"),
        (shiori4_host::SHIORI_E_PANIC, Vec::new())
    );

    assert_eq!(h.helper.exit_code(), 3);
    assert!(h.helper.quit_requested());
    assert!(h.helper.shared().engine.borrow().is_none());
    assert!(h.helper.shared().uplink.borrow().is_none());
    assert_eq!(
        h.call("ID: OnBoot\r\n"),
        (500, Vec::new()),
        "外した後も v4 の枠の 500"
    );
}

#[test]
fn unload_acks_1_and_exit_code_stays_0() {
    let h = Loaded::new("win-v4-unload");
    assert_eq!(h.call("ID: OnBoot\r\n"), greeting());
    h.send(MsgTag::Unload, &[]);
    assert_eq!(h.last(), [UNLOAD_ACK]);
    assert!(h.helper.quit_requested());
    assert!(h.helper.shared().engine.borrow().is_none());
    assert_eq!(h.helper.exit_code(), 0);
}

#[test]
fn a_post_made_in_a_call_is_pumped_after_the_response() {
    let h = Loaded::new("win-v4-pump-after-reply");
    take_helper_log();
    assert_eq!(
        h.call("ID: OnTestPost\r\nReference0: in-call\r\n"),
        (204, Vec::new())
    );
    assert_logged(&take_helper_log(), "post を送らずここに残す: in-call");
}

#[test]
fn a_post_from_another_thread_is_pumped_on_wm_null() {
    let h = Loaded::new("win-v4-pump-on-wake");
    take_helper_log();
    assert_eq!(
        h.call("ID: OnTestPostFromThread\r\nReference0: from-thread\r\n"),
        (204, Vec::new())
    );
    let mut log = Vec::new();
    for _ in 0..500 {
        let mut msg = MSG::default();
        // SAFETY: Win32 境界。このスレッドの窓に届いたメッセージを取り出して配るだけ。
        while unsafe { PeekMessageW(&mut msg, core::ptr::null_mut(), 0, 0, PM_REMOVE as u32) }
            .as_bool()
        {
            // SAFETY: 直前に取り出したメッセージを配るだけ。
            unsafe { DispatchMessageW(&msg) };
        }
        log.extend(take_helper_log());
        if log.iter().any(|l| l.contains("from-thread")) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_logged(&log, "post を送らずここに残す: from-thread");
}

#[test]
fn a_request_nested_after_a_deferred_unload_leaves_the_cleanup_to_the_outer_call() {
    let h = Loaded::new("win-v4-nested-unload");
    let s = h.helper.shared();
    {
        let _outer = s.engine.borrow_mut();
        s.in_dll_call.set(true);
        h.send(MsgTag::Unload, &[]);
        assert_eq!(h.last(), [UNLOAD_ACK]);
        h.call("ID: OnBoot\r\n");
        assert_eq!(h.last(), encode_v4_reply(500, &[]), "最中の REQUEST は 500");
        h.send(MsgTag::Load, &[]);
        assert_eq!(
            h.last(),
            [LoadAck::V4.as_byte()],
            "最中の LOAD は読んだ ack"
        );
        s.in_dll_call.set(false);
    }
    assert!(s.engine.borrow().is_some(), "最中は外さない");
    assert!(!s.quit_requested.get());

    assert!(finish_deferred_unload(&s, h.helper.hwnd(), "RESPONSE"));
    assert!(s.engine.borrow().is_none());
    assert!(s.quit_requested.get());
}
