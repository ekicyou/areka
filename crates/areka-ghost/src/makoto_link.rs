//! MAKOTO の DLL 1 本の状態と、外から終わらせる手の置き場。

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use crate::makoto_peer::KillPeer;

/// DLL 1 本の状態。
#[cfg_attr(not(test), expect(dead_code, reason = "接続のスレッドと鎖がまだ無い"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkState {
    Loading,
    Ready,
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
    #[cfg_attr(not(test), expect(dead_code, reason = "接続のスレッドと鎖がまだ無い"))]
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
#[cfg_attr(not(test), expect(dead_code, reason = "接続のスレッドと鎖がまだ無い"))]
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
    #[cfg_attr(not(test), expect(dead_code, reason = "接続のスレッドと鎖がまだ無い"))]
    pub(crate) fn state(&self) -> LinkState {
        self.board.lock().state(self.id)
    }

    /// 状態を書き、待っている側を起こす。先に書いた側が決める。
    ///
    /// 今の状態から `to` へ進めなければ何も変えず、今の状態を `Err` で返す。
    #[cfg_attr(not(test), expect(dead_code, reason = "接続のスレッドと鎖がまだ無い"))]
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
    #[cfg_attr(not(test), expect(dead_code, reason = "接続のスレッドと鎖がまだ無い"))]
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

#[cfg(test)]
#[path = "makoto_link_tests.rs"]
mod makoto_link_tests;
