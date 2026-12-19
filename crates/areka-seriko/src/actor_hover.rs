//! 乗っている名前の腕（`SerikoMsg::Hover` を受けて、見た目の組と再生を動かす）。

use areka_sakura::ActorKey;
use dola::TimePoint;

use super::emit_display;
use crate::looper::LoopRuntime;
use crate::output::SurfaceOutput;
use crate::state::{BindApplyOutcome, ScopeStates, Slot};

/// スコープ `scope` の乗っている名前を `region` へ替え、変わった絵を 1 回だけ出す。SHIORI へは何も送らない。
pub(super) fn on_hover<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    scope: u32,
    region: Option<String>,
    at: TimePoint,
) {
    let scope = ActorKey::from(scope.to_string());
    let caught = loop_runtime.catch_up(&scope, Slot::Shell, at, states);
    // `set_hover` は見た目の組が同じなら名前が替わっても Unchanged なので、名前の変化はここで見る。
    if states.hover_region(&scope) == region.as_deref() {
        if let Some(command) = caught {
            emit_display(out, command);
        }
        return;
    }
    let shown = match states.set_hover(&scope, region.as_deref(), at) {
        BindApplyOutcome::Changed(command) => Some(command),
        BindApplyOutcome::StateOnly | BindApplyOutcome::Unchanged => None,
    };
    let command = loop_runtime
        .refresh(&scope, Slot::Shell, at, states)
        .or(shown)
        .or(caught);
    if let Some(command) = command {
        emit_display(out, command);
    }
}

#[cfg(test)]
#[path = "actor_hover_tests.rs"]
mod tests;
