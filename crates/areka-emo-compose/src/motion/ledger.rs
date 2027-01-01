//! 席 1 つの動きの台帳。スコープごとに、今のシェルの動きを持つ。

use std::array::from_fn;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use areka_emo_atlas::AtlasTable;
use dola::runtime::{IterationCount, NextChange};
use dola::{TimeDelta, TimePoint, TimeSpan};

use super::issue::{Acceptance, DefId, MotionFault, MotionIssue, Slot, accepts};
use super::layer::{Basis, Layers};
use super::margin::{Margin, shell_margin};
use super::place::{Applied, Place, applied_at, center_of};
use super::playback::{Playback, earlier};
use super::sight::{Shift, Widths, grow_of};
use crate::draw_plan::DrawPlan;
use crate::keyframe::{KeyframeDef, PlayOptions, ShellKeyframes};
use crate::lenders::Lenders;
use crate::look::{Look, Looks};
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
    /// 描き直す幅。`None` なら、値が変わるたびに描く。
    widths: Option<Widths>,
    scopes: BTreeMap<u32, ScopeLedger>,
}

/// 1 度に先を見る回数の上限。これだけ見ても幅の内なら、そこで 1 度起きて見直す。
const PROBES: usize = 32;

/// 先を見る時刻を、更新が来る見込みの時刻から後ろへずらす長さ（更新の間隔をこれで割る）。
/// 見込みより遅れて来た更新も、ずらした分の内なら値を確かめた時刻に入り、起こさずに済む。長くずらすと、
/// 離れる時刻がずらした分に落ちて、描かない更新を起こす割合が増える。
const LATE: i64 = 8;

/// 画面の更新の間隔として数える範囲。フレームが落ちたり続けて届いたりした間隔を、そのまま信じないため。
const REFRESH: [TimeSpan; 2] = [TimeSpan::from_millis(2), TimeSpan::from_millis(20)];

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
    /// 最後に渡した値。何も変えない値は入れない。
    looks: Looks,
    next: NextChange,
    em: f64,
    /// 絵の 1 画素が、画面の物理画素のいくつに当たるか。
    scale: f64,
    /// 最後に値を求めた時刻。見えない間は忘れる。
    answered: Option<TimePoint>,
    /// 画面の更新の間隔。次の更新を頼んでから起きるまでの長さで測る。
    refresh: Option<TimeSpan>,
    /// 先を見る写しを進めた時刻。
    scouted: Option<TimePoint>,
    /// 最後に値を求めたときの、動きごとの様子の印。
    phase: u64,
    /// 時刻と 1em によらず、次の答えで値を返すか。
    stale: bool,
    /// 前の答えで値を返したか。
    handed: bool,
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
    /// 動きを当てた一番近い親の、`targets` の添字。
    parent: Option<usize>,
    /// 自分の外の長さ 1 が、根のサーフェスの画素のいくつに当たるか（拡大して置かれた分）。
    whole: f64,
    /// 今の時刻・先の時刻・最後に渡した姿。
    now: Look,
    ahead: Look,
    drawn: Look,
    /// 最後に渡した姿から、比べている姿への変わり方。
    shift: Shift,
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
            widths: None,
            scopes: BTreeMap::new(),
        }
    }

    /// 最後に描いた姿から `widths` より変わって見える時刻だけ値を渡し、その間は起こさない台帳にする。
    pub fn skipping(mut self, widths: Widths) -> Self {
        self.widths = (widths != Widths::EVERY_CHANGE).then_some(widths);
        self
    }

    /// 絵の 1 画素が画面の物理画素のいくつに当たるかと、値を渡さなくても絵が描き直されたかを知らせる。
    /// 倍率が替わるか描き直されていれば、次の答えで今の時刻の値を返す。
    pub fn on_screen(&mut self, scope: u32, scale: f64, redrawn: bool) {
        if let Some(ledger) = self.scopes.get_mut(&scope) {
            ledger.stale |= redrawn || ledger.scale != scale;
            ledger.scale = scale;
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
        let widths = self.widths;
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
            scouted: widths.is_some(),
        };
        ledger.match_targets(&input, &mut starter);
        ledger.answer(input.em, input.now, widths)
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
    /// 先の時刻を見る写しを付けて始めるか。
    scouted: bool,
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
            scale: 1.0,
            answered: None,
            refresh: None,
            scouted: None,
            phase: 0,
            // 前のシェルの値が画面に残っていても、最初の答えで替わる。
            stale: true,
            handed: false,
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
        self.answered = None;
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
        let pictures = plan.picture_facts(input.atlas);
        for facts in &pictures {
            let Some(applied) = applied_at(&self.keyframes, &facts.path) else {
                continue;
            };
            let origin = applied.keyframes.transform_origin.as_ref();
            let motions = match before.iter().position(|target| target.path == facts.path) {
                Some(at) => before.swap_remove(at).motions,
                None => start_motions(&applied, &mut self.endless, starter),
            };
            let outer = pictures.iter().filter(|one| holds(&one.path, &facts.path));
            self.targets.push(Target {
                basis: Basis::of(facts, input.em),
                center: center_of(applied.kind, origin, facts.size),
                path: facts.path.clone(),
                motions,
                parent: None,
                whole: outer.map(|one| grow_of(&Basis::of(one, 0.0))).product(),
                now: Look::default(),
                ahead: Look::default(),
                drawn: Look::default(),
                shift: Shift::default(),
            });
        }
        for at in 0..self.targets.len() {
            let inner = &self.targets[at].path;
            let outer = self.targets.iter().enumerate();
            let outer = outer.filter(|(_, outer)| holds(&outer.path, inner));
            let nearest = outer.max_by_key(|(_, outer)| outer.path.steps.len());
            self.targets[at].parent = nearest.map(|(parent, _)| parent);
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

    /// 値が変わりうるときだけ求め直す。`widths` が在れば、最後に渡した姿から幅より変わって見えるときだけ返し、
    /// 次に起きる時刻を、幅より離れる手前まで延ばす。
    fn answer(&mut self, em: f64, now: TimePoint, widths: Option<Widths>) -> MotionOutput<'_> {
        let due = match self.next {
            NextChange::EveryFrame => true,
            NextChange::At(at) => at <= now,
            NextChange::Never => false,
        };
        let forced = self.stale || self.em != em;
        if !due && !forced {
            return MotionOutput {
                looks: None,
                next: self.next,
            };
        }
        (self.stale, self.em) = (false, em);
        let asked_each = self.next == NextChange::EveryFrame;
        let since = self.answered.replace(now).and_then(|at| now.span_since(at));
        if let Some(span) = since.filter(|&span| asked_each && span > TimeSpan::ZERO) {
            self.refresh = Some(span.clamp(REFRESH[0], REFRESH[1]));
        }
        let (next, phase) = self.measure(now, false);
        let Some(widths) = widths else {
            self.hand_over();
            self.next = next;
            return MotionOutput {
                looks: Some(&self.looks),
                next,
            };
        };
        // 動きが始まった・止まった・待ちに入った時刻の値は、幅より小さい変化でも描く。
        let settled = std::mem::replace(&mut self.phase, phase) != phase;
        let moving = next == NextChange::EveryFrame;
        let apart = if moving && !settled {
            self.apart(false, widths)
        } else {
            self.targets.iter().any(|target| target.now != target.drawn)
        };
        let hand = forced || apart;
        if hand {
            self.hand_over();
        }
        let again = std::mem::replace(&mut self.handed, hand);
        self.next = match next {
            // 更新ごとに続けて描いている間は、先を見ない。
            NextChange::EveryFrame if asked_each && apart && again => next,
            NextChange::EveryFrame => self.look_ahead(now, phase, widths),
            _ => next,
        };
        MotionOutput {
            looks: hand.then_some(&self.looks),
            next: self.next,
        }
    }

    /// 値が変わり続ける間の、次に起きる時刻。先を見る写しを画面の更新の間隔で進め、最後に渡した姿から
    /// 幅より離れるか、どれかの動きの様子が替わる時刻の手前で、最後に値を確かめた時刻まで休む。
    ///
    /// 確かめた時刻より後の更新は、必ず起こす。離れる時刻も様子が替わる時刻も、確かめた時刻と次に見た時刻の
    /// 間のどこかとしか分からないので、その間に来た更新を飛ばすと、跳んだ値や止まった値が 1 回遅れる。
    fn look_ahead(&mut self, now: TimePoint, phase: u64, widths: Widths) -> NextChange {
        let Some(refresh) = self.refresh else {
            return NextChange::EveryFrame;
        };
        let late = TimeDelta::from_ticks(refresh.as_ticks() / LATE);
        let (mut calm, mut at) = (now, now.checked_add_delta(late));
        for _ in 0..PROBES {
            at = at.and_then(|at| at.checked_add(refresh));
            // 写しの時刻は戻せない。
            let Some(at) = at.filter(|&at| self.scouted.is_none_or(|scouted| scouted <= at)) else {
                break;
            };
            self.scouted = Some(at);
            if self.measure(at, true).1 != phase || self.apart(true, widths) {
                break;
            }
            calm = at;
        }
        match calm.checked_add_delta(TimeDelta::from_ticks(1)) {
            Some(after) if calm != now => NextChange::At(after),
            _ => NextChange::EveryFrame,
        }
    }

    /// 今の時刻の姿を、渡す値の組へ写し、最後に渡した姿として覚える。
    fn hand_over(&mut self) {
        for target in &mut self.targets {
            target.drawn = target.now;
            if target.now.is_identity() {
                self.looks.remove(&target.path);
            } else if let Some(shown) = self.looks.get_mut(&target.path) {
                *shown = target.now;
            } else {
                self.looks.insert(target.path.clone(), target.now);
            }
        }
    }

    /// 描いている相手の動きを `at` まで進め、参照の順に重ねた姿を相手ごとに置く。`ahead` なら、先を見る写しを
    /// 進める。次に値か状態が変わる時刻と、動きごとの様子（変わり続ける・待つ・止まった）をまとめた印を返す。
    fn measure(&mut self, at: TimePoint, ahead: bool) -> (NextChange, u64) {
        let (mut next, mut phase) = (NextChange::Never, 0_u64);
        let mut note = |change: NextChange| {
            next = earlier(next, change);
            let state = match change {
                NextChange::Never => 0,
                NextChange::EveryFrame => 1,
                // 段で跳ぶ動きは、跳ぶ前も後も待っている。待つ終わりの時刻でしか見分けられない。
                NextChange::At(at) => at.as_ticks().cast_unsigned().wrapping_add(2),
            };
            phase = phase.wrapping_mul(0x100_0000_01B3).wrapping_add(state);
        };
        for &visible in &self.visible {
            let playback = self.endless[visible].1.side_mut(ahead);
            playback.tick(at);
            note(playback.next_change());
        }
        for target in &mut self.targets {
            target.basis.em = self.em;
            let mut layers = Layers::new(&target.basis);
            for motion in &mut target.motions {
                let playback = match motion {
                    Motion::Own(playback) => {
                        let playback = playback.side_mut(ahead);
                        playback.tick(at);
                        note(playback.next_change());
                        &*playback
                    }
                    Motion::Endless(at) => self.endless[*at].1.side(ahead),
                };
                if let Some(value) = playback.sample() {
                    let composition = playback.composition;
                    layers.put(&playback.target, composition, &value, &target.basis);
                }
            }
            let look = layers.look(target.center);
            *(if ahead {
                &mut target.ahead
            } else {
                &mut target.now
            }) = look;
        }
        (next, phase)
    }

    /// 今の時刻（`ahead` なら先の時刻）の姿が、最後に渡した姿から幅より変わって見えるか。
    /// 親の動きは中の絵も動かすので、親までの変わり方を足して比べる。
    fn apart(&mut self, ahead: bool, widths: Widths) -> bool {
        for target in &mut self.targets {
            let seen = if ahead { &target.ahead } else { &target.now };
            let grow = grow_of(&target.basis);
            target.shift = Shift::between(&target.basis, grow, &target.drawn, seen);
        }
        self.targets.iter().any(|target| {
            let (mut inner, mut shift) = (target, target.shift);
            while let Some(outer) = inner.parent.map(|parent| &self.targets[parent]) {
                // 自分の外の長さを、親の範囲の画素に直す。
                let unit = inner.whole / outer.whole;
                let (moved, reach, up) = (shift.moved * unit, shift.reach * unit, outer.shift);
                shift.moved = up.stretch * moved + up.moved + up.turn * (reach + moved);
                shift.reach = up.stretch * reach + up.reach;
                shift.fade += up.fade;
                inner = outer;
            }
            !widths.hides(shift.moved * inner.whole * self.scale, shift.fade)
        })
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
        let start = if starter.scouted {
            Playback::scouted
        } else {
            Playback::start
        };
        let playback = start(one, *starter.seed, starter.now);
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

/// `outer` が、`inner` を中に持つ相手の道筋か。
fn holds(outer: &PicturePath, inner: &PicturePath) -> bool {
    let (outer_steps, inner_steps) = (&outer.steps, &inner.steps);
    outer.root == inner.root
        && outer_steps.len() < inner_steps.len()
        && inner_steps.starts_with(outer_steps)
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

#[cfg(test)]
#[path = "ledger_skip_tests.rs"]
mod skip_tests;
