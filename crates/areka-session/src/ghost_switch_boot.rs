//! ゴーストの切替先の起動・既定への戻り・降ろし・致命の扱い。

use super::*;
use crate::ghost_session::{DownTarget, shut_down_timed};
use crate::package::InstallSide;
use crate::seat_arrival::{ArrivalPending, GhostFace};
use areka_interface::switch_in_flight::{
    PrevGhost, SwitchInFlight, SwitchStage, SwitchTarget, WelcomeAttempt,
};

/// 切替先を起こす。
///
/// 席の予約の切替先へ: 席のゴーストを同期で降ろす → 席の窓を閉じる → 本体の上書きの口 → [`boot_into`]（由来＝切替で
/// 来た〔予約に起動の知らせが在ればネットワーク更新で読み直した〕・経路＝切替）。成功なら段を「迎え入れ（切替先）」に。同期の失敗は、切替先が既定なら致命、
/// そうでなければ [`switch_to_default`]（窓は投函していないので壊れた切替先の窓は生えない）。
/// 上書きの口が [`hold_between`] を呼んだら起こさずに戻り、[`resume_between`] が続きを起こす（段は送り出しのまま）。
///
/// shiori の読み直し（窓口自身の予約・[`crate::reload::wants_runtime_only`]）だけは降ろさず・窓を閉じず・
/// 起動中のゴーストへ入れる一周も回さずに、[`rebuild_runtime_in_place`] で実行系だけを組み直す。組み直せたら段を「迎え入れ（切替先）」に。
/// 降ろした直後の記憶を書けなければ予約を下ろして書けない致命へ。起こせなければ、切替先が既定なら致命、そうでなければ [`switch_to_default`]。
pub fn switch_to(world: &mut World, seat: GhostSeatId, handoff: ChangeHandoff) {
    let Some((target, prev, boot_event)) = switch_in_flight(world, seat)
        .map(|f| (f.target.clone(), f.prev.clone(), f.boot_event.clone()))
    else {
        tracing::error!(
            event = "ghost_switch_no_reservation",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "切替の予約が無いのに切替先を起こす指示が来た——何もしない"
        );
        return;
    };
    // 写し中なら段を「写し待ち」にして戻る（前のゴーストはそのまま・`switch_copy::poll` が続きを走らせる）。
    let Some(dir) = crate::switch_copy::boot_dir(world, seat, &handoff) else {
        return;
    };
    // shiori の読み直し（窓口自身の予約）: 窓・seriko・loop ticker を残して実行系だけを組み直す。
    // `take_down`・`close_windows_for_restart`・`run_overwrite_between` は呼ばない。
    if crate::reload::wants_runtime_only(world, seat) {
        match rebuild_runtime_in_place(world, seat, &target.name) {
            RuntimeRebuild::Rebuilt => {
                crate::seat_arrival::on_seat_booted(world, seat, None);
                set_stage(world, seat, WelcomeAttempt::Target);
            }
            RuntimeRebuild::WriteFailed(failure) => {
                end_switch(world, seat, SwitchEnd::WriteFailure);
                crate::write_failure::fatal(world, failure);
            }
            RuntimeRebuild::BootFailed
                if same_folder_name(&target.folder, DEFAULT_GHOST_FOLDER) =>
            {
                fatal(
                    world,
                    seat,
                    format!("読み直した既定ゴースト {} を起こせなかった", target.name),
                )
            }
            RuntimeRebuild::BootFailed => switch_to_default(world, seat, &target.name),
        }
        return;
    }
    let carries = crate::reload::carries_shell_state(world, seat);
    let carry = areka_runtime::shell_carry::capture_for_reload(world, Some(seat), carries);
    let reason = if carries {
        DiscardReason::Reload
    } else {
        DiscardReason::Switch
    };
    log_stay_on_top_discard(world, seat, reason);
    // 更新の後の読み直しも同じゴーストへの切替で来る。次の起動だけが記憶から探し直す。
    let same_ghost = prev
        .dir
        .file_name()
        .is_some_and(|name| same_folder_name(&name.to_string_lossy(), &target.folder));
    let shell = same_ghost
        .then(|| crate::reload::shell_to_reload(world, seat))
        .flatten();
    take_down(world, seat);
    // 降ろし終えた直後に、名簿のこの席の位置を切替先へ書き換える（最後のゴースト＝既定・印＝切替先）。
    // 既定への戻しと致命はこれに触れない（印は切替先のまま）。
    // 書けなければ切替の予約を下ろして致命へ渡し、切替先を起こさずに戻る。
    let writes_app = crate::ghost_session::ghost_seats::writes_app_scope(world, Some(seat));
    if let Err(failure) = crate::seat_roster::try_update(world, |roster, dir| {
        if writes_app {
            roster.replace(dir, seat, &target.folder)
        } else {
            Ok(())
        }
    }) {
        end_switch(world, seat, SwitchEnd::WriteFailure);
        crate::write_failure::fatal(world, failure);
        return;
    }
    let closed = Some(close_windows_for_restart(world, seat));
    // 起動中のゴーストへ入れる一周（本体の `install::desk::run_overwrite_between`）。口の中で
    // [`hold_between`] が呼ばれたら、起こすのは [`resume_between`] まで待つ。前の切替の材料の無い印は先に消す。
    super::between::clear_stale_hold(world);
    (BodySystems::of(world).overwrite_between)(world);
    let arrival = ArrivalPending::Changed {
        prev: prev_face(&prev),
        script: handoff.script.clone(),
    };
    // 読み直しの窓口自身の予約なら読み直しの由来。それ以外は、起動の知らせが在れば
    // （ネットワーク更新の読み直し）それを根に、無ければ「切替で来た」。
    let origin =
        crate::reload::boot_origin_override(world, seat).unwrap_or_else(|| match boot_event {
            Some((id, references)) => BootOrigin::Updated { id, references },
            None => BootOrigin::ChangedFrom(ChangedFrom {
                sakura_name: prev.sakura_name.unwrap_or_default(),
                script: handoff.script.unwrap_or_default(),
                name: prev.name.unwrap_or_default(),
                dir: std::path::absolute(&prev.dir)
                    .unwrap_or(prev.dir)
                    .display()
                    .to_string(),
            }),
        });
    let arrival = matches!(origin, BootOrigin::ChangedFrom(_)).then_some(arrival);
    let ghost = GhostDecision {
        route: GhostRoute::Switched,
        dir,
        folder: Some(target.folder.clone()),
    };
    super::between::boot_or_hold(
        world,
        super::between::BootPlan {
            seat,
            closed,
            ghost,
            shell,
            origin,
            carry,
            arrival,
            name: target.name,
            folder: target.folder,
        },
    );
}

/// 既定ゴーストへ戻す。試みは 1 回だけで、失敗は致命。告知は出さない。
///
/// 席が止まりかけなら既定を起こさず、予約を下ろして SHIORI の失敗の止まりとして判定へ渡す（席を降ろし印に残す）。
/// 既定がほかの席で動いていれば既定を起こさず、予約を下ろして既定へ戻せなかった席として判定へ渡す。
/// 既定が目録に無いか、入れ先を守る走りで写せなければ致命。在れば席のゴースト（切替先）が残っていれば降ろして席の窓を閉じ、
/// [`boot_into`]（由来＝前回落ちた・経路＝既定）。成功なら段を「迎え入れ（既定）」に。
pub(super) fn switch_to_default(world: &mut World, seat: GhostSeatId, fallen_name: &str) {
    if crate::seat_closing::is_closing(world, seat) {
        let fault = ShioriFault {
            kind: ShioriFaultKind::Internal,
            reason: format!("止まりかけの席の切替先 {fallen_name} が失敗した"),
        };
        stop_closing_target(world, seat, fallen_name, fault);
        return;
    }
    if crate::seat_arrival::is_call_booting(world, seat) {
        tracing::warn!(
            event = "ghost_switch_default_skipped_call_booting",
            seat = %seat,
            ghost = %fallen_name,
            "呼ばれて起動の台詞を終えていない席の切替先が失敗した——既定へ戻さずに席を降ろす"
        );
        end_switch(world, seat, SwitchEnd::Fatal);
        let stopped = KanadeStopped {
            cause: KanadeStopCause::Fault(ShioriFault {
                kind: ShioriFaultKind::Internal,
                reason: format!("呼ばれた席の切替先 {fallen_name} が失敗した"),
            }),
            handoff: None,
            closing_script: None,
        };
        crate::seat_closing::on_seat_stopped(world, seat, stopped);
        return;
    }
    if crate::seat_closing::default_elsewhere(world, seat) {
        tracing::warn!(
            event = "ghost_switch_default_elsewhere",
            seat = %seat,
            ghost = %fallen_name,
            "既定ゴーストがほかの席で動いている——既定へ戻さずに席を降ろす"
        );
        end_switch(world, seat, SwitchEnd::Fatal);
        let reason = format!(
            "既定ゴースト {DEFAULT_GHOST_FOLDER} がほかの席で動いている（落ちたゴースト: {fallen_name}）"
        );
        crate::seat_closing::on_seat_lost(world, seat, reason);
        return;
    }
    let default_dir = world.get_resource::<BootContext>().and_then(|ctx| {
        // 非常口は起こす前に同期で写す（写せなければ元のフォルダ・入れ先を守る走りでは断る）。
        let side = crate::package::side_of(world);
        let exe_dir = match &side {
            InstallSide::Sealed { dir } => Some(dir.clone()),
            InstallSide::Open => crate::roots::user_root::exe_dir(),
        };
        areka_ghost::catalog_roots::find_ghost(&ctx.roots, DEFAULT_GHOST_FOLDER).map(|e| {
            crate::roots::user_root::writable_ghost_with(
                crate::readonly::of(world),
                &side,
                &ctx.roots,
                exe_dir.as_deref(),
                &e.dir,
            )
        })
    });
    let dir = match default_dir {
        Some(Ok(dir)) => dir,
        Some(Err(refused)) => {
            fatal(
                world,
                seat,
                format!(
                    "既定ゴースト {DEFAULT_GHOST_FOLDER} を起こせなかった（{} へ写せない・落ちたゴースト: {fallen_name}）",
                    refused.to.display()
                ),
            );
            return;
        }
        None => {
            fatal(
                world,
                seat,
                format!(
                    "既定ゴースト {DEFAULT_GHOST_FOLDER} が目録に無い（落ちたゴースト: {fallen_name}）"
                ),
            );
            return;
        }
    };
    log_stay_on_top_discard(world, seat, DiscardReason::Switch);
    take_down(world, seat);
    let closed = Some(close_windows_for_restart(world, seat));
    let ghost = GhostDecision {
        route: GhostRoute::Default,
        dir,
        folder: Some(DEFAULT_GHOST_FOLDER.to_owned()),
    };
    let origin = BootOrigin::Halted {
        ghost_name: fallen_name.to_owned(),
    };
    let arrival = switch_in_flight(world, seat).map(|flight| ArrivalPending::Changed {
        prev: prev_face(&flight.prev),
        script: None,
    });
    if boot_into(world, seat, closed, ghost, None, origin) {
        crate::seat_arrival::on_seat_booted(world, seat, arrival);
        set_stage(world, seat, WelcomeAttempt::Default);
    } else {
        fatal(
            world,
            seat,
            format!(
                "既定ゴースト {DEFAULT_GHOST_FOLDER} を起こせなかった（落ちたゴースト: {fallen_name}）"
            ),
        );
    }
}

fn prev_face(prev: &PrevGhost) -> GhostFace {
    GhostFace {
        sakura_name: prev.sakura_name.clone().unwrap_or_default(),
        name: prev.name.clone().unwrap_or_default(),
        shell_folder: prev.shell_folder.clone(),
    }
}

/// 止まりかけの席の切替先の失敗: 既定へ戻さず、予約を下ろして `fault` の止まりとして判定へ渡す。
pub(super) fn stop_closing_target(
    world: &mut World,
    seat: GhostSeatId,
    fallen_name: &str,
    fault: ShioriFault,
) {
    tracing::warn!(
        event = "ghost_switch_default_skipped_closing",
        seat = %seat,
        ghost = %fallen_name,
        kind = ?fault.kind,
        "止まりかけの席の切替先が失敗した——既定へ戻さずに席を降ろす"
    );
    end_switch(world, seat, SwitchEnd::Closing);
    let stopped = KanadeStopped {
        cause: KanadeStopCause::Fault(fault),
        handoff: None,
        closing_script: None,
    };
    crate::seat_closing::on_seat_stopped(world, seat, stopped);
}

/// SHIORI が失敗して止まった席を既定ゴーストへ戻す（`OnBoot` の Reference6＝halt・Reference7＝`fallen_name`）。
///
/// 迎え入れ（既定）の段の予約を置いてから [`switch_to_default`] を呼ぶ。定常到達・失敗はその予約の段で捌かれる。
pub(crate) fn fall_back_seat(world: &mut World, seat: GhostSeatId, fallen_name: &str) {
    let session = world.get_non_send::<GhostSeats>().and_then(|s| s.get(seat));
    let prev = PrevGhost {
        dir: session
            .map(|s| s.ghost_dir().to_path_buf())
            .unwrap_or_default(),
        name: Some(fallen_name.to_owned()),
        sakura_name: session.and_then(|s| s.names()?.sakura_name.clone()),
        shell_folder: session
            .and_then(|s| s.current_shell_folder())
            .unwrap_or_default(),
    };
    let default_dir = world.get_resource::<BootContext>().and_then(|ctx| {
        areka_ghost::catalog_roots::find_ghost(&ctx.roots, DEFAULT_GHOST_FOLDER).map(|e| e.dir)
    });
    put_in_seat_map(
        world,
        seat,
        SwitchInFlight {
            target: SwitchTarget {
                dir: default_dir.unwrap_or_default(),
                folder: DEFAULT_GHOST_FOLDER.to_owned(),
                name: DEFAULT_GHOST_FOLDER.to_owned(),
                sakura_name: None,
            },
            prev,
            stage: SwitchStage::Welcoming {
                attempt: WelcomeAttempt::Default,
            },
            boot_event: None,
            copy: areka_interface::switch_in_flight::SwitchCopy::None,
        },
    );
    switch_to_default(world, seat, fallen_name);
}

/// 席のゴーストを同期で降ろす（SHIORI の解放を待つ・席は残る）。所要 ms を残す。
/// 席が空なら何もしない。降ろす失敗は `shutdown` が `error!` 済みで、戻す先が無いので続ける。
pub(super) fn take_down(world: &mut World, seat: GhostSeatId) {
    let Some(session) = world
        .get_non_send_mut::<GhostSeats>()
        .and_then(|mut seats| seats.take(seat))
    else {
        tracing::debug!(
            event = "ghost_switch_nothing_to_down",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "席が空——降ろすゴーストは無い"
        );
        return;
    };
    session.drain_notices_on_remove(seat);
    shut_down_timed(world, seat, DownTarget::Ghost, || {
        session.shutdown(CloseReason::System)
    });
}

/// 1 体を起こす共通の手順（同期）: 起動入力の作り口の有無 → ほかの席で動いていないか → バルーンの解決 → 窓の準備 → 厳格な起動。
/// 成功したときだけ窓を投函し、席へ入れ（席の識別子は保ち、名前と今のゴーストの決めを書き直す）て `true`。
/// ほかの席で動いていれば `warn!(ghost_switch_boot_refused)` の上で `false`。
/// `shell` は引き継ぐシェル（`None` なら記憶から決める）。
/// 失敗は `error!(ghost_switch_boot_failed, stage)` の上で `false`（窓は投函していない）。
pub(super) fn boot_into(
    world: &mut World,
    seat: GhostSeatId,
    closed: Option<WindowsClosed>,
    ghost: GhostDecision,
    shell: Option<String>,
    origin: BootOrigin,
) -> bool {
    let name = ghost.folder.clone().unwrap_or_default();
    let failed = |stage: &str, detail: String| {
        tracing::error!(
            event = "ghost_switch_boot_failed",
            seat = %seat,
            ghost = %name,
            dir = %ghost.dir.display(),
            stage,
            detail = %detail,
            "ゴーストを起こせなかった（窓は投函していない）"
        );
        false
    };
    // 作り口と文脈は同期の I/O の前に確かめる（無ければ何を解いても起こせない）。
    let kept = seat_current(world, seat).map(|c| c.balloon.clone());
    let roots = world.get_resource::<BootContext>().map(|c| c.roots.clone());
    let has_source = world.contains_non_send::<GhostBootInputsSource>();
    let has_kept = kept.is_some();
    // 席が無ければ閉じた証も無いが、席の決め（`kept`）も無いので同じ断りに入る。
    let (Some(roots), Some(kept), true, Some(closed)) = (roots, kept, has_source, closed) else {
        let reason = match (has_source, has_kept) {
            (false, _) => "inputs_source",
            (true, false) => "seat_current",
            (true, true) => "boot_context",
        };
        tracing::error!(
            event = "ghost_switch_no_context",
            reason,
            seat = %seat,
            ghost = %name,
            "起動の文脈か席の決めか起動入力の作り口が無いのでゴーストを起こせない"
        );
        return failed("no_context", reason.to_owned());
    };
    let folder = running_folder(&ghost);
    if let Some(other) = seat_running(world, &folder, Some(seat)) {
        tracing::warn!(
            event = "ghost_switch_boot_refused",
            seat = %seat,
            ghost = %folder,
            other_seat = %other,
            reason = "running_in_other_seat",
            "ゴーストがほかの席で動いているので起こさない（窓も SHIORI も起こしていない）"
        );
        return false;
    }
    let last = LastResort::Kept(&kept);
    let balloon = match resolve_balloon_or_last_resort(&roots, &ghost.dir, last, pick_index) {
        Ok(balloon) => balloon,
        Err(unresolved) => return failed("balloon", unresolved.to_string()),
    };
    tracing::info!(
        event = "switch_balloon_resolved",
        seat = %seat,
        ghost = %name,
        route = ?balloon.route,
        dir = %balloon.dir.display(),
        "切替先のバルーンが決まりました"
    );
    let cfg = ConfigInputs {
        ghost_root: ghost.dir.clone(),
        balloon_root: balloon.dir.clone(),
    };
    let prepared = match reopen_ghost_windows(world, &cfg, closed, shell) {
        Ok(prepared) => prepared,
        Err(err) => return failed("windows", err.to_string()),
    };
    let inputs = (world.non_send::<GhostBootInputsSource>().0)(&cfg, origin);
    let Ok(session) = boot_ghost_strict(world, seat, inputs, &prepared.descript, &ghost, &balloon)
    else {
        // 成立しなかった理由は起動の結線が記録済み。
        return failed("boot", String::new());
    };
    let current = CurrentGhost {
        cfg,
        ghost,
        balloon,
    };
    crate::ghost_session::ghost_seats::reseat_session(world, seat, session, current);
    commit_ghost_windows(world, prepared, seat);
    true
}

/// 段を「迎え入れ」にして `ghost_switch_booted` を残す。
pub(super) fn set_stage(world: &mut World, seat: GhostSeatId, attempt: WelcomeAttempt) {
    let ghost = seat_current(world, seat).and_then(|c| c.ghost.folder.clone());
    match in_seat_map_mut::<SwitchInFlight>(world, seat) {
        Some(flight) => flight.stage = SwitchStage::Welcoming { attempt },
        None => tracing::error!(
            event = "ghost_switch_no_reservation",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "切替の予約が無いのに段を進める指示が来た——段は記録しない"
        ),
    }
    tracing::info!(
        event = "ghost_switch_booted",
        seat = %seat,
        ghost = ?ghost,
        attempt = ?attempt,
        "切替でゴーストを起こした（定常到達を待つ）"
    );
}

/// 致命: 席の予約を下ろし、既定へ戻せなかった席として判定へ渡す（最後の席なら出所「既定ゴーストへ戻せなかった」で終了）。
/// 告知と終了コード 1 は `main` の後始末が SHIORI の失敗と同じ経路で行う。
pub(super) fn fatal(world: &mut World, seat: GhostSeatId, reason: String) {
    end_switch(world, seat, SwitchEnd::Fatal);
    tracing::error!(
        event = "ghost_switch_fatal",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        reason = %reason,
        "既定ゴーストへ戻せない——既定へ戻せなかった席として扱う"
    );
    crate::seat_closing::on_seat_lost(world, seat, reason);
}
