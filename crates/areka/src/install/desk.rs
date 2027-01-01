//! UI 側の窓口。
//!
//! World に触る仕事を 1 か所に集める。窓口 [`InstallDesk`] は World の NonSend・プロセスに 1 つで、
//! ゴーストを起こし直しても作り直さない。取り出しの系 [`drain`] が毎 tick ⑴ 入口（台本の受け口・
//! 選ぶ画面と取得のスレッド）からの生の要求のうち、パスは受付 [`submit`] へ流し、URL は取得の待ち行列へ
//! 積み ⑵ 背景のスレッドの頼み [`DeskAsk`] を捌き ⑶ 手元のイベントの頼み（高々 1 件）を条件を満たせば
//! 送り ⑷ 背景のスレッドが空いていれば次の依頼を、取得のスレッドが空いていれば次の URL を渡し
//! ⑸ 預かった書庫の段を切替の予約の有無で見直す。入れた後の記録（受け皿・バルーンの
//! 記憶・置換語）は反映を待ってから答える。
//! 起動中のゴーストへ入れる一周（預かった書庫と段）は子の `overwrite` が持ち、ここは知らせから
//! 呼ばれる口 [`run_overwrite_between`]・[`on_steady`] と、背景のスレッドの展開の答えの腕を開けるだけ。
//!
//! イベントを送るのは、切替の予約が無い・終了が始まっていない・置き場のゴーストに kanade への
//! 送出端がある tick で、送り先は送る時点の置き場のゴースト。定常かどうかの正本は kanade で、
//! 窓口は旗を持たず定常到達の回数だけを数える: 送り直しの頼みは、前に送った後に定常到達が
//! 届いているときだけ送る。起床の旗は立てない。

use areka_interface::marks::{BootHold, BusyMarks};
use areka_interface::seat_ghost::{seat_ghost, seat_kanade};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SendError, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

use areka_actor::ReplySender;
use areka_kanade::{KanadeMsg, RaiseOutcome, ShioriMethod};
use areka_nar::InstallKind;
use areka_sylphya::{PersistKey, PersistScope, SylphyaPublisher};
use bevy_ecs::world::World;
use wintf::ecs::world::{WakingSender, waking_channel};

use super::ends::ArchiveEnd;
use super::fetch_url::{self, FetchJob, FetchTools};
use super::judge::GhostFacts;
use super::names;
use super::order_seat::{is_gone, order_seat};
use super::pick::{self, PickError};
use super::startup::CarriedInstall;
use super::worker::{DeskAsk, spawn_worker};
use super::{InstallOrder, InstallOrigin, RawInstallRequest, submit};
use crate::shared_shell_users::log_shared_shell_users;
use areka_interface::boot_context::BootContext;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_runtime::shell_balloon_resolve::{record_installed_balloon, record_installed_shell};
use areka_session::exit_wait::{EXIT_WAIT_LIMIT, WorkGate};
use areka_session::ghost_session::seat_current;
use areka_session::ghost_swap::operation;
use areka_session::ghost_switch::{BUSY_INSTALL, record_last_installed, switch_in_flight};
use areka_session::seat_closing::is_app_closing;

/// 手元に置いたイベントの頼み（送る条件がそろうまで待つ）。
pub(super) struct HeldRaise {
    /// 送る先の席（注文の席）。
    pub(super) seat: Option<GhostSeatId>,
    pub(super) id: &'static str,
    references: Vec<String>,
    resend: bool,
    reply: ReplySender<RaiseOutcome>,
}

/// UI 側の窓口（World の NonSend・プロセスに 1 つ）。
pub(crate) struct InstallDesk {
    /// 入口へ配る生の要求の送出端と、その受信端。
    raw_tx: WakingSender<RawInstallRequest>,
    raw_rx: Receiver<RawInstallRequest>,
    /// 待っている依頼（届いた順）。
    pub(super) queue: VecDeque<InstallOrder>,
    /// 背景のスレッドへの依頼の送出端（最初の依頼で起こす・倒れた・居なくなったら捨てて起こし直す）。
    pub(super) worker: Option<Sender<InstallOrder>>,
    /// 背景のスレッドが依頼を扱っている最中か。
    pub(super) busy: bool,
    /// 背景のスレッドが扱っている引き渡しの依頼の札。
    pub(super) running_ticket: Option<u32>,
    /// 終わった引き渡しの依頼の札と終わり方（取り出されるまで、最後の 1 件だけ預かる）。
    pub(super) ticket_ends: Option<(u32, Vec<ArchiveEnd>)>,
    /// 背景のスレッドへ最後に渡した依頼の席。
    pub(super) order_seat: Option<GhostSeatId>,
    /// 背景のスレッドへ最後に渡した依頼の宛先のゴーストの名前（席が降りた後の記録に使う）。
    order_ghost: String,
    /// 背景のスレッドの頼みの送出端（スレッドへ渡す）と、その受信端。
    pub(super) asks_tx: WakingSender<DeskAsk>,
    asks_rx: Receiver<DeskAsk>,
    /// 手元に置いたイベントの頼み（高々 1 件）。
    pub(super) held: Option<HeldRaise>,
    /// 届いた定常到達の回数。
    steady_count: u64,
    /// 最後にイベントを送ったときの定常到達の回数（まだ送っていなければ None）。
    sent_at_steady: Option<u64>,
    /// 終了の待ちへ登記した門（背景のスレッドと共有）。
    pub(super) gate: Arc<WorkGate>,
    /// 選ぶ画面が出ているか（選ぶ画面のスレッドと共有・スレッドが終わると降りる）。
    picking: Arc<AtomicBool>,
    /// 起動中のゴーストへ入れる、預かった書庫と段（高々 1 件・中身は [`overwrite`]）。
    overwrite: Option<overwrite::Pending>,
    /// 取得を待っている URL と頼んだ席（届いた順）。
    pub(super) fetch_queue: VecDeque<(Option<GhostSeatId>, String)>,
    /// 取得のスレッドへの送出端（最初の URL で起こす・倒れたら捨てて起こし直す）。
    fetch_tx: Option<Sender<FetchJob>>,
    /// 取得のスレッドへ渡した URL ごとの、落とした書庫の受信端と頼んだ席（送出端が落ちたら捨てる）。
    pub(super) fetched: Vec<(Option<GhostSeatId>, Receiver<RawInstallRequest>)>,
    /// 取得のスレッドが URL を扱っている最中か。
    fetching: bool,
    /// 終了の待ちへ登記した取得の門（取得のスレッドと共有）。
    fetch_gate: Arc<WorkGate>,
    fetch_tools: FetchTools,
}

impl InstallDesk {
    pub(super) fn new(gate: Arc<WorkGate>, fetch_gate: Arc<WorkGate>) -> Self {
        let (raw_tx, raw_rx) = waking_channel();
        let (asks_tx, asks_rx) = waking_channel();
        InstallDesk {
            raw_tx,
            raw_rx,
            queue: VecDeque::new(),
            worker: None,
            busy: false,
            running_ticket: None,
            ticket_ends: None,
            order_seat: None,
            order_ghost: String::new(),
            asks_tx,
            asks_rx,
            held: None,
            steady_count: 0,
            sent_at_steady: None,
            gate,
            picking: Arc::new(AtomicBool::new(false)),
            overwrite: None,
            fetch_queue: VecDeque::new(),
            fetch_tx: None,
            fetched: Vec::new(),
            fetching: false,
            fetch_gate,
            fetch_tools: FetchTools::real(),
        }
    }

    /// 忙しいか（背景のスレッドが依頼を扱っている・待っている依頼が在る・起動中のゴーストへ入れる書庫を
    /// 預かっている）。
    fn is_busy(&self) -> bool {
        self.busy || !self.queue.is_empty() || self.overwrite.is_some()
    }
}

/// 窓口を借りて `f` を走らせ、戻る前に印を今の値に合わせる。窓口が無ければ `None`。
/// 窓口を書き換える道はここだけにする。
pub(crate) fn with_desk<R>(world: &mut World, f: impl FnOnce(&mut InstallDesk) -> R) -> Option<R> {
    let mut desk = world.get_non_send_mut::<InstallDesk>()?;
    let out = f(&mut desk);
    write_marks(world);
    Some(out)
}

/// 窓口を据え、印を合わせる。
pub(super) fn insert_desk(world: &mut World, desk: InstallDesk) {
    world.insert_non_send(desk);
    write_marks(world);
}

/// 忙しさの印と、起こすのを待たせる印を、窓口の今の値に合わせる（窓口が無ければ下ろす）。
fn write_marks(world: &mut World) {
    let desk = world.get_non_send::<InstallDesk>();
    let busy = desk.is_some_and(|desk| desk.is_busy());
    let hold = desk.and_then(overwrite::boot_hold);
    world
        .get_resource_or_init::<BusyMarks>()
        .set(BUSY_INSTALL, busy);
    world.get_resource_or_init::<BootHold>().0 = hold;
}

/// 窓口が忙しいか（テスト用・窓口が無ければ偽）。印が窓口の答えと食い違っていれば落とす。
#[cfg(test)]
#[track_caller]
pub(crate) fn is_busy(world: &World) -> bool {
    let busy = world
        .get_non_send::<InstallDesk>()
        .is_some_and(|desk| desk.is_busy());
    assert_eq!(
        areka_interface::marks::is_busy(world, BUSY_INSTALL),
        busy,
        "(印, 窓口の答え) が食い違う"
    );
    busy
}

/// 窓口を外し、印を合わせる（テスト用）。
#[cfg(test)]
pub(crate) fn remove_desk_for_test(world: &mut World) {
    world.remove_non_send::<InstallDesk>();
    write_marks(world);
}

/// 取り出しの系（Input の段・`dispatch_pointer_events` の後）。窓口が無ければ無操作。
pub(crate) fn drain(world: &mut World) {
    let Some((mut raws, asks)) = with_desk(world, |desk| {
        let fetched = take_fetched(desk);
        let raws: Vec<(Option<GhostSeatId>, RawInstallRequest)> = desk
            .raw_rx
            .try_iter()
            .map(|raw| (None, raw))
            .chain(fetched)
            .collect();
        let asks: Vec<DeskAsk> = desk.asks_rx.try_iter().collect();
        (raws, asks)
    }) else {
        return;
    };
    raws.extend(
        crate::seat_cues::take::<RawInstallRequest>(world)
            .into_iter()
            .map(|(seat, raw)| (Some(seat), raw)),
    );
    for (seat, raw) in raws {
        match raw {
            RawInstallRequest::Path { path, origin } => {
                submit(
                    world,
                    InstallOrder {
                        archives: vec![path],
                        origin,
                        seat,
                    },
                );
            }
            RawInstallRequest::Url(url) => queue_fetch(world, seat, url),
        }
    }
    for ask in asks {
        answer(world, ask);
    }
    send_held(world);
    hand_next_order(world);
    hand_next_fetch(world);
    overwrite::on_tick(world);
}

/// 席のゴーストが定常に入った知らせを受けた（[`crate::desk_notices`] から）。回数を数え、
/// 預かった書庫の段を進める（展開した結果を返す・預かったままなら切替を頼み直す）。
pub(crate) fn on_steady(world: &mut World) {
    with_desk(world, |desk| desk.steady_count += 1);
    overwrite::on_steady(world);
}

/// 席の切替が、降ろして全窓を閉じた後に起こすのを待っている知らせを受けた。「降ろした」を背景の
/// スレッドへ返す（返せなければ続けて起こす）。
pub(crate) fn run_overwrite_between(world: &mut World, seat: GhostSeatId) {
    overwrite::run_between(world, seat);
}

/// 窓口の生の要求の送出端（窓口が無ければ受信端の無い送出端・テストが席の無い入口として使う）。
#[cfg(test)]
pub(crate) fn raw_sender(world: &World) -> WakingSender<RawInstallRequest> {
    match world.get_non_send::<InstallDesk>() {
        Some(desk) => desk.raw_tx.clone(),
        None => waking_channel().0,
    }
}

/// 依頼を扱っている最中の窓口を据える（テスト用・背景スレッドは起こさない）。
#[cfg(test)]
pub(crate) fn insert_busy_desk_for_test(world: &mut World) {
    let mut desk = InstallDesk::new(Arc::new(WorkGate::default()), Arc::new(WorkGate::default()));
    desk.busy = true;
    insert_desk(world, desk);
}

/// 背景のスレッドの代わりに、渡された依頼の受信端と、窓口への頼みの送出端を返す（テスト用）。
#[cfg(test)]
pub(crate) fn fake_worker_for_test(
    world: &mut World,
) -> (Receiver<InstallOrder>, WakingSender<DeskAsk>) {
    let (worker, orders) = std::sync::mpsc::channel();
    let asks = with_desk(world, |desk| {
        desk.worker = Some(worker);
        desk.asks_tx.clone()
    })
    .expect("窓口は据えてある");
    (orders, asks)
}

/// 窓口を登記した World（テスト用・背景スレッドは起こさない）。取り出しの系を `Input` に足し、
/// 終わりの待ちの門 `install`・`install-fetch` も登記する。
#[cfg(test)]
pub(crate) fn desk_world() -> World {
    let mut world = World::new();
    world.init_resource::<bevy_ecs::schedule::Schedules>();
    super::register(&mut world);
    world
}

/// 取得のスレッドの道具を差し替える（テスト用・偽の作り口と一時フォルダを差す）。
#[cfg(test)]
pub(crate) fn set_fetch_tools_for_test(world: &mut World, tools: FetchTools) {
    with_desk(world, |desk| desk.fetch_tools = tools);
}

/// メニュー「インストール…」を選べるか（窓口が在り・終了が始まっておらず・選ぶ画面が出ていない）。
pub(crate) fn can_pick(world: &World) -> bool {
    world
        .get_non_send::<InstallDesk>()
        .is_some_and(|desk| !desk.gate.is_closing() && !desk.picking.load(Ordering::Acquire))
}

/// メニューの動作: 選ぶ画面のスレッド `install-pick` を起こす（選ばれた書庫は `seat` の注文になる）。出ている最中なら
/// `debug!` で無視し、`AREKA_NO_ALERT` で抑止されていればスレッドを起こさず取り消しと同じに扱う。
pub(crate) fn pick_and_submit(world: &mut World, seat: GhostSeatId) {
    start_pick(
        world,
        Some(seat),
        areka_session::alert::suppressed(),
        pick::pick_archive,
    );
}

/// [`pick_and_submit`] の中身（テストは抑止の判定と選ぶ画面の代わりを差し込む）。起こしたスレッドの
/// 取っ手を返す（本番は持たない）。
fn start_pick<F>(
    world: &mut World,
    seat: Option<GhostSeatId>,
    suppressed: bool,
    pick: F,
) -> Option<JoinHandle<()>>
where
    F: FnOnce() -> Result<Option<PathBuf>, PickError> + Send + 'static,
{
    let seat_tx = seat.and_then(|seat| crate::seat_cues::install_sender(world, seat));
    let Some(desk) = world.get_non_send::<InstallDesk>() else {
        tracing::debug!(
            event = "install_pick_no_desk",
            seat = seat.map(GhostSeatId::get),
            ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
            "[install] 窓口が無いので、ファイルを選ぶ画面を出しません"
        );
        return None;
    };
    let raw_tx = desk.raw_tx.clone();
    spawn_pick(
        &desk.picking,
        &PickLabels {
            thread: "install-pick",
            tag: "[install] ファイル",
            busy: "install_pick_busy",
            suppressed: "install_pick_suppressed",
            failed: "install_pick_failed",
        },
        suppressed,
        pick,
        move |result| {
            send_pick(result, |request| match &seat_tx {
                Some(tx) => tx.send(request).is_ok(),
                None => raw_tx.send(request).is_ok(),
            })
        },
    )
}

/// 選ぶ画面の窓口ごとの名（スレッドの名・記録の頭・記録の語）。
pub(crate) struct PickLabels {
    pub(crate) thread: &'static str,
    pub(crate) tag: &'static str,
    pub(crate) busy: &'static str,
    pub(crate) suppressed: &'static str,
    pub(crate) failed: &'static str,
}

/// 選ぶ画面のスレッドを起こす（インストールと置き場の窓口の共通の口）。出ている最中なら `debug!` で
/// 無視し、抑止のときは出さずに `info!`（理由 `no_alert`）で取り消しと同じに扱う。選ぶ口の結果は
/// 同じスレッドで `send` へ渡す。起こしたスレッドの取っ手を返す。
pub(crate) fn spawn_pick<F, S>(
    picking: &Arc<AtomicBool>,
    labels: &PickLabels,
    suppressed: bool,
    pick: F,
    send: S,
) -> Option<JoinHandle<()>>
where
    F: FnOnce() -> Result<Option<PathBuf>, PickError> + Send + 'static,
    S: FnOnce(Result<Option<PathBuf>, PickError>) + Send + 'static,
{
    let tag = labels.tag;
    if picking.load(Ordering::Acquire) {
        tracing::debug!(
            event = labels.busy,
            "{tag}を選ぶ画面が出ているので、2 つ目は出しません"
        );
        return None;
    }
    if suppressed {
        tracing::info!(
            event = labels.suppressed,
            reason = "no_alert",
            "{tag}を選ぶ画面は、告知が抑止されているので出さずに取り消しと同じに扱います"
        );
        return None;
    }
    picking.store(true, Ordering::Release);
    // 旗はスレッドが終わるとき（panic も含む）と、スレッドを起こせずに閉包が落ちたときに降りる。
    let flag = PickingFlag(picking.clone());
    let spawned = thread::Builder::new()
        .name(labels.thread.to_owned())
        .spawn(move || {
            let _flag = flag;
            send(pick());
        });
    match spawned {
        Ok(handle) => Some(handle),
        Err(err) => {
            tracing::error!(
                event = labels.failed,
                error = %err,
                "{tag}を選ぶ画面のスレッドを起こせません"
            );
            None
        }
    }
}

/// 選ぶ画面が出ている旗（落ちると降りる）。
struct PickingFlag(Arc<AtomicBool>);

impl Drop for PickingFlag {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// 選ぶ画面の結果を窓口へ流す（選ぶ画面のスレッド）。選ばれたら出どころ「メニュー」の生の要求 1 件、
/// 取り消しは `info!`、出せなければ `error!` でどちらも 0 件。
fn send_pick(
    result: Result<Option<PathBuf>, PickError>,
    send: impl FnOnce(RawInstallRequest) -> bool,
) {
    match result {
        Ok(Some(path)) => {
            let shown = path.display().to_string();
            let request = RawInstallRequest::Path {
                path,
                origin: InstallOrigin::Menu,
            };
            if !send(request) {
                tracing::warn!(
                    event = "install_pick_send_failed",
                    path = shown,
                    "[install] 選ばれた書庫を窓口へ送れません（窓口が無い）"
                );
            }
        }
        Ok(None) => tracing::info!(
            event = "install_pick_cancelled",
            "[install] ファイルを選ぶ画面が取り消されました"
        ),
        Err(err) => tracing::error!(
            event = "install_pick_failed",
            error = ?err,
            "[install] ファイルを選ぶ画面を出せません"
        ),
    }
}

/// 終了が始まった: 待っている依頼・手元のイベントの頼み・預かった
/// 書庫を捨てて記録に残す（頼みの返信端を落とすので、背景のスレッドは閉じた扱いで止まる）。件数は
/// まだ始めていない捨てた書庫の数。取得を待っている URL は 1 件ずつ記録して捨て、取得のスレッドへの
/// 送出端を落とす（スレッドは今の取得を終えると抜ける）。
pub(crate) fn discard_for_exit(world: &mut World) {
    let Some((paths, held, overwrite)) = with_desk(world, |desk| {
        desk.fetch_tx = None;
        for (_, url) in desk.fetch_queue.drain(..) {
            record_fetch_abandoned(&url);
        }
        let paths: Vec<PathBuf> = desk.queue.drain(..).flat_map(|o| o.archives).collect();
        (paths, desk.held.take(), overwrite::discard(desk))
    }) else {
        return;
    };
    if paths.is_empty() && held.is_none() && overwrite.is_none() {
        return;
    }
    tracing::warn!(
        event = "install_pending_discarded",
        count = paths.len(),
        paths = ?paths,
        held = held.map(|h| h.id),
        overwrite = ?overwrite,
        "[install] 終了が始まったので、待っている依頼・手元のイベントの頼み・預かった書庫を捨てます"
    );
}

/// 背景のスレッドの頼みを 1 件捌く。終了が始まった後は返信端をそのまま落とす。
fn answer(world: &mut World, ask: DeskAsk) {
    let closing = world.non_send::<InstallDesk>().gate.is_closing();
    match ask {
        DeskAsk::OrderEnds { ticket, ends } => {
            with_desk(world, |desk| {
                desk.running_ticket = None;
                desk.ticket_ends = Some((ticket, ends));
            });
        }
        DeskAsk::OrderDone => {
            with_desk(world, |desk| {
                desk.busy = false;
                desk.running_ticket = None;
            });
        }
        DeskAsk::WorkerPanicked => {
            with_desk(world, |desk| {
                desk.busy = false;
                desk.running_ticket = None;
                desk.worker = None;
            });
            overwrite::on_worker_panicked(world);
        }
        DeskAsk::Extracted { reply } => overwrite::extracted(world, reply),
        DeskAsk::FetchDone { panicked } => {
            with_desk(world, |desk| {
                desk.fetching = false;
                if panicked {
                    desk.fetch_tx = None;
                }
            });
        }
        ask if closing => {
            drop(ask);
            tracing::debug!(
                event = "install_ask_dropped",
                "[install] 終了が始まっているので、背景のスレッドの頼みに答えません"
            );
        }
        DeskAsk::Raise {
            id,
            references,
            resend,
            reply,
        } => {
            let new = HeldRaise {
                seat: order_seat(world),
                id,
                references,
                resend,
                reply,
            };
            if let Some(old) = with_desk(world, |desk| desk.held.replace(new)).flatten() {
                // 背景のスレッドは返事を待って止まるので 2 件目は来ない。来たら古い方を閉じる。
                tracing::warn!(
                    event = "install_raise_replaced",
                    old = old.id,
                    new = id,
                    "[install] 手元のイベントの頼みが 2 件になったので、古い方を閉じます"
                );
            }
        }
        DeskAsk::ExitStarted { reply } => {
            reply_to(reply, is_app_closing(world));
        }
        DeskAsk::Facts { reply } => {
            let facts = ghost_facts(world);
            if facts.is_none() {
                tracing::debug!(
                    event = "install_facts_none",
                    "[install] 起動の文脈か置き場のゴーストが無いので、素性は無しと答えます"
                );
            }
            reply_to(reply, facts);
        }
        DeskAsk::Overwrite {
            archive,
            target_ghost,
            reply,
        } => overwrite::take(world, archive, target_ghost, reply),
        DeskAsk::Record { installed, reply } => {
            tracing::debug!(
                event = "install_record_received",
                record = ?installed,
                "[install] 入れた後の記録を受けました"
            );
            record_installed(world, installed);
            reply_to(reply, ());
        }
    }
}

/// 入れた後の記録: `ghost` は受け皿へ、`balloon` だけなら今のゴーストの「最後に使ったバルーン」の
/// 記憶へフォルダ名を書き、シェル・追加ファイルは置換語だけ（表示は替えない）。シェルとバルーンは
/// `lastinstalled` の控えも置く。フリーシェルは使っている席も記録し、どの席も読み直さない。
/// フォルダ名と名前は背景のスレッドが目録の綴りに直した値をそのまま使う。
/// 最後に今のゴーストの記憶の書き手の反映を上限まで待つ（背景のスレッドへ答えるのはその後）。
pub(super) fn record_installed(world: &mut World, installed: CarriedInstall) {
    if installed.kind == InstallKind::Balloon {
        remember_balloon(world, installed.folder.clone());
    }
    if let Some(dir) = &installed.shared_shell {
        log_shared_shell_users(world, dir, "install", None);
    }
    place_last_installed(world, installed);
    if let Some(runtime) = names::current_runtime(world) {
        settle_record(runtime.sylphya_publisher());
    }
}

/// 今のゴーストの記憶の書き手の反映を、上限まで待つ。待てなければ error を 1 件残して続ける。
pub(super) fn settle_record(publisher: &SylphyaPublisher) {
    if let Err(err) = publisher.barrier_within(EXIT_WAIT_LIMIT) {
        tracing::error!(
            event = "install_record_unsettled",
            error = %err,
            "[install] 今のゴーストの記憶の書き手が止まっているか遅れているので、入れた後の記録の反映を確かめないまま続けます"
        );
    }
}

/// 「最後に入れた物」の受け皿（ゴースト・シェル・バルーン・追加ファイルは無し）と置換語へ置く
/// （窓口の記録と起動の前の控えの引き継ぎの共通の口・記憶へは書かない）。
pub(super) fn place_last_installed(world: &mut World, installed: CarriedInstall) {
    match installed.kind {
        InstallKind::Ghost => record_last_installed(world, installed.folder),
        InstallKind::Balloon => record_installed_balloon(world, installed.folder),
        InstallKind::Shell | InstallKind::FreeShell { .. } => {
            record_installed_shell(world, installed.ghost_folder, installed.folder)
        }
        InstallKind::Supplement => {}
    }
    names::update(world, installed.object_name, installed.ghost_name);
}

/// 今のゴーストの「最後に使ったバルーン」の記憶を書き換える（次に起こしたときから使われる）。
pub(crate) fn remember_balloon(world: &World, folder: String) {
    let Some(runtime) = names::current_runtime(world) else {
        tracing::warn!(
            event = "install_balloon_not_remembered",
            folder = %folder,
            "[install] 今のゴーストが居ないので、入れたバルーンを記憶へ書けません"
        );
        return;
    };
    runtime.sylphya_publisher().persist_put(
        PersistScope::Ghost,
        vec![(PersistKey::LastBalloon, folder.clone())],
    );
    tracing::info!(
        event = "install_balloon_remembered",
        folder = %folder,
        "[install] 今のゴーストの「最後に使ったバルーン」を入れたバルーンへ書き換えるように頼みました"
    );
}

/// 背景のスレッドへ答える（答えられたら真）。スレッドが居なければ記録だけ残す。
fn reply_to<T: Send>(reply: ReplySender<T>, value: T) -> bool {
    let sent = reply.send(value).is_ok();
    if !sent {
        tracing::debug!(
            event = "install_reply_unread",
            "[install] 背景のスレッドが答えを待っていません"
        );
    }
    sent
}

/// 今のゴーストの素性（席の決めと置き場のゴーストから引く・どちらかが無ければ None）。
fn ghost_facts(world: &World) -> Option<GhostFacts> {
    let (ctx, seat) = (world.get_resource::<BootContext>()?, order_seat(world)?);
    let ghost = seat_ghost(world, seat)?;
    let dir = ghost.ghost_dir();
    let folder = seat_current(world, seat)?.ghost.folder.clone();
    let name = ghost
        .names()
        .and_then(|n| n.name.clone())
        .or_else(|| folder.clone())
        .unwrap_or_else(|| dir.display().to_string());
    Some(GhostFacts {
        roots: ctx.roots.clone(),
        dir: dir.to_path_buf(),
        running_dir: folder.as_ref().map(|_| dir.to_path_buf()),
        folder,
        name,
        sakura_name: None,
        install_accept: Vec::new(),
    })
}

/// 手元のイベントの頼みを、条件がそろっていれば注文の席のゴーストへ GET で送る。その席が降りているか、
/// 切り替えなどの途中でないのに kanade が無ければ、記録して捨てる（返信端が落ちるので、背景のスレッドは
/// 閉じた扱いで止まる）。
fn send_held(world: &mut World) {
    let Some(seat) = world
        .get_non_send::<InstallDesk>()
        .and_then(|desk| desk.held.as_ref())
        .and_then(|held| held.seat.or_else(|| order_seat(world)))
    else {
        return;
    };
    if is_gone(world, seat) {
        with_desk(world, |desk| {
            let id = desk.held.take().map(|held| held.id);
            tracing::warn!(
                event = "install_event_seat_gone",
                seat = %seat,
                ghost = desk.order_ghost,
                id,
                "[install] 注文の席のゴーストが降りたので、イベントを捨てます"
            );
        });
        return;
    }
    let switching = switch_in_flight(world, seat).is_some();
    let Some(kanade) = seat_kanade(world, seat).cloned() else {
        if operation(world, seat).is_none() {
            with_desk(world, |desk| {
                let id = desk.held.take().map(|held| held.id);
                tracing::warn!(
                    event = "install_event_no_kanade",
                    seat = %seat,
                    ghost = desk.order_ghost,
                    id,
                    "[install] 注文の席のゴーストに SHIORI の実行部が無いので、イベントを捨てます"
                );
            });
        }
        return;
    };
    let ready = with_desk(world, |desk| {
        if switching || desk.gate.is_closing() {
            return None;
        }
        let steady = desk.steady_count;
        let waiting_steady = desk.sent_at_steady == Some(steady);
        let held = desk.held.take_if(|h| !(h.resend && waiting_steady))?;
        desk.sent_at_steady = Some(steady);
        Some(held)
    });
    let Some(held) = ready.flatten() else {
        return;
    };
    let (id, resend) = (held.id, held.resend);
    let msg = KanadeMsg::RaiseEvent {
        id: id.to_owned(),
        references: held.references,
        method: ShioriMethod::Get,
        reply: Some(held.reply),
    };
    // 送れなければ返信端は落ちるので、背景のスレッドは閉じた扱いで止まる。
    match kanade.send(msg) {
        Ok(()) => tracing::debug!(
            event = "install_event_sent",
            seat = %seat,
            id,
            resend,
            "[install] イベントを今のゴーストへ送りました"
        ),
        Err(_) => tracing::warn!(
            event = "install_event_send_failed",
            seat = %seat,
            id,
            "[install] kanade が止まっているので、イベントを送れません"
        ),
    }
}

/// 背景のスレッドが空いていれば、待っている依頼の先頭を渡す（最初の依頼でスレッドを起こす・倒れた・
/// 居なくなったら次の依頼で起こし直す）。
fn hand_next_order(world: &mut World) {
    let handed = with_desk(world, |desk| {
        if desk.busy || desk.gate.is_closing() {
            return None;
        }
        let order = desk.queue.pop_front()?;
        let worker = desk.worker.get_or_insert_with(|| {
            tracing::debug!(
                event = "install_worker_spawned",
                "[install] 背景のスレッドを起こします"
            );
            // 取っ手は持たない（落としても join しない）。終了で待つのは門の役目。
            spawn_worker(desk.asks_tx.clone(), desk.gate.clone()).0
        });
        let (seat, ticket) = (order.seat, order.origin.ticket());
        let sent = worker.send(order);
        if sent.is_ok() {
            desk.busy = true;
            desk.running_ticket = ticket;
            desk.order_seat = seat;
        } else {
            desk.worker = None;
        }
        Some((seat, sent))
    });
    let Some((seat, sent)) = handed.flatten() else {
        return;
    };
    match sent {
        Ok(()) => {
            let ghost = order_seat(world).map_or("", |s| seat_ghost_name(world, s));
            let ghost = ghost.to_owned();
            with_desk(world, |desk| desk.order_ghost = ghost);
        }
        Err(SendError(order)) => {
            tracing::error!(
                event = "install_worker_gone",
                seat = seat.map(GhostSeatId::get),
                ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
                archives = ?order.archives,
                "[install] 背景のスレッドが居ないので、依頼を扱えません"
            );
        }
    }
}

/// URL を頼んだ席とともに取得の待ち行列の末尾へ積む。終了が始まっていれば積まずに記録だけ残す。
fn queue_fetch(world: &mut World, seat: Option<GhostSeatId>, url: String) {
    with_desk(world, |desk| {
        if desk.gate.is_closing() {
            return record_fetch_abandoned(&url);
        }
        desk.fetch_queue.push_back((seat, url));
    });
}

/// 落とした書庫の生の要求を、頼んだ席を付けて全件取り出す。送出端が落ちた受信端は捨てる。
fn take_fetched(desk: &mut InstallDesk) -> Vec<(Option<GhostSeatId>, RawInstallRequest)> {
    let mut raws = Vec::new();
    desk.fetched.retain(|(seat, rx)| {
        loop {
            match rx.try_recv() {
                Ok(raw) => raws.push((*seat, raw)),
                Err(TryRecvError::Empty) => break true,
                Err(TryRecvError::Disconnected) => break false,
            }
        }
    });
    raws
}

/// 取得のスレッドが空いていれば、待っている URL の先頭を渡す。スレッドが居なければ起こし直し、
/// 起こせなければその URL を捨てて次へ進む。
fn hand_next_fetch(world: &mut World) {
    with_desk(world, hand_fetch);
}

fn hand_fetch(desk: &mut InstallDesk) {
    while !desk.fetching && !desk.gate.is_closing() {
        let Some((seat, url)) = desk.fetch_queue.pop_front() else {
            return;
        };
        let (reply, fetched) = waking_channel();
        desk.fetched.push((seat, fetched));
        let job = match &desk.fetch_tx {
            Some(tx) => match tx.send((url, reply)) {
                Ok(()) => {
                    desk.fetching = true;
                    continue;
                }
                Err(SendError(job)) => job,
            },
            None => (url, reply),
        };
        desk.fetch_tx = fetch_url::spawn_fetcher(
            job,
            desk.fetch_tools.clone(),
            desk.fetch_gate.clone(),
            desk.asks_tx.clone(),
        );
        desk.fetching = desk.fetch_tx.is_some();
    }
}

fn record_fetch_abandoned(url: &str) {
    tracing::warn!(
        event = "install_fetch_abandoned",
        url,
        "[install] 終了が始まったので、取得を待っている URL を捨てます"
    );
}

#[path = "overwrite.rs"]
mod overwrite;

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "desk_notice_tests.rs"]
mod notice_tests;

#[cfg(test)]
#[path = "desk_record_tests.rs"]
mod record_tests;

#[cfg(test)]
#[path = "desk_pick_tests.rs"]
mod pick_tests;

#[cfg(test)]
#[path = "desk_overwrite_tests.rs"]
mod overwrite_tests;

#[cfg(test)]
#[path = "desk_worker_gone_tests.rs"]
mod worker_gone_tests;

#[cfg(test)]
#[path = "fetch_queue_tests.rs"]
mod fetch_queue_tests;

#[cfg(test)]
#[path = "desk_seat_pair_tests.rs"]
mod seat_pair_tests;
