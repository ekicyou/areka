//! 名指しの腕（`\p` のキャリアで、面の指令をまだ受けていないスコープに既定の面を出す）・スコープを足す・出し直す・忘れる。

use std::collections::{BTreeMap, BTreeSet};

use areka_sakura::{ActorKey, SURFACE_FOLLOWS_MARK, TalkCue};

use super::{SerikoMsg, SerikoSink, emit_display, show_shell};
use crate::looper::LoopRuntime;
use crate::output::{DisplayCommand, SurfaceOutput};
use crate::resolve::SurfaceTarget;
use crate::state::{ScopeStates, Slot};
use crate::table::AnimationTable;

/// 名指しで出す既定の面の候補（前から試す）。どちらも空なら名指しで面を出さない。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NamingDefaults {
    /// descript に既定の面が書かれたスコープ → 候補の並び。
    pub written: BTreeMap<ActorKey, Vec<u32>>,
    /// 書かれていないスコープの候補の並び。
    pub others: Vec<u32>,
}

/// 名指しされたスコープの面がまだ決まっていなければ、候補のうち今のシェルに在る最初の面を出す。
pub(super) fn on_scope_named<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    cue: &TalkCue,
    tokens: &[&str],
) {
    let scope = &cue.actor;
    if tokens.contains(&SURFACE_FOLLOWS_MARK) {
        tracing::debug!(scope = %scope, "seriko: 名指しの後に面の指令が続くので既定の面を出さない");
        return;
    }
    if states.shell_decided(scope) {
        return;
    }
    let defaults = loop_runtime.naming_defaults();
    let candidates = defaults.written.get(scope).unwrap_or(&defaults.others);
    let surface_ids = &loop_runtime.text_routing().surface_ids;
    let Some(&id) = candidates.iter().find(|id| surface_ids.contains(id)) else {
        if candidates.is_empty() {
            tracing::debug!(scope = %scope, "seriko: 名指しの既定の面の候補が無いので面を出さない");
        } else {
            tracing::warn!(
                scope = %scope,
                ?candidates,
                "seriko: 名指しの既定の面の候補がどれもシェルに無いので面を出さない"
            );
        }
        return;
    };
    show_shell(
        states,
        loop_runtime,
        out,
        scope,
        cue.fire_time,
        SurfaceTarget::Show(id),
    );
}

/// 足したスコープのバルーンのアニメ表を入れる。
pub(super) fn on_scope_added(
    states: &ScopeStates,
    loop_runtime: &mut LoopRuntime,
    scope: ActorKey,
    balloon_table: AnimationTable,
) {
    tracing::debug!(scope = %scope, "seriko: スコープを足した");
    if loop_runtime.add_balloon_table(scope, balloon_table) {
        loop_runtime.seed_talk_routes(states);
    }
}

/// 差し替えで残さないスコープの状態を忘れる（次の名指しで同じ面の指令が面を出すように）。
pub(super) fn forget_unkept(
    keep: &BTreeSet<ActorKey>,
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
) {
    loop_runtime.retain_scopes(keep, states);
    let forgotten = states.retain_scopes(keep);
    if !forgotten.is_empty() {
        tracing::debug!(
            ?forgotten,
            "seriko: 差し替えで残さないスコープの状態を忘れた"
        );
    }
}

impl SerikoSink {
    /// 外して作り直したスコープの今の面の出し直しを inbox へ送る。受信端が消えていれば `false` を返す
    /// （呼び手が記録を残す）。
    pub fn send_reshow(&self, actor: ActorKey) -> bool {
        self.tx.send(SerikoMsg::Reshow { actor }).is_ok()
    }
}

/// スコープのシェルの今の面をもう 1 度出す（面が決まっていない・隠したスコープは何も出さない）。
pub(super) fn on_reshow<O: SurfaceOutput>(states: &ScopeStates, out: &mut O, scope: ActorKey) {
    let Some(surface_id) = states.surface_of(&scope, Slot::Shell) else {
        tracing::debug!(scope = %scope, "seriko: 出し直す面が無い");
        return;
    };
    let command = DisplayCommand::Show {
        binds: states.current_binds(&scope).clone(),
        pattern: states.current_pattern(&scope, Slot::Shell).clone(),
        scope,
        surface_id,
    };
    emit_display(out, command);
}
