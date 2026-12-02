//! 試験のプロセスの中で helper を回し、v4 の往復と SHIORI からの札を親の受信窓まで通す。
//!
//! 受信窓の記録は受信スレッドで出るので、全スレッドの捕捉で見る。捕捉は共有なので試験は
//! 1 本ずつ順に回し、各試験は自分の始まりより後の記録だけを見る。

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use common::{HANDSHAKE_TIMEOUT, TestRoot};
use log_capture_kit::{CapturedEvent, install_global_capture_all};
use shiori_host32_helper::HelperParams;
use shiori_host32_host::{
    HostAnswer, HostInbox, HostRequestSink, ParentMessageWindow, REQUEST_TIMEOUT,
};
use shiori_host32_ipc::MsgTag;
use shiori_host32_ipc::frames::{
    LoadAck, QUERY_TIMEOUT, V4Method, decode_v4_reply, encode_load_params, encode_v4_call,
};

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
}

impl RecordingSink {
    fn requests(&self) -> Vec<(String, bool)> {
        self.requests.lock().unwrap().clone()
    }

    fn saw_request(&self, text: &str) -> bool {
        self.requests().iter().any(|(t, _)| t == text)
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

    fn log(&self, _level: i32, _message: &str) {}
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + WAIT_BOUND;
    while !done() {
        assert!(Instant::now() < until, "{what} が上限の中で起きない");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// 親の窓・受信窓・別のスレッドの helper を組み、試験用の v4 DLL を v4 で読み終えた形。
/// 落ちる順は helper のスレッド → 受信窓 → 親の窓 → 根。
struct InProc {
    helper: Option<JoinHandle<i32>>,
    inbox: Option<HostInbox>,
    parent: ParentMessageWindow,
    sink: Arc<RecordingSink>,
    log: Arc<Mutex<Vec<CapturedEvent>>>,
    log_from: usize,
    _root: TestRoot,
}

impl InProc {
    fn start(tag: &str, query_timeout: Duration) -> Self {
        let log = install_global_capture_all();
        let log_from = log.lock().unwrap().len();
        let root = TestRoot::new(tag);
        std::fs::copy(
            shiori_v4::locate_built_dll(),
            root.path().join(shiori_v4::DLL_FILE_NAME),
        )
        .expect("copy shiori_v4.dll into load_dir");
        let sink = Arc::new(RecordingSink::default());
        let inbox = HostInbox::start(sink.clone()).expect("受信窓を作れない");
        let parent = ParentMessageWindow::create().expect("親の窓を作れない");
        let params = HelperParams {
            parent_hwnd: parent.hwnd_u32(),
            load_dir: root.path().to_path_buf(),
            shiori_name: shiori_v4::DLL_FILE_NAME.to_string(),
            query_timeout,
        };
        let helper = std::thread::spawn(move || shiori_host32_helper::run(params));
        let helper_hwnd = parent
            .pump_until_hello_or(HANDSHAKE_TIMEOUT)
            .expect("HELLO が届かない");
        inbox.bind_helper(helper_hwnd);
        let ack = parent
            .send_request(
                MsgTag::Load,
                &encode_load_params(Some(inbox.hwnd_u32())),
                REQUEST_TIMEOUT,
            )
            .expect("LOAD の往復");
        assert_eq!(ack, [LoadAck::V4.as_byte()]);
        Self {
            helper: Some(helper),
            inbox: Some(inbox),
            parent,
            sink,
            log,
            log_from,
            _root: root,
        }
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

    fn query(&self, text: &str) -> (i32, String) {
        self.call(&format!("ID: OnTestQuery\r\nReference0: {text}\r\n"))
    }

    fn events(&self, event: &str) -> Vec<CapturedEvent> {
        self.log.lock().unwrap()[self.log_from..]
            .iter()
            .filter(|e| e.field_str("event") == Some(event))
            .cloned()
            .collect()
    }

    fn unload(mut self) {
        let ack = self
            .parent
            .send_request(MsgTag::Unload, &[], REQUEST_TIMEOUT)
            .expect("UNLOAD の往復");
        assert_eq!(ack, UNLOAD_ACK);
        let code = self
            .helper
            .take()
            .unwrap()
            .join()
            .expect("helper のスレッド");
        assert_eq!(code, 0);
        drop(self.inbox.take());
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
