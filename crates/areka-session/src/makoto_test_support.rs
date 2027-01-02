//! 席のテストが使う偽の MAKOTO の DLL。決めた呼び出しで、終わらせる手が来るまで止まる。

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use areka_ghost::{ExchangeFailure, LinkPlan, MakotoConnector, MakotoHost, MakotoPeer, MakotoSide};
use areka_shiori_client::{Charset, CharsetNegotiator};

/// 合図を待つ上限。終わらせる手が来ない誤りで、テストが永遠に止まるのを防ぐ。
const PATIENCE: Duration = Duration::from_secs(30);

/// 偽の DLL が止まる呼び出し。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HangAt {
    Exchange,
    Unload,
}

#[derive(Default)]
struct FakeState {
    loaded: bool,
    hanging: bool,
    kills: usize,
}

/// 偽の DLL の操り手（複製しても同じ DLL を指す）。
#[derive(Clone)]
pub(crate) struct FakeDll {
    hang_at: HangAt,
    state: Arc<(Mutex<FakeState>, Condvar)>,
}

impl FakeDll {
    /// この DLL を `host` のゴースト側に載せ、読み込みが済むまで待つ。
    pub(crate) fn load_into(host: &Arc<MakotoHost>, ghost: &str, hang_at: HangAt) -> Self {
        let dll = Self {
            hang_at,
            state: Arc::default(),
        };
        let plan = LinkPlan {
            ghost: ghost.to_owned(),
            side: MakotoSide::Ghost,
            order: 1,
            dll: "fake.dll".to_owned(),
            dll_path: "fake.dll".into(),
            negotiator: CharsetNegotiator::new(Charset::UTF_8, false),
            charset_source: "default",
            connect: dll.connector(),
        };
        host.swap(MakotoSide::Ghost, vec![plan])
            .expect("片付けの前なので入れ替えられる");
        assert!(dll.wait(|state| state.loaded), "偽の DLL が読み込まれない");
        dll
    }

    /// 呼び出しが止まるまで待つ。
    pub(crate) fn wait_hanging(&self) {
        assert!(self.wait(|state| state.hanging), "偽の DLL が止まらない");
    }

    /// 終わらせる手が呼ばれた回数。
    pub(crate) fn kills(&self) -> usize {
        self.state.0.lock().unwrap().kills
    }

    fn connector(&self) -> MakotoConnector {
        let dll = self.clone();
        Box::new(move |slot| {
            let killed = dll.clone();
            slot.install(Arc::new(move || {
                killed.update(|state| state.kills += 1);
                Ok(())
            }))
            .expect("読み込みの間は切られない");
            dll.update(|state| state.loaded = true);
            Ok(Box::new(FakePeer(dll)))
        })
    }

    fn update(&self, change: impl FnOnce(&mut FakeState)) {
        change(&mut self.state.0.lock().unwrap());
        self.state.1.notify_all();
    }

    /// `done` になるまで待ち、なったかを返す。
    fn wait(&self, done: impl Fn(&FakeState) -> bool) -> bool {
        let state = self.state.0.lock().unwrap();
        let (_state, timeout) = self
            .state
            .1
            .wait_timeout_while(state, PATIENCE, |state| !done(state))
            .unwrap();
        !timeout.timed_out()
    }

    /// 止まる呼び出しなら、終わらせる手が来るまで止まる。
    fn enter(&self, call: HangAt) {
        if call == self.hang_at {
            self.update(|state| state.hanging = true);
            self.wait(|state| state.kills > 0);
        }
    }
}

struct FakePeer(FakeDll);

impl MakotoPeer for FakePeer {
    fn exchange(&mut self, _request: &[u8]) -> Result<Vec<u8>, ExchangeFailure> {
        self.0.enter(HangAt::Exchange);
        Err(ExchangeFailure::Exited)
    }

    fn exited(&mut self) -> bool {
        self.0.kills() > 0
    }

    fn unload(&mut self) -> Result<(), String> {
        self.0.enter(HangAt::Unload);
        Ok(())
    }
}
