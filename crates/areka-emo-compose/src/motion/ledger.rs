//! 席 1 つの動きの台帳。スコープごとに、今のシェルの動きを持つ。

use std::array::from_fn;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use areka_emo_atlas::AtlasTable;
use dola::TimePoint;
use dola::runtime::{IterationCount, NextChange};

use super::issue::{Acceptance, DefId, MotionFault, MotionIssue, Slot, accepts};
use super::layer::{Basis, Layers};
use super::margin::{Margin, shell_margin};
use super::place::{Applied, Place, applied_at, center_of};
use super::playback::{Playback, earlier};
use crate::draw_plan::DrawPlan;
use crate::keyframe::{KeyframeDef, PlayOptions, ShellKeyframes};
use crate::lenders::Lenders;
use crate::look::Looks;
use crate::origin::PicturePath;
use crate::world::EmoWorld;

/// 席 1 つの動きの全部。スコープごとの台帳と、1 度だけ残す記録の覚えを持つ。
pub struct ShellMotions {
    /// 次に始める動きの種。
    seed: u64,
    /// もう返した記録の、サーフェス・相手・定義。
    reported: Reported,
    /// 最後に台帳を作ったシェルの実体。これと違う実体の台帳を作るときだけ、`reported` を空にする。
    latest: Option<Arc<ShellKeyframes>>,
    scopes: BTreeMap<u32, ScopeLedger>,
}

type Reported = HashSet<(u32, Slot, DefId)>;

/// スコープの絵が、今の画面で見えているか。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// 絵が出ている。
    Seen,
    /// 面は出ているが、窓が隠れているか最小化されている。
    Covered,
    /// `\s[-1]` か、描く絵が無い。
    Gone,
}

/// 1 つのスコープを、1 つのフレームの時刻へ進める材料。
pub struct MotionInput<'a> {
    pub scope: u32,
    pub world: &'a EmoWorld,
    pub atlas: &'a AtlasTable,
    /// 今表示に使っている計画。絵が出ていても、合成メモを捨てた直後は無い。
    pub plan: Option<&'a DrawPlan>,
    /// 表示中のサーフェスの番号。計画の無いフレームでも在る。面が出ていなければ `None`。
    pub surface: Option<u32>,
    /// 表示が替わるたびに進む番号。
    pub shown_serial: u64,
    pub presence: Presence,
    /// このフレームの指令で出直したか。
    pub reappeared: bool,
    /// 1em の画素の数。
    pub em: f64,
    pub now: TimePoint,
}

/// 1 つのスコープの答え。
pub struct MotionOutput<'a> {
    /// 渡す値の全部。`None` なら、渡し直さなくてよい。
    pub looks: Option<&'a Looks>,
    /// 次に値か状態が変わる時刻。
    pub next: NextChange,
}

/// スコープ 1 つの台帳。
struct ScopeLedger {
    /// 今のシェルの実体。持ち続けるので、比べる間に同じ番地が使い回されない。
    keyframes: Arc<ShellKeyframes>,
    has_motion: bool,
    /// 終わらない動き。相手が見えなくなっても残すので、`Motion::Endless` の添字は変わらない。
    endless: Vec<(EndlessKey, Playback)>,
    /// 今描いている相手が使う `endless` の添字。重なりは無い。
    visible: Vec<usize>,
    /// 最後に表示していたサーフェス。消えている間も覚えておく。
    surface: Option<u32>,
    /// 前のフレームの、表示が替わるたびに進む番号。
    shown_serial: Option<u64>,
    /// 絵が出ていて計画も在る次のフレームで、相手の列を作り直すか。
    rematch: bool,
    /// 絵が出ている次のフレームで、回数の決まった動きを頭から始めるか。
    restart: bool,
    /// 今描いている相手の列。
    targets: Vec<Target>,
    /// 前に答えた値。何も変えない値は入れない。
    looks: Looks,
    next: NextChange,
    em: f64,
    /// 時刻と 1em によらず、次の答えで値を返すか。
    stale: bool,
    /// 余白を見積もった 1em。まだ見積もっていなければ `None`。
    margin_em: Option<f64>,
    /// 今まで見積もった余白の、辺ごとの最大。渡した値でもある。
    margin: Margin,
}

/// 今描いている相手 1 つ。
struct Target {
    path: PicturePath,
    basis: Basis,
    /// 変形の中心。
    center: (f64, f64),
    /// 参照の順。
    motions: Vec<Motion>,
}

/// 相手に当てた動き 1 つ。
enum Motion {
    /// 回数の決まった動き。この相手だけが持つ。
    Own(Playback),
    /// 終わらない動き。`endless` の添字。
    Endless(usize),
}

/// 終わらない動きの見分け。
#[derive(Clone, Debug, PartialEq)]
enum EndlessKey {
    /// `option,shared` の定義。
    Shared(DefId),
    Own {
        place: Place,
        def: DefId,
        options: PlayOptions,
    },
}

impl ShellMotions {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            reported: HashSet::new(),
            latest: None,
            scopes: BTreeMap::new(),
        }
    }

    /// シェルのどこかで動きが当たっているか。台帳が在れば確保しない。
    pub fn has_motion(&mut self, scope: u32, keyframes: &Arc<ShellKeyframes>) -> bool {
        self.ledger(scope, keyframes).0.has_motion
    }

    /// スコープの動きを、フレームの時刻に合わせる。見えない間は、値も起きる時刻も答えない。
    /// 使えない動きの記録を `issues` へ足す。同じサーフェスの同じ相手と同じ定義の分は、読み込みごとに 1 度だけ。
    /// 読み直しの前のシェルに居るスコープは、記録を返さない。
    pub fn advance(
        &mut self,
        input: MotionInput<'_>,
        issues: &mut Vec<MotionIssue>,
    ) -> MotionOutput<'_> {
        let (ledger, seed, reported) = self.ledger(input.scope, input.world.keyframes());
        ledger.watch(&input);
        if input.presence != Presence::Seen {
            ledger.rest(input.presence);
            return MotionOutput {
                looks: None,
                next: NextChange::Never,
            };
        }
        let mut starter = Starter {
            seed,
            now: input.now,
            reported,
            lenders: input.world.lenders(),
            issues,
        };
        ledger.match_targets(&input, &mut starter);
        ledger.answer(input.em, input.now)
    }

    /// 渡す余白。渡し直さなくてよければ `None`。見積もるのは、台帳が新しいときと 1em が替わったときだけ。
    pub fn margin(
        &mut self,
        scope: u32,
        world: &EmoWorld,
        atlas: &AtlasTable,
        em: f64,
    ) -> Option<Margin> {
        let ledger = self.ledger(scope, world.keyframes()).0;
        if ledger.margin_em.replace(em) == Some(em) {
            return None;
        }
        let (before, estimate) = (ledger.margin, shell_margin(world, atlas, em));
        ledger.margin = from_fn(|i| before[i].max(estimate[i]));
        (ledger.margin != before).then_some(ledger.margin)
    }

    /// 値を画面に映せなかった。次に呼ばれたとき、もう 1 度値を返す。
    pub fn looks_failed(&mut self, scope: u32) {
        if let Some(ledger) = self.scopes.get_mut(&scope) {
            ledger.stale = true;
        }
    }

    /// 在るスコープだけを残す。
    pub fn retain_scopes(&mut self, keep: impl Fn(u32) -> bool) {
        self.scopes.retain(|&scope, _| keep(scope));
    }

    /// スコープの台帳と、席の種と、席の記録の覚え。台帳は、前と別の実体なら空から作り直す。
    /// 台帳のシェルが、最後に台帳を作った実体でなければ、覚えは渡さない。
    fn ledger(
        &mut self,
        scope: u32,
        keyframes: &Arc<ShellKeyframes>,
    ) -> (&mut ScopeLedger, &mut u64, Option<&mut Reported>) {
        let mut create = || {
            let latest = self.latest.as_ref();
            if latest.is_none_or(|latest| !Arc::ptr_eq(latest, keyframes)) {
                self.latest = Some(Arc::clone(keyframes));
                self.reported.clear();
            }
            ScopeLedger::new(keyframes)
        };
        let ledger = self.scopes.entry(scope).or_insert_with(&mut create);
        if !Arc::ptr_eq(&ledger.keyframes, keyframes) {
            *ledger = create();
        }
        let latest = self.latest.as_ref();
        let current = latest.is_some_and(|latest| Arc::ptr_eq(latest, keyframes));
        (
            ledger,
            &mut self.seed,
            current.then_some(&mut self.reported),
        )
    }
}

/// 動きを始めるのに使う席の物と、始められなかった動きの記録の出し先。
struct Starter<'a> {
    seed: &'a mut u64,
    now: TimePoint,
    /// 前のシェルの台帳なら `None`。記録は出さず、覚えもしない。
    reported: Option<&'a mut Reported>,
    lenders: &'a Lenders,
    issues: &'a mut Vec<MotionIssue>,
}

impl Starter<'_> {
    /// 使えない動きを、まだ返していなければ記録に足す。
    fn report(&mut self, applied: &Applied<'_>, def: &KeyframeDef, fault: MotionFault) {
        let (surface, slot, keyframe) = (applied.surface, applied.slot, id_of(def));
        let Some(reported) = self.reported.as_deref_mut() else {
            return;
        };
        if reported.insert((surface, slot, keyframe.clone())) {
            let lent = self.lenders.origin(surface);
            self.issues.push(MotionIssue {
                surface,
                slot,
                keyframe,
                fault,
                lent: lent.map(|(folder, _, number)| (folder.into(), number)),
            });
        }
    }
}

impl ScopeLedger {
    fn new(keyframes: &Arc<ShellKeyframes>) -> Self {
        Self {
            keyframes: Arc::clone(keyframes),
            has_motion: any_applied(keyframes),
            endless: Vec::new(),
            visible: Vec::new(),
            surface: None,
            shown_serial: None,
            rematch: true,
            restart: false,
            targets: Vec::new(),
            looks: Looks::new(),
            next: NextChange::Never,
            em: 0.0,
            // 前のシェルの値が画面に残っていても、最初の答えで替わる。
            stale: true,
            margin_em: None,
            margin: [0; 4],
        }
    }

    /// 絵の替わりと出直しを覚える。見えない間も、毎フレーム通る。
    fn watch(&mut self, input: &MotionInput<'_>) {
        self.restart |= input.reappeared;
        self.rematch |= self.shown_serial.replace(input.shown_serial) != Some(input.shown_serial);
        if let Some(surface) = input.surface {
            let before = self.surface.replace(surface);
            self.restart |= before.is_some_and(|before| before != surface);
        }
    }

    /// 見えない間の姿にする。終わらない動きは、消えていても残す。
    fn rest(&mut self, presence: Presence) {
        self.rematch = true;
        if presence == Presence::Gone {
            self.targets.clear();
            self.visible.clear();
            self.looks.clear();
        }
    }

    /// 絵が替わったか、見えるようになったら、相手の列を作り直す。前の列に在る道筋は動きを移し、無い道筋は
    /// 今から始める（終わらない動きは、見分けの同じ物が在れば続ける）。
    /// 計画が無ければ前の列のままにし、計画が在る次のフレームで作り直す。前の列が別のサーフェスの物なら、
    /// 始め直しもそのフレームまで待つ。
    fn match_targets(&mut self, input: &MotionInput<'_>, starter: &mut Starter<'_>) {
        let Some(plan) = input.plan else {
            self.rematch = true;
            self.stale = true;
            let mut roots = self.targets.iter().map(|target| target.path.root);
            if self.restart && roots.all(|root| input.surface == Some(root)) {
                self.restart = false;
                for target in &mut self.targets {
                    if let Some(applied) = applied_at(&self.keyframes, &target.path) {
                        target.motions = start_motions(&applied, &mut self.endless, starter);
                    }
                }
            }
            return;
        };
        let restart = std::mem::take(&mut self.restart);
        if !std::mem::take(&mut self.rematch) && !restart {
            return;
        }
        self.stale = true;
        self.looks.clear();
        let mut before = std::mem::take(&mut self.targets);
        if restart {
            before.clear();
        }
        for facts in plan.picture_facts(input.atlas) {
            let Some(applied) = applied_at(&self.keyframes, &facts.path) else {
                continue;
            };
            let origin = applied.keyframes.transform_origin.as_ref();
            let motions = match before.iter().position(|target| target.path == facts.path) {
                Some(at) => before.swap_remove(at).motions,
                None => start_motions(&applied, &mut self.endless, starter),
            };
            self.targets.push(Target {
                basis: Basis::of(&facts, input.em),
                center: center_of(applied.kind, origin, facts.size),
                path: facts.path,
                motions,
            });
        }
        self.list_visible();
    }

    fn list_visible(&mut self) {
        let motions = self.targets.iter().flat_map(|target| &target.motions);
        self.visible.clear();
        self.visible
            .extend(motions.filter_map(|motion| match motion {
                Motion::Own(_) => None,
                Motion::Endless(at) => Some(*at),
            }));
        self.visible.sort_unstable();
        self.visible.dedup();
    }

    /// 値が変わりうるときだけ求め直して返す。
    fn answer(&mut self, em: f64, now: TimePoint) -> MotionOutput<'_> {
        let due = match self.next {
            NextChange::EveryFrame => true,
            NextChange::At(at) => at <= now,
            NextChange::Never => false,
        };
        let fresh = due || self.stale || self.em != em;
        if fresh {
            (self.stale, self.em) = (false, em);
            self.measure(now);
        }
        MotionOutput {
            looks: fresh.then_some(&self.looks),
            next: self.next,
        }
    }

    /// 描いている相手の動きを `now` まで進め、参照の順に重ねる。
    fn measure(&mut self, now: TimePoint) {
        self.next = NextChange::Never;
        for &at in &self.visible {
            let playback = &mut self.endless[at].1;
            playback.tick(now);
            self.next = earlier(self.next, playback.next_change());
        }
        for target in &mut self.targets {
            target.basis.em = self.em;
            let mut layers = Layers::new(&target.basis);
            for motion in &mut target.motions {
                let playback = match motion {
                    Motion::Own(playback) => {
                        playback.tick(now);
                        self.next = earlier(self.next, playback.next_change());
                        playback
                    }
                    Motion::Endless(at) => &self.endless[*at].1,
                };
                if let Some(value) = playback.sample() {
                    let composition = playback.composition;
                    layers.put(&playback.target, composition, &value, &target.basis);
                }
            }
            let look = layers.look(target.center);
            if look.is_identity() {
                self.looks.remove(&target.path);
            } else if let Some(shown) = self.looks.get_mut(&target.path) {
                *shown = look;
            } else {
                self.looks.insert(target.path.clone(), look);
            }
        }
    }
}

/// 相手に当てた動きの全部を、参照の順に返す。終わらない動きは、見分けの同じ物が `endless` に在れば
/// それを指す。残りは今から始め、始められない動きは記録を残して飛ばす。
fn start_motions(
    applied: &Applied<'_>,
    endless: &mut Vec<(EndlessKey, Playback)>,
    starter: &mut Starter<'_>,
) -> Vec<Motion> {
    let mut motions = Vec::new();
    for one in &applied.keyframes.applied {
        let def = one.def();
        let unusable = match accepts(applied.kind, &def.target) {
            Acceptance::Yes => None,
            Acceptance::Unsupported => Some(MotionFault::Unsupported(def.target.clone())),
            Acceptance::NotYet => Some(MotionFault::NotYetUsable(def.target.clone())),
        };
        if let Some(fault) = unusable {
            starter.report(applied, def, fault);
            continue;
        }
        let count = one.options().iteration_count.unwrap_or(def.iteration_count);
        let key = (count == IterationCount::Infinite).then(|| {
            let id = id_of(def);
            if def.shared {
                EndlessKey::Shared(id)
            } else {
                EndlessKey::Own {
                    place: applied.place.clone(),
                    def: id,
                    options: one.options().clone(),
                }
            }
        });
        let known = key
            .as_ref()
            .and_then(|key| endless.iter().position(|(known, _)| known == key));
        if let Some(at) = known {
            motions.push(Motion::Endless(at));
            continue;
        }
        let playback = Playback::start(one, *starter.seed, starter.now);
        *starter.seed = starter.seed.wrapping_add(1);
        let playback = match playback {
            Ok(playback) => playback,
            Err(fault) => {
                starter.report(applied, def, fault);
                continue;
            }
        };
        motions.push(match key {
            None => Motion::Own(playback),
            Some(key) => {
                endless.push((key, playback));
                Motion::Endless(endless.len() - 1)
            }
        });
    }
    motions
}

fn id_of(def: &KeyframeDef) -> DefId {
    DefId {
        shell: def.shell,
        name: def.name.clone(),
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

#[cfg(test)]
#[path = "ledger_carry_tests.rs"]
mod carry_tests;

#[cfg(test)]
#[path = "ledger_values_tests.rs"]
mod values_tests;

#[cfg(test)]
#[path = "ledger_unseen_tests.rs"]
mod unseen_tests;

#[cfg(test)]
#[path = "ledger_issue_tests.rs"]
mod issue_tests;

#[cfg(test)]
#[path = "ledger_margin_tests.rs"]
mod margin_tests;
