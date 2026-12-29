//! ゴーストの呼び出しの進み（台詞の切れ目と写しの待ち・起こす・取りやめ・門と席の忘れ）。

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use areka_ghost::catalog_roots::list_ghosts;
use areka_ghost::{BasewareRoots, GhostEntry};
use areka_input::input_slot::InputSlot;
use areka_kanade::{BootOrigin, ChangeOrigin, ChangedFrom, GapLeft, TalkGap};
use areka_placement::seat::{
    GhostSeatForgetters, GhostSeatId, in_seat_map, in_seat_map_mut, put_in_seat_map,
    seat_ghost_name, seats_in_map, take_from_seat_map,
};
use areka_runtime::call_cue::CallRequestRaw;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use bevy_ecs::world::World;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;

use crate::boot_resolve::pick_index;
use crate::exit_wait::{self, WorkGate};
use crate::ghost_call::{CallGap, CallInFlight, CallPurpose, CallRequest, request_ghost_call_with};
use crate::ghost_seat_extra::{ExtraSeatRefusal, boot_extra_seat_with};
use crate::ghost_session::{GhostSeatOrigin, GhostSeats};
use crate::ghost_swap::handover;
use crate::ghost_switch::GhostSpec;
use crate::seat_arrival::ArrivalPending;
use crate::seat_closing::is_closing;
use crate::switch_copy::take_done;
use areka_interface::switch_in_flight::SwitchCopy;

/// 進めの系を入力の段（`dispatch_pointer_events` の後）へ登録し、席の忘れの口と終わりの門を据える
/// （プロセスに 1 回・呼び手は `ghost_session::register_systems`）。
pub(crate) fn register(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain_call_requests
            .after(dispatch_pointer_events)
            .after(InputSlot::AfterBalloonLeave)
            .after(crate::other_ghost_line::drain_other_ghost_lines),
    );
    world
        .get_resource_or_init::<GhostSeatForgetters>()
        .register(forget_call);
    exit_wait::register_gate(
        world,
        "ghost-call",
        Arc::new(WorkGate::default()),
        discard_for_exit,
    );
    crate::other_ghost_line::register(world);
}

/// 台本からの呼び出し要求の受信端（席の表に席ごと・ゴーストごとに新品）。
pub(crate) struct CallRx(pub(crate) Receiver<CallRequestRaw>);

/// 席ごとに台本の呼び出し要求を汲んで「自動」の出どころで入口へ渡し、次に呼び出しの控えを持つ席ごとに
/// [`advance`] を 1 回呼ぶ（Input の系）。
pub(crate) fn drain_call_requests(world: &mut World) {
    drain_call_requests_with(world, list_ghosts);
}

/// 系の中身。目録の読み方を外から受ける（決定論テスト用）。
pub(crate) fn drain_call_requests_with(
    world: &mut World,
    mut read: impl FnMut(&BasewareRoots) -> Vec<GhostEntry>,
) {
    for caller in seats_in_map::<CallRx>(world) {
        let pending: Vec<CallRequestRaw> = in_seat_map::<CallRx>(world, caller)
            .map(|rx| rx.0.try_iter().collect())
            .unwrap_or_default();
        for raw in pending {
            let req = CallRequest {
                ghost: GhostSpec::Name(raw.name),
                raise_event: raw.raise_event,
                origin: ChangeOrigin::Automatic,
            };
            let _ = request_ghost_call_with(world, caller, req, pick_index, &mut read);
        }
    }
    for caller in seats_in_map::<CallInFlight>(world) {
        let _ = advance(world, caller);
    }
}

/// 控えを 1 回進めた決まり。
enum Step {
    Wait,
    Cancel(&'static str),
    Boot(PathBuf),
}

/// 呼ぶ側の席の控えを 1 回進める。待つなら `None`。起こしたら呼ばれた席、起こせない・取りやめたら理由。
/// どちらでも控えを外し、理由つきで記録する（イベントは送らない）。
pub(crate) fn advance(
    world: &mut World,
    caller: GhostSeatId,
) -> Option<Result<GhostSeatId, &'static str>> {
    let purpose = in_seat_map::<CallInFlight>(world, caller)?.purpose;
    let cancel = match purpose {
        _ if is_closing(world, caller) => Some("closing"),
        CallPurpose::Call => None,
        CallPurpose::GhostSwap => handover::cannot_hand_over(world, caller),
    };
    let has_session = world
        .get_non_send::<GhostSeats>()
        .is_some_and(|seats| seats.get(caller).is_some());
    let flight = in_seat_map_mut::<CallInFlight>(world, caller)?;
    let step = match cancel {
        Some(reason) => Step::Cancel(reason),
        None => step(flight, has_session),
    };
    match step {
        Step::Wait => None,
        Step::Cancel(reason) => {
            let flight = take_from_seat_map::<CallInFlight>(world, caller)?;
            cancelled(world, caller, &flight, reason);
            Some(Err(reason))
        }
        Step::Boot(dir) => {
            let flight = take_from_seat_map::<CallInFlight>(world, caller)?;
            Some(boot(world, caller, flight, dir))
        }
    }
}

fn step(flight: &mut CallInFlight, has_session: bool) -> Step {
    if let CallGap::Waiting(rx) = &flight.gap {
        flight.gap = match rx.try_recv() {
            Ok(None) => return Step::Wait,
            Ok(Some(TalkGap::Reached { script, .. })) => CallGap::Done { script },
            Ok(Some(TalkGap::CancelledByUser)) => return Step::Cancel("user_break"),
            Ok(Some(TalkGap::Left { reason })) => {
                return Step::Cancel(match reason {
                    GapLeft::Closing => "closing",
                    GapLeft::GhostChange => "ghost_change",
                    GapLeft::NotSteady => "not_steady",
                });
            }
            Ok(Some(TalkGap::NotSent { .. })) => return Step::Cancel("not_sent"),
            Err(_) if has_session => return Step::Cancel("gap_overtaken"),
            Err(_) => return Step::Cancel("caller_stopped"),
        };
    }
    wait_copy(flight).map_or(Step::Wait, Step::Boot)
}

/// 起こすフォルダ（写す要なし＝目録のまま・写し終えた＝答え・写し中＝`None`）。
fn wait_copy(flight: &mut CallInFlight) -> Option<PathBuf> {
    let folder = &flight.target.folder;
    let _ = take_done(&mut flight.copy, &flight.target.dir, || {
        tracing::error!(
            event = "ghost_call_copy_lost",
            ghost = %folder,
            "写しのスレッドが答えを返さずに終わった——元のフォルダから起こす"
        );
    });
    match &flight.copy {
        SwitchCopy::None => Some(flight.target.dir.clone()),
        SwitchCopy::Done(dir) => Some(dir.clone()),
        SwitchCopy::Running(_) => None,
    }
}

fn boot(
    world: &mut World,
    caller: GhostSeatId,
    flight: CallInFlight,
    dir: PathBuf,
) -> Result<GhostSeatId, &'static str> {
    let purpose = flight.purpose;
    let (seat_origin, boot_origin, arrival) = match purpose {
        CallPurpose::Call => {
            let script = match flight.gap {
                CallGap::Done { script } => script,
                CallGap::NotRaised | CallGap::Waiting(_) => None,
            };
            let from = ChangedFrom {
                sakura_name: flight.caller.sakura_name,
                script: script.unwrap_or_default(),
                name: flight.caller.name,
                dir: std::path::absolute(&flight.caller.dir)
                    .unwrap_or(flight.caller.dir)
                    .display()
                    .to_string(),
            };
            let arrival = ArrivalPending::Called {
                caller,
                caller_folder: flight.caller.folder,
            };
            (GhostSeatOrigin::Called, BootOrigin::Called(from), arrival)
        }
        CallPurpose::GhostSwap => (
            GhostSeatOrigin::Startup,
            BootOrigin::Plain,
            ArrivalPending::Booted,
        ),
    };
    match boot_extra_seat_with(world, &dir, seat_origin, boot_origin) {
        Ok(seat) => {
            put_in_seat_map(world, seat, arrival);
            tracing::info!(
                event = "ghost_call_booted",
                caller = %caller,
                ghost = seat_ghost_name(world, caller),
                to = %flight.target.name,
                purpose = ?purpose,
                origin = flight.origin.as_ref_str(),
                seat = %seat,
                dir = %dir.display(),
                "呼ばれたゴーストを起こした"
            );
            // 断りは予約の口が記録する（交代モードでなければ、呼ばれたゴーストは並んで出る）。
            let _ = handover::to_running(world, caller, seat, purpose.cause());
            Ok(seat)
        }
        Err(refusal) => {
            let reason = match refusal {
                ExtraSeatRefusal::DuplicateGhost { .. } => "running_in_other_seat",
                ExtraSeatRefusal::NotFound => "not_found",
                ExtraSeatRefusal::Unreadable { .. } => "unreadable",
                ExtraSeatRefusal::BootFailed { .. } => "boot_failed",
            };
            tracing::warn!(
                event = "ghost_call_failed",
                caller = %caller,
                ghost = seat_ghost_name(world, caller),
                to = %flight.target.name,
                purpose = ?purpose,
                dir = %dir.display(),
                reason,
                "呼ばれたゴーストを起こせなかった（席を残さない・既定へ戻さない）"
            );
            Err(reason)
        }
    }
}

fn cancelled(world: &World, caller: GhostSeatId, flight: &CallInFlight, reason: &'static str) {
    let ghost = seat_ghost_name(world, caller);
    let to = &flight.target.name;
    if reason == "not_sent" {
        tracing::error!(
            event = "ghost_call_cancelled",
            caller = %caller,
            ghost,
            to = %to,
            origin = flight.origin.as_ref_str(),
            reason,
            "OnGhostCalling を送れなかったので呼び出しを取りやめる"
        );
    } else if flight.purpose == CallPurpose::GhostSwap {
        tracing::warn!(
            event = "ghost_call_cancelled",
            caller = %caller,
            ghost,
            to = %to,
            purpose = ?flight.purpose,
            origin = flight.origin.as_ref_str(),
            reason,
            "切り替え先を起こす前に、切り替えを続けられなくなったので取りやめる"
        );
    } else {
        tracing::warn!(
            event = "ghost_call_cancelled",
            caller = %caller,
            ghost,
            to = %to,
            origin = flight.origin.as_ref_str(),
            reason,
            "OnGhostCalling の台詞の切れ目に達しなかったので呼び出しを取りやめる"
        );
    }
}

/// 席を忘れるときに呼び出しの控えを捨てる。
fn forget_call(world: &mut World, caller: GhostSeatId) {
    if let Some(flight) = take_from_seat_map::<CallInFlight>(world, caller) {
        dropped(caller, &flight, "caller_gone");
    }
}

/// アプリの終わりに全部の控えを捨てる。
fn discard_for_exit(world: &mut World) {
    for caller in seats_in_map::<CallInFlight>(world) {
        if let Some(flight) = take_from_seat_map::<CallInFlight>(world, caller) {
            dropped(caller, &flight, "exit");
        }
    }
}

fn dropped(caller: GhostSeatId, flight: &CallInFlight, reason: &'static str) {
    tracing::warn!(
        event = "ghost_call_dropped",
        caller = %caller,
        ghost = %flight.caller.name,
        to = %flight.target.name,
        purpose = ?flight.purpose,
        reason,
        "呼び出しの控えを捨てた（呼ばない）"
    );
}

#[cfg(test)]
#[path = "ghost_call_progress_tests.rs"]
mod tests;
