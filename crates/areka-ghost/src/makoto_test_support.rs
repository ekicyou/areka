//! 偽の MAKOTO の DLL（兄弟のテストが分け合う）。合図で止め、放し、呼ばれた回数を数える。

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use crate::makoto_peer::{
    ExchangeFailure, KillPeer, LoadStage, MakotoConnector, MakotoLoadFailure, MakotoPeer,
};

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
    Kill,
}

#[derive(Default)]
struct FakeState {
    calls: Vec<FakeCall>,
    hang_at: Option<FakeCall>,
    hanging: bool,
    /// 放した回数。同じ呼び出しを止め直しても、前に放した分は止まったままにならない。
    releases: u64,
    killed: bool,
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

    /// `call` が呼ばれた回数。
    pub(crate) fn count(&self, call: FakeCall) -> usize {
        self.lock().calls.iter().filter(|c| **c == call).count()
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
            if dll.enter(FakeCall::Load) {
                return Err(MakotoLoadFailure {
                    stage: LoadStage::Handshake,
                    detail: "killed while loading".to_owned(),
                });
            }
            Ok(Box::new(FakePeer(dll)))
        })
    }

    fn kill_peer(&self) -> KillPeer {
        let dll = self.clone();
        Arc::new(move || {
            let mut state = dll.lock();
            state.calls.push(FakeCall::Kill);
            state.killed = true;
            state.hanging = false;
            dll.0.changed.notify_all();
            Ok(())
        })
    }

    /// 呼び出しを覚え、止める番なら止まる。終わらされていれば真を返す。
    fn enter(&self, call: FakeCall) -> bool {
        let mut state = self.lock();
        state.calls.push(call);
        let hangs = state.hang_at == Some(call) && !state.killed;
        state.hanging |= hangs;
        let releases = state.releases;
        self.0.changed.notify_all();
        let (state, timeout) = self
            .0
            .changed
            .wait_timeout_while(state, PATIENCE, |s| {
                hangs && s.releases == releases && !s.killed
            })
            .unwrap();
        let killed = state.killed;
        drop(state);
        assert!(!timeout.timed_out(), "nobody released {call:?}");
        killed
    }

    fn lock(&self) -> MutexGuard<'_, FakeState> {
        self.0.state.lock().unwrap()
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
        self.0.lock().killed
    }

    fn unload(&mut self) -> Result<(), String> {
        if self.0.enter(FakeCall::Unload) {
            return Err("killed while unloading".to_owned());
        }
        Ok(())
    }

    fn on_idle(&mut self) {
        self.0.enter(FakeCall::Idle);
    }
}
