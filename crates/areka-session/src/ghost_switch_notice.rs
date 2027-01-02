//! ゴーストの切替の止まりと知らせの捌き。

use super::*;
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_interface::seat_ghost::seat_ghost;
use areka_interface::switch_in_flight::{SwitchStage, WelcomeAttempt};

/// 席の予約の下で届いた停止通知を切替の段で振り分ける。
///
/// 送り出し＋中身あり → [`switch_to`]（握手の途中の失敗でも中身があれば続ける）。ただし席が
/// 止まりかけ（「終了」を受け付けた後）なら切り替えず `info!(switch_dropped_for_close)`・予約を下ろして止まりとして扱う。
/// 送り出し＋中身なし → `warn!(ghost_switch_not_accepted)`・予約を下ろして止まりとして扱う。
/// 迎え入れ（切替先）＋失敗 → `error!(ghost_switch_target_fault)` の上で [`switch_to_default`]（席が止まりかけなら
/// 既定へ戻さず、元の失敗のまま止まりとして扱う）。
/// 迎え入れ（既定）か、既定ゴーストへの切替の迎え入れ＋失敗 → 予約を下ろし（戻す試みは 1 回だけ）、
/// ほかに席が在ればその席を既定へ戻せなかった席として降ろし、無ければ失敗の経路（告知・終了コード 1）で終了。
/// 記録は既定ゴーストの失敗を表す `error!(ghost_switch_default_fault)`（切替先の失敗 `ghost_switch_target_fault` とは別の語）。
/// 迎え入れ＋失敗以外 → `info!(ghost_switch_target_quit)`・予約を下ろして止まりとして扱う。
/// 止まりは席の止まりの判定（[`seat_closing`](crate::seat_closing)）が「その席を降ろす」と「アプリを終える」に振り分ける。
/// 呼び手は予約が在るときだけ呼ぶ。無ければ `error!(ghost_switch_no_reservation)` の上で予約の無い止まりとして判定へ渡す。
/// エラー応答は停止通知を生まないので、ここに判断は無い。
pub(crate) fn on_ghost_stopped(world: &mut World, seat: GhostSeatId, stopped: KanadeStopped) {
    let Some((stage, target_name, target_is_default)) = switch_in_flight(world, seat).map(|f| {
        let is_default = same_folder_name(&f.target.folder, DEFAULT_GHOST_FOLDER);
        (f.stage, f.target.name.clone(), is_default)
    }) else {
        tracing::error!(
            event = "ghost_switch_no_reservation",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            cause = ?stopped.cause,
            "切替の予約が無いのに停止通知を切替の段で捌く指示が来た——予約の無い止まりとして扱う"
        );
        crate::seat_closing::on_seat_stopped(world, seat, stopped);
        return;
    };
    let closing = crate::seat_closing::is_closing(world, seat);
    let cause = stopped.cause;
    match (stage, stopped.handoff) {
        (SwitchStage::SendOff | SwitchStage::CopyWait, Some(handoff)) if closing => {
            drop_switch_for_close(world, seat, &target_name, cause, handoff);
        }
        (SwitchStage::SendOff | SwitchStage::CopyWait, Some(handoff)) => {
            switch_to(world, seat, handoff);
            crate::switch_copy::keep_cause(world, seat, cause);
        }
        (SwitchStage::SendOff | SwitchStage::CopyWait, None) => {
            tracing::warn!(
                event = "ghost_switch_not_accepted",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                cause = ?cause,
                "kanade が切替の要求を受理しないまま止まった（終了要求と競合）——切替をやめて止まりとして扱う"
            );
            end_switch(world, seat, SwitchEnd::NotAccepted);
            crate::seat_closing::on_seat_stopped(world, seat, stopped_without(cause));
        }
        (SwitchStage::Welcoming { attempt }, _) => match (attempt, cause) {
            (WelcomeAttempt::Target, KanadeStopCause::Fault(fault)) if !target_is_default => {
                tracing::error!(
                    event = "ghost_switch_target_fault",
                    seat = %seat,
                    ghost = %target_name,
                    reason = %fault.reason,
                    "切替先の SHIORI が失敗した——既定ゴーストへ戻す"
                );
                if closing {
                    stop_closing_target(world, seat, &target_name, fault);
                } else {
                    switch_to_default(world, seat, &target_name);
                }
            }
            (_, KanadeStopCause::Fault(fault)) => {
                tracing::error!(
                    event = "ghost_switch_default_fault",
                    seat = %seat,
                    ghost = %DEFAULT_GHOST_FOLDER,
                    attempt = ?attempt,
                    reason = %fault.reason,
                    "既定ゴーストの SHIORI が失敗した（戻す試みは済んだ／切替先が既定）——既定へ戻せなかった席として扱う"
                );
                end_switch(world, seat, SwitchEnd::DefaultFault);
                // 最後の席は今までどおり SHIORI の失敗を最初の出所にする（告知の種類と終了コードを変えない）。
                if crate::seat_closing::has_other_seat(world, seat) {
                    crate::seat_closing::on_seat_lost(world, seat, fault.reason);
                } else {
                    let cause = KanadeStopCause::Fault(fault);
                    crate::seat_closing::on_seat_stopped(world, seat, stopped_without(cause));
                }
            }
            (attempt, cause) => {
                tracing::info!(
                    event = "ghost_switch_target_quit",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    attempt = ?attempt,
                    cause = ?cause,
                    "迎え入れたゴーストが失敗以外で止まった——止まりとして扱う"
                );
                end_switch(world, seat, SwitchEnd::TargetQuit);
                crate::seat_closing::on_seat_stopped(world, seat, stopped_without(cause));
            }
        },
    }
}

/// 止まりかけの席の切替を捨て、止まりとして席の止まりの判定へ渡す（切替先は起こさない）。
pub(crate) fn drop_switch_for_close(
    world: &mut World,
    seat: GhostSeatId,
    target_name: &str,
    cause: KanadeStopCause,
    handoff: ChangeHandoff,
) {
    tracing::info!(
        event = "switch_dropped_for_close",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        target = %target_name,
        cause = ?cause,
        "止まりかけの席に切替の引き継ぎが届いた——切り替えずに止まりとして扱う"
    );
    end_switch(world, seat, SwitchEnd::Closing);
    let stopped = KanadeStopped {
        cause,
        handoff: Some(handoff),
        closing_script: None,
    };
    crate::seat_closing::on_seat_stopped(world, seat, stopped);
}

fn stopped_without(cause: KanadeStopCause) -> KanadeStopped {
    KanadeStopped {
        cause,
        handoff: None,
        closing_script: None,
    }
}

/// 席の運行の通知をその席の切替の段で振り分ける。
///
/// 定常到達: 迎え入れの予約を下ろし `info!(ghost_switch_done)`。送り出しの段の予約は残す（まだ
/// 握手の途中）。予約が無ければ `debug!`（初回起動・切替の外）。切替の中止: 予約を下ろし
/// `info!(ghost_switch_cancelled)`。予約が無ければ `warn!`。停止は終了相 `ghost_quit` が捌く（ここへ来たら [`on_ghost_stopped`] へ）。
pub fn on_notice(world: &mut World, seat: GhostSeatId, notice: KanadeNotice) {
    let stage = switch_in_flight(world, seat).map(|f| f.stage);
    match notice {
        KanadeNotice::Steady => {
            match stage {
                Some(SwitchStage::Welcoming { attempt }) => {
                    record_steady_memory(world, seat, attempt);
                    end_switch(world, seat, SwitchEnd::Steady { attempt });
                    let ghost = seat_current(world, seat).and_then(|c| c.ghost.folder.clone());
                    tracing::info!(
                        event = "ghost_switch_done",
                        seat = %seat,
                        ghost = ?ghost,
                        attempt = ?attempt,
                        "切替で起こしたゴーストが定常に入った——切替を終える"
                    );
                    tell(
                        world,
                        LayerNotice::SwitchEnded {
                            seat,
                            reached_target: attempt == WelcomeAttempt::Target,
                        },
                    );
                }
                stage => tracing::debug!(
                    event = "ghost_switch_done",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    stage = ?stage,
                    "迎え入れの予約の外の定常到達——予約は触らない"
                ),
            }
            crate::ghost_session::ghost_seats::mark_steady(world, seat);
            tell(world, LayerNotice::SeatSteady { seat });
        }
        KanadeNotice::ChangeCancelled { reason } => {
            // 起動の途中に入った切替が中止されると、`BootTalkEnded` は届かない。受理されなかった要求は
            // 起動を止めないので、`BootTalkEnded` が後から届く。
            if reason != areka_kanade::CancelReason::Rejected {
                crate::ghost_swap::boot_ended(world, seat);
            }
            if switch_in_flight(world, seat).is_some() {
                end_switch(world, seat, SwitchEnd::Cancelled);
                tracing::info!(
                    event = "ghost_switch_cancelled",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    reason = ?reason,
                    "切替は中止された——予約を下ろす（元のゴーストは定常へ戻るか、終了要求が勝っていれば通常どおり終わる）"
                );
                tell(
                    world,
                    LayerNotice::SwitchEnded {
                        seat,
                        reached_target: false,
                    },
                );
            } else if world.contains_resource::<crate::session_end::SessionEnded>() {
                tracing::debug!(
                    event = "ghost_switch_cancelled",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    reason = ?reason,
                    "OS のセッションの終了で予約は下ろし済み——遅れて届いた中止の通知は読み捨てる"
                );
            } else {
                tracing::warn!(
                    event = "ghost_switch_cancelled",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    reason = ?reason,
                    "切替の予約が無いのに中止の通知が届いた——無視する"
                );
            }
        }
        KanadeNotice::Stopped(stopped) => on_ghost_stopped(world, seat, stopped),
        KanadeNotice::BootTalkEnded { script } => {
            crate::ghost_swap::boot_ended(world, seat);
            crate::seat_arrival::on_boot_talk_ended(world, seat, script)
        }
        KanadeNotice::DefaultPositions { values } => {
            areka_placement::shiori_defaults::stash(world, seat, values)
        }
    }
}

/// 迎え入れたゴーストが定常に入った時点の記憶。
///
/// 段を問わず同じ手順で、席のゴーストの記憶の書き手へ最後に使ったもの（バルーン・シェル）を投函し、
/// argv で始まったプロセスでなく App スコープを書く席なら名簿の定常到達を書く（最後のゴースト・印＝
/// 今のゴースト）。既定へ戻した迎え入れは、名簿のこの席の位置を既定へ書き換えてから定常到達にし、
/// halt で伝え終えた落ちた項目を印から外す。
/// 置き場・実行系・文脈が無ければ `warn!(steady_memory_not_recorded)` で続ける（最後のゴーストは既定のまま）。
pub(super) fn record_steady_memory(world: &mut World, seat: GhostSeatId, attempt: WelcomeAttempt) {
    let ctx = world.get_resource::<BootContext>();
    let current = seat_current(world, seat);
    let seated = seat_ghost(world, seat);
    let runtime = seated.and_then(|g| g.runtime());
    let (Some(ctx), Some(current), Some(runtime)) = (ctx, current, runtime) else {
        let reason = match (ctx.is_some(), current.is_some(), seated.map(|_| true)) {
            (false, _, _) => "boot_context",
            (true, false, _) => "seat_current",
            (true, true, None | Some(false)) => "ghost_slot",
            (true, true, Some(true)) => "runtime",
        };
        tracing::warn!(
            event = "steady_memory_not_recorded",
            reason,
            seat = %seat,
            ghost = ?current.and_then(|c| c.ghost.folder.as_deref()),
            "定常に入ったゴーストの記憶を書く相手が無い（最後のゴーストは既定のまま・次の起動は既定で起きる）"
        );
        return;
    };
    crate::boot_seam::record_last_used(
        runtime.sylphya_publisher(),
        &runtime.mount().shell.dir,
        &current.ghost,
        &current.balloon,
    );
    let argv_session = ctx.argv_session;
    let folder = running_folder(&current.ghost);
    if argv_session {
        tracing::debug!(
            event = "session_mark_untouched_argv",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "argv で始まったプロセスなので定常到達でも App の範囲の記憶に触れない"
        );
        return;
    }
    if !crate::ghost_session::ghost_seats::writes_app_scope(world, Some(seat)) {
        tracing::debug!(
            event = "session_mark_untouched_seat",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "App スコープを書かない席なので定常到達でも App の範囲の記憶に触れない"
        );
        return;
    }
    crate::seat_roster::update(world, |roster, dir| {
        if attempt == WelcomeAttempt::Default {
            roster.replace(dir, seat, &folder)?;
            roster.running(dir, seat)?;
            roster.told_by_halt(dir, seat)
        } else {
            roster.running(dir, seat)
        }
    });
    tracing::info!(
        event = "session_mark_steady",
        seat = %seat,
        ghost = %folder,
        "定常に入ったゴーストを名簿の起動中の印と最後のゴーストへ書いた"
    );
}
