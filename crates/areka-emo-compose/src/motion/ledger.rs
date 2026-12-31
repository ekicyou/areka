//! 席 1 つの動きの台帳。スコープごとに、今のシェルの動きを持つ。

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use super::issue::{DefId, Slot};
use super::playback::Playback;
use crate::keyframe::ShellKeyframes;

/// 席 1 つの動きの全部。スコープごとの台帳と、1 度だけ残す記録の覚えを持つ。
pub struct ShellMotions {
    seed: u64,
    /// もう返した記録の、サーフェス・相手・定義。
    reported: HashSet<(u32, Slot, DefId)>,
    scopes: BTreeMap<u32, ScopeLedger>,
}

/// スコープ 1 つの台帳。
struct ScopeLedger {
    /// 今のシェルの実体。持ち続けるので、比べる間に同じ番地が使い回されない。
    keyframes: Arc<ShellKeyframes>,
    has_motion: bool,
    /// 終わらない動き。
    endless: Vec<(EndlessKey, Playback)>,
}

/// 終わらない動きの見分け。
#[derive(Clone, Debug, PartialEq)]
enum EndlessKey {
    /// `option,shared` の定義。
    Shared(DefId),
}

impl ShellMotions {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            reported: HashSet::new(),
            scopes: BTreeMap::new(),
        }
    }

    /// シェルのどこかで動きが当たっているか。台帳が在れば確保しない。
    pub fn has_motion(&mut self, scope: u32, keyframes: &Arc<ShellKeyframes>) -> bool {
        self.ledger(scope, keyframes).has_motion
    }

    /// 在るスコープだけを残す。
    pub fn retain_scopes(&mut self, keep: impl Fn(u32) -> bool) {
        self.scopes.retain(|&scope, _| keep(scope));
    }

    /// スコープの台帳。前と別の実体なら、空から作り直す。
    fn ledger(&mut self, scope: u32, keyframes: &Arc<ShellKeyframes>) -> &mut ScopeLedger {
        let ledger = self
            .scopes
            .entry(scope)
            .or_insert_with(|| ScopeLedger::new(keyframes));
        if !Arc::ptr_eq(&ledger.keyframes, keyframes) {
            *ledger = ScopeLedger::new(keyframes);
        }
        ledger
    }
}

impl ScopeLedger {
    fn new(keyframes: &Arc<ShellKeyframes>) -> Self {
        Self {
            keyframes: Arc::clone(keyframes),
            has_motion: any_applied(keyframes),
            endless: Vec::new(),
        }
    }
}

/// どれかのサーフェスのどれかの相手に、定義が当たっているか。
fn any_applied(keyframes: &ShellKeyframes) -> bool {
    keyframes.surfaces().any(|(_, surface)| {
        let elements = surface.elements.values().map(|one| &one.target);
        let animations = surface.animations.values().map(|one| &one.target);
        let mut targets = surface.own.iter().chain(elements).chain(animations);
        targets.any(|target| !target.applied.is_empty())
    })
}

#[cfg(test)]
#[path = "ledger_tests.rs"]
mod tests;
