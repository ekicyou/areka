//! 起動中のゴーストへ入れる一周（窓口の子）。
//!
//! 背景のスレッドから預かった書庫（高々 1 件）を段で進める: 預かった → 切替を頼んだ → 展開中 →
//! 起こし直した。預かったら切替の入口（`request_ghost_switch`）へ「同じフォルダ・知らせなし・出どころ＝自動」で頼む
//! （再生中の台詞の終わりは kanade の保留が待つ）。頼んでいる間は印（[`boot_hold`]）を立て、切替の
//! 道筋は全窓を閉じた後に起こすのを待たせて知らせる。受けた [`run_between`] が「降ろした」を背景の
//! スレッドへ返し、背景のスレッドが展開し終えた答え [`extracted`] で切替を続け、定常到達 [`on_steady`] で背景のスレッドへ返事をする。
//! 展開の成否によらず、切替の道筋はそのまま進む。

use areka_actor::ReplySender;
use areka_ghost::same_folder_name;
use areka_kanade::ChangeOrigin;
use areka_nar::NarArchive;
use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;

use super::{InstallDesk, reply_to, with_desk};
use crate::install::worker::OverwriteAnswer;
use areka_interface::boot_context::BootContext;
use areka_interface::exit::FirstExit;
use areka_interface::marks::BootHoldFor;
use areka_session::ghost_switch::{
    GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch, resume_between, switch_in_flight,
};

/// 預かった書庫の段。
enum Stage {
    /// 預かった（切替はまだ頼んでいない・次の定常到達で頼む）。
    Held(NarArchive, ReplySender<OverwriteAnswer>),
    /// 預かったが別の切替の最中だった（その予約が下りた tick か次の定常到達で頼み直す）。
    Busy(NarArchive, ReplySender<OverwriteAnswer>),
    /// この席へ切替を頼んだ（切替の入口が受理した）。席を持たない注文の席は途中で替わりうるので、頼んだ席を持つ。
    Requested(
        NarArchive,
        ReplySender<OverwriteAnswer>,
        Option<GhostSeatId>,
    ),
    /// 降ろしたと返した（背景のスレッドが展開している・切替は起こす前で待っている）。
    Extracting,
    /// 展開の答えを受けて起こし直した（定常到達で背景のスレッドへ返事をする）。
    Resumed(ReplySender<()>),
}

/// 預かった書庫と段（窓口が高々 1 件持つ）。
pub(super) struct Pending {
    /// 宛先のゴーストのフォルダ名（`ghost` は書庫の `directory`・`supplement` は宛先のゴースト）。
    folder: String,
    stage: Stage,
}

/// 背景のスレッドの上書きの頼みを預かり、切替を頼む。
pub(super) fn take(
    world: &mut World,
    archive: NarArchive,
    target_ghost: Option<String>,
    reply: ReplySender<OverwriteAnswer>,
) {
    let folder = target_ghost.unwrap_or_else(|| archive.manifest().directory.clone());
    let pending = Pending {
        folder,
        stage: Stage::Held(archive, reply),
    };
    if let Some(old) = with_desk(world, |desk| desk.overwrite.replace(pending)).flatten() {
        // 背景のスレッドは返事を待って止まるので 2 件目は来ない。来たら古い方を閉じる。
        tracing::warn!(
            event = "install_overwrite_replaced",
            old = %old.folder,
            "[install] 預かった書庫が 2 件になったので、古い方を閉じます"
        );
    }
    request(world);
}

/// 預かった書庫（「預かった」か「別の切替の最中だった」）について切替を頼む。宛先がもう起動中の
/// ゴーストでなければ書庫を返す。
fn request(world: &mut World) {
    let seat = super::order_seat(world);
    let running = seat
        .and_then(|seat| areka_session::ghost_session::seat_current(world, seat))
        .map(|c| c.ghost.folder.clone());
    let Some(pending) = with_desk(world, |desk| desk.overwrite.take()).flatten() else {
        return;
    };
    let (Stage::Held(archive, reply) | Stage::Busy(archive, reply)) = pending.stage else {
        with_desk(world, |desk| desk.overwrite = Some(pending));
        return;
    };
    // 目録と同じ綴り（起動中のゴーストのフォルダ名）で名指しする。起動の文脈が無ければ預かった宛先の
    // まま頼み、切替の入口の判定（`NoContext`）に任せる。
    let folder = match running {
        None => pending.folder.clone(),
        Some(running) => match running.filter(|r| same_folder_name(r, &pending.folder)) {
            Some(running) => running,
            None => {
                tracing::debug!(
                    event = "install_overwrite_returned",
                    folder = %pending.folder,
                    "[install] 宛先はもう起動中のゴーストではないので、書庫を返します"
                );
                reply_to(reply, OverwriteAnswer::NotRunning(archive));
                return;
            }
        },
    };
    let req = SwitchRequest {
        ghost: GhostSpec::Folder(folder),
        raise_event: false,
        origin: ChangeOrigin::Automatic,
        boot_event: None,
    };
    let verdict = match seat {
        Some(seat) => request_ghost_switch(world, seat, req),
        None => SwitchVerdict::NoContext,
    };
    let stage = match verdict {
        SwitchVerdict::Accepted => {
            tracing::info!(
                event = "install_overwrite_requested",
                folder = %pending.folder,
                "[install] 起動中のゴーストを降ろして入れるために、同じゴーストへの切替を頼みました"
            );
            Stage::Requested(archive, reply, seat)
        }
        // 別の切替の最中: 預かったまま、その予約が下りた tick か次の定常到達で頼み直す。
        SwitchVerdict::Busy => Stage::Busy(archive, reply),
        SwitchVerdict::NotFound
        | SwitchVerdict::NoContext
        | SwitchVerdict::Updating
        | SwitchVerdict::RunningInOtherSeat { .. }
        | SwitchVerdict::CallBooting
        | SwitchVerdict::DisplaySwitched
        | SwitchVerdict::BootFailed
        | SwitchVerdict::NotDisplayed
        | SwitchVerdict::CopyRefused => {
            tracing::warn!(
                event = "install_overwrite_unavailable",
                verdict = ?verdict,
                folder = %pending.folder,
                "[install] 起動中のゴーストを降ろして入れられないので、書庫を返してよそへの展開へ進ませます"
            );
            reply_to(reply, OverwriteAnswer::NotRunning(archive));
            return;
        }
    };
    let pending = Pending { stage, ..pending };
    with_desk(world, |desk| desk.overwrite = Some(pending));
}

/// 段が「切替を頼んだ」の間だけ、起こすのを待たせる切替先と頼んだ席。
pub(super) fn boot_hold(desk: &InstallDesk) -> Option<BootHoldFor> {
    let pending = desk.overwrite.as_ref()?;
    let Stage::Requested(_, _, seat) = pending.stage else {
        return None;
    };
    Some(BootHoldFor {
        folder: pending.folder.clone(),
        seat,
    })
}

/// 席 `seat` の切替が、降ろして全窓を閉じた後に起こすのを待っている: 「降ろした」を背景のスレッドへ
/// 返す。返せなければ、待たせた切替を続けて起こす。
pub(super) fn run_between(world: &mut World, seat: GhostSeatId) {
    // 並びと、起動中のゴーストの場所（根の下のゴーストのときだけ）。
    let running = areka_session::ghost_session::seat_current(world, seat)
        .and_then(|c| c.ghost.folder.as_ref().map(|_| c.ghost.dir.clone()));
    let roots = world
        .get_resource::<BootContext>()
        .map(|ctx| (ctx.roots.clone(), running));
    let down = with_desk(world, |desk| {
        let Some(pending) = desk.overwrite.as_ref() else {
            return false;
        };
        if !matches!(pending.stage, Stage::Requested(..)) {
            return false;
        }
        let Some((roots, running)) = roots else {
            tracing::debug!(
                event = "install_overwrite_skipped",
                folder = %pending.folder,
                "[install] 預かった宛先への切替ではない（または起動の文脈が無い）ので、展開しません"
            );
            return false;
        };
        let Some(Pending {
            folder,
            stage: Stage::Requested(archive, reply, _),
        }) = desk.overwrite.take()
        else {
            return false;
        };
        let down = OverwriteAnswer::Down {
            archive,
            roots,
            running,
        };
        if !reply_to(reply, down) {
            return false;
        }
        desk.overwrite = Some(Pending {
            folder,
            stage: Stage::Extracting,
        });
        true
    });
    if down != Some(true) {
        resume_between(world);
    }
}

/// 背景のスレッドが展開し終えた: 段が「展開中」なら待たせた切替を続けて起こし、定常到達を待つ。
/// 段が合わなければ（終了の後・切替の中止の後）warn を 1 件残してその場で返事をする。
pub(super) fn extracted(world: &mut World, reply: ReplySender<()>) {
    let resumed = with_desk(world, |desk| {
        let Some(pending) = desk
            .overwrite
            .as_mut()
            .filter(|p| matches!(p.stage, Stage::Extracting))
        else {
            tracing::warn!(
                event = "install_overwrite_unexpected",
                folder = desk.overwrite.as_ref().map(|p| p.folder.as_str()),
                "[install] 展開中でないのに展開し終えた知らせが来たので、切替は続けずに返事だけします"
            );
            reply_to(reply, ());
            return false;
        };
        pending.stage = Stage::Resumed(reply);
        true
    });
    if resumed == Some(true) {
        resume_between(world);
    }
}

/// 背景のスレッドが倒れた: 展開の最中なら書庫を捨て、待たせた切替を続けて起こす。
pub(super) fn on_worker_panicked(world: &mut World) {
    let extracting = with_desk(world, |desk| {
        desk.overwrite
            .take_if(|p| matches!(p.stage, Stage::Extracting))
            .is_some()
    });
    if extracting == Some(true) {
        resume_between(world);
    }
}

/// 終了が始まった（`desk::discard_for_exit` から）: 預かった書庫を捨て、宛先のフォルダ名と段の語を
/// 返す。返信端は落とす（背景のスレッドは閉じた扱いで止まるか、書き終えていれば結果を手続きへ返す）。
/// 待たせた切替は解かない（プロセスは終わるので起こさない）。
pub(super) fn discard(desk: &mut InstallDesk) -> Option<(String, &'static str)> {
    let pending = desk.overwrite.take()?;
    let stage = match pending.stage {
        Stage::Held(..) => "held",
        Stage::Busy(..) => "busy",
        Stage::Requested(..) => "requested",
        Stage::Extracting => "extracting",
        Stage::Resumed(_) => "resumed",
    };
    Some((pending.folder, stage))
}

/// 定常到達: 「起こし直した」なら背景のスレッドへ返事をして消す。「切替を頼んだ」のまま予約が消えて
/// いれば「預かった」へ戻し、「預かった」「別の切替の最中だった」なら切替を頼み直す。
pub(super) fn on_steady(world: &mut World) {
    requeue_if_cancelled(world);
    let ask = with_desk(world, |desk| match desk.overwrite.take() {
        Some(Pending {
            stage: Stage::Resumed(reply),
            ..
        }) => {
            reply_to(reply, ());
            false
        }
        other => {
            desk.overwrite = other;
            matches!(
                desk.overwrite,
                Some(Pending {
                    stage: Stage::Held(..) | Stage::Busy(..),
                    ..
                })
            )
        }
    });
    if ask == Some(true) {
        request(world);
    }
}

/// 毎 tick（取り出しの系から）: 「切替を頼んだ」のまま予約が消えていれば「預かった」へ戻して次の
/// 定常到達を待つ（頼み直しても終了の保留や起動の途中で同じく断られるだけ）。「別の切替の最中だった」
/// なら、その予約が下りた tick に頼み直す（中止された切替は定常到達を伴わない）。終了が指示された後は
/// 頼み直さない。
pub(super) fn on_tick(world: &mut World) {
    requeue_if_cancelled(world);
    let busy = world.get_non_send::<InstallDesk>().is_some_and(|desk| {
        matches!(
            desk.overwrite,
            Some(Pending {
                stage: Stage::Busy(..),
                ..
            })
        )
    });
    if busy && !order_seat_switching(world) && !world.contains_resource::<FirstExit>() {
        request(world);
    }
}

/// 「切替を頼んだ」のまま切替の予約が消えていたら（切替が中止された）「預かった」へ戻す。
fn requeue_if_cancelled(world: &mut World) {
    if order_seat_switching(world) {
        return;
    }
    with_desk(world, |desk| {
        let Some(pending) = desk.overwrite.take() else {
            return;
        };
        let stage = match pending.stage {
            Stage::Requested(archive, reply, _) => {
                tracing::info!(
                    event = "install_overwrite_requeued",
                    folder = %pending.folder,
                    "[install] 頼んだ切替が中止されたので、書庫を預かり直して次の定常到達で頼み直します"
                );
                Stage::Held(archive, reply)
            }
            stage => stage,
        };
        desk.overwrite = Some(Pending { stage, ..pending });
    });
}

/// 切替を頼んだ席（頼む前は注文の席）。
fn requested_seat(world: &World) -> Option<GhostSeatId> {
    let requested =
        world
            .get_non_send::<InstallDesk>()
            .and_then(|desk| match desk.overwrite.as_ref()?.stage {
                Stage::Requested(_, _, seat) => seat,
                _ => None,
            });
    requested.or_else(|| super::order_seat(world))
}

fn order_seat_switching(world: &World) -> bool {
    requested_seat(world).is_some_and(|seat| switch_in_flight(world, seat).is_some())
}
