//! looper の子: 着せ替えが有効になった時刻の控えと、有効になり直した animation の後始末。

use std::collections::HashMap;

use areka_emo_compose::BindSet;
use areka_sakura::ActorKey;
use dola::TimePoint;

use super::top_calls::StoppedAlways;
use crate::parts::PartClocks;
use crate::state::{ScopeStates, Slot};
use crate::table::AnimationTable;
use crate::trigger::{Armed, BindOn, BindsOn};

/// `key` のスコープの着せ替えの集合 `binds` を時刻 `at` に見たと控える: 新しく有効になった番号に `at` と、その面が
/// 数え終えた文字の数を付け、外れた番号を捨てる（既に在る番号は書き換えない）。控えを書くのはここだけ。シェルの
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
/// なった番号の、着せ替えが要る animation を始め直せる状態へ戻す: 止めた `always` の印・1 回の印・周期の周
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
        .filter(|a| a.needs_bind && fresh.contains(&a.id))
    {
        stopped_always.remove(&(scope.clone(), *slot, anim.id));
        if let Some(state) = armed.get_mut(key) {
            state.forget(anim.id);
        }
    }
    parts.forget_dressed(key, table, &fresh);
}
