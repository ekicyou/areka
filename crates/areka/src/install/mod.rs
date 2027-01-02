//! ゴースト／シェル／バルーン／追加ファイルの `.nar` を入れる手続き。
//!
//! メニュー・台本・窓への投げ込み（`file_drop.rs`）は受付 [`submit`] へ依頼を渡す（別のスレッドの入口は
//! [`RawInstallRequest`] を窓口 [`desk`] へ送る）。系の登録は [`register`]（プロセスに 1 回）。
//! 書庫の読み取り・検査・展開は `areka-nar` に任せる。

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use areka_input::input_slot::InputSlot;
use areka_interface::cue_sinks::ScriptCueSinks;
use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use bevy_ecs::schedule::common_conditions::resource_exists;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;

use areka_placement::seat::{GhostSeatForgetters, GhostSeatId};
use areka_session::exit_wait::{self, WorkGate};
pub(crate) use ends::ArchiveEnd;
#[cfg(test)]
pub(crate) use procedure::procedure_test_support;
#[cfg(test)]
pub(crate) use worker::DeskAsk;

mod announce;
mod before_boot_ports;
mod bootghost;
mod content;
pub(crate) mod desk;
pub(crate) mod destination;
mod ends;
pub(crate) mod fetch_url;
#[cfg(test)]
pub(crate) mod fetch_url_test_support;
/// `\![execute,install,…]` の受け口。
pub(crate) mod install_cue;
pub(crate) mod judge;
pub(crate) mod names;
pub(crate) mod order_seat;
mod package;
mod package_notice;
pub(crate) mod pick;
mod procedure;
mod seat_gone;
pub(crate) mod startup;
pub(crate) mod startup_call;
mod terms;
mod worker;

/// インストールの依頼（書庫のパスを 1 本以上・並んだ順に扱う）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InstallOrder {
    pub archives: Vec<PathBuf>,
    pub origin: InstallOrigin,
    /// 操作を起こしたゴーストの席（`None` は起動の席へ当てる）。
    pub seat: Option<GhostSeatId>,
}

/// 依頼の出どころ（記録の語彙・手続きは分岐しない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstallOrigin {
    Menu,
    Script,
    /// 窓への投げ込み。
    WindowDrop,
    /// 起動の引数 `--install`。
    StartupArgs,
    /// exe の隣の `initial_install.nar`。
    InitialInstall,
    /// ほかの areka からの引き渡し。終わりの結果は札 `ticket` で受け取る（[`ticket_state`]）。
    Handoff {
        ticket: u32,
        delete_source: bool,
    },
}

impl InstallOrigin {
    fn ticket(self) -> Option<u32> {
        if let InstallOrigin::Handoff { ticket, .. } = self {
            Some(ticket)
        } else {
            None
        }
    }
}

/// 引き渡しの依頼の札の状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TicketState {
    /// 待ち行列に在るか、背景のスレッドが扱っている。
    Waiting,
    /// 終わった（書庫ごとの終わり方）。
    Finished(Vec<ArchiveEnd>),
    /// 結果を残さずに消えた（スレッドが倒れた・依頼が捨てられた）か、知らない札。
    Lost,
}

/// 受付の判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubmitVerdict {
    Queued,
    /// 書庫が 0 本。
    Empty,
    /// 窓口が無い（系の登録の前）。
    NoDesk,
    /// 終了が始まっている。
    Closing,
    /// 読み取りだけの走り（積まない・ゴーストへ何も送らない）。
    ReadOnly,
}

/// 別のスレッド（台本の受け口・選ぶ画面・取得のスレッド）から窓口へ届く、依頼になる前の要求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RawInstallRequest {
    Path {
        path: PathBuf,
        origin: InstallOrigin,
    },
    /// 台本の `\![execute,install,url,…]` の URL（窓口が取得の待ち行列へ積む）。
    Url(String),
}

/// 依頼を手続きへ渡す唯一の口（UI スレッド）。受けたら窓口の待ち行列の末尾に
/// 積んで `info!(install_order_queued)`、断ったら `warn!(install_order_refused)` を 1 件残す。
/// 読み取りだけの走りなら積む前に断り、`info!(readonly_refused)` だけを 1 件残す。
pub(crate) fn submit(world: &mut World, order: InstallOrder) -> SubmitVerdict {
    let count = order.archives.len();
    let (origin, seat) = (order.origin, order.seat);
    if areka_session::readonly::of(world) {
        record_readonly_refused(origin, count);
        return SubmitVerdict::ReadOnly;
    }
    let verdict = if count == 0 {
        SubmitVerdict::Empty
    } else {
        desk::with_desk(world, |desk| {
            if desk.gate.is_closing() {
                return SubmitVerdict::Closing;
            }
            desk.queue.push_back(order);
            SubmitVerdict::Queued
        })
        .unwrap_or(SubmitVerdict::NoDesk)
    };
    if verdict == SubmitVerdict::Queued {
        tracing::info!(
            event = "install_order_queued",
            origin = ?origin,
            seat = ?seat,
            count,
            "[install] 依頼を受けました"
        );
    } else {
        tracing::warn!(
            event = "install_order_refused",
            verdict = ?verdict,
            origin = ?origin,
            seat = ?seat,
            count,
            "[install] 依頼を受けられません（書庫が無い・窓口が無い・終了が始まっている）"
        );
    }
    verdict
}

/// 引き渡しの依頼の札の状態を答える。終わっていれば結果を取り出すので、次からは `Lost` になる。
pub(crate) fn ticket_state(world: &mut World, ticket: u32) -> TicketState {
    desk::with_desk(world, |desk| {
        if let Some((_, ends)) = desk.ticket_ends.take_if(|(done, _)| *done == ticket) {
            return TicketState::Finished(ends);
        }
        let queued = desk.queue.iter().map(|order| order.origin.ticket());
        if queued
            .chain([desk.running_ticket])
            .any(|t| t == Some(ticket))
        {
            TicketState::Waiting
        } else {
            TicketState::Lost
        }
    })
    .unwrap_or(TicketState::Lost)
}

/// 読み取りだけの断りの記録（窓口の `submit` と起動の前の道の共通）。
pub(crate) fn record_readonly_refused(origin: InstallOrigin, count: usize) {
    tracing::info!(
        event = "readonly_refused",
        what = "install",
        origin = ?origin,
        count,
        "[install] 読み取りだけなので、インストールの依頼を断ります"
    );
}

/// 窓口の待ち行列の中身（届いた順の写し・テストが依頼の中身と順を読む口・本番には無い）。
#[cfg(test)]
pub(crate) fn queued_orders(world: &World) -> Vec<InstallOrder> {
    world
        .get_non_send::<desk::InstallDesk>()
        .map_or_else(Vec::new, |desk| desk.queue.iter().cloned().collect())
}

/// 窓口を据え、取り出しの系を Input の段（[`InputSlot::BeforeChoiceDrain`]）へ登録し、門 2 つ（依頼と
/// 取得）を終了の待ちへ登記し、席の消し方と知らせの受け手を登録する（プロセスに 1 回・呼び手は `register_body`）。窓口はゴーストを
/// 起こし直しても作り直さない。
pub(crate) fn register(world: &mut World) {
    let gate = Arc::new(WorkGate::default());
    let fetch_gate = Arc::new(WorkGate::default());
    let desk = desk::InstallDesk::new(gate.clone(), fetch_gate.clone());
    desk::insert_desk(world, desk);
    let sink = install_cue::InstallCueSink::new(crate::seat_cues::open(world));
    world
        .get_resource_or_init::<ScriptCueSinks>()
        .register(Box::new(sink));
    world.resource_mut::<Schedules>().add_systems(
        Input,
        desk::drain
            .in_set(InputSlot::BeforeChoiceDrain)
            .after(crate::update::desk::drain),
    );
    world.resource_mut::<Schedules>().add_systems(
        Input,
        startup_call::run.run_if(resource_exists::<startup_call::StartupCallGhost>),
    );
    exit_wait::register_gate(world, "install", gate);
    exit_wait::register_gate(world, "install-fetch", fetch_gate);
    world
        .get_resource_or_init::<GhostSeatForgetters>()
        .register(seat_gone::forget_install_seat);
    let inbox = subscribe(world);
    world.insert_non_send(InstallNotices(inbox));
    world.resource_mut::<Schedules>().add_systems(
        LayerNoticeDrain,
        take_notices.in_set(LayerNoticeOrder::Body),
    );
}

/// 起こすのを待っている切替と、終了の始まりの知らせの受信端。
struct InstallNotices(Receiver<LayerNotice>);

pub(crate) fn take_notices(world: &mut World) {
    let notices: Vec<_> = world.non_send::<InstallNotices>().0.try_iter().collect();
    for notice in notices {
        match notice {
            LayerNotice::SwitchBootHeld { seat } => desk::run_overwrite_between(world, seat),
            LayerNotice::ExitStarted => desk::discard_for_exit(world),
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "submit_readonly_tests.rs"]
mod submit_readonly_tests;

#[cfg(test)]
#[path = "ticket_tests.rs"]
mod ticket_tests;
