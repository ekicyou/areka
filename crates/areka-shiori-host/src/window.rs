//! helper の窓（HelperMessageWindow）と札の受け口（handle_message）。

use crate::engine::{EngineLoadError, ShioriEngine};
use crate::log::helper_log;
#[cfg(test)]
use crate::log::take_helper_log;
use crate::relay_host::{QuerySlot, RelayHost};
use crate::uplink::Uplink;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

#[cfg(all(test, target_arch = "x86"))]
use crate::disinherit_std_handles;
use areka_shiori_host_ipc::frames::{self, LoadAck};
use areka_shiori_host_ipc::{
    FramingError, IpcError, MsgTag, copydata_payload, encode_hwnd_le, hwnd_from_u32, read_copydata,
    send_copydata, send_copydata_response,
};
use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_COPYDATA, WM_NULL};
use wintf_winmsg_executor::util::{Window, WindowMessage, WindowType};
#[cfg(test)]
use wintf_winmsg_executor::{FilterResult, MessageLoop};

/// 応答送出 `SendMessageTimeoutW` の上限時間。
///
/// ハングした peer でも上限時間で戻るための上限。RESPONSE 返送は同期送出で即完了するので短めで足りる。
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

/// unload-ack の 1 byte（unload を済ませて終わりに入った）。
const UNLOAD_ACK: u8 = 1;

/// 送りの列の流し切りの上限。
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

/// post・log の 1 通の送りの上限が、問い合わせの上限より長い分。
const UPLINK_MARGIN: Duration = Duration::from_secs(5);

/// SHIORI がパニックした後に輪を抜けるときの終了コード。
const EXIT_POISONED: i32 = 3;

/// REQUEST を駆動できなかったとき RESPONSE で返す、識別可能なエラーバイト列。
///
/// echo でも空でもなく error status の SHIORI/3.0 応答にして、host の codec が SHIORI エラーと
/// 読めるようにする。新しい `MsgTag` は足さない。
pub(crate) const REQUEST_ERROR_RESPONSE: &[u8] = b"SHIORI/3.0 500 Internal Server Error\r\n\r\n";

/// 応答（`MsgTag::Response`）の送出の失敗を、生の last error と一緒に行へ残す。
///
/// `SendMessageTimeoutW` の戻り 0 は `IpcError::SendFailed` に潰れて由来が見分けられない
/// （期限切れ＝last error 1460 は `IpcError::Timeout` で別に届く）。応答方向は `SMTO_ABORTIFHUNG` を
/// 付けないので、last error 0 の失敗はその旗以外の原因を疑う手がかりになる。
fn log_response_send_failure(what: &str, e: &IpcError) {
    // SAFETY: Win32 境界。直前の送出呼び出しが残したスレッド局所のエラー値を読むだけ。
    let last_error = unsafe { GetLastError() }.0;
    helper_log(&format!(
        "[helper] {what} 送出失敗（観測）: {e:?} / last_error={last_error}"
    ));
}

/// 自窓へ `PostMessageW(WM_NULL)` を置き、メッセージループを起こす。
/// 置けなければ `[helper]` の行で書いて偽を返す。
pub(crate) fn wake_self(hwnd: *mut c_void) -> bool {
    // SAFETY: WM_NULL(0) は無害な起こし用メッセージ。無効な窓なら失敗は Err で返る。
    match unsafe { PostMessageW(Some(HWND(hwnd)), 0, WPARAM(0), LPARAM(0)) } {
        Ok(()) => true,
        Err(e) => {
            helper_log(&format!(
                "[helper] 自窓を起こせない（PostMessageW 失敗）: {e}"
            ));
            false
        }
    }
}

/// inbound WM_COPYDATA の framing 検証の結果に応じて WndProc が取る動作。
///
/// 実窓なしで単体検証できるよう、窓・FFI から切り離した [`classify_inbound`] が算出し、
/// 副作用（送出・カウンタ更新）は WndProc が行う。
#[derive(Debug, Clone, PartialEq, Eq)]
enum InboundAction {
    /// `Request` を受領。request バイト列を運ぶだけで、SHIORI の駆動は `handle_message` の `Reply` の腕が行う。
    Reply(Vec<u8>),
    /// `Load` を受領＝SHIORI ロードのトリガ。中身は受信窓の HWND（パスは arg/env の `load_dir`）。
    TriggerLoad(Vec<u8>),
    /// `HostResponse` を受領＝問い合わせへの答え。
    HostResponse(Vec<u8>),
    /// `Unload` を受領＝正規の正常終了経路のトリガ。ペイロードの有無を問わずこの動作になる。
    /// DLL の呼び出しの最中に来たときは ack `[1]` を先に返し、`close` 以降は呼び出しが戻ってから行う。
    TriggerUnload,
    /// framing 上は正当だが helper が応答しないタグ（`Hello`/`Response`/親へ向かう札）。crash させず記録のみ。
    IgnoreKnown(MsgTag),
    /// 未知タグ・長さ不整合などの不正フレーム。crash させず記録のみで、上位へ渡さない。
    IgnoreBad(FramingError),
}

/// inbound WM_COPYDATA の生値（tag 生値・宣言長・実データ）を [`InboundAction`] へ写像する純関数。
/// framing 検証は `areka-shiori-host-ipc::copydata_payload` に任せる。
fn classify_inbound(dw_data: usize, declared_len: usize, data: Vec<u8>) -> InboundAction {
    // `copydata_payload` は渡したバイト列をそのまま返すので、受け取った Vec を写さずに渡す。
    match copydata_payload(dw_data, declared_len, &data).map(|(tag, _)| tag) {
        Ok(MsgTag::Request) => InboundAction::Reply(data),
        Ok(MsgTag::Load) => InboundAction::TriggerLoad(data),
        Ok(MsgTag::HostResponse) => InboundAction::HostResponse(data),
        Ok(MsgTag::Unload) => InboundAction::TriggerUnload,
        Ok(tag) => InboundAction::IgnoreKnown(tag),
        Err(err) => InboundAction::IgnoreBad(err),
    }
}

/// WndProc と外側で共有する helper 窓の状態。
///
/// `Window<S>` が `state: S` を窓と同居させ WndProc へ `Pin<&S>` で渡すので、`Rc` も GWLP_USERDATA も
/// 要らない。single-in-flight・単一 UI スレッドなので内部可変は [`Cell`] で足りる。
struct HelperShared {
    /// 親のメッセージ窓 HWND（u32 ワイヤ値）。HELLO と RESPONSE の宛先。
    parent_hwnd: u32,
    /// ロード対象のリソース根（arg2/`AREKA_SHIORI_LOAD_DIR`）。DLL の場所と flat-C `load` の引数に使う。
    load_dir: PathBuf,
    /// SHIORI 名（arg3/`AREKA_SHIORI_NAME`）。descript.txt を解釈せずそのまま使う。
    shiori_name: String,
    /// 同期の問い合わせ 1 つの上限（`RelayHost` と送りの列へ渡す）。
    query_timeout: Duration,
    /// 読んだ SHIORI。再入規律: この borrow を送出関数（ブロッキング SMTO で WndProc が再入しうる）越しに
    /// 保持しない。SHIORI の呼び出しの間だけは可変に借りたままで、その間は `in_dll_call` が立っている。
    engine: RefCell<Option<ShioriEngine>>,
    /// 読んだ口の ack。確立後の再 LOAD は読み直さずこれを返す。
    loaded: Cell<Option<LoadAck>>,
    /// 待っている問い合わせの番号と答えの受け皿（`RelayHost` と共に持つ）。
    query: Arc<QuerySlot>,
    /// v4 のときだけ持つ post・log の送りの列。借りを送りの越しに持たない。
    uplink: RefCell<Option<Uplink>>,
    /// `run` が返す終了コード。
    exit_code: Cell<i32>,
    /// 観測カウンタ: 送出した HELLO 数。
    hellos_sent: Cell<u64>,
    /// 観測カウンタ: 受領した REQUEST 数。
    requests_handled: Cell<u64>,
    /// 観測カウンタ: 返送した RESPONSE 数。
    responses_sent: Cell<u64>,
    /// 観測カウンタ: 不正フレーム／未知タグ受領数。
    bad_frames: Cell<u64>,
    /// LOAD 観測カウンタ: `TriggerLoad` 受領数（冪等の再受領も含む）。
    loads_attempted: Cell<u64>,
    /// LOAD 観測カウンタ: ack `[1]`（成功／冪等）送出数。
    load_acks_ok: Cell<u64>,
    /// LOAD 観測カウンタ: ack `[0]`（あらゆる `ProxyError` 失敗）送出数。
    load_acks_fail: Cell<u64>,
    /// 終了要求の印。UNLOAD の腕が立て、main のフィルタが読んで `msg_loop.quit()` する。
    quit_requested: Cell<bool>,
    /// UNLOAD 観測カウンタ: `TriggerUnload` 受領数。
    unloads_handled: Cell<u64>,
    /// DLL を呼んでいる最中か。立っている間の REQUEST は 500、UNLOAD は後回し、`pump` は呼ばない
    /// （DLL を入れ子に呼ばず、`engine` の借りも衝突させない）。
    in_dll_call: Cell<bool>,
    /// DLL の呼び出しの最中に UNLOAD が来た印。呼び出しが戻ったら遅れた応答を送らずに後始末する。
    unload_pending: Cell<bool>,
}

/// `in_dll_call` を立て、戻り方によらず下ろす見張りの値。
struct InDllCall<'a>(&'a Cell<bool>);

impl<'a> InDllCall<'a> {
    fn enter(flag: &'a Cell<bool>) -> Self {
        flag.set(true);
        Self(flag)
    }
}

impl Drop for InDllCall<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

impl HelperShared {
    fn new(
        parent_hwnd: u32,
        load_dir: PathBuf,
        shiori_name: String,
        query_timeout: Duration,
    ) -> Self {
        Self {
            parent_hwnd,
            load_dir,
            shiori_name,
            query_timeout,
            engine: RefCell::new(None),
            loaded: Cell::new(None),
            query: Arc::default(),
            uplink: RefCell::new(None),
            exit_code: Cell::new(0),
            hellos_sent: Cell::new(0),
            requests_handled: Cell::new(0),
            responses_sent: Cell::new(0),
            bad_frames: Cell::new(0),
            loads_attempted: Cell::new(0),
            load_acks_ok: Cell::new(0),
            load_acks_fail: Cell::new(0),
            quit_requested: Cell::new(false),
            unloads_handled: Cell::new(0),
            in_dll_call: Cell::new(false),
            unload_pending: Cell::new(false),
        }
    }
}

/// 送りの列を上限まで流し切る。間に合わなければ捨てた数を行に残して先へ進む。
fn flush(uplink: &Uplink) {
    if let Err(dropped) = uplink.flush(FLUSH_TIMEOUT) {
        helper_log(&format!(
            "[helper] 送りの列の流し切りが {FLUSH_TIMEOUT:?} に間に合わず {} 通を捨てた",
            dropped.count
        ));
    }
}

/// SHIORI を外し、送りの列を流し切って落とす。`discard_posts` なら先に post の受付を閉じる。
fn release(s: &HelperShared, discard_posts: bool) {
    let uplink = s.uplink.borrow_mut().take();
    if discard_posts && let Some(u) = &uplink {
        u.close_posts();
    }
    let engine = s.engine.borrow_mut().take();
    if let Some(engine) = engine {
        engine.close();
    }
    if let Some(u) = &uplink {
        flush(u);
    }
}

/// UNLOAD の後始末: SHIORI を外してから終了要求を立てる。返事は [1] のまま。
/// `quit_requested` は後始末が済んでから立てる（DLL のモーダルな窓のループの中で回しを止めない）。
fn close_and_request_quit(s: &HelperShared) {
    release(s, true);
    s.quit_requested.set(true);
}

/// 受け付け済みの post を流す。SHIORI の呼び出しの最中は呼ばない。
fn pump(s: &HelperShared) {
    if s.in_dll_call.get() {
        return;
    }
    if let Some(engine) = s.engine.borrow_mut().as_mut() {
        let _call = InDllCall::enter(&s.in_dll_call);
        engine.pump();
    }
}

/// DLL の呼び出しが戻ったとき、最中に来た UNLOAD があれば後始末して真を返す（呼び手は遅れた応答を
/// 送らない・host はもう待っていない）。ack [1] は UNLOAD の受領のときに返し済み。
/// まだ外側の呼び出しの最中（入れ子の腕）なら何もしない。後始末は外側が戻ってから行う。
fn finish_deferred_unload(s: &HelperShared, self_hwnd: *mut c_void, late: &str) -> bool {
    if !s.unload_pending.get() || s.in_dll_call.get() {
        return false;
    }
    helper_log(&format!(
        "[helper] DLL の呼び出しの最中に来た UNLOAD を後始末する（遅れた {late} は送らない）"
    ));
    close_and_request_quit(s);
    wake_self(self_hwnd);
    true
}

/// 読んだ口に合わせた 500（v4 なら v4 の枠）。
fn error_response(s: &HelperShared) -> Vec<u8> {
    if s.loaded.get() == Some(LoadAck::V4) {
        frames::encode_v4_reply(500, &[])
    } else {
        REQUEST_ERROR_RESPONSE.to_vec()
    }
}

/// 応答を親へ返す。応答方向なのでハング打ち切りの旗を付けず上限時間のみ。
fn send_response(s: &HelperShared, self_hwnd: *mut c_void, what: &str, payload: &[u8]) -> bool {
    match send_copydata_response(
        hwnd_from_u32(s.parent_hwnd),
        self_hwnd,
        MsgTag::Response,
        payload,
        REPLY_TIMEOUT,
    ) {
        Ok(()) => true,
        Err(e) => {
            log_response_send_failure(what, &e);
            false
        }
    }
}

/// LOAD の腕: 受信窓を読み、送りの列と `RelayHost` を組んで SHIORI を読み、流し切ってから読んだ口を返す。
/// 送りの列は v4 のときだけ残す。
fn load(s: &HelperShared, self_hwnd: *mut c_void, payload: &[u8]) -> LoadAck {
    let inbox = frames::decode_load_params(payload).ok().flatten();
    if inbox.is_none() && !payload.is_empty() {
        helper_log(&format!(
            "[helper] LOAD に受信窓が無い（中身 {} バイト）: 問い合わせは 500・post と log はこの行に残す",
            payload.len()
        ));
    }
    let self_u32 = u32::from_le_bytes(encode_hwnd_le(self_hwnd));
    let uplink = inbox.map(|h| Uplink::start(self_u32, h, s.query_timeout + UPLINK_MARGIN));
    let relay = RelayHost::new(
        self_u32,
        inbox,
        Arc::clone(&s.query),
        uplink.as_ref().map(Uplink::sender),
        s.query_timeout,
    );
    // 絶対 DLL パス（DLL 検索パスの曖昧さを避ける）。
    let dll_path = s.load_dir.join(&s.shiori_name);
    let result = {
        let _call = InDllCall::enter(&s.in_dll_call);
        ShioriEngine::load(&dll_path, &s.load_dir, relay)
    };
    let ack = match result {
        Ok((engine, ack)) => {
            *s.engine.borrow_mut() = Some(engine);
            s.loaded.set(Some(ack));
            ack
        }
        Err(e) => {
            // Discover の失敗は engine が書いている。
            if !matches!(e, EngineLoadError::Discover(_)) {
                helper_log(&format!("[helper] LOAD 失敗（ack 0）: {e:?}"));
            }
            LoadAck::Failed
        }
    };
    if let Some(u) = &uplink {
        flush(u);
    }
    if ack == LoadAck::V4 {
        *s.uplink.borrow_mut() = uplink;
    }
    ack
}

/// WndProc 本体。RESPONSE の宛先は起動時に決まった `parent_hwnd`、送信元は `self_hwnd`。
/// 1 通返したらそれ以上の跨プロセス `SendMessage` は発行しない（循環待ちを作らない）。
fn handle_message(s: &HelperShared, self_hwnd: *mut c_void, msg: &WindowMessage) -> Option<isize> {
    if msg.msg == WM_NULL {
        pump(s);
        return None;
    }
    if msg.msg != WM_COPYDATA {
        return None; // None を返すと lib が DefWindowProc へ回す。
    }

    // SAFETY: WM_COPYDATA の lparam は COPYDATASTRUCT を指す（OS 契約）。
    let Some((dw_data, declared_len, payload)) = (unsafe { read_copydata(msg.lparam) }) else {
        s.bad_frames.set(s.bad_frames.get() + 1);
        helper_log("[helper] lparam が空の WM_COPYDATA を受領（無視）");
        return Some(0);
    };

    match classify_inbound(dw_data, declared_len, payload) {
        InboundAction::Reply(request_bytes) => {
            s.requests_handled.set(s.requests_handled.get() + 1);

            // DLL の呼び出しの最中（DLL が helper の窓へ送り返した）なら DLL を入れ子に呼ばず 500。
            // ここでは `engine` を借りない（最中は外側の呼び出しが可変に借りている）。
            let response_bytes: Vec<u8> = if s.in_dll_call.get() {
                helper_log(
                    "[helper] DLL の呼び出しの最中に REQUEST を受領（DLL を入れ子に呼ばず 500 返送）",
                );
                error_response(s)
            } else {
                let mut guard = s.engine.borrow_mut();
                match guard.as_mut() {
                    Some(engine) => {
                        let _call = InDllCall::enter(&s.in_dll_call);
                        engine.request(&request_bytes)
                    }
                    None => {
                        helper_log(
                            "[helper] SHIORI 未確立で REQUEST 受領（観測・500 返送）: Load-before-Request 不変違反",
                        );
                        error_response(s)
                    }
                }
            }; // borrow はここで落ちる。以降の送出は borrow を持たない。
            let poisoned = !s.in_dll_call.get()
                && s.engine
                    .borrow()
                    .as_ref()
                    .is_some_and(ShioriEngine::is_poisoned);
            if poisoned {
                s.exit_code.set(EXIT_POISONED);
            }
            if finish_deferred_unload(s, self_hwnd, "RESPONSE") {
                return Some(0);
            }

            if send_response(s, self_hwnd, "RESPONSE", &response_bytes) {
                s.responses_sent.set(s.responses_sent.get() + 1);
            }
            if poisoned {
                helper_log(
                    "[helper] SHIORI がパニックした: 応答を返した後に外し、終了コード 3 で終わる",
                );
                release(s, false);
                s.quit_requested.set(true);
                wake_self(self_hwnd);
            } else {
                pump(s);
            }
        }
        InboundAction::TriggerLoad(load_payload) => {
            s.loads_attempted.set(s.loads_attempted.get() + 1);

            let ack = match s.loaded.get() {
                Some(ack) => ack,
                None if s.in_dll_call.get() => {
                    helper_log(
                        "[helper] DLL の呼び出しの最中に LOAD を受領（入れ子に読まず ack 0）",
                    );
                    LoadAck::Failed
                }
                None => load(s, self_hwnd, &load_payload),
            };
            // 最中に UNLOAD が来ていれば、読めた SHIORI をそのまま外し、遅れた ack は送らない。
            if finish_deferred_unload(s, self_hwnd, "load-ack") {
                return Some(0);
            }

            if ack == LoadAck::Failed {
                s.load_acks_fail.set(s.load_acks_fail.get() + 1);
            } else {
                s.load_acks_ok.set(s.load_acks_ok.get() + 1);
            }
            // 送出失敗は行に残すだけ（親は timeout で検出する）。
            send_response(s, self_hwnd, "load-ack", &[ack.as_byte()]);
            pump(s);
        }
        InboundAction::HostResponse(frame) => match frames::decode_host_reply(&frame) {
            Ok((seq, status, body)) => {
                if !s.query.deliver(seq, status, body) {
                    helper_log(&format!(
                        "[helper] 待っていない番号 {seq} の HostResponse を捨てた"
                    ));
                }
            }
            Err(e) => helper_log(&format!("[helper] 壊れた HostResponse を捨てた: {e:?}")),
        },
        InboundAction::TriggerUnload => {
            s.unloads_handled.set(s.unloads_handled.get() + 1);
            // DLL の呼び出しの最中なら `engine` に触れず（借りの衝突の元を無くす）印だけ立て、後始末は
            // 呼び出しが戻ってから。返事 [1] は先に返す（host は [1] の後に終わりを待つ）。
            let deferred = s.in_dll_call.get();
            if deferred {
                s.unload_pending.set(true);
                helper_log(
                    "[helper] DLL の呼び出しの最中に UNLOAD を受領（ack[1] を返し、後始末は呼び出しが戻ってから）",
                );
            } else {
                close_and_request_quit(s);
            }
            // ack[1]＝unload 完了・終了系列に入った。送出失敗は行に残すだけ（親は ack timeout で検出する）。
            send_response(s, self_hwnd, "unload-ack", &[UNLOAD_ACK]);
            // posted メッセージで MessageLoop を起こす（sent-message はフィルタに現れない）。
            // 後回しのときは終了要求がまだ無いので、後始末の側で起こす。
            if !deferred {
                wake_self(self_hwnd);
            }
        }
        InboundAction::IgnoreKnown(tag) => {
            helper_log(&format!("[helper] 応答対象外タグ受領（無視）: {tag:?}"));
        }
        InboundAction::IgnoreBad(err) => {
            s.bad_frames.set(s.bad_frames.get() + 1);
            helper_log(&format!("[helper] 不正フレーム受領（無視）: {err}"));
        }
    }
    Some(0)
}

/// message-only 窓を生成し、起動時に親へ HELLO を送る helper の窓。
pub(crate) struct HelperMessageWindow {
    /// Drop で `DestroyWindow`。
    window: Window<HelperShared>,
}

impl HelperMessageWindow {
    /// message-only 窓を生成し、親へ HELLO（自 HWND を u32 LE）を送る。
    pub(crate) fn create(
        parent_hwnd: u32,
        load_dir: PathBuf,
        shiori_name: String,
        query_timeout: Duration,
    ) -> Result<Self, String> {
        let shared = HelperShared::new(parent_hwnd, load_dir, shiori_name, query_timeout);
        // Fn（非 FnMut）なので `new` を使う。
        let window = Window::new(
            WindowType::MessageOnly,
            shared,
            move |state: Pin<&HelperShared>, msg: WindowMessage| -> Option<isize> {
                let self_hwnd = msg.hwnd;
                handle_message(state.get_ref(), self_hwnd, &msg)
            },
        )
        .map_err(|e| format!("message-only 窓の生成に失敗: {e:?}"))?;

        let self_hwnd = window.hwnd();
        let hello_payload = encode_hwnd_le(self_hwnd);
        let target = hwnd_from_u32(parent_hwnd);
        send_copydata(
            target,
            self_hwnd,
            MsgTag::Hello,
            &hello_payload,
            REPLY_TIMEOUT,
        )
        .map_err(|e| format!("HELLO 送出に失敗: {e:?}"))?;
        window
            .state()
            .hellos_sent
            .set(window.state().hellos_sent.get() + 1);

        Ok(Self { window })
    }

    /// 終了要求の印（UNLOAD 受領で立つ）。main のループのフィルタが読む。
    pub(crate) fn quit_requested(&self) -> bool {
        self.window.state().quit_requested.get()
    }

    /// `run` が返す終了コード（SHIORI がパニックした後は 3）。
    pub(crate) fn exit_code(&self) -> i32 {
        self.window.state().exit_code.get()
    }

    /// 自窓 HWND（loopback セルフテストからの観測用）。
    #[cfg(test)]
    fn hwnd(&self) -> *mut c_void {
        self.window.hwnd()
    }

    /// 共有状態（観測カウンタ）への参照（loopback セルフテストからの観測用）。
    #[cfg(test)]
    fn shared(&self) -> Pin<&HelperShared> {
        self.window.state()
    }
}

#[cfg(test)]
#[path = "window_classify_tests.rs"]
mod classify_tests;

#[cfg(test)]
#[path = "window_load_ack_tests.rs"]
mod load_ack_tests;

#[cfg(test)]
#[path = "window_loopback_tests.rs"]
mod loopback_tests;

// 約 42 秒の檻。判定は OS の振る舞いで CPU の種類に依らないため、helper を配る i686 の段でだけ走らせる
// （x64 のワークスペース全テストで同じ 42 秒を重ねて払わない）。
#[cfg(all(test, target_arch = "x86"))]
#[path = "window_response_flavor_hung_cage_tests.rs"]
mod response_flavor_hung_cage_tests;

#[cfg(test)]
#[path = "window_v4_tests.rs"]
mod v4_tests;
