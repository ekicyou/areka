//! ゴースト・シェル・バルーンのネットワーク更新。
//!
//! メニューと台本の受け口は、対象を解く前の要求 [`RawUpdateRequest`] を窓口へ運び、窓口が解いた
//! 依頼 [`UpdateOrder`] を手続きへ渡す。取得・照合・確定は `areka-update` のエンジンに任せる。

use areka_interface::cue_sinks::ScriptCueSinks;
use areka_interface::layer_notice::{LayerNotice, LayerNoticeDrain, LayerNoticeOrder, subscribe};
use areka_interface::seat_ghost::seat_ghost;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use areka_input::input_slot::InputSlot;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;

use areka_interface::boot_context::BootContext;
use areka_placement::seat::{GhostSeatForgetters, GhostSeatId};
use areka_session::exit_wait::{self, WorkGate};
use areka_session::ghost_session::seat_current;
use areka_session::ghost_switch::switch_in_flight;

pub(crate) mod desk;
mod procedure;
mod readonly_refusal;
mod refs;
mod seat_gone;
/// `\![update…]` の受け口。
pub(crate) mod update_cue;
mod worker;

/// 後送りの列（イベント名と Reference の組を送る順に）。
pub(crate) type UpdateTail = Vec<(&'static str, Vec<String>)>;

/// `homeurl` の値の前後の空白を落とし、空なら None。
fn trimmed_homeurl(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// 今の 3 つ（ゴースト・シェル・バルーン）。
const CURRENT_ALL: [TargetKind; 3] = [TargetKind::Ghost, TargetKind::Shell, TargetKind::Balloon];

/// 更新の対象の種別（Reference の綴り: ghost／shell／balloon）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetKind {
    Ghost,
    Shell,
    Balloon,
}

impl TargetKind {
    /// Reference に載せる綴り。
    pub(crate) fn as_ref_str(self) -> &'static str {
        match self {
            Self::Ghost => "ghost",
            Self::Shell => "shell",
            Self::Balloon => "balloon",
        }
    }
}

/// 更新の理由（Reference4 の綴り: manual／script）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UpdateReason {
    /// メニューから。
    Manual,
    /// 台本から。
    Script,
}

impl UpdateReason {
    /// Reference4 に載せる綴り。
    pub(crate) fn as_ref_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Script => "script",
        }
    }
}

/// 総括の形（`OnUpdateResult` か、先頭に名前の付く `OnUpdateResultEx` か）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SummaryKind {
    Result,
    ResultEx,
}

/// 解いた対象 1 つ（更新先はまだ決まっていない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TargetSpec {
    pub kind: TargetKind,
    /// 対象のフォルダ（エンジンの `target`・Reference1 の材料）。
    pub dir: PathBuf,
    /// 対象の名前（Reference0・総括 Ex の先頭）。
    pub name: String,
    /// `descript.txt` の `homeurl`（ゴーストは SHIORI の答えが無いときの倒れ先）。
    pub descript_homeurl: Option<String>,
    /// 開発用のエイリアス由来か、エイリアスと重なるシェル（更新の一周で断る印。重なりは背景スレッドが
    /// 対象を扱う直前に見て付ける）。
    pub alias: bool,
    /// パッケージの入れ先を書くことになる対象（更新の一周で断る印。背景スレッドが対象を扱う直前に付ける）。
    pub in_install_folder: bool,
}

/// 更新の依頼（窓口が解いた対象の列・並んだ順に扱う）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UpdateOrder {
    pub targets: Vec<TargetSpec>,
    pub reason: UpdateReason,
    pub summary: SummaryKind,
    /// 依頼を受けた時点のゴーストのフォルダ（読み直しの照合と記録）。
    pub ghost_dir: PathBuf,
    /// 同じくフォルダ名（argv の起動は None＝読み直さない）。
    pub ghost_folder: Option<String>,
    /// 操作を起こしたゴーストの席（対象と知らせと読み直しはこの席のゴースト）。
    pub seat: GhostSeatId,
}

/// 入口が窓口へ運ぶ、対象を解く前の要求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RawUpdateRequest {
    /// 今のゴースト・シェル・バルーンのうち並べた物（メニューは 3 つ・`all` も 3 つ）。
    Current(Vec<TargetKind>),
    /// 名前で引くシェル・バルーン（`\![updateother,…]`・並んだ順）。
    Other(Vec<(TargetKind, String)>),
}

/// 受付の判定（[`submit`] の戻り値）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SubmitVerdict {
    /// 受けて背景スレッドへ渡した。
    Started,
    /// 答え待ち（`OnUpdateProcessExec`）の間に届き、預かった（答えが出てから始めるか断る）。
    Held,
    NoDesk,
    Closing,
    /// 読み取りだけの走り（段を移さず、成否の欄が空の総括だけを送った）。
    ReadOnly,
    /// 走っている（答え待ちで預かりが埋まっているときも）＝`OnUpdateFailure(executing)` を送る（送れたかは記録の `notified`）。
    Executing,
    /// 切替の予約が在る。
    NotSteady,
    /// 置き場のゴーストに送出端が無い・起動の文脈が無い。
    NoContext,
    NoTargets,
    /// 背景スレッドが居ない（仕事を渡せなかった・`error!`）。次の依頼で起こし直す。
    WorkerGone,
}

/// 依頼を手続きへ渡す唯一の口（UI スレッド）。窓口が無い → 終了が始まった →（読み取りだけなら段を移さずに
/// 断って総括だけを送り、`info!(readonly_refused)` を残す）→ 走っている（答え待ちで
/// 預かりが埋まっているときも）→ 切替の予約が在る → 送出端・起動の文脈が無い → 解いた対象が 0 の順に
/// 断り、判定ごとに `warn!(update_refused)` を 1 件残す。答え待ちで預かりが空なら対象を解かずに預かる。
/// 受けたら席 `seat` のゴーストの対象を解き、その kanade の送出端の写しと一緒に背景スレッドへ渡す。
pub(crate) fn submit(
    world: &mut World,
    seat: GhostSeatId,
    raw: RawUpdateRequest,
    reason: UpdateReason,
) -> SubmitVerdict {
    let verdict = judge(world, seat, raw, reason);
    match verdict {
        // 記録は判定した場所が残す（`Executing` は送れたかを添えるため）。
        SubmitVerdict::Started
        | SubmitVerdict::Held
        | SubmitVerdict::Executing
        | SubmitVerdict::ReadOnly
        | SubmitVerdict::WorkerGone => {}
        _ => tracing::warn!(
            event = "update_refused",
            verdict = ?verdict,
            seat = %seat,
            reason = reason.as_ref_str(),
            "[update] 更新の要求を受けられません（窓口が無い・終了が始まった・切替中・文脈が無い・対象が無い）"
        ),
    }
    verdict
}

fn judge(
    world: &mut World,
    seat: GhostSeatId,
    raw: RawUpdateRequest,
    reason: UpdateReason,
) -> SubmitVerdict {
    let Some(desk) = world.get_non_send::<desk::UpdateDesk>() else {
        return SubmitVerdict::NoDesk;
    };
    if desk.gate.is_closing() {
        return SubmitVerdict::Closing;
    }
    if areka_session::readonly::of(world) {
        readonly_refusal::refuse(world, seat, &raw, reason);
        return SubmitVerdict::ReadOnly;
    }
    match (desk.stage, desk.held.is_some()) {
        (desk::Stage::Running, _) | (desk::Stage::AwaitingExec, true) => {
            desk::refuse_executing(world, seat, &raw, reason);
            return SubmitVerdict::Executing;
        }
        (desk::Stage::AwaitingExec, false) => {
            tracing::info!(
                event = "update_request_held",
                seat = %seat,
                raw = ?raw,
                reason = reason.as_ref_str(),
                "[update] ゴーストの答えを待っているので、要求を預かります"
            );
            desk::with_desk(world, |desk| desk.held = Some((seat, raw, reason)));
            return SubmitVerdict::Held;
        }
        (desk::Stage::Idle, _) => {}
    }
    if switch_in_flight(world, seat).is_some() {
        return SubmitVerdict::NotSteady;
    }
    let (Some(ctx), Some(ghost)) = (world.get_resource::<BootContext>(), seat_ghost(world, seat))
    else {
        return SubmitVerdict::NoContext;
    };
    let Some(kanade) = ghost.kanade().cloned() else {
        return SubmitVerdict::NoContext;
    };
    let ghost_dir = ghost.ghost_dir().to_path_buf();
    let ghost_folder = seat_current(world, seat).and_then(|c| c.ghost.folder.clone());
    let roots = ctx.roots.clone();
    let targets = desk::resolve_targets(world, seat, &raw);
    if targets.is_empty() {
        return SubmitVerdict::NoTargets;
    }
    let summary = match raw {
        RawUpdateRequest::Current(_) => SummaryKind::Result,
        RawUpdateRequest::Other(_) => SummaryKind::ResultEx,
    };
    let order = UpdateOrder {
        targets,
        reason,
        summary,
        ghost_dir,
        ghost_folder,
        seat,
    };
    let job = worker::UpdateJob {
        order,
        kanade,
        roots,
        exe_dir: areka_session::roots::user_root::exe_dir(),
        install_side: areka_session::package::side_of(world),
    };
    desk::hand_over(world, job)
}

/// 窓口を据え、取り出しの系を Input の段（[`InputSlot::BeforeChoiceDrain`]＝投げ込みの捌きの後）へ
/// 登録し、門 `update` を終了の待ちへ登記し、席の消し方と知らせの受け手を登録する（プロセスに 1 回・
/// 呼び手は `register_body`）。窓口はゴーストを起こし直しても作り直さない。
pub(crate) fn register(world: &mut World) {
    let gate = Arc::new(WorkGate::default());
    desk::insert_desk(world, desk::UpdateDesk::new(gate.clone()));
    let sink = update_cue::UpdateCueSink::new(crate::seat_cues::open(world));
    world
        .get_resource_or_init::<ScriptCueSinks>()
        .register(Box::new(sink));
    world.resource_mut::<Schedules>().add_systems(
        Input,
        desk::drain
            .in_set(InputSlot::BeforeChoiceDrain)
            .after(crate::mcp::drain),
    );
    exit_wait::register_gate(world, "update", gate);
    world
        .get_resource_or_init::<GhostSeatForgetters>()
        .register(seat_gone::forget_update_seat);
    let inbox = subscribe(world);
    world.insert_non_send(ExitNotices(inbox));
    world.resource_mut::<Schedules>().add_systems(
        LayerNoticeDrain,
        take_exit_notice
            .in_set(LayerNoticeOrder::Body)
            .after(crate::install::take_notices),
    );
}

/// 終了の始まりの知らせの受信端。
struct ExitNotices(Receiver<LayerNotice>);

fn take_exit_notice(world: &mut World) {
    let notices: Vec<_> = world.non_send::<ExitNotices>().0.try_iter().collect();
    for notice in notices {
        if let LayerNotice::ExitStarted = notice {
            desk::discard_for_exit(world);
        }
    }
}

#[cfg(test)]
pub(crate) mod update_test_support;

#[cfg(test)]
mod worker_path_tests;
