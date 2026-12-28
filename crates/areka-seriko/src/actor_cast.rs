//! アクターの登場と退場の腕（`\![actor,…]` の読み・当て・記録）。

use dola::cue::{ActorKey, TalkCue};

use super::ACTOR_COMMAND;
use super::bind_arm::redress;
use crate::looper::LoopRuntime;
use crate::output::SurfaceOutput;
use crate::state::{BindApplyOutcome, ScopeStates};

/// 読み取った命令。
#[derive(Debug, PartialEq, Eq)]
pub(super) enum CastDirective<'a> {
    Enter { who: &'a str, scope: ActorKey },
    Leave { who: &'a str },
    LeaveAll,
    Malformed,
}

/// 第 1 引数が `enter` でも `leave` でもなければ `None`（この命令の担当外）。
pub(super) fn parse<'a>(tokens: &[&'a str]) -> Option<CastDirective<'a>> {
    Some(match *tokens {
        ["enter", who, scope, ..] => match (name_of(who), scope.trim().parse::<u32>()) {
            (Some(who), Ok(scope)) => CastDirective::Enter {
                who,
                scope: ActorKey::from(scope.to_string()),
            },
            _ => CastDirective::Malformed,
        },
        ["leave"] => CastDirective::LeaveAll,
        ["leave", who, ..] => {
            name_of(who).map_or(CastDirective::Malformed, |who| CastDirective::Leave { who })
        }
        ["enter", ..] => CastDirective::Malformed,
        _ => return None,
    })
}

fn name_of(token: &str) -> Option<&str> {
    Some(token.trim()).filter(|name| !name.is_empty())
}

/// 読み取った命令を当てる。絵の指令は、着せ替えが替わる登場だけが、登場した先のスコープに最大 1 件出す。
pub(super) fn on_cast<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    cue: &TalkCue,
    directive: CastDirective<'_>,
) {
    match directive {
        CastDirective::Enter { who, scope } => {
            let Some(dress) = states.enter(who, &scope) else {
                return;
            };
            redress(
                states,
                loop_runtime,
                out,
                &scope,
                cue.fire_time,
                |states| match states.replace_dress(&scope, dress) {
                    BindApplyOutcome::Changed(command) => Some(command),
                    BindApplyOutcome::StateOnly | BindApplyOutcome::Unchanged => None,
                },
            );
        }
        CastDirective::Leave { who } => states.leave(who),
        CastDirective::LeaveAll => states.leave_all(),
        CastDirective::Malformed => tracing::error!(
            name = ACTOR_COMMAND,
            command = ?cue.command,
            "seriko: actor の破損入力（名前・スコープの欠けか破損）を読み飛ばす"
        ),
    }
}

#[cfg(test)]
#[path = "actor_cast_tests.rs"]
mod tests;
