//! 席 1 つの動きの台帳。スコープごとに、今のシェルの動きを持つ。

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use dola::TimePoint;
use dola::runtime::IterationCount;

use super::issue::{Acceptance, DefId, Slot, accepts};
use super::place::{Applied, applied_at};
use super::playback::Playback;
use crate::draw_plan::DrawPlan;
use crate::keyframe::{AppliedKeyframe, ShellKeyframes};
use crate::origin::PicturePath;
use crate::world::EmoWorld;

/// 席 1 つの動きの全部。スコープごとの台帳と、1 度だけ残す記録の覚えを持つ。
pub struct ShellMotions {
    /// 次に始める動きの種。
    seed: u64,
    /// もう返した記録の、サーフェス・相手・定義。
    reported: HashSet<(u32, Slot, DefId)>,
    scopes: BTreeMap<u32, ScopeLedger>,
}

/// 1 つのスコープを、1 つのフレームの時刻へ進める材料。
pub struct MotionInput<'a> {
    pub scope: u32,
    pub world: &'a EmoWorld,
    pub plan: &'a DrawPlan,
    /// 表示が替わるたびに進む番号。
    pub shown_serial: u64,
    /// このフレームの指令で出直したか。
    pub reappeared: bool,
    pub now: TimePoint,
}

/// スコープ 1 つの台帳。
struct ScopeLedger {
    /// 今のシェルの実体。持ち続けるので、比べる間に同じ番地が使い回されない。
    keyframes: Arc<ShellKeyframes>,
    has_motion: bool,
    /// 終わらない動き。
    endless: Vec<(EndlessKey, Playback)>,
    /// 相手の列を作った計画の番号。
    shown_serial: Option<u64>,
    /// 今描いている相手の列。
    targets: Vec<Target>,
}

/// 今描いている相手 1 つ。
struct Target {
    path: PicturePath,
    /// 回数の決まった動き。参照の順。
    finite: Vec<Playback>,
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

    /// 描いている相手の動きを、フレームの時刻に合わせる。
    pub fn advance(&mut self, input: MotionInput<'_>) {
        let mut seed = self.seed;
        self.ledger(input.scope, input.world.keyframes())
            .match_targets(&input, &mut seed);
        self.seed = seed;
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
            shown_serial: None,
            targets: Vec::new(),
        }
    }

    /// 絵が替わっていれば相手の列を作り直す。前の列に在る道筋は動きを移し、無い道筋は今から始める。
    fn match_targets(&mut self, input: &MotionInput<'_>, seed: &mut u64) {
        if self.shown_serial == Some(input.shown_serial) && !input.reappeared {
            return;
        }
        self.shown_serial = Some(input.shown_serial);
        let mut before = std::mem::take(&mut self.targets);
        if input.reappeared {
            before.clear();
        }
        for path in input.plan.pictures() {
            let Some(applied) = applied_at(&self.keyframes, &path) else {
                continue;
            };
            let target = match before.iter().position(|target| target.path == path) {
                Some(at) => before.swap_remove(at),
                None => Target {
                    path,
                    finite: start_finite(&applied, seed, input.now),
                },
            };
            self.targets.push(target);
        }
    }
}

/// 回数の決まった動きの全部を `now` から始める。始められない動きは飛ばす。
fn start_finite(applied: &Applied<'_>, seed: &mut u64, now: TimePoint) -> Vec<Playback> {
    let start = |one: &AppliedKeyframe| {
        let def = one.def();
        let count = one.options().iteration_count.unwrap_or(def.iteration_count);
        if count == IterationCount::Infinite
            || accepts(applied.kind, &def.target) != Acceptance::Yes
        {
            return None;
        }
        let playback = Playback::start(one, *seed, now).ok();
        *seed = seed.wrapping_add(1);
        playback
    };
    applied.keyframes.applied.iter().filter_map(start).collect()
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

#[cfg(test)]
#[path = "ledger_carry_tests.rs"]
mod carry_tests;
