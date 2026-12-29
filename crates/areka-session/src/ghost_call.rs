//! ゴーストの呼び出しの型と入口（名前の解決・断り・受け付け）。

use std::path::PathBuf;

use areka_actor::{ReplyReceiver, reply_channel};
use areka_ghost::catalog_roots::list_ghosts;
use areka_ghost::{BasewareRoots, GhostEntry, same_folder_name};
use areka_kanade::{ChangeOrigin, GapRaise, KanadeMsg, ShioriMethod, TalkGap};
use areka_placement::seat::{GhostSeatId, in_seat_map, put_in_seat_map, seat_ghost_name};
use areka_runtime::skin_switch::SkinSwitchInFlight;
use areka_runtime::special_name::{LastInstalledGhost, NameResolution, resolve_special_name};
use bevy_ecs::world::World;

use crate::boot_resolve::pick_index;
use crate::ghost_session::{GhostSeats, seat_running};
use crate::ghost_swap::board::{HandoverRefusal, SwitchCause};
use crate::ghost_swap::handover;
use crate::ghost_switch::{GhostSpec, resolve_switch_target, switch_in_flight};
use crate::other_ghost_notice::calling_refs;
use crate::seat_arrival::seat_face;
use crate::seat_closing::is_closing;
use areka_interface::boot_context::BootContext;
use areka_interface::reload_in_flight::ReloadInFlight;
use areka_interface::switch_in_flight::SwitchCopy;

/// 呼ばれる側（`OnGhostCalling` の Ref0〜3 の材料）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallTarget {
    /// 目録の項目のフォルダ。
    pub dir: PathBuf,
    pub folder: String,
    /// `descript.txt` の `name`（無ければフォルダ名）。
    pub name: String,
    /// `descript.txt` の `sakura.name`。
    pub sakura_name: Option<String>,
}

/// 呼び出しの依頼（入口 [`request_ghost_call`] の型）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRequest {
    /// 台本は名前、メニューと起動オプションは目録のフォルダ名。
    pub ghost: GhostSpec,
    /// 真なら呼ぶ側へ `OnGhostCalling` を送る。
    pub raise_event: bool,
    pub origin: ChangeOrigin,
}

/// 入口の判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallVerdict {
    /// 呼ぶ側の席に控えを置いた（台詞の切れ目か写しを待つ）。
    Accepted,
    /// 待つものが無く、同じ系の中で起こした（呼ばれた席）。
    Booted(GhostSeatId),
    /// 待つものが無く、同じ系の中で起こせなかった。
    Failed {
        reason: &'static str,
    },
    /// 呼ぶ側の席に控えが既に在る。
    Busy,
    /// 呼ぶ側の席が受け付けられない（`closing`・`switching`・`talk_gap_busy`・`no_session`）。
    CallerUnavailable {
        reason: &'static str,
    },
    NoContext,
    NotFound,
    /// 呼ぶ相手がほかの席（呼ぶ側自身を含む）で動いている。
    RunningInOtherSeat {
        seat: GhostSeatId,
    },
    /// 交代モードの間に相手がほかの席で動いていたので、表示の切り替えを予約した（どの席も降ろさない）。
    DisplaySwitched,
    /// 交代モードの間の、表示中でない席からの呼び出しなので断った。
    NotDisplayed,
}

/// 相手を起こす用途。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallPurpose {
    /// 「他のゴーストを呼ぶ」。
    Call,
    /// 交代モードの間の、起きていない相手への切り替え（普通の起動のイベントで起こす）。
    GhostSwap,
}

impl CallPurpose {
    pub(crate) fn cause(self) -> SwitchCause {
        match self {
            Self::Call => SwitchCause::GhostCall,
            Self::GhostSwap => SwitchCause::GhostSwitch,
        }
    }

    /// 記録に載せる操作の名前。
    pub(crate) fn operation(self) -> &'static str {
        match self {
            Self::Call => "ghost_call",
            Self::GhostSwap => "ghost_switch",
        }
    }
}

/// 受け付けた時点の呼ぶ側。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallerFace {
    pub folder: String,
    pub name: String,
    pub sakura_name: String,
    pub dir: PathBuf,
}

/// `OnGhostCalling` の台詞の切れ目の待ち。
pub(crate) enum CallGap {
    NotRaised,
    Waiting(ReplyReceiver<TalkGap>),
    /// 台詞の切れ目に達した（表示した `OnGhostCalling` の台本・台詞が無ければ `None`）。
    Done {
        script: Option<String>,
    },
}

/// 呼ぶ側の席の呼び出しの控え（1 席に 1 つ）。
pub(crate) struct CallInFlight {
    pub purpose: CallPurpose,
    pub target: CallTarget,
    pub caller: CallerFace,
    pub origin: ChangeOrigin,
    pub gap: CallGap,
    pub copy: SwitchCopy,
}

/// 呼び出しの唯一の入口（`caller` は呼ぶ側の席）。乱数は本番の `pick_index`。
pub fn request_ghost_call(world: &mut World, caller: GhostSeatId, req: CallRequest) -> CallVerdict {
    request_ghost_call_with(world, caller, req, pick_index, list_ghosts)
}

/// 入口の中身。乱数と目録の読み方を外から受ける（決定論テスト用）。
///
/// 断りはどれもイベントを送らず、席・窓・SHIORI を増やさず、理由つきで 1 件記録する。
pub(crate) fn request_ghost_call_with(
    world: &mut World,
    caller: GhostSeatId,
    req: CallRequest,
    pick: impl FnOnce(usize) -> usize,
    read: impl FnOnce(&BasewareRoots) -> Vec<GhostEntry>,
) -> CallVerdict {
    if is_closing(world, caller) {
        return unavailable(world, caller, &req, "closing");
    }
    if switch_in_flight(world, caller).is_some() {
        return unavailable(world, caller, &req, "switching");
    }
    if in_seat_map::<CallInFlight>(world, caller).is_some() {
        refused(world, caller, &req, "busy");
        return CallVerdict::Busy;
    }
    if req.raise_event
        && (in_seat_map::<SkinSwitchInFlight>(world, caller).is_some()
            || in_seat_map::<ReloadInFlight>(world, caller).is_some())
    {
        return unavailable(world, caller, &req, "talk_gap_busy");
    }
    let Some(ctx) = world.get_resource::<BootContext>() else {
        refused(world, caller, &req, "no_context");
        return CallVerdict::NoContext;
    };
    let entries = read(&ctx.roots);
    let Some(target) = resolve_call_target(world, caller, &req.ghost, &entries, pick) else {
        return CallVerdict::NotFound;
    };
    if let Some(other) = seat_running(world, &target.folder, None) {
        match handover::to_running(world, caller, other, SwitchCause::GhostCall) {
            Ok(()) => return CallVerdict::DisplaySwitched,
            Err(HandoverRefusal::NotDisplayed) => return CallVerdict::NotDisplayed,
            Err(HandoverRefusal::ModeOff) => {}
            Err(_) => return CallVerdict::RunningInOtherSeat { seat: other },
        }
        tracing::warn!(
            event = "ghost_call_refused",
            caller = %caller,
            ghost = seat_ghost_name(world, caller),
            name = ?req.ghost,
            to = %target.folder,
            other_seat = %other,
            reason = "running_in_other_seat",
            "呼ぶ相手がもう動いているので呼び出しを断る（何も送らない）"
        );
        return CallVerdict::RunningInOtherSeat { seat: other };
    }
    if handover::refuse_hidden(world, caller, SwitchCause::GhostCall) {
        return CallVerdict::NotDisplayed;
    }
    let roots = ctx.roots.clone();
    start_call(world, caller, target, req, CallPurpose::Call, &roots)
}

/// 決まった相手を起こす手順を始める（控えを置き、待つものが無ければその場で起こす）。
pub(crate) fn start_call(
    world: &mut World,
    caller: GhostSeatId,
    mut target: CallTarget,
    req: CallRequest,
    purpose: CallPurpose,
    roots: &BasewareRoots,
) -> CallVerdict {
    let Some((kanade, dir)) = world
        .get_non_send::<GhostSeats>()
        .and_then(|s| s.get(caller))
        .and_then(|s| s.kanade().map(|k| (k.clone(), s.ghost_dir().to_path_buf())))
    else {
        return unavailable(world, caller, &req, "no_session");
    };
    target.sakura_name = areka_ghost::catalog::sakura_name(&target.dir);
    // kanade は OnGhostCalling を別のスレッドで記録するので、頼む前に出さないと記録の順が入れ替わりうる。
    tracing::info!(
        event = "ghost_call_requested",
        caller = %caller,
        ghost = seat_ghost_name(world, caller),
        to = %target.name,
        purpose = ?purpose,
        raise_event = req.raise_event,
        origin = req.origin.as_ref_str(),
        "呼び出しを受け付けた"
    );
    let raise_event = req.raise_event;
    let gap = if raise_event {
        let (reply, rx) = reply_channel();
        let raise = Some(GapRaise {
            id: "OnGhostCalling".to_owned(),
            references: calling_refs(&target, req.origin),
            method: ShioriMethod::Get,
        });
        if kanade
            .send(KanadeMsg::AwaitTalkGap { raise, reply })
            .is_err()
        {
            tracing::error!(
                event = "ghost_call_send_failed",
                caller = %caller,
                ghost = seat_ghost_name(world, caller),
                to = %target.name,
                "kanade へ OnGhostCalling の台詞の切れ目の待ちを頼めなかった（kanade は止まっている）——呼ばない"
            );
            return CallVerdict::CallerUnavailable {
                reason: "no_session",
            };
        }
        CallGap::Waiting(rx)
    } else {
        CallGap::NotRaised
    };
    let face = seat_face(world, caller);
    let caller_face = CallerFace {
        folder: folder_of(&dir),
        name: face.name,
        sakura_name: face.sakura_name,
        dir,
    };
    let exe_dir = crate::roots::user_root::exe_dir();
    let copy = crate::switch_copy::start(
        crate::readonly::of(world),
        roots,
        exe_dir.as_deref(),
        &target.dir,
    );
    put_in_seat_map(
        world,
        caller,
        CallInFlight {
            purpose,
            target,
            caller: caller_face,
            origin: req.origin,
            gap,
            copy,
        },
    );
    crate::ghost_swap::drop_own_held(world, caller, purpose.operation());
    if raise_event {
        return CallVerdict::Accepted;
    }
    match crate::ghost_call_progress::advance(world, caller) {
        None => CallVerdict::Accepted,
        Some(Ok(seat)) => CallVerdict::Booted(seat),
        Some(Err(reason)) => CallVerdict::Failed { reason },
    }
}

/// 名前を目録の項目へ解く（切り替えと同じ決まり・特別な名前は動いていない項目（交代モードの間は止まりかけでない隠れた項目も）から選ぶ）。
/// 決まらなければ `warn!(ghost_call_unknown)` を 1 件残して `None`。
fn resolve_call_target(
    world: &World,
    caller: GhostSeatId,
    spec: &GhostSpec,
    entries: &[GhostEntry],
    pick: impl FnOnce(usize) -> usize,
) -> Option<CallTarget> {
    let resolved = match spec {
        GhostSpec::Name(name) => match special_candidates(world, caller, name, entries) {
            None => spec.clone(),
            Some(candidates) => {
                let last = world
                    .get_resource::<LastInstalledGhost>()
                    .map(|r| r.0.as_str());
                match resolve_special_name(name, &candidates, None, last, pick) {
                    NameResolution::Resolved { folder, .. } => {
                        tracing::info!(
                            event = "ghost_call_resolved",
                            caller = %caller,
                            ghost = seat_ghost_name(world, caller),
                            name = %name,
                            to = %folder,
                            "特別な名前を目録のフォルダ名へ解いた"
                        );
                        GhostSpec::Folder(folder)
                    }
                    NameResolution::Unresolved(reason) => {
                        unknown(world, caller, spec, reason.as_ref_str());
                        return None;
                    }
                    NameResolution::Plain => spec.clone(),
                }
            }
        },
        GhostSpec::Folder(_) => spec.clone(),
    };
    let Some(hit) = resolve_switch_target(entries, &resolved) else {
        unknown(world, caller, spec, "name");
        return None;
    };
    Some(CallTarget {
        dir: hit.dir,
        folder: hit.folder,
        name: hit.name,
        sakura_name: None,
    })
}

/// 特別な名前の候補（特別な名前でなければ `None`）。`random` は動いていない項目、`sequential` は
/// 呼ぶ側の次から回した並びの動いていない項目（先頭が選ばれる）、`lastinstalled` は目録の全部。
/// 交代モードの間は、動いていない項目に止まりかけでない隠れた項目も入る。
fn special_candidates(
    world: &World,
    caller: GhostSeatId,
    name: &str,
    entries: &[GhostEntry],
) -> Option<Vec<GhostEntry>> {
    let idle = |e: &&GhostEntry| handover::name_candidate(world, &e.identity.folder, caller, false);
    match name {
        "lastinstalled" => Some(entries.to_vec()),
        "random" => Some(entries.iter().filter(idle).cloned().collect()),
        "sequential" => {
            let own = world
                .get_non_send::<GhostSeats>()
                .and_then(|s| s.get(caller))
                .map(|s| folder_of(s.ghost_dir()));
            let start = own
                .and_then(|own| {
                    entries
                        .iter()
                        .position(|e| same_folder_name(&e.identity.folder, &own))
                })
                .map_or(0, |i| i + 1);
            let (head, tail) = entries.split_at(start.min(entries.len()));
            Some(tail.iter().chain(head).filter(idle).cloned().collect())
        }
        _ => None,
    }
}

fn folder_of(dir: &std::path::Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn unavailable(
    world: &World,
    caller: GhostSeatId,
    req: &CallRequest,
    reason: &'static str,
) -> CallVerdict {
    refused(world, caller, req, reason);
    CallVerdict::CallerUnavailable { reason }
}

fn refused(world: &World, caller: GhostSeatId, req: &CallRequest, reason: &'static str) {
    tracing::warn!(
        event = "ghost_call_refused",
        caller = %caller,
        ghost = seat_ghost_name(world, caller),
        name = ?req.ghost,
        reason,
        "呼ぶ側が呼び出しを受け付けられないので断る（何も送らない）"
    );
}

fn unknown(world: &World, caller: GhostSeatId, spec: &GhostSpec, reason: &'static str) {
    tracing::warn!(
        event = "ghost_call_unknown",
        caller = %caller,
        ghost = seat_ghost_name(world, caller),
        name = ?spec,
        reason,
        "呼ぶ相手が決まらないので呼ばない（何も送らない）"
    );
}

#[cfg(test)]
#[path = "ghost_call_tests.rs"]
mod tests;
