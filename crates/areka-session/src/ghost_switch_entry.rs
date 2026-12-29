//! ゴーストの切替の入口（受け口・予約の判定・行き先の解き・受け入れ）。

use super::*;
use crate::ghost_swap::handover;
use crate::package::InstallSide;
use crate::roots::user_root::copy_or_refuse;
use areka_ghost::StoreKind;
use areka_input::input_slot::InputSlot;
use areka_interface::marks::is_busy;
use areka_interface::seat_ghost::seat_ghost;
use areka_interface::swap_board::board::{HandoverRefusal, SwitchCause};
use areka_interface::switch_in_flight::{PrevGhost, SwitchInFlight, SwitchStage, SwitchTarget};

/// 台本からの切替要求の受信端（席の表に席ごと・ゴーストごとに新品）。
pub(crate) struct ChangeRx(pub(crate) Receiver<ChangeRequestRaw>);

/// 受信端を席の表へ据える（ゴーストごと・系は登録しない＝登録は [`register_change_drain`]）。
///
/// 呼び手は席を据える所（`switch_seat::bind_pending_switch_lines`）。席の前のゴーストの受信端は置き換わって落ちる。
pub(crate) fn wire_change_rx(world: &mut World, seat: GhostSeatId, rx: Receiver<ChangeRequestRaw>) {
    put_in_seat_map(world, seat, ChangeRx(rx));
}

/// 取り出しの系を入力の段へ登録する（プロセスに 1 回・持ち物は置かない）。
///
/// 並びは説明書の取り出しと同じく `dispatch_pointer_events` の後。呼び手は `ghost_session::register_systems`。
pub(crate) fn register_change_drain(world: &mut World) {
    world.resource_mut::<Schedules>().add_systems(
        Input,
        drain_change_requests
            .after(dispatch_pointer_events)
            .after(InputSlot::AfterBalloonLeave)
            .after(crate::shell_balloon_switch::drain_switch_requests),
    );
}

/// 席を起きた順に回し、溜まった台本の切替要求を全件取り出して、1 件ごとにその席の要求として入口へ
/// 「自動」の出どころで渡す（Input の系）。
///
/// 先頭で `switch_copy::poll` を呼び、写しが終わっていれば `switch_to` でゴーストを降ろして起こす。
/// 受信端がどの席にも無ければ無操作（LogSink の起動・結線の前）。受け口の借用を切ってから入口を呼ぶ。
pub(crate) fn drain_change_requests(world: &mut World) {
    drain_change_requests_with(world, list_ghosts);
}

/// 取り出しの中身。目録の読み方を外から受ける（決定論テスト用）。
pub(super) fn drain_change_requests_with(
    world: &mut World,
    mut read: impl FnMut(&BasewareRoots) -> Vec<GhostEntry>,
) {
    crate::switch_copy::poll(world);
    let seats = seats_in_map::<ChangeRx>(world);
    if seats.is_empty() {
        tracing::trace!(
            event = "change_drain_no_wiring",
            "台本の切替要求の受信端が無い——取り出しは無操作"
        );
        return;
    }
    let mut catalog = None;
    for seat in seats {
        let pending: Vec<ChangeRequestRaw> = in_seat_map::<ChangeRx>(world, seat)
            .map(|rx| rx.0.try_iter().collect())
            .unwrap_or_default();
        for raw in pending {
            request_ghost_switch_with(
                world,
                seat,
                SwitchRequest {
                    ghost: GhostSpec::Name(raw.name),
                    raise_event: raw.raise_event,
                    origin: ChangeOrigin::Automatic,
                    boot_event: None,
                },
                pick_index,
                &mut catalog,
                &mut read,
            );
        }
    }
}

/// 純粋: 目録の項目と指し方から切替先を決める。
///
/// 名前は `descript.txt` の `name` と先に突き合わせ、一致が無ければフォルダ名と突き合わせる。
/// フォルダ名の指し方はフォルダ名とだけ突き合わせる。`name` は大文字小文字を区別し、フォルダ名は
/// 1 つの規則（`same_folder_name`）で比べる。今のゴーストも除外しない。`sakura_name` は fs を
/// 読むので入口が埋める（ここでは `None`）。
pub(crate) fn resolve_switch_target(
    entries: &[GhostEntry],
    spec: &GhostSpec,
) -> Option<SwitchTarget> {
    let by_folder = |want: &str| {
        entries
            .iter()
            .find(|e| same_folder_name(&e.identity.folder, want))
    };
    let hit = match spec {
        GhostSpec::Name(want) => entries
            .iter()
            .find(|e| e.identity.name.as_deref() == Some(want.as_str()))
            .or_else(|| by_folder(want)),
        GhostSpec::Folder(want) => by_folder(want),
    }?;
    Some(SwitchTarget {
        dir: hit.dir.clone(),
        folder: hit.identity.folder.clone(),
        name: hit
            .identity
            .name
            .clone()
            .unwrap_or_else(|| hit.identity.folder.clone()),
        sakura_name: None,
    })
}

/// 切替要求の唯一の入口（`seat` は切り替える席）。乱数は本番の `pick_index`。
pub fn request_ghost_switch(
    world: &mut World,
    seat: GhostSeatId,
    req: SwitchRequest,
) -> SwitchVerdict {
    request_ghost_switch_with(world, seat, req, pick_index, &mut None, &mut list_ghosts)
}

/// 入口の中身。乱数と目録の読み方を外から受ける（決定論テスト用）。`catalog` は目録を 1 度だけ埋める置き場で、
/// 取り出しの系が 1 回の取り出しの間だけ共用する。席に予約が在れば `warn!(ghost_switch_busy)`、更新の実行中のメニューの要求は `warn!(ghost_switch_updating)`。
/// 名前の要求は特別な名前を解いてから目録と突き合わせ（解けたら `info!(ghost_switch_resolved)`）、切替先が決まらない（該当なし・特別な名前が解けない）
/// ときは `warn!(ghost_switch_unknown)` を `reason` つきで 1 件（降ろさず kanade へ何も送らない）。特別な名前はほかの席で動いているゴーストを候補から外して解き、
/// 決まった切替先がほかの席で動いていれば `warn!(ghost_switch_refused)` で断る（何も送らない）。決まったら [`accept_switch`] へ。
/// 交代モードの間は、動いているゴーストも候補に残し、断る代わりに表示の切り替えを予約する。起きていない
/// 切替先は隠れたまま起こしてから予約する。隠れている席からの、別のゴーストへの要求は断る。
/// 呼ばれて起動の台詞を終えていない席の要求は、何より先に `warn!(ghost_switch_refused{reason: call_booting})` で断る。
pub(super) fn request_ghost_switch_with(
    world: &mut World,
    seat: GhostSeatId,
    req: SwitchRequest,
    pick: impl FnOnce(usize) -> usize,
    catalog: &mut Option<Vec<GhostEntry>>,
    read: &mut impl FnMut(&BasewareRoots) -> Vec<GhostEntry>,
) -> SwitchVerdict {
    if crate::seat_arrival::is_call_booting(world, seat) {
        tracing::warn!(
            event = "ghost_switch_refused",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            spec = ?req.ghost,
            reason = "call_booting",
            "呼ばれたゴーストが起動の台詞を終えていないので切替を断る（何も送らない）"
        );
        return SwitchVerdict::CallBooting;
    }
    if reserved(world, seat, &req.ghost) {
        return SwitchVerdict::Busy;
    }
    if req.origin == ChangeOrigin::Manual && is_busy(world, BUSY_UPDATE) {
        tracing::warn!(
            event = "ghost_switch_updating",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            spec = ?req.ghost,
            "ネットワーク更新の実行中にメニューからゴーストの切替要求が届いた——無視する"
        );
        return SwitchVerdict::Updating;
    }
    let Some(ctx) = world.get_resource::<BootContext>() else {
        return no_boot_context(world, seat);
    };
    let entries = &*catalog.get_or_insert_with(|| read(&ctx.roots));
    let current = seat_current(world, seat).map(|c| &c.ghost);
    let current_folder = current.and_then(|g| g.folder.clone());
    // 特別な名前は同名のゴーストより先に解く。メニューのフォルダの名指しは素通し。記録は読むだけ。
    let spec = match &req.ghost {
        GhostSpec::Name(name) => {
            let last = world
                .get_resource::<LastInstalledGhost>()
                .map(|r| r.0.as_str());
            let candidates: Vec<GhostEntry> = entries
                .iter()
                .filter(|e| handover::name_candidate(world, &e.identity.folder, seat, true))
                .cloned()
                .collect();
            match resolve_special_name(name, &candidates, current_folder.as_deref(), last, pick) {
                NameResolution::Plain => req.ghost.clone(),
                NameResolution::Resolved { folder, position } => {
                    tracing::info!(
                        event = "ghost_switch_resolved",
                        seat = %seat,
                        ghost = seat_ghost_name(world, seat),
                        name = %name,
                        to = %folder,
                        position = ?position,
                        "特別な名前を目録のフォルダ名へ解いた"
                    );
                    GhostSpec::Folder(folder)
                }
                NameResolution::Unresolved(reason) => {
                    tracing::warn!(
                        event = "ghost_switch_unknown",
                        seat = %seat,
                        ghost = seat_ghost_name(world, seat),
                        reason = reason.as_ref_str(),
                        spec = ?req.ghost,
                        "{}",
                        reason.describe()
                    );
                    return SwitchVerdict::NotFound;
                }
            }
        }
        GhostSpec::Folder(_) => req.ghost.clone(),
    };
    let Some(target) = resolve_switch_target(entries, &spec) else {
        tracing::warn!(
            event = "ghost_switch_unknown",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "name",
            spec = ?req.ghost,
            "切替先が目録のどのゴーストにも一致しない——切替を無視する（降ろさず知らせも送らない）"
        );
        return SwitchVerdict::NotFound;
    };
    let target = match current {
        Some(current) => crate::same_folder_pin::pin_to_current(target, current),
        None => target,
    };
    if let Some(other) = seat_running(world, &target.folder, Some(seat)) {
        match handover::to_running(world, seat, other, SwitchCause::GhostSwitch) {
            Ok(()) => return SwitchVerdict::DisplaySwitched,
            Err(HandoverRefusal::NotDisplayed) => return SwitchVerdict::NotDisplayed,
            Err(HandoverRefusal::ModeOff) => {}
            Err(_) => return SwitchVerdict::RunningInOtherSeat { seat: other },
        }
        tracing::warn!(
            event = "ghost_switch_refused",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            to = %target.folder,
            other_seat = %other,
            reason = "running_in_other_seat",
            "切替先がほかの席で動いているので切替を断る（何も送らず、どの席も降ろさない）"
        );
        return SwitchVerdict::RunningInOtherSeat { seat: other };
    }
    // 求めた席で動いている（同じゴーストへの切替）なら、隠れていても普通の道で読み直す。
    let sleeping = seat_running(world, &target.folder, None).is_none();
    if sleeping && handover::refuse_hidden(world, seat, SwitchCause::GhostSwitch) {
        return SwitchVerdict::NotDisplayed;
    }
    let roots = ctx.roots.clone();
    // 受理の後の要求は予約が先に退けるので備え: 予約が同じ取り出しの中で下りても、切替の前に読んだ目録を使わせない。
    *catalog = None;
    if sleeping && handover::cannot_hand_over(world, seat).is_none() {
        return handover::to_sleeping(world, seat, target, req.origin, &roots);
    }
    accept_switch(world, seat, target, req)
}

/// 席に予約が在れば `warn!(ghost_switch_busy)` を残して `true`（入口と受理の後半が共有する）。
/// ほかの席の予約は見ない。
pub(super) fn reserved(world: &World, seat: GhostSeatId, spec: &GhostSpec) -> bool {
    let reserved = switch_in_flight(world, seat).is_some();
    if reserved {
        tracing::warn!(
            event = "ghost_switch_busy",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            spec = ?spec,
            "切替の途中に新しい切替要求が届いた——重ねずに無視する"
        );
    }
    reserved
}

pub(super) fn no_boot_context(world: &World, seat: GhostSeatId) -> SwitchVerdict {
    tracing::warn!(
        event = "ghost_switch_no_context",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        reason = "boot_context",
        "起動の文脈が無いので切替要求を無視する"
    );
    SwitchVerdict::NoContext
}

/// 受理の後半: 席の kanade へ切替の要求を送って席に予約 [`SwitchInFlight`] を立てる。席に予約が既に在れば
/// `warn!(ghost_switch_busy)` で退ける（読み直しの窓口は入口を通らずここを呼ぶ）。文脈・置き場の送出端が無ければ `warn!(ghost_switch_no_context)`、
/// 送出に失敗したら `error!(ghost_switch_send_failed)` で予約は立てない（送ってから立てるので、下ろすべき予約は残らない）。
/// 入れ先を守る走りでは送る前に同期で写し、写せなければ `warn!(ghost_switch_copy_refused)` で断る（何も送らない）。
pub(crate) fn accept_switch(
    world: &mut World,
    seat: GhostSeatId,
    mut target: SwitchTarget,
    req: SwitchRequest,
) -> SwitchVerdict {
    if reserved(world, seat, &req.ghost) {
        return SwitchVerdict::Busy;
    }
    let Some(ctx) = world.get_resource::<BootContext>() else {
        return no_boot_context(world, seat);
    };
    let current_folder = seat_current(world, seat).and_then(|c| c.ghost.folder.clone());
    let Some((kanade, prev)) = seat_ghost(world, seat).and_then(|g| {
        let names = g.names();
        let prev = PrevGhost {
            dir: g.ghost_dir().to_path_buf(),
            name: names.and_then(|n| n.name.clone()).or(current_folder),
            sakura_name: names.and_then(|n| n.sakura_name.clone()),
            shell_folder: g.current_shell_folder().unwrap_or_default(),
        };
        g.kanade().map(|k| (k.clone(), prev))
    }) else {
        tracing::warn!(
            event = "ghost_switch_no_context",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "ghost_slot",
            "切替の要求を送る先のゴーストが居ないので切替要求を無視する"
        );
        return SwitchVerdict::NoContext;
    };

    let side = crate::package::side_of(world);
    if let InstallSide::Sealed { dir: install } = &side
        && !crate::readonly::of(world)
    {
        match copy_or_refuse(
            &side,
            &ctx.roots,
            Some(install),
            StoreKind::Ghost,
            &target.dir,
        ) {
            Ok(dir) => target.dir = dir,
            Err(refused) => {
                tracing::warn!(
                    event = "ghost_switch_copy_refused",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    folder = %target.folder,
                    dir = %refused.dir.display(),
                    to = %refused.to.display(),
                    "切替先を利用者ごとの置き場へ写せないので切替を断る（何も送らず、今のゴーストを続ける）"
                );
                return SwitchVerdict::CopyRefused;
            }
        }
    }

    target.sakura_name = areka_ghost::catalog::sakura_name(&target.dir);
    let change = ChangeRequest {
        target: ChangeTarget {
            sakura_name: target.sakura_name.clone().unwrap_or_default(),
            name: target.name.clone(),
            dir: std::path::absolute(&target.dir)
                .unwrap_or_else(|_| target.dir.clone())
                .display()
                .to_string(),
        },
        origin: req.origin,
        raise_event: req.raise_event,
    };
    if kanade.send(KanadeMsg::ChangeGhost(change)).is_err() {
        tracing::error!(
            event = "ghost_switch_send_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            to = %target.name,
            "kanade へ切替の要求を送れなかった（kanade は止まっている）——切替を行わない"
        );
        return SwitchVerdict::NoContext;
    }
    crate::ghost_swap::drop_own_held(world, seat, "ghost_switch");
    tracing::info!(
        event = "ghost_switch_requested",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        from = ?prev.name,
        to = %target.name,
        raise_event = req.raise_event,
        origin = req.origin.as_ref_str(),
        boot_event = ?req.boot_event.as_ref().map(|(id, _)| *id),
        "切替の要求を kanade へ送った"
    );
    let exe_dir = crate::roots::user_root::exe_dir();
    let copy = crate::switch_copy::start(
        crate::readonly::of(world),
        &ctx.roots,
        exe_dir.as_deref(),
        &target.dir,
    );
    put_in_seat_map(
        world,
        seat,
        SwitchInFlight {
            target,
            prev,
            stage: SwitchStage::SendOff,
            boot_event: req.boot_event,
            copy,
        },
    );
    SwitchVerdict::Accepted
}
