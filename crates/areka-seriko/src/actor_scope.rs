//! 名指しの腕（`\p` のキャリアで、面の指令をまだ受けていないスコープに既定の面を出す）。

use std::collections::BTreeMap;

use areka_sakura::{ActorKey, SURFACE_FOLLOWS_MARK, TalkCue};

use super::show_shell;
use crate::looper::LoopRuntime;
use crate::output::SurfaceOutput;
use crate::resolve::SurfaceTarget;
use crate::state::ScopeStates;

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
