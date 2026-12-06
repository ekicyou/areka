use super::*;

use std::cell::RefCell;
use std::sync::Once;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Instant;

use areka_shiori_host_ipc::{MsgTag, read_copydata};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
    PostMessageW, PostQuitMessage, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE,
    WM_COPYDATA, WM_DESTROY, WNDCLASSW,
};
use windows::core::w;

const CLASS: windows::core::PCWSTR = w!("areka-shiori-host-uplink-tests");
/// 待つ側の上限。重い負荷でも越えない長さにする。
const BOUND: Duration = Duration::from_secs(10);
/// 止めた受け手への送りが上限で戻るまで。受け手の手続きが始まるまでの遅れより十分長くする
/// （配り始める前に上限が来ると OS が送りを取り消し、受け手は何も読まない）。
const DETACHED_SEND_TIMEOUT: Duration = Duration::from_secs(1);

/// 届いた札（`dwData` と中身）。
type Received = Vec<(usize, Vec<u8>)>;

/// 受け手の手続きの止め方: 入ったら `entered` へ知らせ、`go` が来るか送り手が消えるまで待つ。
struct Gate {
    entered: mpsc::Sender<()>,
    go: mpsc::Receiver<()>,
}

std::thread_local! {
    static RECEIVED: RefCell<Received> = const { RefCell::new(Vec::new()) };
    static GATE: RefCell<Option<Gate>> = const { RefCell::new(None) };
}

unsafe extern "system" fn recording_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COPYDATA => {
            GATE.with(|g| {
                if let Some(gate) = g.borrow().as_ref() {
                    let _ = gate.entered.send(());
                    let _ = gate.go.recv();
                }
            });
            // SAFETY: WM_COPYDATA の配送中に OS が渡した lparam をその中で読む。
            if let Some((dw_data, _, payload)) = unsafe { read_copydata(lparam.0) } {
                RECEIVED.with(|r| r.borrow_mut().push((dw_data, payload)));
            }
            LRESULT(1)
        }
        WM_DESTROY => {
            // SAFETY: Win32 境界。自スレッドのループへ終了を積む。
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: Win32 境界。既定の手続きへ委譲する（WM_CLOSE は窓を壊す）。
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

struct Receiver {
    hwnd: HWND,
    done: mpsc::Receiver<Received>,
    handle: JoinHandle<()>,
}

/// 届いた札を記録する受け手の窓を別スレッドに建てる。`gate` があれば手続きの中で止まる。
fn spawn_receiver(gate: Option<Gate>) -> Receiver {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(recording_wnd_proc),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: Win32 境界。プロセス固有名のクラスを 1 度だけ登録する。
        assert_ne!(unsafe { RegisterClassW(&wc) }, 0, "RegisterClassW");
    });

    let (hwnd_tx, hwnd_rx) = mpsc::channel::<usize>();
    let (done_tx, done) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        GATE.with(|g| *g.borrow_mut() = gate);
        // SAFETY: Win32 境界。message-only 窓を作り、WM_QUIT までこのスレッドで回す。
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                w!("uplink-receiver"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
            .expect("message-only 窓の生成に失敗した");
            hwnd_tx
                .send(hwnd.0 as usize)
                .expect("hwnd の受け手が居ない");
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
        let _ = done_tx.send(RECEIVED.with(|r| r.take()));
    });
    let raw = hwnd_rx.recv_timeout(BOUND).expect("窓が建たなかった");
    Receiver {
        hwnd: HWND(raw as *mut core::ffi::c_void),
        done,
        handle,
    }
}

impl Receiver {
    fn wire(&self) -> u32 {
        self.hwnd.0 as usize as u32
    }

    fn start(&self, send_timeout: Duration) -> Uplink {
        Uplink::start(self.wire(), self.wire(), send_timeout)
    }

    fn close(self) -> Received {
        // SAFETY: Win32 境界。WM_CLOSE → DefWindowProcW が窓を壊し WM_DESTROY で抜ける。
        unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .expect("PostMessageW");
        let received = self
            .done
            .recv_timeout(BOUND)
            .expect("窓のスレッドが上限内に終わらない");
        self.handle.join().expect("窓のスレッドが panic した");
        received
    }
}

/// 止まる受け手と、その手続きに入った知らせ・放す送り口。`go` を落とすと以後は止まらない。
fn stalled_receiver() -> (Receiver, mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (entered_tx, entered) = mpsc::channel();
    let (go, go_rx) = mpsc::channel();
    let receiver = spawn_receiver(Some(Gate {
        entered: entered_tx,
        go: go_rx,
    }));
    (receiver, entered, go)
}

fn post(text: &str) -> (usize, Vec<u8>) {
    (MsgTag::HostPost.as_u32() as usize, text.as_bytes().to_vec())
}

fn log(level: i32, text: &str) -> (usize, Vec<u8>) {
    (
        MsgTag::HostLog.as_u32() as usize,
        frames::encode_host_log(level, text),
    )
}

#[test]
fn items_are_sent_in_queued_order() {
    let receiver = spawn_receiver(None);
    let uplink = receiver.start(BOUND);
    let sender = uplink.sender();
    sender.send(Outbound::Log(1, "a".into()));
    sender.send(Outbound::Post("b".into()));
    sender.send(Outbound::Log(-2, "c".into()));
    let flushed = uplink.flush(BOUND);
    drop(uplink);
    let received = receiver.close();
    assert!(flushed.is_ok(), "受け手が配っていれば流し切れる");
    assert_eq!(received, vec![log(1, "a"), post("b"), log(-2, "c")]);
}

#[test]
fn after_close_posts_posts_are_not_sent_but_logs_are() {
    let (receiver, entered, go) = stalled_receiver();
    let uplink = receiver.start(BOUND);
    let sender = uplink.sender();
    sender.send(Outbound::Log(0, "first".into()));
    entered
        .recv_timeout(BOUND)
        .expect("受け手が手続きに入らない");
    sender.send(Outbound::Post("queued-before-close".into()));
    uplink.close_posts();
    sender.send(Outbound::Post("queued-after-close".into()));
    sender.send(Outbound::Log(0, "last".into()));
    drop(go);
    let flushed = uplink.flush(BOUND);
    drop(uplink);
    let received = receiver.close();
    assert!(flushed.is_ok());
    assert_eq!(received, vec![log(0, "first"), log(0, "last")]);
}

#[test]
fn flush_against_a_stalled_receiver_returns_at_its_limit_with_the_dropped_count() {
    let (receiver, entered, go) = stalled_receiver();
    let uplink = receiver.start(BOUND);
    let sender = uplink.sender();
    sender.send(Outbound::Log(0, "in-flight".into()));
    sender.send(Outbound::Post("waiting-1".into()));
    sender.send(Outbound::Log(0, "waiting-2".into()));
    entered
        .recv_timeout(BOUND)
        .expect("受け手が手続きに入らない");
    let limit = Duration::from_millis(300);
    let begun = Instant::now();
    let flushed = uplink.flush(limit);
    let elapsed = begun.elapsed();
    drop(go);
    drop(uplink);
    let received = receiver.close();
    assert_eq!(flushed.map_err(|d| d.count), Err(2), "送らずに捨てた数");
    assert!(elapsed >= limit, "上限まで待つ: {elapsed:?}");
    assert!(elapsed < BOUND, "上限で戻る: {elapsed:?}");
    assert_eq!(received, vec![log(0, "in-flight")]);
}

#[test]
fn items_queued_after_the_queue_is_closed_are_not_sent() {
    let (receiver, entered, go) = stalled_receiver();
    let uplink = receiver.start(BOUND);
    let sender = uplink.sender();
    sender.send(Outbound::Log(0, "in-flight".into()));
    entered
        .recv_timeout(BOUND)
        .expect("受け手が手続きに入らない");
    assert!(
        uplink.flush(Duration::from_millis(100)).is_err(),
        "止まった受け手へは流し切れず列を閉じる"
    );
    sender.send(Outbound::Post("after-close".into()));
    sender.send(Outbound::Log(0, "after-close".into()));
    drop(go);
    drop(uplink);
    let received = receiver.close();
    assert_eq!(received, vec![log(0, "in-flight")]);
}

#[test]
fn drop_returns_within_about_a_second_while_the_receiver_is_stalled() {
    let (receiver, entered, go) = stalled_receiver();
    let uplink = receiver.start(BOUND);
    uplink.sender().send(Outbound::Post("stuck".into()));
    entered
        .recv_timeout(BOUND)
        .expect("受け手が手続きに入らない");
    let begun = Instant::now();
    drop(uplink);
    let elapsed = begun.elapsed();
    drop(go);
    receiver.close();
    assert!(
        elapsed >= Duration::from_millis(900),
        "S を 1s まで待つ: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "送りの上限（10s）を待たずに戻る: {elapsed:?}"
    );
}

#[test]
fn a_receiver_that_completes_after_a_timed_out_send_reads_the_same_payload() {
    let (receiver, entered, go) = stalled_receiver();
    let uplink = receiver.start(DETACHED_SEND_TIMEOUT);
    uplink
        .sender()
        .send(Outbound::Post("delivered-late".into()));
    entered
        .recv_timeout(BOUND)
        .expect("受け手が手続きに入らない");
    let flushed = uplink.flush(BOUND);
    drop(go);
    drop(uplink);
    let received = receiver.close();
    assert!(
        flushed.is_ok(),
        "送りが上限で戻れば S はその 1 通を終え、列は空になる"
    );
    assert_eq!(received, vec![post("delivered-late")]);
}
