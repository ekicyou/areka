//! 着せ替えの腕（`\![bind,…]`・`\![bind-noevent,…]` の読み・当て・記録）。
//!
//! [`super::dispatch_message`] が名前で選んだ正準キャリアだけがここへ来る。2 つの名前は同じに当て、
//! 記録の `name` の欄だけで分かれる。SHIORI へ送る道は持たない。

use dola::TimePoint;
use dola::cue::{ActorKey, TalkCue};

use super::emit_display;
use crate::bind::{BindDirective, BindResolver, NamedBindResult, apply_bind_directive};
use crate::looper::LoopRuntime;
use crate::output::{DisplayCommand, SurfaceOutput};
use crate::state::{BindApplyOutcome, ScopeStates, Slot};

/// 着せ替えの指令を 1 つ読み、パーツ 1 つずつ当てて記録し、変わった分があれば全部当てた後に 1 回だけ出す。
pub(super) fn on_bind<O: SurfaceOutput>(
    bind_resolver: &BindResolver,
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    cue: &TalkCue,
    name: &str,
    tokens: &[&str],
) {
    let directive = crate::bind::parse_bind_directive(tokens);
    if directive == BindDirective::Malformed {
        // カテゴリ欠落・on/off 値破損＝破損入力。
        tracing::error!(
            name,
            command = ?cue.command,
            "seriko: bind の破損入力（カテゴリ欠落・on/off 値破損）を読み飛ばす（D8③）"
        );
        return;
    }

    // 出来事の時刻は合図の発火時刻。
    redress(
        states,
        loop_runtime,
        out,
        &cue.actor,
        cue.fire_time,
        |states| apply_and_log(bind_resolver, states, cue, name, &directive),
    );
}

/// 着せ替えの指令を当てて、パーツごとに記録する。面を出し直す指令は最後の 1 件だけを返す。
fn apply_and_log(
    bind_resolver: &BindResolver,
    states: &mut ScopeStates,
    cue: &TalkCue,
    name: &str,
    directive: &BindDirective,
) -> Option<DisplayCommand> {
    // 形ごとの当て方は `apply_bind_directive`（パーツ 1 つずつ `apply_named_bind`）。ここは記録と発行だけ。
    let mut last_changed: Option<DisplayCommand> = None;
    for applied in apply_bind_directive(states, bind_resolver, &cue.actor, directive) {
        let (category, part, on) = (&applied.category, &applied.part, applied.on);
        match applied.result {
            NamedBindResult::NoNamespace => {
                // 写像なし（数でない scope）。
                tracing::warn!(
                    name,
                    scope = %cue.actor,
                    "seriko: bind の scope 写像なし（数でない scope）で読み飛ばす（D7・D8⑤）"
                );
            }
            NamedBindResult::NotFound => {
                tracing::error!(
                    name,
                    scope = %cue.actor,
                    category = %category,
                    part = %part,
                    "seriko: bind の (カテゴリ, パーツ) を名前解決できず読み飛ばす（未宣言・状態不変・発行なし・R3.7・D8①）"
                );
            }
            NamedBindResult::MustSelectKept { id } => {
                // mustselect の脱衣は正典「解除不可」: 集合を変えず、痕跡を実機の既定水準で見える warn! で残す。
                tracing::warn!(
                    name,
                    scope = %cue.actor,
                    category = %category,
                    part = %part,
                    id,
                    on,
                    "seriko: mustselect カテゴリの脱衣指示を無視（正典・解除不可・bindopt 3.2）"
                );
            }
            NamedBindResult::Applied {
                id,
                outcome: BindApplyOutcome::Changed(command),
            } => {
                last_changed = Some(command);
                // 実機サインオフの grep マーカー（`name="bind-noevent"` も目印）。
                tracing::info!(
                    name,
                    scope = %cue.actor,
                    category = %category,
                    part = %part,
                    id,
                    on,
                    "seriko: bind 適用"
                );
            }
            // 非表示/未知 scope（StateOnly）または同値（Unchanged）は発行しない。
            NamedBindResult::Applied { id, .. } => {
                tracing::debug!(
                    name,
                    scope = %cue.actor,
                    category = %category,
                    part = %part,
                    id,
                    on,
                    "seriko: bind 集合を更新（非表示/未知 scope または同値ゆえ発行なし）"
                );
            }
        }
    }

    last_changed
}

/// `scope` の着せ替えを時刻 `at` に `apply` で替え、変われば今の絵で 1 回だけ出す。`apply` は面を出し直す指令を返す。
pub(super) fn redress<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    scope: &ActorKey,
    at: TimePoint,
    apply: impl FnOnce(&mut ScopeStates) -> Option<DisplayCommand>,
) {
    // `at` までの区切りを今の着せ替えで判定してから替える。
    let caught = loop_runtime.catch_up(scope, Slot::Shell, at, states);
    let before = loop_runtime.before_dressing(scope, states);
    let changed = apply(states);
    let restored = loop_runtime.note_dressed(scope, at, before, states);
    if let Some(command) = restored.or(changed) {
        // 途中の姿は出さず、最後の集合で 1 件だけ。部品のコマを載せ直した Show があればそれを出す。
        let command = loop_runtime
            .refresh(scope, Slot::Shell, at, states)
            .unwrap_or(command);
        emit_display(out, command);
    } else if let Some(command) = caught {
        // 着せ替えが変わらなくても、発火時刻まで進めた絵は出す。
        emit_display(out, command);
    }
}

#[cfg(test)]
#[path = "actor_bind_dressing_tests.rs"]
mod dressing_tests;

#[cfg(test)]
#[path = "actor_bind_combination_tests.rs"]
mod combination_tests;
