//! looper の子: 着せ替えが有効になった時刻の控えと、有効になり直した animation の後始末。

use std::collections::HashMap;

use areka_emo_compose::{BindSet, Cell, PatternState};
use dola::TimePoint;
use dola::cue::ActorKey;

use super::LoopRuntime;
use super::top_calls::StoppedAlways;
use crate::output::DisplayCommand;
use crate::parts::PartClocks;
use crate::state::{PatternApplyOutcome, ScopeStates, Slot};
use crate::table::{AnimationTable, LoopTrigger};
use crate::trigger::{Armed, BindOn, BindsOn};

/// `key` のスコープの着せ替えの集合 `binds` を時刻 `at` に見たと控える: 新しく有効になった鍵に `at` と、その面が
/// 数え終えた文字の数を付け、外れた鍵を捨てる（既に在る鍵は書き換えない）。控えを書くのはここだけ。シェルの
/// 面だけが着せ替えを持つ（バルーンの面は `None`）。
pub(super) fn note_binds<'a>(
    binds_on: &'a mut HashMap<ActorKey, BindsOn>,
    armed: &HashMap<(ActorKey, Slot), Armed>,
    key: &(ActorKey, Slot),
    binds: &BindSet,
    at: TimePoint,
) -> Option<&'a BindsOn> {
    let (scope, Slot::Shell) = key else {
        return None;
    };
    // 名前を写すのは初めて見たスコープのときだけ。
    if !binds_on.contains_key(scope) {
        binds_on.insert(scope.clone(), BindsOn::new());
    }
    let on = binds_on.get_mut(scope)?;
    on.retain(|id, _| binds.contains(*id));
    for &id in binds.ids() {
        on.entry(id).or_insert_with(|| BindOn {
            at,
            counted: armed
                .get(key)
                .and_then(Armed::talk_window_bounds)
                .map_or(0, |(counted, _)| counted),
        });
    }
    Some(on)
}

/// 着せ替えの組み合わせを持つ表で、`key` のスコープの今の着せ替えを時刻 `at` で控え（[`note_binds`]）、新しく有効に
/// なった鍵の、着せ替えが要る animation を始め直せる状態へ戻す: 止めた `always` の印・1 回の印・周期の周
/// （今の一番上の面と全部の部品）と、部品に残った時計を捨てる。組み合わせの無い表では何もしない。
#[allow(clippy::too_many_arguments)]
pub(super) fn renew_dressed(
    binds_on: &mut HashMap<ActorKey, BindsOn>,
    armed: &mut HashMap<(ActorKey, Slot), Armed>,
    stopped_always: &mut StoppedAlways,
    parts: &mut PartClocks,
    key: &(ActorKey, Slot),
    table: &AnimationTable,
    states: &ScopeStates,
    at: TimePoint,
) {
    let (scope, slot) = key;
    if *slot != Slot::Shell || !table.has_bound() {
        return;
    }
    let binds = states.current_binds(scope);
    let known = binds_on.get(scope);
    let fresh: Vec<u32> = binds
        .ids()
        .iter()
        .copied()
        .filter(|id| !known.is_some_and(|on| on.contains_key(id)))
        .collect();
    note_binds(binds_on, armed, key, binds, at);
    if fresh.is_empty() {
        return;
    }
    let tops = states
        .surface_of(scope, *slot)
        .map_or(&[][..], |sid| table.animations(sid));
    for anim in tops
        .iter()
        .filter(|a| a.needs_bind && fresh.contains(&a.gate))
    {
        stopped_always.remove(&(scope.clone(), *slot, anim.id));
        if let Some(state) = armed.get_mut(key) {
            state.forget(anim.id);
        }
    }
    parts.forget_dressed(key, table, &fresh);
}

/// 着せ替えの命令を当てる前の控え: 着せ替えの鍵が有効で絵を出している animation の（番号, 着せ替えの条件を持てばその鍵）と、
/// その時の絵。
pub(crate) struct BeforeDressing {
    drawn: Vec<(u32, Option<u32>)>,
    pattern: PatternState,
}

impl LoopRuntime {
    /// 着せ替えを変える命令の前に呼ぶ: 番号が外れて消えるコマのうち、残すはずのものを戻すための控え（戻すものが
    /// 在りえなければ `None`）。
    pub(crate) fn before_dressing(
        &self,
        scope: &ActorKey,
        states: &ScopeStates,
    ) -> Option<BeforeDressing> {
        let sid = states.surface_of(scope, Slot::Shell)?;
        let binds = states.current_binds(scope);
        let pattern = states.current_pattern(scope, Slot::Shell);
        let table = &self.config.shell_table;
        let drawn: Vec<(u32, Option<u32>)> = (table.animations(sid).iter())
            .filter(|a| !table.is_pure_bind(sid, a.id))
            .filter(|a| binds.contains(a.gate) && pattern.holds(None, a.id))
            .map(|a| {
                let bound = a.needs_bind || matches!(a.trigger, LoopTrigger::BindRandom { .. });
                (a.id, bound.then_some(a.gate))
            })
            .collect();
        (!drawn.is_empty()).then(|| BeforeDressing {
            drawn,
            pattern: pattern.clone(),
        })
    }

    /// 着せ替えの命令を全部当てた直後に呼ぶ（面が隠れていてもよい）: 今の着せ替えを合図の時刻 `at` で控え
    /// （[`renew_dressed`]）、消えたコマのうち、命令の途中で外れてまた入った番号のものと、着せ替えの条件を持たない
    /// animation のものを戻す。戻したら、その絵の指令を返す。
    pub(crate) fn note_dressed(
        &mut self,
        scope: &ActorKey,
        at: TimePoint,
        before: Option<BeforeDressing>,
        states: &mut ScopeStates,
    ) -> Option<DisplayCommand> {
        renew_dressed(
            &mut self.binds_on,
            &mut self.armed,
            &mut self.stopped_always,
            &mut self.parts,
            &(scope.clone(), Slot::Shell),
            &self.config.shell_table,
            states,
            at,
        );
        let before = before?;
        let binds = states.current_binds(scope);
        let mut pattern = states.current_pattern(scope, Slot::Shell).clone();
        for (id, gate) in before.drawn {
            if gate.is_some_and(|gate| !binds.contains(gate)) {
                continue;
            }
            match before.pattern.cell(None, id) {
                Cell::Frame(frame) => pattern.set(id, frame.clone()),
                Cell::Imported(frame) => pattern.set_import(id, frame),
                // 着せ替えを当てる側は「消えている」の印を外さない。
                Cell::Rest | Cell::Blank | Cell::Picture(_) => {}
            }
        }
        match states.commit_pattern(scope, Slot::Shell, pattern) {
            PatternApplyOutcome::Changed(command) => Some(command),
            PatternApplyOutcome::Unchanged => None,
        }
    }
}
