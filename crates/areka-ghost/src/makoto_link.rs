//! MAKOTO の DLL 1 本を受け持つスレッドと、その状態、外から終わらせる手の置き場。

use std::collections::BTreeMap;
use std::fmt;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use areka_actor::spawn_actor;
use areka_shiori_client::CharsetNegotiator;
use areka_shiori_client::makoto::{
    MakotoOutcome, MakotoReply, Unencodable, UnusableReason, build_execute, parse_reply,
};

use crate::makoto_peer::{ExchangeFailure, KillPeer, MakotoPeer};
use crate::makoto_wiring::{LinkPlan, MakotoSide};

const LOG_TARGET: &str = "ghost-makoto";

/// 要求の `Sender` に書く名前。
const SENDER: &str = "areka";

/// DLL 1 本の状態。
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
    /// 最後に届いた結果（仕事の番号と台詞）。待つのは一度に 1 人なので、1 件で足りる。
    ///
    /// DLL が [`LinkState::Gone`] になった後でも取り出せるよう、DLL ごとの記録とは別に持つ。
    result: Option<(u64, String)>,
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
#[cfg_attr(not(test), expect(dead_code, reason = "片付けの手がまだ無い"))]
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

/// 番号だけを書く。状態を読むと鍵を取るので、鍵を持ったまま書式化すると止まる。
impl fmt::Debug for LinkCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LinkCell").field(&self.id).finish()
    }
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
        self.write_with(to, None)
    }

    /// 状態と台詞の結果を一度に書く。状態を書けなければ、結果も置かない。
    fn write_with(
        &self,
        to: LinkState,
        result: Option<(u64, String)>,
    ) -> Result<Written, LinkState> {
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
        if result.is_some() {
            links.result = result;
        }
        self.board.changed.notify_all();
        Ok(Written { from, kill })
    }

    /// 番号 `seq` の仕事の結果を待つ。結果が無いまま DLL を使えなくなったら `None`。
    ///
    /// `links` は呼び手が取った鍵で、待つ間は放す。読み込みも往復も必ず終わりを書くので、上限は置かない。
    fn wait_result(&self, mut links: MutexGuard<'_, Links>, seq: u64) -> Option<String> {
        loop {
            if let Some(script) = links.take_result(seq) {
                return Some(script);
            }
            match links.state(self.id) {
                LinkState::Loading | LinkState::Ready | LinkState::Calling => {}
                LinkState::Unloading
                | LinkState::Disabled
                | LinkState::Abandoned
                | LinkState::Gone => return None,
            }
            links = self
                .board
                .changed
                .wait(links)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    /// DLL が [`LinkState::Gone`] になるのを、`until` まで待つ。
    pub(crate) fn wait_gone(&self, until: Instant) {
        let mut links = self.board.lock();
        while links.state(self.id) != LinkState::Gone {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            // `wait_timeout_while` は、鍵を持ったまま panic した持ち手がいると、最初の知らせで戻る。
            (links, _) = self
                .board
                .changed
                .wait_timeout(links, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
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

    /// 番号 `seq` の仕事の結果を取り出す。状態より先に見れば、外れた DLL の結果も失わない。
    fn take_result(&mut self, seq: u64) -> Option<String> {
        self.result
            .take_if(|(arrived, _)| *arrived == seq)
            .map(|(_, script)| script)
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
pub(crate) enum LinkJob {
    /// 台詞を 1 つ DLL へ通し、結果を [`LinkBoard`] へ置く。
    Execute {
        /// 結果を受け取るときの番号。同じ [`LinkBoard`] の中で使い回さない。
        seq: u64,
        script: String,
        /// 元のイベントの ID（無ければ空）。
        source_id: String,
    },
    /// DLL を降ろして終わる。送り端が全部落ちたときも同じに扱う。
    #[cfg_attr(not(test), expect(dead_code, reason = "片付けの手がまだ無い"))]
    Unload,
}

/// 起こした DLL 1 本。`jobs` を全部落とすと、スレッドは DLL を降ろして終わる。
pub(crate) struct Link {
    pub(crate) cell: LinkCell,
    pub(crate) jobs: Sender<LinkJob>,
}

impl Link {
    /// 台詞を 1 つ DLL へ通し、結果を待つ。DLL を使えなければ `None`。
    pub(crate) fn execute(&self, seq: u64, script: &str, source_id: &str) -> Option<String> {
        let job = LinkJob::Execute {
            seq,
            script: script.to_owned(),
            source_id: source_id.to_owned(),
        };
        self.jobs.send(job).ok()?;
        self.cell.wait_result(self.cell.board.lock(), seq)
    }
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
pub(crate) fn spawn_link(board: &Arc<LinkBoard>, plan: LinkPlan, idle_interval: Duration) -> Link {
    let cell = board.add();
    let name = format!("makoto-{}-{}", plan.side.as_str(), plan.order);
    let gone = GoneOnDrop(cell.clone());
    let (jobs, _) = spawn_actor(&name, move |jobs| {
        run_link(gone, plan, &jobs, idle_interval)
    });
    Link { cell, jobs }
}

/// 落ちるときに [`LinkState::Gone`] を書く番人。スレッドが panic しても、起こせなくても書く。
struct GoneOnDrop(LinkCell);

impl Drop for GoneOnDrop {
    fn drop(&mut self) {
        // 終わりを書くのはこの番人だけなので、断られることは無い。
        let _ = self.0.write(LinkState::Gone);
    }
}

fn run_link(
    // 先に置いたものほど後に落ちる。相手と窓を落とし終えてから `Gone` を書くため、最初に置く。
    gone: GoneOnDrop,
    plan: LinkPlan,
    jobs: &Receiver<LinkJob>,
    idle_interval: Duration,
) {
    let cell = &gone.0;
    let mut negotiator = plan.negotiator;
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
                charset = negotiator.current().name(),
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
            Ok(LinkJob::Execute {
                seq,
                script,
                source_id,
            }) => {
                let source_id = if source_id.is_empty() {
                    "none"
                } else {
                    &source_id
                };
                let call = Call {
                    cell,
                    label: &label,
                    seq,
                    source_id,
                };
                if call.execute(script, peer.as_mut(), &mut negotiator) {
                    continue;
                }
                return;
            }
            Ok(LinkJob::Unload) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        peer.on_idle();
        if peer.exited() {
            if cell.write(LinkState::Disabled).is_err() {
                log_late(&label, "idle");
                return;
            }
            log_disabled(&label, "exited", None);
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

/// 台詞 1 つの往復。
struct Call<'a> {
    cell: &'a LinkCell,
    label: &'a LinkLabel,
    seq: u64,
    source_id: &'a str,
}

impl Call<'_> {
    /// 台詞を DLL へ通し、結果と状態を書く。DLL をまだ使えるなら真を返す。
    fn execute(
        &self,
        script: String,
        peer: &mut dyn MakotoPeer,
        negotiator: &mut CharsetNegotiator,
    ) -> bool {
        let Self {
            label, source_id, ..
        } = *self;
        if self.cell.write(LinkState::Calling).is_err() {
            log_late(label, "request");
            return false;
        }
        let charset = negotiator.current();
        let request = match build_execute(SENDER, &script, charset) {
            Ok(request) => request,
            Err(Unencodable(count)) => {
                if self.finish(LinkState::Ready, script).is_none() {
                    return false;
                }
                link_log!(
                    warn,
                    label,
                    event = "makoto_unencodable",
                    source_id,
                    charset = charset.name(),
                    count,
                    "台詞に送る文字コードで表せない文字があるので、DLL を呼ばずに元の台詞を使う"
                );
                return true;
            }
        };
        if request.removed > 0 {
            link_log!(
                debug,
                label,
                event = "makoto_script_sanitized",
                source_id,
                removed = request.removed,
                "台詞から CR・LF・NUL を除いて送る"
            );
        }

        let response = match peer.exchange(&request.bytes) {
            Ok(response) => response,
            Err(failure) => {
                self.disable(script, &failure);
                return false;
            }
        };
        let MakotoReply {
            outcome,
            charset_header,
            decode_had_errors,
        } = parse_reply(&response, negotiator.policy());
        let (result, unused) = match outcome {
            MakotoOutcome::Translated(translated) => (translated, None),
            unused => (script, Some(unused)),
        };
        if self.finish(LinkState::Ready, result).is_none() {
            return false;
        }
        negotiator.note_response(charset_header.as_deref(), decode_had_errors);
        match unused {
            Some(MakotoOutcome::NoContent) => link_log!(
                debug,
                label,
                event = "makoto_no_content",
                source_id,
                "DLL が台詞を変えなかった"
            ),
            Some(MakotoOutcome::Unusable(why)) => {
                let (reason, status) = match why {
                    UnusableReason::NotMakoto => ("not_makoto", None),
                    UnusableReason::Status(status) => ("status", Some(status)),
                    UnusableReason::NoString => ("no_string", None),
                };
                link_log!(
                    warn,
                    label,
                    event = "makoto_reply_unusable",
                    source_id,
                    reason,
                    status,
                    "DLL の応答を使えないので、元の台詞を使う"
                );
            }
            Some(MakotoOutcome::Translated(_)) | None => {}
        }
        true
    }

    /// 結果と状態を書く。期限で切られた後なら、捨てたことを残して `None` を返す。
    fn finish(&self, to: LinkState, result: String) -> Option<Written> {
        let written = self.cell.write_with(to, Some((self.seq, result))).ok();
        if written.is_none() {
            log_late(self.label, "request");
        }
        written
    }

    /// 往復に失敗した DLL を外し、まだ動いていれば終わらせる。
    fn disable(&self, script: String, failure: &ExchangeFailure) {
        let Some(written) = self.finish(LinkState::Disabled, script) else {
            return;
        };
        let (reason, detail) = match failure {
            ExchangeFailure::Exited => ("exited", None),
            ExchangeFailure::TimedOut => ("timeout", None),
            ExchangeFailure::Broken(detail) => ("transport", Some(detail.as_str())),
        };
        log_disabled(self.label, reason, detail);
        if *failure != ExchangeFailure::Exited {
            kill_peer(self.label, written.kill);
        }
    }
}

/// DLL を鎖から外したことを残す。`Disabled` を書けた側だけが呼ぶ。
fn log_disabled(label: &LinkLabel, reason: &'static str, detail: Option<&str>) {
    link_log!(
        error,
        label,
        event = "makoto_dll_disabled",
        reason,
        detail,
        "MAKOTO の DLL を使えなくなったので、鎖から外す"
    );
}

/// 相手を終わらせる。鍵を放してから呼ぶ。
fn kill_peer(label: &LinkLabel, kill: Option<KillPeer>) {
    let killed = kill.map_or_else(|| Err("no kill handle".to_owned()), |kill| kill());
    if let Err(detail) = killed {
        link_log!(
            warn,
            label,
            event = "makoto_kill_failed",
            detail = detail.as_str(),
            "MAKOTO の補助のプロセスを終わらせられなかった"
        );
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
