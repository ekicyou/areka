//! 試験のプロセスの中で helper を回し、v4 の往復と SHIORI からの札を親の受信窓まで通す。
//!
//! 受信窓の記録は受信スレッドで出るので、全スレッドの捕捉で見る。捕捉は共有なので試験は
//! 1 本ずつ順に回し、各試験は自分の始まりより後の記録だけを見る。

mod common;

use std::collections::HashSet;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use areka_shiori_client::{
    HostAnswer, HostInbox, HostRequestSink, ParentMessageWindow, REQUEST_TIMEOUT,
};
use areka_shiori_host::HelperParams;
use areka_shiori_host_ipc::frames::{
    LoadAck, QUERY_TIMEOUT, V4Method, decode_v4_reply, encode_host_reply, encode_load_params,
    encode_v4_call,
};
use areka_shiori_host_ipc::{MsgTag, hwnd_from_u32, send_copydata};
use common::{HANDSHAKE_TIMEOUT, TestRoot};
use log_capture_kit::{CapturedEvent, install_global_capture_all};
use shiori4_host::shiori4::SHIORI_E_PANIC;
#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    reason = "テストごとに使う名が違い、束縛を共有するため"
)]
#[path = "support/bindings.rs"]
mod bindings;
use bindings::{
    CloseHandle, CreateToolhelp32Snapshot, GUITHREADINFO, GetCurrentProcessId, GetGUIThreadInfo,
    GetThreadId, GetWindowThreadProcessId, HANDLE, HWND, OpenThread, TH32CS_SNAPTHREAD,
    THREADENTRY32, Thread32First, Thread32Next, WAIT_OBJECT_0, WaitForSingleObject,
};

/// `SYNCHRONIZE`（0.101 のメタデータに `THREAD_SYNCHRONIZE` は無い）。
const THREAD_SYNCHRONIZE: u32 = 0x0010_0000;

const SHORT_QUERY_TIMEOUT: Duration = Duration::from_millis(300);
const SINK_OVERRUN: Duration = Duration::from_secs(1);
const SINK_POST_BLOCK: Duration = Duration::from_millis(1500);
const WAIT_BOUND: Duration = Duration::from_secs(10);
const UNLOAD_ACK: [u8; 1] = [1];

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct RecordingSink {
    parent_waiting: AtomicBool,
    requests: Mutex<Vec<(String, bool)>>,
    requests_returned: Mutex<Vec<String>>,
    posts: Mutex<Vec<String>>,
    post_blocking: AtomicBool,
    logs: Mutex<Vec<String>>,
    helper_hwnd: AtomicU32,
}

impl RecordingSink {
    fn requests(&self) -> Vec<(String, bool)> {
        self.requests.lock().unwrap().clone()
    }

    fn saw_request(&self, text: &str) -> bool {
        self.requests().iter().any(|(t, _)| t == text)
    }

    fn posts(&self) -> Vec<String> {
        self.posts.lock().unwrap().clone()
    }

    fn logs(&self) -> Vec<String> {
        self.logs.lock().unwrap().clone()
    }

    fn calls(&self) -> usize {
        self.requests().len() + self.posts().len() + self.logs().len()
    }
}

impl HostRequestSink for RecordingSink {
    fn request(&self, request: &str) -> HostAnswer {
        let waiting = self.parent_waiting.load(Ordering::SeqCst);
        self.requests
            .lock()
            .unwrap()
            .push((request.to_owned(), waiting));
        if request.starts_with("sleep") {
            std::thread::sleep(SINK_OVERRUN);
        }
        if request == "spoof" {
            send_copydata(
                hwnd_from_u32(self.helper_hwnd.load(Ordering::SeqCst)),
                hwnd_from_u32(0),
                MsgTag::HostResponse,
                &encode_host_reply(u32::MAX, 200, "Value: spoofed\r\n"),
                WAIT_BOUND,
            )
            .expect("番号違いの HOST_RESPONSE を送る");
        }
        self.requests_returned
            .lock()
            .unwrap()
            .push(request.to_owned());
        HostAnswer {
            status: 200,
            body: format!("Value: answer {request}\r\n"),
        }
    }

    fn post(&self, message: String) {
        if message == "block" {
            self.post_blocking.store(true, Ordering::SeqCst);
            std::thread::sleep(SINK_POST_BLOCK);
            self.post_blocking.store(false, Ordering::SeqCst);
        }
        self.posts.lock().unwrap().push(message);
    }

    fn log(&self, _level: i32, message: &str) {
        self.logs.lock().unwrap().push(message.to_owned());
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + WAIT_BOUND;
    while !done() {
        assert!(Instant::now() < until, "{what} が上限の中で起きない");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 親の窓・受信窓・別のスレッドの helper を組み、試験用の v4 DLL を読ませた形。
/// 落ちる順は helper のスレッド → 受信窓 → 親の窓 → 根。
struct InProc {
    helper: Option<JoinHandle<i32>>,
    inbox: Option<HostInbox>,
    parent: ParentMessageWindow,
    sink: Arc<RecordingSink>,
    log: Arc<Mutex<Vec<CapturedEvent>>>,
    log_from: usize,
    threads_before: HashSet<u32>,
    _root: TestRoot,
}

impl InProc {
    fn start(tag: &str, query_timeout: Duration) -> Self {
        let (p, ack) = Self::launch(tag, shiori_v4::DLL_FILE_NAME, query_timeout);
        assert_eq!(ack, [LoadAck::V4.as_byte()]);
        p
    }

    /// `dll_name` の名前で置いた試験用の v4 DLL を LOAD し、ack を返す。
    fn launch(tag: &str, dll_name: &str, query_timeout: Duration) -> (Self, Vec<u8>) {
        let log = install_global_capture_all();
        let log_from = log.lock().unwrap().len();
        let threads_before = process_threads();
        let root = TestRoot::new(tag);
        std::fs::copy(shiori_v4::locate_built_dll(), root.path().join(dll_name))
            .expect("copy shiori_v4.dll into load_dir");
        let sink = Arc::new(RecordingSink::default());
        let inbox = HostInbox::start(sink.clone()).expect("受信窓を作れない");
        let parent = ParentMessageWindow::create().expect("親の窓を作れない");
        let params = HelperParams {
            parent_hwnd: parent.hwnd_u32(),
            load_dir: root.path().to_path_buf(),
            shiori_name: dll_name.to_string(),
            query_timeout,
        };
        let helper = std::thread::spawn(move || areka_shiori_host::run(params));
        let helper_hwnd = parent
            .pump_until_hello_or(HANDSHAKE_TIMEOUT)
            .expect("HELLO が届かない");
        inbox.bind_helper(helper_hwnd);
        sink.helper_hwnd.store(helper_hwnd, Ordering::SeqCst);
        let ack = parent
            .send_request(
                MsgTag::Load,
                &encode_load_params(Some(inbox.hwnd_u32())),
                REQUEST_TIMEOUT,
            )
            .expect("LOAD の往復");
        let p = Self {
            helper: Some(helper),
            inbox: Some(inbox),
            parent,
            sink,
            log,
            log_from,
            threads_before,
            _root: root,
        };
        (p, ack)
    }

    fn call(&self, headers: &str) -> (i32, String) {
        self.sink.parent_waiting.store(true, Ordering::SeqCst);
        let reply = self.parent.send_request(
            MsgTag::Request,
            &encode_v4_call(V4Method::Request, headers),
            REQUEST_TIMEOUT,
        );
        self.sink.parent_waiting.store(false, Ordering::SeqCst);
        let reply = reply.expect("REQUEST の往復");
        let (status, body) = decode_v4_reply(&reply).expect("v4 の応答の枠");
        (
            status,
            String::from_utf8(body.to_vec()).expect("UTF-8 の本文"),
        )
    }

    fn event(&self, id: &str, reference0: &str) -> (i32, String) {
        self.call(&format!("ID: {id}\r\nReference0: {reference0}\r\n"))
    }

    fn query(&self, text: &str) -> (i32, String) {
        self.event("OnTestQuery", text)
    }

    fn events(&self, event: &str) -> Vec<CapturedEvent> {
        self.log.lock().unwrap()[self.log_from..]
            .iter()
            .filter(|e| e.field_str("event") == Some(event))
            .cloned()
            .collect()
    }

    fn unload(mut self) {
        self.send_unload();
        self.end();
    }

    fn send_unload(&self) {
        let ack = self
            .parent
            .send_request(MsgTag::Unload, &[], REQUEST_TIMEOUT)
            .expect("UNLOAD の往復");
        assert_eq!(ack, UNLOAD_ACK);
    }

    /// UNLOAD の後: helper のスレッドが 0 で終わるのを待ち、受信窓を落とす。
    fn end(&mut self) {
        assert_eq!(self.join_helper(), 0);
        drop(self.inbox.take());
    }

    fn join_helper(&mut self) -> i32 {
        self.helper
            .take()
            .unwrap()
            .join()
            .expect("helper のスレッド")
    }

    /// 始まりより後に生まれ、今生きている GUI のスレッドのうち、helper と受信窓のスレッドでないもの。
    fn stray_gui_threads(&self) -> Vec<u32> {
        let mut known: Vec<u32> = self
            .inbox
            .iter()
            .map(|i| {
                // SAFETY: 受信窓は生きている。出力のプロセス番号は要らない。
                unsafe {
                    GetWindowThreadProcessId(
                        hwnd_from_u32(i.hwnd_u32()) as HWND,
                        core::ptr::null_mut(),
                    )
                }
            })
            .collect();
        known.extend(self.helper.iter().map(|h| {
            // SAFETY: JoinHandle が持つスレッドの取っ手は join するまで有効。
            unsafe { GetThreadId(h.as_raw_handle()) }
        }));
        process_threads()
            .difference(&self.threads_before)
            .copied()
            .filter(|t| !known.contains(t) && is_gui_thread(*t))
            .collect()
    }
}

/// このプロセスで今生きているスレッドの番号。
fn process_threads() -> HashSet<u32> {
    // SAFETY: Win32 境界。取った写しはこの関数の中で閉じる。
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD as u32, 0) };
    assert_ne!(snap as isize, -1, "スレッドの写し");
    // SAFETY: Win32 境界。自分のプロセスの番号を読むだけ。
    let pid = unsafe { GetCurrentProcessId() };
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut out = HashSet::new();
    // SAFETY: snap は上で取った写し。entry は dwSize を入れた書き込み先。
    let mut more = unsafe { Thread32First(snap, &mut entry) }.as_bool();
    while more {
        if entry.th32OwnerProcessID == pid {
            out.insert(entry.th32ThreadID);
        }
        // SAFETY: 同上。
        more = unsafe { Thread32Next(snap, &mut entry) }.as_bool();
    }
    // SAFETY: snap はこの関数が開いた取っ手で、ほかに持ち主はいない。
    let _ = unsafe { CloseHandle(snap) };
    out
}

/// 窓の仕組みに触れた（GUI に変わった）スレッドか。生きていないスレッドは偽。
fn is_gui_thread(tid: u32) -> bool {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info は cbSize を入れた書き込み先。
    unsafe { GetGUIThreadInfo(tid, &mut info) }.as_bool()
}

/// 終わったかを後で確かめるためのスレッドの取っ手。
struct ThreadWatch(HANDLE);

impl ThreadWatch {
    fn open(tid: u32) -> Self {
        // SAFETY: Win32 境界。待つ権利だけで開く。取っ手は Drop で閉じる。
        let h = unsafe { OpenThread(THREAD_SYNCHRONIZE, false.into(), tid) };
        assert!(!h.is_null(), "スレッドを開けない");
        Self(h)
    }

    fn ended(&self) -> bool {
        // SAFETY: 取っ手は open で開いたもので、Drop まで有効。
        (unsafe { WaitForSingleObject(self.0, 0) }) == WAIT_OBJECT_0.0 as u32
    }
}

impl Drop for ThreadWatch {
    fn drop(&mut self) {
        // SAFETY: open で開いた取っ手で、ほかに持ち主はいない。
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn shiori_saw(status: i32, body: &str) -> (i32, String) {
    (
        200,
        format!(
            "Value: {}\r\n",
            shiori_v4::query_value(status, body.as_bytes())
        ),
    )
}

#[test]
fn a_query_made_while_the_parent_waits_for_the_response_is_answered_by_the_sink() {
    let _serial = serial();
    let p = InProc::start("v4-inproc-nested", QUERY_TIMEOUT);

    let started = Instant::now();
    let reply = p.query("GET nested");
    let took = started.elapsed();

    assert_eq!(reply, shiori_saw(200, "Value: answer GET nested\r\n"));
    assert!(
        p.sink.requests().contains(&("GET nested".to_owned(), true)),
        "口は親が REQUEST の待ちの中にいる間に呼ばれる: {:?}",
        p.sink.requests()
    );
    assert!(took < QUERY_TIMEOUT, "上限の中で終わる: {took:?}");
    p.unload();
}

#[test]
fn a_sink_overrunning_the_query_limit_gives_shiori_500_and_the_next_round_trip_works() {
    let _serial = serial();
    let p = InProc::start("v4-inproc-overrun", SHORT_QUERY_TIMEOUT);

    let started = Instant::now();
    assert_eq!(p.query("sleep"), shiori_saw(500, ""));
    assert!(
        started.elapsed() < SINK_OVERRUN,
        "往復は口が戻るのを待たずに終わる: {:?}",
        started.elapsed()
    );
    wait_until("口の request が戻る", || {
        p.sink
            .requests_returned
            .lock()
            .unwrap()
            .iter()
            .any(|t| t == "sleep")
    });
    wait_until("overrun の記録", || {
        !p.events("host_query_failed").is_empty()
    });
    let failed = p.events("host_query_failed");
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].field_str("reason"), Some("overrun"));

    assert_eq!(
        p.query("GET next"),
        shiori_saw(200, "Value: answer GET next\r\n")
    );
    assert_eq!(p.events("host_query_failed").len(), 1);
    p.unload();
}

#[test]
fn a_query_queued_behind_a_blocked_receiver_is_never_given_to_the_sink() {
    let _serial = serial();
    let p = InProc::start("v4-inproc-expired", SHORT_QUERY_TIMEOUT);

    assert_eq!(
        p.call("ID: OnTestPost\r\nReference0: block\r\n"),
        (204, String::new())
    );
    wait_until("口の post が受信スレッドをふさぐ", || {
        p.sink.post_blocking.load(Ordering::SeqCst)
    });
    assert_eq!(p.query("GET expired"), shiori_saw(500, ""));

    assert_eq!(
        p.call("ID: OnTestPost\r\nReference0: after\r\n"),
        (204, String::new())
    );
    wait_until("後の post が口に届く", || {
        p.sink.posts.lock().unwrap().iter().any(|m| m == "after")
    });
    assert!(
        !p.sink.saw_request("GET expired"),
        "締め切りを過ぎた問い合わせは口へ渡らない: {:?}",
        p.sink.requests()
    );
    let expired = p.events("host_query_expired");
    assert!(
        expired.is_empty(),
        "受け手が配る前に上限で戻った送りは OS が取り消し、受信窓に届かない: {expired:?}"
    );
    p.unload();
}

const LOAD_QUERY: &str = "ID: getproperty\r\nReference0: currentghost.name\r\n";

#[test]
fn the_query_and_the_log_made_inside_load_reach_the_sink_before_the_v4_ack() {
    let _serial = serial();
    let p = InProc::start("v4-inproc-load", QUERY_TIMEOUT);

    assert!(p.sink.saw_request(LOAD_QUERY), "{:?}", p.sink.requests());
    let logs = p.sink.logs();
    assert!(
        logs.iter()
            .any(|l| l.starts_with("shiori_v4: loaded dir=") && l.ends_with("load-query=200")),
        "log は ack が返る前に口に届いている: {logs:?}"
    );
    p.unload();
}

#[test]
fn a_refused_v4_load_acks_0_after_its_reason_and_leaves_no_sender_thread() {
    let _serial = serial();
    let (mut p, ack) = InProc::launch(
        "v4-inproc-loadfail",
        "shiori_v4_loadfail.dll",
        QUERY_TIMEOUT,
    );

    assert_eq!(ack, [LoadAck::Failed.as_byte()]);
    let logs = p.sink.logs();
    assert!(
        logs.iter()
            .any(|l| l == "shiori_v4: load refused by file name (_loadfail)"),
        "失敗の理由の log は ack 0 より前に届いている: {logs:?}"
    );
    p.send_unload();
    p.end();
    assert_eq!(
        p.stray_gui_threads(),
        Vec::<u32>::new(),
        "run の後に送りのスレッドが残らない"
    );
}

#[test]
fn unload_drops_queued_posts_delivers_its_log_before_the_ack_and_ends_the_sender_thread() {
    let _serial = serial();
    let mut p = InProc::start("v4-inproc-unload", QUERY_TIMEOUT);
    let strays = p.stray_gui_threads();
    assert_eq!(
        strays.len(),
        1,
        "つながっている間は送りのスレッドが 1 つ見える: {strays:?}"
    );
    let sender = ThreadWatch::open(strays[0]);

    assert_eq!(p.event("OnTestPost", "block"), (204, String::new()));
    wait_until("口の post が受信スレッドをふさぐ", || {
        p.sink.post_blocking.load(Ordering::SeqCst)
    });
    assert_eq!(p.event("OnTestPost", "queued"), (204, String::new()));

    p.send_unload();
    let logs = p.sink.logs();
    assert!(
        logs.iter().any(|l| l == "shiori_v4: unload"),
        "unload の中の log は ack より前に届く: {logs:?}"
    );
    p.end();
    assert_eq!(
        p.sink.posts(),
        ["block"],
        "積んだまま UNLOAD した post は届かない"
    );
    assert!(sender.ended(), "run の後に送りのスレッドが残らない");
    assert_eq!(p.stray_gui_threads(), Vec::<u32>::new());
}

#[test]
fn after_the_inbox_is_dropped_the_sink_is_never_called() {
    let _serial = serial();
    let mut p = InProc::start("v4-inproc-inbox-drop", QUERY_TIMEOUT);
    let before = p.sink.calls();
    drop(p.inbox.take());

    assert_eq!(p.query("GET gone"), shiori_saw(500, ""));
    assert_eq!(p.event("OnTestPost", "gone"), (204, String::new()));
    assert_eq!(p.event("OnTestLog", "gone"), (204, String::new()));
    p.send_unload();
    p.end();
    assert_eq!(
        p.sink.calls(),
        before,
        "posts={:?} logs={:?}",
        p.sink.posts(),
        p.sink.logs()
    );
}

#[test]
fn posts_and_logs_reach_the_sink_outside_any_round_trip_in_the_order_shiori_made_them() {
    let _serial = serial();
    let p = InProc::start("v4-inproc-post", QUERY_TIMEOUT);

    for m in ["p1", "p2", "p3"] {
        assert_eq!(p.event("OnTestPost", m), (204, String::new()));
    }
    for m in ["l1", "l2"] {
        assert_eq!(p.event("OnTestLog", m), (204, String::new()));
    }
    assert_eq!(p.event("OnTestPostFromThread", "t1"), (204, String::new()));
    wait_until("post と log が往復の外で口に届く", || {
        p.sink.posts().len() == 4
            && p.sink
                .logs()
                .iter()
                .any(|l| l.starts_with("shiori_v4: posted from thread"))
    });

    assert_eq!(p.sink.posts(), ["p1", "p2", "p3", "t1"]);
    let logs = p.sink.logs();
    let mine: Vec<&str> = logs
        .iter()
        .map(String::as_str)
        .filter(|l| l.len() == 2)
        .collect();
    assert_eq!(mine, ["l1", "l2"], "{logs:?}");
    p.unload();
}

#[test]
fn a_panicking_shiori_still_gets_a_response_back_and_run_returns_3() {
    let _serial = serial();
    let mut p = InProc::start("v4-inproc-panic", QUERY_TIMEOUT);

    assert_eq!(
        p.call("ID: OnTestPanic\r\n"),
        (SHIORI_E_PANIC, String::new())
    );
    assert_eq!(p.join_helper(), 3);
    drop(p.inbox.take());
}

#[test]
fn a_mismatched_host_response_and_a_frame_from_another_window_do_not_stop_the_round_trips() {
    let _serial = serial();
    let p = InProc::start("v4-inproc-spoof", QUERY_TIMEOUT);

    assert_eq!(
        p.query("spoof"),
        shiori_saw(200, "Value: answer spoof\r\n"),
        "待っている番号と違う HOST_RESPONSE は捨てられ、本物の答えが返る"
    );

    send_copydata(
        hwnd_from_u32(p.inbox.as_ref().unwrap().hwnd_u32()),
        hwnd_from_u32(p.parent.hwnd_u32()),
        MsgTag::HostPost,
        b"forged",
        WAIT_BOUND,
    )
    .expect("別の窓から受信窓へ送る");
    assert!(!p.events("inbox_frame_ignored").is_empty());

    assert_eq!(p.event("OnTestPost", "after"), (204, String::new()));
    wait_until("後の post が口に届く", || {
        p.sink.posts().iter().any(|m| m == "after")
    });
    assert_eq!(p.sink.posts(), ["after"]);
    assert_eq!(
        p.query("GET next"),
        shiori_saw(200, "Value: answer GET next\r\n")
    );
    p.unload();
}
