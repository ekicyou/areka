//! 偽の MAKOTO の DLL（兄弟のテストが分け合う）。合図で止め、放し、呼ばれた回数を数える。

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use areka_shiori_client::{Charset, CharsetNegotiator};

use crate::makoto_peer::{
    ExchangeFailure, KillPeer, LoadStage, MakotoConnector, MakotoLoadFailure, MakotoPeer,
};
use crate::makoto_wiring::{LinkPlan, MakotoSide};

/// 合図を待つ上限。越えたらテストを失敗させる。
const PATIENCE: Duration = Duration::from_secs(30);

/// 偽の DLL が受けた呼び出し。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FakeCall {
    /// 相手を起こす直前（終わらせる手はまだ無い）。
    Spawn,
    /// 終わらせる手を据えた後の読み込み。
    Load,
    Exchange,
    Idle,
    Unload,
    /// 接続のスレッドが相手を落とすところ。相手が終わった後でも止まる。
    Drop,
    Kill,
}

#[derive(Default)]
struct FakeState {
    calls: Vec<FakeCall>,
    hang_at: Option<FakeCall>,
    fail_at: Option<FakeCall>,
    panic_at: Option<FakeCall>,
    hanging: bool,
    /// 放した回数。同じ呼び出しを止め直しても、前に放した分は止まったままにならない。
    releases: u64,
    /// 相手のプロセスが終わっているか（自分から終わった場合と、終わらされた場合）。
    ended: bool,
}

impl FakeState {
    fn end(&mut self) {
        self.ended = true;
        self.hanging = false;
    }
}

type Reply = Box<dyn FnMut(&[u8]) -> Result<Vec<u8>, ExchangeFailure> + Send>;

struct FakeInner {
    state: Mutex<FakeState>,
    changed: Condvar,
    reply: Mutex<Reply>,
}

/// 偽の DLL の操り手（複製しても同じ DLL を指す）。
#[derive(Clone)]
pub(crate) struct FakeDll(Arc<FakeInner>);

impl FakeDll {
    /// `reply` が往復の答えを決める。
    pub(crate) fn new(
        reply: impl FnMut(&[u8]) -> Result<Vec<u8>, ExchangeFailure> + Send + 'static,
    ) -> Self {
        Self(Arc::new(FakeInner {
            state: Mutex::default(),
            changed: Condvar::new(),
            reply: Mutex::new(Box::new(reply)),
        }))
    }

    /// 次からの `call` を、[`Self::release`] か終わらせる手が来るまで止める。
    ///
    /// 止まっている呼び出しが在れば、先に放しておく。
    pub(crate) fn hang_at(&self, call: FakeCall) {
        let mut state = self.lock();
        let hanging = state.hanging;
        state.hang_at = Some(call);
        drop(state);
        assert!(!hanging, "release the hanging call before {call:?}");
    }

    /// 呼び出しが止まるまで待つ。
    pub(crate) fn wait_hanging(&self) {
        let (state, _) = self
            .0
            .changed
            .wait_timeout_while(self.lock(), PATIENCE, |state| !state.hanging)
            .unwrap();
        let (hanging, calls) = (state.hanging, state.calls.clone());
        drop(state);
        assert!(hanging, "the fake DLL never hung; calls: {calls:?}");
    }

    /// 止まっている呼び出しを放し、もう止めない。
    pub(crate) fn release(&self) {
        let mut state = self.lock();
        state.hang_at = None;
        state.hanging = false;
        state.releases += 1;
        self.0.changed.notify_all();
    }

    /// 次からの `call`（読み込み・降ろし・終わらせる手）を失敗させる。
    pub(crate) fn fail_at(&self, call: FakeCall) {
        self.lock().fail_at = Some(call);
    }

    /// 次からの `call` を、止まる番ならその後で、panic させる。
    pub(crate) fn panic_at(&self, call: FakeCall) {
        self.lock().panic_at = Some(call);
    }

    /// 相手が自分から終わる（終わらせる手は数えない）。
    pub(crate) fn exit(&self) {
        self.lock().end();
        self.0.changed.notify_all();
    }

    /// `call` が呼ばれた回数。
    pub(crate) fn count(&self, call: FakeCall) -> usize {
        self.lock().calls.iter().filter(|c| **c == call).count()
    }

    /// `call` が呼ばれるまで待つ。
    pub(crate) fn wait_called(&self, call: FakeCall) {
        let (state, _) = self
            .0
            .changed
            .wait_timeout_while(self.lock(), PATIENCE, |state| !state.calls.contains(&call))
            .unwrap();
        let calls = state.calls.clone();
        drop(state);
        assert!(calls.contains(&call), "never called {call:?}: {calls:?}");
    }

    /// この DLL を読み込む手。
    pub(crate) fn connector(&self) -> MakotoConnector {
        let dll = self.clone();
        Box::new(move |slot| {
            dll.enter(FakeCall::Spawn);
            let kill = dll.kill_peer();
            if slot.install(Arc::clone(&kill)).is_err() {
                kill().expect("the fake kill never fails");
            }
            let (stage, detail) = if dll.enter(FakeCall::Load) {
                (LoadStage::Handshake, "ended while loading")
            } else if dll.fails(FakeCall::Load) {
                (LoadStage::LoadRefused, "refused to load")
            } else {
                return Ok(Box::new(FakePeer(dll)));
            };
            Err(MakotoLoadFailure {
                stage,
                detail: detail.to_owned(),
            })
        })
    }

    fn kill_peer(&self) -> KillPeer {
        let dll = self.clone();
        Arc::new(move || {
            let mut state = dll.lock();
            state.calls.push(FakeCall::Kill);
            if state.fail_at == Some(FakeCall::Kill) {
                return Err("refused to end".to_owned());
            }
            state.end();
            dll.0.changed.notify_all();
            Ok(())
        })
    }

    fn fails(&self, call: FakeCall) -> bool {
        self.lock().fail_at == Some(call)
    }

    /// 呼び出しを覚え、止める番なら止まる。相手が終わっていれば真を返す。
    fn enter(&self, call: FakeCall) -> bool {
        let mut state = self.lock();
        state.calls.push(call);
        let let_go = |state: &FakeState| state.ended && call != FakeCall::Drop;
        let hangs = state.hang_at == Some(call) && !let_go(&state);
        state.hanging |= hangs;
        let releases = state.releases;
        self.0.changed.notify_all();
        let (state, timeout) = self
            .0
            .changed
            .wait_timeout_while(state, PATIENCE, |s| {
                hangs && s.releases == releases && !let_go(s)
            })
            .unwrap();
        let (ended, panics) = (state.ended, state.panic_at == Some(call));
        drop(state);
        assert!(!timeout.timed_out(), "nobody released {call:?}");
        assert!(!panics, "the fake DLL was told to panic at {call:?}");
        ended
    }

    fn lock(&self) -> MutexGuard<'_, FakeState> {
        self.0.state.lock().unwrap()
    }
}

/// 届いた台詞を `change` で変えて返す DLL。
pub(crate) fn changing(change: impl Fn(&str) -> String + Send + 'static) -> FakeDll {
    FakeDll::new(move |request| {
        let request = str::from_utf8(request).expect("UTF-8 request");
        let script = request
            .lines()
            .find_map(|line| line.strip_prefix("String: "))
            .expect("the request carries a script");
        Ok(format!("MAKOTO/2.0 200 OK\r\nString: {}\r\n\r\n", change(script)).into_bytes())
    })
}

/// 届いた台詞の末尾に `tail` を足して返す DLL。
pub(crate) fn appending(tail: &'static str) -> FakeDll {
    changing(move |script| format!("{script}{tail}"))
}

/// 偽の DLL 1 本の材料（名前は順番から付ける）。
pub(crate) fn plan(side: MakotoSide, order: usize, connect: MakotoConnector) -> LinkPlan {
    LinkPlan {
        ghost: "emo".to_owned(),
        side,
        order,
        dll: format!("{order}.dll"),
        dll_path: format!("{order}.dll").into(),
        negotiator: CharsetNegotiator::new(Charset::UTF_8, false),
        charset_source: "default",
        connect,
    }
}

struct FakePeer(FakeDll);

impl MakotoPeer for FakePeer {
    fn exchange(&mut self, request: &[u8]) -> Result<Vec<u8>, ExchangeFailure> {
        if self.0.enter(FakeCall::Exchange) {
            return Err(ExchangeFailure::Exited);
        }
        (self.0.0.reply.lock().unwrap())(request)
    }

    fn exited(&mut self) -> bool {
        self.0.lock().ended
    }

    fn unload(&mut self) -> Result<(), String> {
        if self.0.enter(FakeCall::Unload) {
            return Err("ended while unloading".to_owned());
        }
        if self.0.fails(FakeCall::Unload) {
            return Err("refused to unload".to_owned());
        }
        Ok(())
    }

    fn on_idle(&mut self) {
        self.0.enter(FakeCall::Idle);
    }
}

impl Drop for FakePeer {
    fn drop(&mut self) {
        self.0.enter(FakeCall::Drop);
    }
}
