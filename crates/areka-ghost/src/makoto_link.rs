//! MAKOTO の DLL 1 本を受け持つスレッドと、その状態、外から終わらせる手の置き場。

use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use areka_actor::spawn_actor;

use crate::makoto_peer::KillPeer;
use crate::makoto_wiring::{LinkPlan, MakotoSide};

const LOG_TARGET: &str = "ghost-makoto";

/// DLL 1 本の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkState {
    Loading,
    Ready,
    #[cfg_attr(not(test), expect(dead_code, reason = "台詞の往復がまだ無い"))]
    Calling,
    Unloading,
    /// 失敗して外した。もう呼ばない。
    Disabled,
    /// 期限で切った。後から届いた結果は捨てる。
    Abandoned,
    /// 相手も窓も落とし終えた。入れ物はこの DLL を忘れる。
    Gone,
}

impl LinkState {
    fn may_become(self, to: Self) -> bool {
        use LinkState::*;
        match to {
            Loading => false,
            Ready => matches!(self, Loading | Calling),
            Calling | Unloading => self == Ready,
            Disabled => matches!(self, Loading | Ready | Calling),
            // Ready からも切れる。降ろしの頼みが仕事の列にある間に、期限が来ることがある。
            Abandoned => matches!(self, Loading | Ready | Calling | Unloading),
            // どこからでも書ける。スレッドが panic したときも終わりを知らせる。
            Gone => true,
        }
    }
}

struct LinkRecord {
    state: LinkState,
    kill: Option<KillPeer>,
}

#[derive(Default)]
struct Links {
    next_id: u64,
    records: BTreeMap<u64, LinkRecord>,
}

/// 1 体のゴーストの、終わっていない DLL の状態。1 つの鍵と条件変数で守る。
///
/// 鍵を持ったまま、送信・記録・相手の終了をしない。
#[derive(Default)]
pub(crate) struct LinkBoard {
    links: Mutex<Links>,
    changed: Condvar,
}

impl LinkBoard {
    /// DLL を 1 本、`Loading` で足す。
    pub(crate) fn add(self: &Arc<Self>) -> LinkCell {
        let mut links = self.lock();
        let id = links.next_id;
        links.next_id += 1;
        links.records.insert(
            id,
            LinkRecord {
                state: LinkState::Loading,
                kill: None,
            },
        );
        LinkCell {
            board: Arc::clone(self),
            id,
        }
    }

    /// 持ち手が panic しても中身は単純な値なので、そのまま読み書きを続ける。
    fn lock(&self) -> MutexGuard<'_, Links> {
        self.links
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// 状態を書けたときに、書いた側が受け取るもの。
#[cfg_attr(not(test), expect(dead_code, reason = "鎖がまだ無い"))]
pub(crate) struct Written {
    /// 書く前の状態。
    pub(crate) from: LinkState,
    /// 据えてあった終わらせる手。
    pub(crate) kill: Option<KillPeer>,
}

/// [`LinkBoard`] の中の DLL 1 本を指す札（複製しても同じ DLL を指す）。
///
/// 入れ物が忘れた DLL の札は [`LinkState::Gone`] と答える。
#[derive(Clone)]
pub(crate) struct LinkCell {
    board: Arc<LinkBoard>,
    id: u64,
}

impl LinkCell {
    /// 今の状態。
    pub(crate) fn state(&self) -> LinkState {
        self.board.lock().state(self.id)
    }

    /// 状態を書き、待っている側を起こす。先に書いた側が決める。
    ///
    /// 今の状態から `to` へ進めなければ何も変えず、今の状態を `Err` で返す。
    pub(crate) fn write(&self, to: LinkState) -> Result<Written, LinkState> {
        let mut links = self.board.lock();
        let Some(record) = links.records.get_mut(&self.id) else {
            return Err(LinkState::Gone);
        };
        let from = record.state;
        if !from.may_become(to) {
            return Err(from);
        }
        record.state = to;
        let kill = if to == LinkState::Gone {
            links.records.remove(&self.id).and_then(|gone| gone.kill)
        } else {
            record.kill.clone()
        };
        self.board.changed.notify_all();
        Ok(Written { from, kill })
    }

    /// 外から終わらせる手の置き場。
    pub(crate) fn kill_slot(&self) -> KillSlot {
        KillSlot(self.clone())
    }
}

impl Links {
    fn state(&self, id: u64) -> LinkState {
        self.records
            .get(&id)
            .map_or(LinkState::Gone, |record| record.state)
    }
}

/// 外から終わらせる手の置き場。
pub struct KillSlot(LinkCell);

impl KillSlot {
    /// 終わらせる手を据える。
    ///
    /// # Errors
    /// 既に切られていれば据えずに断る。呼び手は、起こした相手をその場で終わらせる。
    pub fn install(&self, kill: KillPeer) -> Result<(), AlreadyAbandoned> {
        let mut links = self.0.board.lock();
        match links.records.get_mut(&self.0.id) {
            Some(record) if record.state == LinkState::Loading => {
                record.kill = Some(kill);
                Ok(())
            }
            _ => Err(AlreadyAbandoned),
        }
    }
}

/// 終わらせる手を据える前に、DLL が切られていた。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyAbandoned;

/// 接続のスレッドへ渡す仕事。
#[cfg_attr(not(test), expect(dead_code, reason = "鎖がまだ無い"))]
pub(crate) enum LinkJob {
    /// DLL を降ろして終わる。送り端が全部落ちたときも同じに扱う。
    Unload,
}

/// 起こした DLL 1 本。`jobs` を全部落とすと、スレッドは DLL を降ろして終わる。
#[cfg_attr(not(test), expect(dead_code, reason = "鎖がまだ無い"))]
pub(crate) struct Link {
    pub(crate) cell: LinkCell,
    pub(crate) jobs: Sender<LinkJob>,
}

/// どの DLL の記録かを示す欄。
struct LinkLabel {
    ghost: String,
    side: MakotoSide,
    dll: String,
}

/// DLL を示す欄を付けて `ghost-makoto` へ記録する。
macro_rules! link_log {
    ($level:ident, $label:expr, $($fields:tt)*) => {
        tracing::$level!(
            target: LOG_TARGET,
            ghost = $label.ghost.as_str(),
            side = $label.side.as_str(),
            dll = $label.dll.as_str(),
            $($fields)*
        )
    };
}

/// DLL 1 本を受け持つスレッドを起こす。読み込みを待たずに戻る。
///
/// `idle_interval` は、手空きの保守と、相手の終わりを確かめる周期。
#[cfg_attr(not(test), expect(dead_code, reason = "鎖がまだ無い"))]
pub(crate) fn spawn_link(board: &Arc<LinkBoard>, plan: LinkPlan, idle_interval: Duration) -> Link {
    let cell = board.add();
    let name = format!("makoto-{}-{}", plan.side.as_str(), plan.order);
    let own_cell = cell.clone();
    let (jobs, _) = spawn_actor(&name, move |jobs| {
        run_link(&own_cell, plan, &jobs, idle_interval);
    });
    Link { cell, jobs }
}

/// 落ちるときに [`LinkState::Gone`] を書く番人。スレッドが panic しても書く。
struct GoneOnDrop<'a>(&'a LinkCell);

impl Drop for GoneOnDrop<'_> {
    fn drop(&mut self) {
        // 終わりを書くのはこの番人だけなので、断られることは無い。
        let _ = self.0.write(LinkState::Gone);
    }
}

fn run_link(cell: &LinkCell, plan: LinkPlan, jobs: &Receiver<LinkJob>, idle_interval: Duration) {
    // 先に置いたものほど後に落ちる。相手と窓を落とし終えてから `Gone` を書くため、最初に置く。
    let _gone = GoneOnDrop(cell);
    let label = LinkLabel {
        ghost: plan.ghost,
        side: plan.side,
        dll: plan.dll,
    };
    // 交渉の状態や補助のプロセスの記録は欄を持たないので、span でも示す。
    let _span = tracing::info_span!(
        target: LOG_TARGET,
        "makoto",
        ghost = label.ghost.as_str(),
        side = label.side.as_str(),
        dll = label.dll.as_str()
    )
    .entered();

    let mut peer = match (plan.connect)(&cell.kill_slot()) {
        Ok(peer) => {
            if cell.write(LinkState::Ready).is_err() {
                log_late(&label, "loading");
                return;
            }
            link_log!(
                info,
                label,
                event = "makoto_loaded",
                order = plan.order,
                charset = plan.negotiator.current().name(),
                charset_source = plan.charset_source,
                "MAKOTO の DLL を読み込んだ"
            );
            peer
        }
        Err(failure) => {
            if cell.write(LinkState::Disabled).is_err() {
                log_late(&label, "loading");
                return;
            }
            link_log!(
                error,
                label,
                event = "makoto_load_failed",
                path = %plan.dll_path.display(),
                stage = failure.stage.as_str(),
                detail = failure.detail.as_str(),
                "MAKOTO の DLL を読み込めないので、鎖から外す"
            );
            return;
        }
    };

    loop {
        match jobs.recv_timeout(idle_interval) {
            Ok(LinkJob::Unload) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        peer.on_idle();
        if peer.exited() {
            if cell.write(LinkState::Disabled).is_err() {
                log_late(&label, "idle");
                return;
            }
            link_log!(
                error,
                label,
                event = "makoto_dll_disabled",
                reason = "exited",
                "MAKOTO の補助のプロセスが終わっていたので、DLL を鎖から外す"
            );
            return;
        }
        if cell.state() == LinkState::Abandoned {
            log_late(&label, "idle");
            return;
        }
    }

    if cell.write(LinkState::Unloading).is_err() {
        log_late(&label, "idle");
        return;
    }
    let unloaded = peer.unload();
    if cell.state() == LinkState::Abandoned {
        log_late(&label, "unloading");
        return;
    }
    match unloaded {
        Ok(()) => link_log!(
            info,
            label,
            event = "makoto_unloaded",
            "MAKOTO の DLL を降ろした"
        ),
        Err(reason) => link_log!(
            warn,
            label,
            event = "makoto_unload_failed",
            reason = reason.as_str(),
            "MAKOTO の DLL を降ろせなかった"
        ),
    }
}

/// 期限で切られた後だったことを残す。切った側がもう記録しているので `debug` にする。
fn log_late(label: &LinkLabel, stage: &'static str) {
    link_log!(
        debug,
        label,
        event = "makoto_late_result",
        stage,
        "期限で切った後に進んだので、結果を捨てる"
    );
}

#[cfg(test)]
#[path = "makoto_link_tests.rs"]
mod makoto_link_tests;
