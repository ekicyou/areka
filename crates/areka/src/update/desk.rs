//! UI 側の窓口。
//!
//! 窓口 [`UpdateDesk`] は World の NonSend・プロセスに 1 つで、ゴーストを起こし直しても作り直さない
//! （据えるのは [`super::register`]）。取り出しの系 [`drain`] が毎 tick ⑴ 背景スレッドの頼み
//! [`DeskAsk`] ⑵ 入口からの生の要求 [`RawUpdateRequest`] ⑶ `homeurl` の照会の返事 を順に捌く。
//! 終了が始まったら [`discard_for_exit`] が照会の返事待ちと読み直しの切替の後送りを捨てる（走っている
//! 依頼は門が待つ）。
//!
//! 対象の解決 [`resolve_targets`] は、置き場のゴーストのフォルダ・今のシェルとバルーンの
//! フォルダから今の 3 つを、今のゴーストのシェルとバルーンの一覧（どちらもゴーストの中が先・
//! 根が後）の `name` から `updateother` の名前を引く。

use areka_interface::marks::BusyMarks;
use areka_interface::seat_ghost::{seat_ghost, seat_kanade};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use areka_actor::ReplyReceiver;
use areka_ghost::BasewareRoots;
use areka_ghost::catalog::{descript_name, homeurl};
use areka_ghost::catalog_roots::{balloons_for, is_alias_origin, shells_for};
use areka_kanade::online::OnlineCounter;
use areka_kanade::resources::{ResourceId, ResourceOutcome};
use areka_kanade::{ChangeOrigin, KanadeMsg, ShioriMethod};
use bevy_ecs::world::World;
use wintf::ecs::world::{WakingSender, waking_channel};

use super::refs::{ON_UPDATE_FAILURE, executing_refs};
use super::worker::{DeskAsk, HOMEURL, NewFetch, UpdateJob, spawn_worker, winhttp_fetch};
use super::{
    CURRENT_ALL, RawUpdateRequest, SubmitVerdict, TargetKind, TargetSpec, UpdateReason, UpdateTail,
    trimmed_homeurl,
};
use crate::menu::captions::{QueryReply, send_query};
use crate::shared_shell_users::log_shared_shell_users;
use areka_interface::boot_context::BootContext;
use areka_placement::seat::{GhostSeatId, GhostSeatIndex, seat_ghost_name};
use areka_session::exit_wait::WorkGate;
use areka_session::ghost_session::ghost_seats::orderless_target_seat;
use areka_session::ghost_session::seat_current;
use areka_session::ghost_switch::{
    BUSY_UPDATE, GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch, switch_in_flight,
};

/// UI 側の窓口（World の NonSend・プロセスに 1 つ）。
pub(crate) struct UpdateDesk {
    /// 背景スレッドの頼みの送出端（スレッドへ渡す）と、その受信端。
    asks_tx: WakingSender<DeskAsk>,
    asks_rx: Receiver<DeskAsk>,
    /// 背景スレッドへの仕事の送出端（最初の依頼で 1 度だけ起こす）。
    pub(super) worker: Option<Sender<UpdateJob>>,
    /// 背景スレッドへ渡す取得口の作り方（本番は [`winhttp_fetch`]・テストは起こす前に偽物へ差し替える）。
    pub(super) new_fetch: NewFetch,
    /// 背景スレッドへ渡す通信中の数（本番はプロセスの数・テストは起こす前に自分の数へ差し替える）。
    pub(super) online: &'static OnlineCounter,
    /// 手続きの段。
    pub(super) stage: Stage,
    /// 答え待ちの間に届いた要求の預かり（高々 1 件・対象はまだ解かない）。
    pub(super) held: Option<(GhostSeatId, RawUpdateRequest, UpdateReason)>,
    /// 背景スレッドへ最後に渡した依頼の席（読み直しと後送りの列の宛先）。
    pub(super) order_seat: Option<GhostSeatId>,
    /// 背景スレッドへ最後に渡した依頼の宛先のゴーストの名前（席が降りた後の記録に使う）。
    order_ghost: String,
    /// 終了の待ちへ登記した門（背景スレッドと共有）。
    pub(super) gate: Arc<WorkGate>,
    /// 定常到達のたびに照会した席ごとの SHIORI の `homeurl` の写し（灰色の判定用）。
    ghost_homeurl: BTreeMap<GhostSeatId, String>,
    /// `homeurl` の照会の返事待ち（席ごとに高々 1 件）。
    homeurl_query: Vec<(GhostSeatId, ReplyReceiver<QueryReply>)>,
    /// 受け付けた読み直しのゴーストのフォルダと後送りの列の残り（その切替が終わったら成功した走行の
    /// 残りを消し、列の残りを送る・失敗や中止なら捨てる）。
    pub(super) after_switch: Option<(PathBuf, UpdateTail)>,
}

impl UpdateDesk {
    pub(super) fn new(gate: Arc<WorkGate>) -> Self {
        let (asks_tx, asks_rx) = waking_channel();
        UpdateDesk {
            asks_tx,
            asks_rx,
            worker: None,
            new_fetch: winhttp_fetch(),
            online: default_online(),
            stage: Stage::Idle,
            held: None,
            order_seat: None,
            order_ghost: String::new(),
            gate,
            ghost_homeurl: BTreeMap::new(),
            homeurl_query: Vec::new(),
            after_switch: None,
        }
    }

    /// 更新の実行中か（手続きが走っている・答えを待っている間＝段が `Idle` でないか、読み直しの切替の
    /// 後送りを持っている間）。
    fn is_busy(&self) -> bool {
        self.stage != Stage::Idle || self.after_switch.is_some()
    }
}

/// 窓口を借りて `f` を走らせ、戻る前に印を今の値に合わせる。窓口が無ければ `None`。
/// 窓口を書き換える道はここだけにする。
pub(crate) fn with_desk<R>(world: &mut World, f: impl FnOnce(&mut UpdateDesk) -> R) -> Option<R> {
    let mut desk = world.get_non_send_mut::<UpdateDesk>()?;
    let out = f(&mut desk);
    mark_busy(world);
    Some(out)
}

/// 窓口を据え、印を合わせる。
pub(super) fn insert_desk(world: &mut World, desk: UpdateDesk) {
    world.insert_non_send(desk);
    mark_busy(world);
}

fn mark_busy(world: &mut World) {
    let busy = world
        .get_non_send::<UpdateDesk>()
        .is_some_and(|desk| desk.is_busy());
    world
        .get_resource_or_init::<BusyMarks>()
        .set(BUSY_UPDATE, busy);
}

/// 窓口が忙しいか（テスト用・窓口が無ければ偽）。印が窓口の答えと食い違っていれば落とす。
#[cfg(test)]
#[track_caller]
pub(crate) fn is_busy(world: &World) -> bool {
    let busy = world
        .get_non_send::<UpdateDesk>()
        .is_some_and(|desk| desk.is_busy());
    assert_eq!(
        areka_interface::marks::is_busy(world, BUSY_UPDATE),
        busy,
        "(印, 窓口の答え) が食い違う"
    );
    busy
}

/// 窓口を外し、印を合わせる（テスト用）。
#[cfg(test)]
pub(crate) fn remove_desk_for_test(world: &mut World) {
    world.remove_non_send::<UpdateDesk>();
    mark_busy(world);
}

/// 窓口の通信中の数の既定。本番はプロセスの数。テストのビルドでは、窓口を据えるだけの他のテスト
/// （メニュー・台本の受け口・切替の土台）が背景スレッドを起こしてもプロセスの数に触れないよう、
/// 誰も読まないテスト専用の数にする（読む側のテストは起こす前に自分の数へ差し替える）。
#[cfg(not(test))]
fn default_online() -> &'static OnlineCounter {
    &areka_kanade::online::PROCESS
}

#[cfg(test)]
fn default_online() -> &'static OnlineCounter {
    static UNOBSERVED: OnlineCounter = OnlineCounter::new();
    &UNOBSERVED
}

/// 手続きの段。`Idle`＝走っていない／`AwaitingExec`＝メニューの要求が `OnUpdateProcessExec` の答えを
/// 待っている／`Running`＝標準の手続きが走っている。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    Idle,
    AwaitingExec,
    Running,
}

/// 取り出しの系（Input の段・`dispatch_pointer_events` の後）: 背景スレッドの頼み → 生の要求 →
/// 照会の返事の順に捌く。窓口が無ければ無操作。
pub(crate) fn drain(world: &mut World) {
    let Some(desk) = world.get_non_send::<UpdateDesk>() else {
        return;
    };
    let asks: Vec<DeskAsk> = desk.asks_rx.try_iter().collect();
    let raws = crate::seat_cues::take::<RawUpdateRequest>(world);
    for ask in asks {
        answer(world, ask);
    }
    for (seat, raw) in raws {
        take_raw(world, seat, raw);
    }
    peek_homeurl(world);
}

/// 背景スレッドの頼みを 1 件捌く。`Started`＝答え待ちなら走っているへ移し、預かりを `executing` で
/// 断る（答え待ち以外では無操作）／`OrderDone`＝走っていないへ戻し、預かりを受付に掛け直す（`WorkerPanicked`
/// は加えて送出端を捨て、次の依頼で起こし直す）／
/// `Reload`＝[`reload`]（条件を満たせば同じゴーストへの切替を 1 回頼む）／`ShellChanged`＝依頼の席の
/// ほかに、そのシェルを使っている席を記録する。正しさは段の判定が持ち、頼みと生の要求の届く順に依らない。
fn answer(world: &mut World, ask: DeskAsk) {
    tracing::debug!(event = "update_desk_ask", ask = ?ask, "[update] 背景スレッドの頼みを受けました");
    match ask {
        DeskAsk::Started => {
            let held = with_desk(world, |desk| {
                if desk.stage != Stage::AwaitingExec {
                    return None;
                }
                set_stage(desk, Stage::Running);
                desk.held.take()
            });
            if let Some((seat, raw, reason)) = held.flatten() {
                refuse_executing(world, seat, &raw, reason);
            }
        }
        DeskAsk::OrderDone | DeskAsk::WorkerPanicked => {
            let held = with_desk(world, |desk| {
                if ask == DeskAsk::WorkerPanicked {
                    desk.worker = None;
                }
                set_stage(desk, Stage::Idle);
                desk.held.take()
            });
            if let Some((seat, raw, reason)) = held.flatten() {
                super::submit(world, seat, raw, reason);
            }
        }
        DeskAsk::Reload { ghost_dir, tail } => reload(world, &ghost_dir, tail),
        DeskAsk::ShellChanged { dir } => {
            log_shared_shell_users(world, &dir, "update", order_seat(world));
        }
    }
}

/// 読み直しの頼み: 条件を満たせば既存の切替の入口へ「同じフォルダ・知らせなし・出どころ＝自動・
/// 起動の知らせ＝列の先頭」で 1 回頼み、判定を残す（`Accepted` は `info!`・他は `warn!`）。満たさなければ
/// 理由つきの `warn!(update_reload_skipped)` で頼まない。頼み直しはしない（終了の後に届いた頼みも落とす）。
/// 列の行き先: `Accepted` ならゴーストのフォルダと列の残りを覚え、その切替が終わったら
/// [`on_switch_end`] が残りを消して列の残りを送る／`argv`・`switching`・入口が受け付けない
/// （`Busy`・`NotFound`・`NoContext`）なら列を今のゴーストへ送る／`closing`・`seat_gone`・`other_ghost` なら捨てる。
fn reload(world: &mut World, ghost_dir: &Path, mut tail: UpdateTail) {
    let seat = order_seat(world);
    let ghost = order_ghost(world, seat);
    let folder = match reload_folder(world, seat, ghost_dir) {
        Ok(folder) => folder,
        Err(reason) => {
            tracing::warn!(
                event = "update_reload_skipped",
                seat = seat.map(GhostSeatId::get),
                ghost,
                reason,
                ghost_dir = %ghost_dir.display(),
                "[update] 読み直しの条件を満たさないので、読み直しません（更新した中身は次の起動で効きます）"
            );
            match reason {
                "closing" | "other_ghost" | "seat_gone" => drop_tail(seat, &ghost, &tail, reason),
                _ => send_tail(world, seat, tail, "no_reload"),
            }
            return;
        }
    };
    let head = (!tail.is_empty()).then(|| tail.remove(0));
    let req = SwitchRequest {
        ghost: GhostSpec::Folder(folder.clone()),
        raise_event: false,
        origin: ChangeOrigin::Automatic,
        boot_event: head.clone(),
    };
    let verdict = match seat {
        Some(seat) => request_ghost_switch(world, seat, req),
        None => SwitchVerdict::NoContext,
    };
    if verdict == SwitchVerdict::Accepted {
        with_desk(world, |desk| {
            desk.after_switch = Some((ghost_dir.to_path_buf(), tail));
        });
        tracing::info!(
            event = "update_reload_requested",
            seat = seat.map(GhostSeatId::get),
            ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
            verdict = ?verdict,
            folder = %folder,
            "[update] 更新した中身を読むために、同じゴーストへの切替を頼みました"
        );
    } else {
        tracing::warn!(
            event = "update_reload_requested",
            seat = seat.map(GhostSeatId::get),
            ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
            verdict = ?verdict,
            folder = %folder,
            "[update] 同じゴーストへの切替が受け付けられなかったので、読み直しません"
        );
        tail.splice(0..0, head);
        send_tail(world, seat, tail, "no_reload");
    }
}

/// 後送りの列を席のゴーストへ順に送る（返事を待たない・`refuse_executing` と同じ形）。空なら何もしない。
/// 送れたら `info!(update_tail_sent, when, count)`、送出端が無い・途中で送れなくなったら残りを捨てる。
fn send_tail(world: &World, seat: Option<GhostSeatId>, tail: UpdateTail, when: &'static str) {
    if tail.is_empty() {
        return;
    }
    let Some(kanade) = seat.and_then(|seat| seat_kanade(world, seat)) else {
        return drop_tail(seat, &order_ghost(world, seat), &tail, "no_ghost");
    };
    let count = tail.len();
    let mut rest = tail.into_iter();
    while let Some((id, references)) = rest.next() {
        let raise = KanadeMsg::RaiseEvent {
            id: id.to_owned(),
            references,
            method: ShioriMethod::Get,
            reply: None,
        };
        if kanade.send(raise).is_err() {
            let left: UpdateTail = std::iter::once((id, Vec::new())).chain(rest).collect();
            return drop_tail(seat, &order_ghost(world, seat), &left, "no_ghost");
        }
    }
    tracing::info!(
        event = "update_tail_sent",
        seat = seat.map(GhostSeatId::get),
        ghost = seat.map_or("", |s| seat_ghost_name(world, s)),
        when,
        count,
        "[update] 後送りの列を今のゴーストへ送りました"
    );
}

/// 席 `seat`（ゴースト `ghost`）あての後送りの列を捨てる（空でなければ `warn!(update_tail_dropped, reason)` を 1 件）。
fn drop_tail(
    seat: Option<GhostSeatId>,
    ghost: &str,
    tail: &[(&'static str, Vec<String>)],
    reason: &'static str,
) {
    if tail.is_empty() {
        return;
    }
    let ids: Vec<&str> = tail.iter().map(|(id, _)| *id).collect();
    tracing::warn!(
        event = "update_tail_dropped",
        seat = seat.map(GhostSeatId::get),
        ghost,
        reason,
        ids = ?ids,
        "[update] 後送りの列を捨てます"
    );
}

/// 切替が終わった知らせを受けた（[`crate::desk_notices`] から）。読み直しを覚えていれば、`finished`
/// （頼んだゴーストが定常に入った＝古い SHIORI は降りている）なら成功した走行の残りを消して記録し、
/// 列の残りを新しいゴーストへ送る（`when = "after_switch"`・起動の知らせの台詞の終わりは待たない）。
/// そうでなければ（既定へ戻った・中止）覚えた物を捨てる（残りは次の走行の始めにエンジンが消す／
/// 列は既定ゴーストへ送らず `warn!(update_tail_dropped, reason = "switch_failed")`）。
/// 消せた件数は `info!(update_purge_done)`（0 件なら `debug!`）、
/// 消せなかった物は 1 件ずつ `warn!(update_purge_held)`。
pub(crate) fn on_switch_end(world: &mut World, finished: bool) {
    let Some((dir, rest)) = with_desk(world, |desk| desk.after_switch.take()).flatten() else {
        return;
    };
    if !finished {
        return abandon_reload(&dir, rest.len(), "switch_failed");
    }
    let purge = areka_update::purge_committed(&dir);
    for path in &purge.held {
        tracing::warn!(
            event = "update_purge_held",
            path = %path.display(),
            "[update] 古い SHIORI を降ろした後も更新の残りを消せませんでした（次の走行の始めにもう一度消します）"
        );
    }
    let removed = purge.removed.len();
    if removed > 0 {
        tracing::info!(event = "update_purge_done", removed, dir = %dir.display(), "[update] 読み直しの後に更新の残りを消しました");
    } else {
        tracing::debug!(event = "update_purge_done", removed, dir = %dir.display(), "[update] 読み直しの後に消す更新の残りはありませんでした");
    }
    send_tail(world, order_seat(world), rest, "after_switch");
}

/// 背景スレッドへ最後に渡した依頼の席（窓口か依頼が無ければ起動の席）。
fn order_seat(world: &World) -> Option<GhostSeatId> {
    world
        .get_non_send::<UpdateDesk>()
        .and_then(|desk| desk.order_seat)
        .or_else(|| orderless_target_seat(world))
}

/// 依頼の宛先のゴーストの名前（席が降りていれば依頼を渡したときに控えた名前）。
fn order_ghost(world: &World, seat: Option<GhostSeatId>) -> String {
    match seat.map(|s| seat_ghost_name(world, s)) {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => world
            .get_non_send::<UpdateDesk>()
            .map(|desk| desk.order_ghost.clone())
            .unwrap_or_default(),
    }
}

/// 読み直す先のフォルダ名。終了が始まった → 席が降りた → 切替の予約が在る → 席のゴーストが頼みの
/// ゴーストと違う → フォルダ名が無い（引数の起動）の順に理由を返す。
fn reload_folder(
    world: &World,
    seat: Option<GhostSeatId>,
    ghost_dir: &Path,
) -> Result<String, &'static str> {
    if world
        .get_non_send::<UpdateDesk>()
        .is_none_or(|desk| desk.gate.is_closing())
    {
        return Err("closing");
    }
    let index = world.get_resource::<GhostSeatIndex>();
    if seat.is_some_and(|seat| index.is_none_or(|index| index.entity(seat).is_none())) {
        return Err("seat_gone");
    }
    if seat.is_some_and(|seat| switch_in_flight(world, seat).is_some()) {
        return Err("switching");
    }
    let running = seat
        .and_then(|seat| seat_ghost(world, seat))
        .map(|g| g.ghost_dir());
    if running != Some(ghost_dir) {
        return Err("other_ghost");
    }
    seat.and_then(|seat| seat_current(world, seat))
        .and_then(|c| c.ghost.folder.clone())
        .ok_or("argv")
}

/// 入口（台本の受け口）からの生の要求を 1 件、受け口の席と理由 `script` で受付へ掛ける。
fn take_raw(world: &mut World, seat: GhostSeatId, raw: RawUpdateRequest) {
    tracing::debug!(event = "update_desk_raw", seat = %seat, raw = ?raw, "[update] 入口からの要求を受けました");
    super::submit(world, seat, raw, UpdateReason::Script);
}

/// 段を移す（変わったときだけ `debug!(update_stage)`）。
fn set_stage(desk: &mut UpdateDesk, to: Stage) {
    if desk.stage != to {
        tracing::debug!(
            event = "update_stage",
            from = ?desk.stage,
            to = ?to,
            "[update] 手続きの段が移りました"
        );
        desk.stage = to;
    }
}

/// 二重起動を断る: 置き場のゴーストへ `OnUpdateFailure(executing)` を返事なしで 1 件送り、
/// `warn!(update_refused)` を 1 件残す（送れたかを添える）。種別は要求の先頭の対象（空ならゴースト）。
pub(super) fn refuse_executing(
    world: &World,
    seat: GhostSeatId,
    raw: &RawUpdateRequest,
    reason: UpdateReason,
) {
    let kind = match raw {
        RawUpdateRequest::Current(kinds) => kinds.first().copied(),
        RawUpdateRequest::Other(names) => names.first().map(|(kind, _)| *kind),
    }
    .unwrap_or(TargetKind::Ghost);
    let kanade = seat_kanade(world, seat);
    let notified = kanade.is_some_and(|kanade| {
        kanade
            .send(KanadeMsg::RaiseEvent {
                id: ON_UPDATE_FAILURE.to_owned(),
                references: executing_refs(kind, reason),
                method: ShioriMethod::Get,
                reply: None,
            })
            .is_ok()
    });
    tracing::warn!(
        event = "update_refused",
        verdict = ?SubmitVerdict::Executing,
        seat = %seat,
        kind = kind.as_ref_str(),
        reason = reason.as_ref_str(),
        notified,
        "[update] 更新が走っているので要求を断ります（notified＝OnUpdateFailure(executing) を送れたか）"
    );
}

/// 受けた依頼を背景スレッドへ渡す（最初の依頼でスレッドを起こす）。渡せたらメニューは答え待ち、
/// 台本は走っているの段へ（台本は `OnUpdateProcessExec` を送らないので待つ段が無い）。
pub(super) fn hand_over(world: &mut World, job: UpdateJob) -> SubmitVerdict {
    let ghost = seat_ghost_name(world, job.order.seat).to_owned();
    with_desk(world, |desk| start_order(desk, job, ghost)).unwrap_or(SubmitVerdict::NoDesk)
}

fn start_order(desk: &mut UpdateDesk, job: UpdateJob, ghost: String) -> SubmitVerdict {
    let worker = desk.worker.get_or_insert_with(|| {
        tracing::debug!(
            event = "update_worker_spawned",
            "[update] 背景スレッドを起こします"
        );
        // 取っ手は持たない（落としても join しない）。終了で待つのは門の役目。
        spawn_worker(
            desk.asks_tx.clone(),
            desk.gate.clone(),
            desk.new_fetch.clone(),
            desk.online,
        )
        .0
    });
    let (reason, seat) = (job.order.reason, job.order.seat);
    let names: Vec<String> = job.order.targets.iter().map(|t| t.name.clone()).collect();
    if worker.send(job).is_err() {
        desk.worker = None;
        tracing::error!(
            event = "update_worker_gone",
            seat = %seat,
            ghost,
            targets = ?names,
            "[update] 背景スレッドが居ないので依頼を扱えません（次の依頼で起こし直します）"
        );
        return SubmitVerdict::WorkerGone;
    }
    desk.order_seat = Some(seat);
    desk.order_ghost = ghost;
    tracing::info!(
        event = "update_order_started",
        seat = %seat,
        origin = reason.as_ref_str(),
        targets = ?names,
        "[update] 更新の依頼を受けました"
    );
    let to = match reason {
        UpdateReason::Manual => Stage::AwaitingExec,
        UpdateReason::Script => Stage::Running,
    };
    set_stage(desk, to);
    SubmitVerdict::Started
}

/// 席のゴーストが定常に入った知らせを受けた（[`crate::desk_notices`] から）: 写しを全部の席について消し、席ごとに `homeurl` の照会を
/// 1 件送る（どの席の定常到達でも、全部の席を照会し直す）。送れない席（kanade が居ない・切れている）は
/// 照会を持たず `debug!` を 1 件。窓口が無い・終了が始まった後は何もしない（捨てた返事待ちを掛け直さない）。
pub(crate) fn on_steady(world: &mut World) {
    if !world
        .get_non_send::<UpdateDesk>()
        .is_some_and(|desk| !desk.gate.is_closing())
    {
        return;
    }
    let mut queries = Vec::new();
    if let Some(index) = world.get_resource::<GhostSeatIndex>() {
        for seat in index.in_boot_order() {
            let Some(ghost) = seat_ghost(world, seat) else {
                continue;
            };
            match ghost
                .kanade()
                .and_then(|kanade| send_query(kanade, vec![ResourceId::Fixed(HOMEURL)]).ok())
            {
                Some(query) => queries.push((seat, query)),
                None => tracing::debug!(
                    event = "update_homeurl_unqueried",
                    seat = %seat,
                    "[update] kanade へ homeurl を照会できません（写しは空のまま）"
                ),
            }
        }
    }
    with_desk(world, |desk| {
        desk.ghost_homeurl.clear();
        desk.homeurl_query = queries;
    });
}

/// メニューの項目を選べるか: 窓口が在り・終了が始まっておらず・段が `Idle`（答え待ちも灰色）・
/// 読み直しの切替の後送りを持っておらず・席の写しか席の 3 つの `descript.txt` のどれかに更新先が在る。
pub(crate) fn can_update(world: &World, seat: GhostSeatId) -> bool {
    let Some(desk) = world.get_non_send::<UpdateDesk>() else {
        return false;
    };
    if desk.gate.is_closing() || desk.is_busy() {
        return false;
    }
    if desk.ghost_homeurl.contains_key(&seat) {
        return true;
    }
    here(world, seat).is_some_and(|here| {
        [
            Some(here.ghost_dir.join("ghost").join("master")),
            here.shell_dir,
            Some(here.balloon_dir),
        ]
        .into_iter()
        .flatten()
        .any(|dir| homeurl(&dir).is_some())
    })
}

/// メニューの動作: 席の今の 3 つを対象に理由 `manual` で受付へ（判定の記録は受付が残す）。
pub(crate) fn update_current(world: &mut World, seat: GhostSeatId) {
    super::submit(
        world,
        seat,
        RawUpdateRequest::Current(CURRENT_ALL.to_vec()),
        UpdateReason::Manual,
    );
}

/// 席ごとの `homeurl` の照会の返事を覗く（待たない）。
fn peek_homeurl(world: &mut World) {
    with_desk(world, |desk| {
        desk.homeurl_query.retain(|(seat, query)| {
            let reply = match query.try_recv() {
                Ok(None) => return true,
                Ok(Some(reply)) => Ok(reply),
                Err(e) => Err(e.to_string()),
            };
            copy_homeurl(&mut desk.ghost_homeurl, *seat, reply);
            false
        });
    });
}

/// 照会の返事のうち空でない値だけを席の写しに置く。返事が失敗・返信端が落ちたときは写しを空のまま `warn!` を 1 件。
fn copy_homeurl(
    copies: &mut BTreeMap<GhostSeatId, String>,
    seat: GhostSeatId,
    reply: Result<QueryReply, String>,
) {
    let outcome = reply.map(|reply| {
        reply
            .into_iter()
            .find(|(id, _)| id.as_str() == HOMEURL)
            .map(|(id, answer)| match answer {
                ResourceOutcome::Value(v) => (
                    id,
                    trimmed_homeurl(&v).map_or(ResourceOutcome::NoContent, ResourceOutcome::Value),
                ),
                other => (id, other),
            })
    });
    match outcome {
        Ok(Some((_, ResourceOutcome::Value(v)))) => {
            tracing::debug!(event = "update_homeurl_copied", seat = %seat, homeurl = %v, "[update] SHIORI の homeurl を写しました");
            copies.insert(seat, v);
        }
        Ok(Some((_, ResourceOutcome::Failed(reason)))) | Err(reason) => tracing::warn!(
            event = "update_homeurl_query_failed",
            seat = %seat,
            reason = %reason,
            "[update] SHIORI の homeurl を照会できませんでした（写しは空のまま）"
        ),
        Ok(_) => tracing::debug!(
            event = "update_homeurl_absent",
            seat = %seat,
            "[update] SHIORI は homeurl を答えませんでした（写しは空のまま）"
        ),
    }
}

/// 標準の手続きが走っている窓口を据える（テスト用・背景スレッドは起こさない）。
#[cfg(test)]
pub(crate) fn insert_running_desk_for_test(world: &mut World) {
    let mut desk = UpdateDesk::new(Arc::new(WorkGate::default()));
    desk.stage = Stage::Running;
    insert_desk(world, desk);
}

/// 背景スレッドと同じ道（窓口の頼みの送出端）で、`ghost_dir` の読み直しを列つきで頼む（テスト用・
/// 捌くのは次の取り出しの系）。
#[cfg(test)]
pub(crate) fn ask_reload_for_test(world: &World, ghost_dir: PathBuf, tail: UpdateTail) {
    world
        .non_send::<UpdateDesk>()
        .asks_tx
        .send(DeskAsk::Reload { ghost_dir, tail })
        .expect("窓口の頼みの受信端は生きている");
}

/// 頼みの宛先の席を `seat` にする（テスト用・依頼を渡した後と同じ）。
#[cfg(test)]
pub(crate) fn set_order_seat_for_test(world: &mut World, seat: GhostSeatId) {
    with_desk(world, |desk| desk.order_seat = Some(seat));
}

/// 覚えた読み直しを捨てる: 残りの片付けは次の走行の始めに任せ（`debug!(update_purge_dropped)`）、
/// 列は既定ゴーストへ送らずに捨てる（残りが空でも `warn!(update_tail_dropped, reason)` を 1 件）。
fn abandon_reload(dir: &Path, rest: usize, reason: &'static str) {
    if reason == "closing" {
        tracing::debug!(
            event = "update_purge_dropped",
            dir = %dir.display(),
            "[update] 終了が始まったので、読み直しの後の残りは次の走行の始めに消します"
        );
    } else {
        tracing::debug!(
            event = "update_purge_dropped",
            dir = %dir.display(),
            "[update] 読み直しの切替が終わらなかったので、残りは次の走行の始めに消します"
        );
    }
    // 列の先頭（起動の知らせ）の届き先が定常に入っていない＝残りが空でも列は捨てた。
    tracing::warn!(
        event = "update_tail_dropped",
        reason,
        rest,
        "[update] 読み直しの後送りの列を捨てます（既定ゴーストへは送りません）"
    );
}

/// 終了が始まった（`exit_wait::begin_close` が呼ぶ）: 照会の返事待ちと覚えた読み直しを捨てる。
/// 走っている依頼は門が待つ。
pub(crate) fn discard_for_exit(world: &mut World) {
    with_desk(world, |desk| {
        if let Some((dir, rest)) = desk.after_switch.take() {
            abandon_reload(&dir, rest.len(), "closing");
        }
        if !std::mem::take(&mut desk.homeurl_query).is_empty() {
            tracing::debug!(
                event = "update_query_discarded",
                "[update] 終了が始まったので、homeurl の照会の返事待ちを捨てます"
            );
        }
    });
}

/// 今の 3 つを解く材料（World から写す）。
struct Here {
    roots: BasewareRoots,
    /// 置き場のゴーストのフォルダ（`ghost/<フォルダ名>`）。
    ghost_dir: PathBuf,
    /// 実行系が読んだゴーストの名前（実行系が無ければ None）。
    ghost_name: Option<String>,
    /// 今のシェルのフォルダ（実行系が無ければ None）。
    shell_dir: Option<PathBuf>,
    /// 今のバルーンのフォルダ。
    balloon_dir: PathBuf,
}

/// 対象を解く（起動の文脈と席のゴーストを読む・どちらかが無ければ 0 件）。引けない名前・無い
/// フォルダは `warn!` で飛ばす。
pub(crate) fn resolve_targets(
    world: &World,
    seat: GhostSeatId,
    raw: &RawUpdateRequest,
) -> Vec<TargetSpec> {
    let Some(here) = here(world, seat) else {
        return Vec::new();
    };
    resolve(&here, raw)
}

fn here(world: &World, seat: GhostSeatId) -> Option<Here> {
    let ctx = world.get_resource::<BootContext>()?;
    let ghost = seat_ghost(world, seat)?;
    Some(Here {
        roots: ctx.roots.clone(),
        ghost_dir: ghost.ghost_dir().to_path_buf(),
        ghost_name: ghost.names().and_then(|n| n.name.clone()),
        shell_dir: ghost.runtime().map(|r| r.mount().shell.dir.clone()),
        balloon_dir: seat_current(world, seat)?.balloon.dir.clone(),
    })
}

/// 生の要求を対象の列へ（並んだ順）。今の 3 つ: ゴーストは置き場のフォルダ（名前は実行系の名前 →
/// `descript.txt` の `name` → フォルダ名）、シェル・バルーンは今のフォルダ（名前は
/// `descript.txt` の `name` → フォルダ名）。`updateother` は今のゴーストのシェルの列挙（`shells_for`）と
/// バルーンの一覧（`balloons_for`・どちらもゴーストの中が先・根が後）の `name` に完全一致（大文字小文字を
/// 区別）で引く（隠しシェルは列挙に無い・同じ `name` はゴーストの中が当たる）。
fn resolve(here: &Here, raw: &RawUpdateRequest) -> Vec<TargetSpec> {
    match raw {
        RawUpdateRequest::Current(kinds) => kinds
            .iter()
            .filter_map(|&kind| match kind {
                TargetKind::Ghost => target(
                    &here.roots,
                    kind,
                    here.ghost_dir.clone(),
                    here.ghost_name.clone(),
                ),
                TargetKind::Shell => match &here.shell_dir {
                    Some(dir) => target(&here.roots, kind, dir.clone(), None),
                    None => skip(kind, "no_shell", ""),
                },
                TargetKind::Balloon => target(&here.roots, kind, here.balloon_dir.clone(), None),
            })
            .collect(),
        RawUpdateRequest::Other(names) => names
            .iter()
            .filter_map(|(kind, name)| {
                let named = |entry_name: &Option<String>| entry_name.as_deref() == Some(name);
                let dir = match kind {
                    TargetKind::Shell => shells_for(&here.roots, &here.ghost_dir, false)
                        .listed
                        .into_iter()
                        .find(|e| named(&e.identity.name))
                        .map(|e| e.dir),
                    TargetKind::Balloon => balloons_for(&here.roots, &here.ghost_dir)
                        .listed
                        .into_iter()
                        .find(|e| named(&e.identity.name))
                        .map(|e| e.dir),
                    // 入口（`updateother`）はシェル・バルーンしか作らない。
                    TargetKind::Ghost => None,
                };
                match dir {
                    Some(dir) => target(&here.roots, *kind, dir, Some(name.clone())),
                    None => skip(*kind, "name_not_found", name),
                }
            })
            .collect(),
    }
}

/// 対象 1 つを組む（フォルダが無ければ `warn!` で飛ばす）。`first_name` が無ければ `descript.txt` の
/// `name`、それも無ければフォルダ名。倒れ先の `homeurl` は同じ `descript.txt` のもの。
fn target(
    roots: &BasewareRoots,
    kind: TargetKind,
    dir: PathBuf,
    first_name: Option<String>,
) -> Option<TargetSpec> {
    if !dir.is_dir() {
        return skip(kind, "no_folder", &dir.display().to_string());
    }
    let descript_dir = match kind {
        TargetKind::Ghost => dir.join("ghost").join("master"),
        TargetKind::Shell | TargetKind::Balloon => dir.clone(),
    };
    let name = first_name
        .or_else(|| descript_name(&descript_dir))
        .or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| dir.display().to_string());
    let spec = TargetSpec {
        kind,
        name,
        descript_homeurl: homeurl(&descript_dir),
        alias: is_alias_origin(roots, &dir),
        in_install_folder: false,
        dir,
    };
    tracing::debug!(
        event = "update_target_resolved",
        kind = kind.as_ref_str(),
        name = %spec.name,
        dir = %spec.dir.display(),
        homeurl = spec.descript_homeurl.as_deref(),
        "[update] 対象を解きました"
    );
    Some(spec)
}

/// 解けない対象を飛ばす（`warn!` を 1 件）。
fn skip(kind: TargetKind, reason: &'static str, what: &str) -> Option<TargetSpec> {
    tracing::warn!(
        event = "update_target_skipped",
        kind = kind.as_ref_str(),
        reason,
        what,
        "[update] 対象を解けないので飛ばします"
    );
    None
}

#[cfg(test)]
#[path = "desk_resolve_tests.rs"]
mod resolve_tests;

#[cfg(test)]
#[path = "desk_reload_tests.rs"]
mod reload_tests;

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "worker_panic_tests.rs"]
mod worker_panic_tests;

#[cfg(test)]
#[path = "desk_seat_pair_tests.rs"]
mod seat_pair_tests;

#[cfg(test)]
#[path = "shared_shell_tests.rs"]
pub(crate) mod shared_shell_tests;
