//! 差し替えと無い面の `\b` の記録・差し替え後の最初の表示・窓の知らせ・面を出した後始末の腕。

use std::collections::BTreeMap;

use dola::TimePoint;
use dola::cue::ActorKey;

use super::emit_display;
use crate::looper::LoopRuntime;
use crate::output::{DisplayCommand, RebaseKind, RebasedShow, SurfaceOutput};
use crate::state::{ApplyOutcome, BalloonFaceFallback, ScopeStates, Slot, StageFace, StageNote};
use crate::stop_log::StopCause;

/// シェルの差し替えで、表示の面・文字の層向けの番号の控え・字の行き先の番号を、同じ決め方で新しいシェルの
/// 番号へ替える。
pub(super) fn carry_surfaces(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    fallback: &crate::ShellSurfaceFallback,
) {
    for outcome in states.fall_back_shell_surfaces(fallback) {
        log_shell_fallback(&outcome);
    }
    states.fall_back_text_surfaces(fallback);
    loop_runtime.renumber_talk(fallback);
}

/// シェルの差し替えで今の面を替えたスコープ 1 つぶんの記録。
pub(super) fn log_shell_fallback(outcome: &crate::ShellFallbackOutcome) {
    match outcome {
        crate::ShellFallbackOutcome::Renumbered { scope, from, to } => tracing::debug!(
            event = "shell_switch_surface_renumbered",
            scope = %scope,
            from,
            to,
            "シェルの差し替えで、今の面の番号が変わった——同じ絵の新しい番号を出す"
        ),
        crate::ShellFallbackOutcome::FellBack { scope, missing, to } => tracing::warn!(
            event = "shell_switch_surface_fell_back",
            scope = %scope,
            missing,
            to,
            "シェルの切替で今の面が新しいシェルに無い——戻り先の面へ替えた"
        ),
        crate::ShellFallbackOutcome::Hidden {
            scope,
            missing,
            tried,
        } => tracing::warn!(
            event = "shell_switch_surface_hidden",
            scope = %scope,
            missing,
            ?tried,
            "シェルの切替で今の面も戻り先の面も新しいシェルに無い——面を出さない"
        ),
    }
}

/// バルーンの差し替えで頼んだ面の代わりを選んだスコープ 1 つぶんの記録。
pub(super) fn log_balloon_fallback(fallback: &BalloonFaceFallback) {
    let BalloonFaceFallback { scope, missing, to } = fallback;
    tracing::warn!(
        event = "balloon_switch_face_fell_back",
        scope = %scope,
        missing,
        to,
        "バルーンの切替で頼んだ面が新しいバルーンに無い——在る面へ替えた"
    );
}

/// 今のバルーンに無い面 `face` を頼んだ `\b` 1 つぶんの記録。
pub(super) fn log_balloon_missing(scope: &ActorKey, face: u32) {
    tracing::warn!(
        event = "balloon_face_missing",
        scope = %scope,
        face,
        "今のバルーンに無い面を `\\b` で頼まれた——表示は変えず、番号だけを次の切替のために覚えた"
    );
}

/// 差し替えの後の最初の表示を載せた合図。
///
/// シェルは各スコープの今の面（無ければ `None`）と見た目の組（新しい既定 ∪ 乗っている名前の組）、バルーンは各スコープの
/// 選んだ面（[`ScopeStates::selected_balloon_face`]・隠れたスコープにも載せる）と空の着せ替えを載せる。
/// スコープは seriko が見たスコープと `extra` の和（`\s`・`\b` の届いていないスコープも起動時に面 0 で
/// 確立されている）。
pub(super) fn rebased(
    epoch: u64,
    kind: RebaseKind,
    states: &ScopeStates,
    extra: Vec<ActorKey>,
) -> DisplayCommand {
    let slot = match kind {
        RebaseKind::Shell => Slot::Shell,
        RebaseKind::Balloon => Slot::Balloon,
    };
    let mut surfaces: BTreeMap<ActorKey, Option<u32>> =
        states.current_surfaces(slot).into_iter().collect();
    for scope in extra {
        surfaces.entry(scope).or_insert(None);
    }
    let shows = surfaces
        .into_iter()
        .map(|(scope, surface_id)| RebasedShow {
            binds: match kind {
                RebaseKind::Shell => states.current_binds(&scope).clone(),
                RebaseKind::Balloon => Default::default(),
            },
            surface_id: match kind {
                RebaseKind::Shell => surface_id,
                RebaseKind::Balloon => Some(states.selected_balloon_face(&scope)),
            },
            scope,
        })
        .collect();
    DisplayCommand::Rebased { epoch, kind, shows }
}

/// 窓の知らせ。
///
/// 順に: ①世代が覚えている値より新しければ合図 `StageAck` を先に 1 件出し、閉じて開いたのと同じに扱う
/// （閉じた知らせを見ていなくても新しい出番＝[`LoopRuntime::on_new_stage`]）②`note_stage`（面の番号が
/// 替わったら面を離れた扱い＝[`LoopRuntime::on_surface_changed`]）③`refresh`（閉じた知らせなら
/// ここで回数つきを捨てる＝[`LoopRuntime::refresh`] の閉じた窓の決まり）④返った指令を出す。発行はどれも [`emit_display`] から（出口は 1 つ）。
pub(super) fn on_stage<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    note: StageNote,
    at: TimePoint,
) {
    let StageNote::Balloon {
        scope, generation, ..
    } = &note;
    if *generation > states.stage_generation(scope) {
        emit_display(
            out,
            DisplayCommand::StageAck {
                scope: scope.clone(),
                generation: *generation,
            },
        );
        loop_runtime.on_new_stage(scope);
    }
    if let StageFace::Changed { left } = states.note_stage(&note) {
        loop_runtime.on_surface_changed(scope, Slot::Balloon, left, StopCause::StageFace, at);
    }
    if let Some(command) = loop_runtime.refresh(scope, Slot::Balloon, at, states) {
        emit_display(out, command);
    }
}

/// 面を出す合図を解いた後に、ずれを 0 へ戻し、止めた `always` の印を消す（変わった・同じ面の出し直しの
/// どちらでも）。同じ面の出し直しでは、印を消したら合図の発火時刻 `at` で始め直した絵を、消さなければ
/// 替える前に発火時刻まで進めた絵 `caught`（[`LoopRuntime::catch_up`]）を出す（変わったときは続く
/// [`LoopRuntime::refresh`] が出す）。
pub(super) fn on_surface_shown<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    (scope, slot, at): (&ActorKey, Slot, TimePoint),
    outcome: &ApplyOutcome,
    caught: Option<DisplayCommand>,
) {
    let restart = loop_runtime.on_surface_shown(scope, slot);
    if !matches!(outcome, ApplyOutcome::Unchanged) {
        return;
    }
    let restarted = if restart {
        loop_runtime.refresh(scope, slot, at, states)
    } else {
        None
    };
    if let Some(command) = restarted.or(caught) {
        emit_display(out, command);
    }
}
