//! 位置の指令の預かり。
//!
//! `\![move]` は、動かす窓と基準の窓（`--base` のスコープ）の**両方が最初の面を表示して拡大率が
//! 取れる**まで預かる。表示の前の窓は仮の矩形（表示の前の大きさ）のままなので、そこを基準に当てると
//! 表示の後の照合で窓が縮んだ分だけ隙間が残る。GPU の装着だけを待つ形は
//! 取らない——装着の後でも最初の `\s` の前の窓が残るからである。
//!
//! 預かった指令に関わる窓への後の指令は追い越さない（同じ窓への順を保つ）。関わりの無い窓の指令は
//! 先に当てる（表示されない窓が 1 つあっても列全体を詰まらせない）。預かる間は順のまま取りこぼさない。
//! 並べ直しは、窓のある全部のスコープの表示が決まる（表示した、または表示しないまま決まった）まで
//! 預かる。仮の大きさで並べると、表示の後の照合で縮んだ分だけ先頭の窓が作業領域の端から離れる。
//!
//! 面の指令をまだ受けていない窓は、その指令を運んだトークが終わるまで待ち、終わったら表示しないまま
//! 決まった（隠れたまま）と読む。
//!
//! 判定はゴースト・初回起動・特定のイベントを見ない。入力は窓の在庫・表示の拡大率・窓の組の帳簿と、
//! トークの終わりの通し番号と、終わったパラレルの流れの集まりだけである。

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::sync::mpsc::Sender;

use areka_emo_compose::ScaleRatio;
use areka_emo_present::presenter::ShownOsuwariPoint;
use areka_emo_present::{EmoPresenter, NeverShown};
use areka_kanade::talk::{FlowId, ParallelId};
use dola::TimePoint;
use tracing::{debug, info};
use wintf::ecs::world::TickWaker;

use areka_placement::seat::GhostSeatId;
use areka_placement::spawn::GhostWindows;
use areka_placement::sticky_group_ledger::{
    StickyGroup, StickyGroupLedger, StickySource, parse_sticky_tokens,
};

use super::super::move_cue::{MoveBase, MoveDirective};
use super::super::target_map::shell_target;
use super::default_pos_query::ResetGate;
use super::move_base_wait::BaseAt;
use super::{PositionCue, RuntimeWiring};

/// 移動の基準を窓の居場所へ解く口（呼び手が World と他の席の表示から組む）。
pub(super) type BaseResolver<'a> = &'a dyn Fn(&MoveBase) -> BaseAt;

/// スコープのシェルが最初の面を表示した後の拡大率を答える読み口（本番は表示層・檻は閉包）。
///
/// `None` は「まだ最初の面を表示していない」（または表示層に登録の無いスコープ）。
// 公開の `run_move_drain_with` が名指すので開ける
pub trait ShownRatioSource {
    fn shown_ratio(&self, scope: u32) -> Option<ScaleRatio>;

    /// 表示しないまま決まった理由（まだ決まっていなければ `None`）。
    fn never_shown(&self, _scope: u32) -> Option<NeverShown> {
        None
    }

    /// 実際に表示した窓の物理寸（まだ表示していなければ `None`）。
    fn physical_size(&self, _scope: u32) -> Option<(u32, u32)> {
        None
    }

    /// 表示している面のお座り位置（点を書いていない面は両軸とも `None`・表示していなければ `None`）。
    fn osuwari_point(&self, _scope: u32) -> Option<ShownOsuwariPoint> {
        None
    }
}

impl ShownRatioSource for EmoPresenter {
    fn shown_ratio(&self, scope: u32) -> Option<ScaleRatio> {
        self.applied_ratio(shell_target(scope))
    }

    fn never_shown(&self, scope: u32) -> Option<NeverShown> {
        EmoPresenter::never_shown(self, shell_target(scope))
    }

    fn physical_size(&self, scope: u32) -> Option<(u32, u32)> {
        self.target_physical_size(shell_target(scope))
    }

    fn osuwari_point(&self, scope: u32) -> Option<ShownOsuwariPoint> {
        let target = shell_target(scope);
        self.current_surface_id(target)?;
        let unwritten = ShownOsuwariPoint {
            native: (0, 0),
            x: None,
            y: None,
            mirrored: (false, false),
        };
        Some(self.shown_osuwari_point(target).unwrap_or(unwritten))
    }
}

impl<F: Fn(u32) -> Option<ScaleRatio>> ShownRatioSource for F {
    fn shown_ratio(&self, scope: u32) -> Option<ScaleRatio> {
        self(scope)
    }
}

/// 窓の組の見え方（帳簿の今と、この巡で当てると決めた組の作成）。移動が連れ動かす相手を引く。
///
/// 当てる指令はこの巡の判定がすべて済んでから当たるので、同じ巡で先に当てると決めた組の作成は
/// 帳簿にまだ無い。その分を `added` で足す（足りない側に外すと関わる窓を見落として追い越すため）。
struct Groups<'a> {
    ledger: Option<&'a StickyGroupLedger>,
    added: Vec<BTreeSet<u32>>,
}

impl Groups<'_> {
    fn ledger_groups(&self) -> impl Iterator<Item = &StickyGroup> {
        self.ledger.into_iter().flat_map(|l| l.groups())
    }

    /// `scope` と同じ組の窓（`scope` 自身を含む）。
    fn members_with(&self, scope: u32) -> impl Iterator<Item = u32> + '_ {
        self.ledger_groups()
            .map(|g| &g.members)
            .chain(&self.added)
            .filter(move |m| m.contains(&scope))
            .flatten()
            .copied()
    }
}

/// 預かった位置の指令と、届いたときのトークの終わりの通し番号。
pub(super) struct HeldCue {
    pub(super) cue: PositionCue,
    /// 指令が流れの印を持たない種類のときの、運んだパラレルの流れ（[`PositionCue::InFlow`] から取り出す）。
    flow: Option<ParallelId>,
    talk_ends: u64,
    /// 並べ直しの `reset_window_pos_held` を残したか（待つ間に 1 度だけ残す）。
    held_logged: bool,
    query_wait_logged: bool,
    /// 運んだ流れが区切りで止まり、この指令がその区切りを塞いでいるか（巡ごとに決め直す）。
    carrier_stalled: bool,
    /// 運んだ流れが、実行系を組み直す前に最後まで進んだか。流れの番号は組み直しで振り直されるので、後は番号で照らさない。
    flow_done: bool,
}

impl HeldCue {
    /// 運んだパラレルの流れ（組み直しの前に終わった流れは答えない）。印を持たない種類の分は、当てる時の判定には使わない（終わりを待つ指令ではない）。
    fn parallel_flow(&self) -> Option<ParallelId> {
        let flow = self.flow.or(self.cue.carrier().and_then(FlowId::parallel));
        flow.filter(|_| !self.flow_done)
    }
}

/// 外したスコープの窓を動かす・置き直す指令を預かりの列から捨て、捨てた件数を返す（ほかの指令の順は保つ）。
pub(super) fn forget_scope_cues(held: &mut VecDeque<HeldCue>, scope: u32) -> usize {
    let (kept, gone): (VecDeque<HeldCue>, VecDeque<HeldCue>) = std::mem::take(held)
        .into_iter()
        .partition(|h| match &h.cue {
            PositionCue::Move { directive: d, .. } => d.scope != scope,
            PositionCue::MoveCancel { scope: s, .. } => *s != scope,
            PositionCue::SetScaling { directive: d, .. } => d.scope != scope,
            PositionCue::SetAlpha { directive: d, .. } => d.scope != scope,
            PositionCue::SetAlignment { scope: s, .. }
            | PositionCue::BalloonMoveLock { scope: s, .. }
            | PositionCue::SetBalloonOffset { scope: s, .. }
            | PositionCue::SetBalloonAlign { scope: s, .. } => *s != scope,
            _ => true,
        });
    *held = kept;
    let dropped = gone.len();
    for h in gone {
        h.cue.discard_release("scope_forgotten");
    }
    dropped
}

impl RuntimeWiring {
    /// 実行系だけを降ろした直後に呼び、止まったパラレルの流れが残した位置の指令を当てずに捨てる。
    ///
    /// 捨てるのは、流れの終わりをまだ読んでいない預かりと、線に残る流れの指令。ほかの指令は `line`（この結線の
    /// 線）へ順のまま送り直す。もう走っている移動は終わりまで動かし、待つ流れの無い同期の移動の知らせだけを外す。
    pub fn drop_stopped_flow_moves(&self, line: &Sender<PositionCue>) {
        self.timed.borrow_mut().silence_stopped_flows();
        let ended = self.move_ended_flows.take();
        let (mut kept, gone): (VecDeque<HeldCue>, VecDeque<HeldCue>) = self
            .move_held
            .take()
            .into_iter()
            .partition(|h| h.parallel_flow().is_none_or(|id| ended.contains(&id)));
        for h in &mut kept {
            h.flow_done |= h.parallel_flow().is_some();
        }
        self.move_held.replace(kept);
        let mut stopped: Vec<_> = gone.into_iter().map(|h| h.cue).collect();
        for cue in self.move_rx.try_iter().collect::<Vec<_>>() {
            if cue.carrier().and_then(FlowId::parallel).is_some() {
                stopped.push(cue);
            } else if !matches!(cue, PositionCue::ParallelEnded(_)) && line.send(cue).is_err() {
                tracing::error!(
                    event = "stopped_flow_moves_resend_failed",
                    "位置の指令の線が切れていて、残す指令を送り直せない"
                );
            }
        }
        if stopped.is_empty() {
            return;
        }
        info!(
            event = "stopped_flow_moves_dropped",
            dropped = stopped.len(),
            "実行系を降ろしたので、止まった流れが残した位置の指令を当てずに捨てる"
        );
        for cue in stopped {
            if let PositionCue::Move {
                release: Some(token),
                ..
            } = cue
            {
                token.discard_stopped();
            }
        }
    }
}

/// 指令が待つ作成待ちのスコープ（動かす窓・自分の席の基準の窓・スコープ宛ての指令の対象のうち最初の 1 つ）。
fn pending_target(
    cue: &PositionCue,
    pending: &BTreeSet<u32>,
    base_at: BaseResolver,
) -> Option<u32> {
    match cue {
        PositionCue::Move { directive: d, .. } => std::iter::once(d.scope)
            .chain(match base_at(&d.base) {
                BaseAt::Own(base) => Some(base),
                _ => None,
            })
            .find(|s| pending.contains(s)),
        PositionCue::SetAlignment { scope, .. }
        | PositionCue::BalloonMoveLock { scope, .. }
        | PositionCue::SetBalloonOffset { scope, .. }
        | PositionCue::SetBalloonAlign { scope, .. }
        | PositionCue::MoveCancel { scope, .. } => pending.contains(scope).then_some(*scope),
        PositionCue::SetScaling { directive: d, .. } => {
            pending.contains(&d.scope).then_some(d.scope)
        }
        PositionCue::SetAlpha { directive: d, .. } => pending.contains(&d.scope).then_some(d.scope),
        _ => None,
    }
}

/// `\![set,sticky-window,…]` が組にする窓（読めない並びは何も組まないので空）。
fn sticky_members(tokens: &[String]) -> Vec<u32> {
    parse_sticky_tokens(tokens)
        .map(|m| m.into_iter().collect())
        .unwrap_or_default()
}

/// 指令が関わる窓のスコープ。`None` はすべての窓に関わる指令（並べ直し）。
///
/// 移動は対象・基準と、連れ動く組の相手に関わる。組の指令は連れ動く相手が変わる窓だけに関わる:
/// 組の作成は名指しの窓（重なる組は拒否されるので他の組は変えない）、台本の組を解く指令は台本の組の
/// 窓（帳簿の今と、預かっている組の作成の分）。
fn touched_scopes(
    cue: &PositionCue,
    groups: &Groups,
    held: &VecDeque<HeldCue>,
    base_at: BaseResolver,
) -> Option<Vec<u32>> {
    match cue {
        PositionCue::Move { directive: d, .. } => {
            let mut scopes = vec![d.scope];
            if let BaseAt::Own(base) = base_at(&d.base) {
                scopes.push(base);
            }
            if !d.ignore_sticky_window {
                scopes.extend(groups.members_with(d.scope));
            }
            Some(scopes)
        }
        PositionCue::SetAlignment { scope, .. }
        | PositionCue::BalloonMoveLock { scope, .. }
        | PositionCue::SetBalloonOffset { scope, .. }
        | PositionCue::SetBalloonAlign { scope, .. }
        | PositionCue::MoveCancel { scope, .. } => Some(vec![*scope]),
        PositionCue::SetScaling { directive: d, .. } => Some(vec![d.scope]),
        PositionCue::SetAlpha { directive: d, .. } => Some(vec![d.scope]),
        PositionCue::SetSticky { tokens } => Some(sticky_members(tokens)),
        PositionCue::ResetSticky => Some(
            groups
                .ledger_groups()
                .filter(|g| g.source == StickySource::Script)
                .flat_map(|g| g.members.iter().copied())
                .chain(held.iter().flat_map(|h| match &h.cue {
                    PositionCue::SetSticky { tokens } => sticky_members(tokens),
                    _ => Vec::new(),
                }))
                .collect(),
        ),
        // バルーン位置初期化は窓ごとに自分のキャラ窓の今の位置から置き直し、後の移動はバルーンを連れ
        // 動かすので、移動とは入れ替えても同じ。順を保つのは預かったバルーン側の指令とだけ。
        PositionCue::ResetBalloonPos => Some(
            held.iter()
                .filter_map(|h| match h.cue {
                    PositionCue::BalloonMoveLock { scope, .. }
                    | PositionCue::SetAlignment { scope, .. }
                    | PositionCue::SetBalloonOffset { scope, .. }
                    | PositionCue::SetBalloonAlign { scope, .. } => Some(scope),
                    _ => None,
                })
                .collect(),
        ),
        // 並べ直しは全部の窓を動かす。
        PositionCue::ResetWindowPos { .. } => None,
        PositionCue::InFlow(..) | PositionCue::ParallelEnded(_) => Some(Vec::new()),
    }
}

/// スコープの表示の決まり（窓のあるスコープだけを判定する）。
pub(super) enum Settle {
    Shown,
    NeverShown(NeverShown),
    Pending,
}

/// `talk_ended` は、指令を運んだトークが終わったか（終わる前は面の指令の来ていない窓にも面が来うる）。
pub(super) fn settle<S: ShownRatioSource + ?Sized>(
    scope: u32,
    shown: &S,
    talk_ended: bool,
) -> Settle {
    if shown.shown_ratio(scope).is_some() {
        return Settle::Shown;
    }
    match shown.never_shown(scope) {
        None => Settle::Pending,
        Some(NeverShown::NotRequested) if !talk_ended => Settle::Pending,
        Some(reason) => Settle::NeverShown(reason),
    }
}

fn reason_word(reason: NeverShown) -> &'static str {
    match reason {
        NeverShown::Hidden => "hidden",
        NeverShown::Failed => "failed",
        NeverShown::NotRequested => "not_requested",
    }
}

fn window_scopes(windows: &GhostWindows) -> impl Iterator<Item = u32> + '_ {
    windows.scopes().map(|s| s as u32)
}

/// 窓があり、表示の決まっていないスコープ（昇順）。空なら並べ直しを当ててよい。
fn pending_scopes<S: ShownRatioSource + ?Sized>(
    windows: &GhostWindows,
    shown: &S,
    talk_ended: bool,
) -> Vec<u32> {
    window_scopes(windows)
        .filter(|&s| matches!(settle(s, shown, talk_ended), Settle::Pending))
        .collect()
}

/// 移動が表示を待つスコープ（対象・基準）の決まり。基準が他の席の窓なら、その席のスコープの決まり。
///
/// 窓の無いスコープは待っても表示されないので待たない（動かす窓が無ければ当てる側が `warn!` で残し、
/// 基準の窓が無ければ当てる側が `screen` へ倒す）。
fn move_waits<S: ShownRatioSource + ?Sized>(
    d: &MoveDirective,
    windows: &GhostWindows,
    shown: &S,
    talk_ended: bool,
    base_at: BaseResolver,
) -> Vec<(u32, Settle, Option<GhostSeatId>)> {
    let (own_base, other) = match base_at(&d.base) {
        BaseAt::Own(base) => (Some(base), None),
        BaseAt::Other {
            seat,
            scope,
            settle,
        } => (None, Some((scope, settle, Some(seat)))),
        BaseAt::Unwaited => (None, None),
    };
    std::iter::once(d.scope)
        .chain(own_base)
        .filter(|&s| windows.char_window(s as usize).is_some())
        .map(|s| (s, settle(s, shown, talk_ended), None))
        .chain(other)
        .collect()
}

/// 預かった指令が関わる窓（この巡の判定の中で積む）。
#[derive(Default)]
struct Blocked {
    all: bool,
    scopes: BTreeSet<u32>,
}

impl Blocked {
    fn is_empty(&self) -> bool {
        !self.all && self.scopes.is_empty()
    }

    fn overlaps(&self, touched: &Option<Vec<u32>>) -> bool {
        match touched {
            _ if self.all => true,
            None => !self.is_empty(),
            Some(ss) => ss.iter().any(|s| self.scopes.contains(s)),
        }
    }

    fn add(&mut self, touched: Option<Vec<u32>>) {
        match touched {
            None => self.all = true,
            Some(ss) => self.scopes.extend(ss),
        }
    }
}

/// 区切りを解く札を持つ移動の終わりの時刻（札の無い指令は `None`）。
fn barrier_end(cue: &PositionCue) -> Option<TimePoint> {
    match cue {
        PositionCue::Move {
            release: Some(_),
            motion,
            stamp,
            ..
        } => Some(stamp.fire_time + motion.duration),
        _ => None,
    }
}

/// `touched` の窓に関わる指令を塞ぐ預かり（ほかの預かりを介して塞ぐ物を含む）のうち、`stalled` の流れか、
/// 塞がれた指令と同じトーク `own` が運んだ物に印を付ける。新しく付けたら真。
fn mark_stalled_blockers(
    held: &mut VecDeque<HeldCue>,
    touched: &Option<Vec<u32>>,
    stalled: &HashSet<ParallelId>,
    own: Option<FlowId>,
    groups: &Groups,
    base_at: BaseResolver,
) -> bool {
    let mut chain = Blocked::default();
    chain.add(touched.clone());
    let mut marked = false;
    for i in (0..held.len()).rev() {
        let blocker = touched_scopes(&held[i].cue, groups, held, base_at);
        if !chain.overlaps(&blocker) {
            continue;
        }
        chain.add(blocker);
        let h = &mut held[i];
        let carrier = h.cue.carrier();
        let waiting = |flow: FlowId| {
            own == Some(flow) || flow.parallel().is_some_and(|id| stalled.contains(&id))
        };
        if !h.carrier_stalled && carrier.is_some_and(waiting) {
            h.carrier_stalled = true;
            marked = true;
        }
    }
    marked
}

/// 前の巡から預かっている指令（先）と、この巡に届いた指令（後）を順に判定し、今当てる指令を順のまま
/// 返す。当てない指令は `held` へ順のまま戻す（取りこぼさない）。
///
/// 預かる理由は 5 つ: 動かす窓・基準の窓・スコープ宛ての指令の対象が作成待ち（`pending`・窓ができた後は
/// 次の理由へ続く）／移動の対象か基準の窓の表示がまだ決まっていない（表示しないまま決まった窓への
/// 移動は預からずに位置だけ置く）／並べ直しのとき窓のある
/// どれかのスコープの表示がまだ決まっていない／並べ直しのとき SHIORI の既定位置の答えがまだ無い（`gate` が
/// 照会を望む）／それより前に預かった指令と同じ窓に関わる（追い越さない）。
/// 記録は届いた巡に 1 度だけ残す（預かり続ける巡ごとには出さない）。塞がれて届いた並べ直しは、自分が
/// 表示を待ち始めた巡に 1 度残す。
///
/// 届いた指令には `arrived_talk_ends`（前に線を取り出したときの番号）を添え、`talk_ends`（今の番号）が
/// それより進んだ指令だけ、運んだトークが終わったと読む。今の番号を添えると、トークの終わりと同じ巡に
/// 届いた指令が次のトークの終わりまで待つ。区切りを解く札を持つ指令は、フレームの時刻 `now` が合図の
/// 終わりの時刻に着いたら終わったと読む。
///
/// パラレルの流れが運んだ指令は、番号でなく、その流れの終わりの知らせ（`ParallelEnded`）で終わったと読む。
/// 届いた知らせは判定の前に `ended_flows` へ移し、預かっている指令が指さない流れは巡の終わりに捨てる。
/// ただし、終わりの時刻に着いた札つきの移動を塞ぐ預かりは、運んだ流れも区切りで待っているなら終わったと
/// 読む。その流れは区切りが解けるまで面の指令を出せず、流れには利用者の中断も置き換えも無いので、終わりを
/// 待つと互いに待ち続ける。主のトークの札つきの移動を塞ぐ、同じトークの預かりも同じに読む（主のトークの預かりが
/// 流れの移動を塞ぐときは、主のトークの終わりを待つ）。
///
/// 並べ直し（`\![execute,resetwindowpos]`）は、それより前に預かった移動を当てずに捨てる。並べ直しは
/// 全部の窓を既定の位置へ置くので、順のまま当てても移動の結果は残らない（結果は順のまま当てたのと同じ）。
/// 捨てないと、最初の面を表示しない窓への移動が並べ直しを預からせ、それに続く全部の指令が預かられ
/// 続ける（表示されない窓が 1 つで列全体が詰まる）。
#[allow(clippy::too_many_arguments)] // 判定の入力（列・届いた指令・2 つの番号・窓・表示・帳簿・基準）をそのまま受ける口
pub(super) fn release_ready<S: ShownRatioSource + ?Sized>(
    held: &mut VecDeque<HeldCue>,
    mut arrived: Vec<PositionCue>,
    ended_flows: &mut HashSet<ParallelId>,
    arrived_talk_ends: u64,
    talk_ends: u64,
    now: Option<TimePoint>,
    windows: &GhostWindows,
    pending: &BTreeSet<u32>,
    shown: &S,
    ledger: Option<&StickyGroupLedger>,
    base_at: BaseResolver,
    gate: &mut ResetGate,
) -> Vec<PositionCue> {
    arrived.retain(|cue| match cue {
        PositionCue::ParallelEnded(id) => {
            ended_flows.insert(*id);
            false
        }
        _ => true,
    });
    let mut queue: VecDeque<(HeldCue, bool)> = std::mem::take(held)
        .into_iter()
        .map(|mut h| {
            h.carrier_stalled = false;
            (h, false)
        })
        .chain(arrived.into_iter().map(|cue| {
            let (flow, cue) = match cue {
                PositionCue::InFlow(id, cue) => (Some(id), *cue),
                cue => (None, cue),
            };
            let h = HeldCue {
                cue,
                flow,
                talk_ends: arrived_talk_ends,
                held_logged: false,
                query_wait_logged: false,
                carrier_stalled: false,
                flow_done: false,
            };
            (h, true)
        }))
        .collect();
    let stalled: HashSet<ParallelId> = queue
        .iter()
        .filter(|(h, _)| barrier_end(&h.cue).is_some_and(|end| now.is_some_and(|now| now >= end)))
        .filter_map(|(h, _)| h.cue.carrier().and_then(FlowId::parallel))
        .collect();
    let mut groups = Groups {
        ledger,
        added: Vec::new(),
    };
    let mut blocked = Blocked::default();
    let mut ready = Vec::new();
    while let Some((mut h, just_arrived)) = queue.pop_front() {
        // 区切りで待つトークは終わらないので、区切りを解く札を持つ指令は合図の終わりの時刻をトークの終わりと読む。
        let barrier = barrier_end(&h.cue);
        let talk_ended = match barrier {
            Some(end) => {
                let ended = now.is_some_and(|now| now >= end);
                if !ended {
                    TickWaker::new().wake_at(end);
                }
                ended
            }
            None => match h.cue.carrier().and_then(FlowId::parallel) {
                Some(id) => h.flow_done || h.carrier_stalled || ended_flows.contains(&id),
                None => h.carrier_stalled || talk_ends > h.talk_ends,
            },
        };
        if matches!(h.cue, PositionCue::ResetWindowPos { .. })
            && held
                .iter()
                .any(|c| matches!(c.cue, PositionCue::Move { .. }))
        {
            // 預かった移動を捨て、残りの預かり（移動でない指令）を並べ直しの前へ戻して判定し直す。
            // 残りは移動に関わって預かっていただけなので、移動が無くなればこの巡で当たる。
            // 並べ直しが材料の不在で読み飛ばした窓でも、捨てた移動は後で表示しても当てない
            // （`reset_window_pos_skipped` と `move_hold_superseded` の 2 行が残る）。
            let rest: Vec<HeldCue> = std::mem::take(held)
                .into_iter()
                .filter_map(|c| {
                    let PositionCue::Move { directive: d, .. } = &c.cue else {
                        return Some(c);
                    };
                    info!(
                        event = "move_hold_superseded",
                        scope = d.scope,
                        "預かった \\![move] は後の並べ直しで上書きされるので当てずに捨てる"
                    );
                    c.cue.discard_release("superseded");
                    None
                })
                .collect();
            queue.push_front((h, just_arrived));
            for earlier in rest.into_iter().rev() {
                queue.push_front((earlier, false));
            }
            blocked = Blocked::default();
            continue;
        }
        let touched = touched_scopes(&h.cue, &groups, held, base_at);
        if barrier.is_some()
            && talk_ended
            && blocked.overlaps(&touched)
            && mark_stalled_blockers(held, &touched, &stalled, h.cue.carrier(), &groups, base_at)
        {
            queue.push_front((h, just_arrived));
            for earlier in std::mem::take(held).into_iter().rev() {
                queue.push_front((earlier, false));
            }
            blocked = Blocked::default();
            continue;
        }
        let waits = match &h.cue {
            PositionCue::Move { directive: d, .. } => {
                move_waits(d, windows, shown, talk_ended, base_at)
            }
            _ => Vec::new(),
        };
        let unshown = match &h.cue {
            PositionCue::Move { directive: d, .. } => waits
                .iter()
                .find(|(_, w, _)| matches!(w, Settle::Pending))
                .map(|&(w, _, seat)| (d.scope, w, seat)),
            _ => None,
        };
        let reset_waiting = match &h.cue {
            PositionCue::ResetWindowPos { .. } => pending_scopes(windows, shown, talk_ended),
            _ => Vec::new(),
        };
        if blocked.overlaps(&touched) {
            if just_arrived {
                debug!(
                    event = "move_hold_behind",
                    cue = %behind_record(&h.cue),
                    "先に預かった指令と同じ窓に関わるので追い越さずに預かる"
                );
            }
        } else if let Some(waiting) = pending_target(&h.cue, pending, base_at) {
            if just_arrived {
                info!(
                    event = "move_hold_scope_pending",
                    cue = ?h.cue,
                    waiting,
                    "作成待ちのスコープに関わる位置の指令を、窓ができるまで預かる"
                );
            }
        } else if let Some((scope, waiting, waiting_seat)) = unshown {
            // ほかの席の窓の表示は、その席が席の繰り返しで後ろに回るとこの巡の後で届き、旗が来ない。
            if waiting_seat.is_some() {
                TickWaker::new().wake();
            }
            if just_arrived {
                // 拡大率が取れない（表示の前）ので預かったことを、測りの語で残す。
                info!(
                    event = "move_ratio_unset",
                    scope,
                    waiting,
                    waiting_seat = ?waiting_seat,
                    "表示の前なので \\![move] を預かる（対象と基準の窓が最初の面を表示した巡で当てる）"
                );
            }
        } else if !reset_waiting.is_empty() {
            if !h.held_logged {
                h.held_logged = true;
                info!(
                    event = "reset_window_pos_held",
                    waiting = ?reset_waiting,
                    "表示の決まっていない窓があるので並べ直しを預かる（窓のある全部のスコープの表示が決まった巡で当てる）"
                );
            }
        } else if matches!(h.cue, PositionCue::ResetWindowPos { .. }) && !gate.ready() {
            if !h.query_wait_logged {
                h.query_wait_logged = true;
                debug!(
                    event = "reset_window_pos_query_wait",
                    "SHIORI の既定位置の答えが来るまで並べ直しを預かる"
                );
            }
        } else {
            if matches!(h.cue, PositionCue::ResetWindowPos { .. }) {
                for scope in window_scopes(windows) {
                    if let Settle::NeverShown(reason) = settle(scope, shown, talk_ended) {
                        info!(
                            event = "reset_window_pos_unshown",
                            scope,
                            reason = reason_word(reason),
                            "最初の面を表示しないまま決まった窓は待たずに並べ直す（今の大きさで入れる）"
                        );
                    }
                }
            }
            if let PositionCue::Move { directive: d, .. } = &h.cue
                && let Some(&(waiting, Settle::NeverShown(reason), waiting_seat)) = waits
                    .iter()
                    .find(|(_, w, _)| matches!(w, Settle::NeverShown(_)))
            {
                info!(
                    event = "move_hold_unshown",
                    scope = d.scope,
                    waiting,
                    waiting_seat = ?waiting_seat,
                    reason = reason_word(reason),
                    handling = "placed",
                    "最初の面を表示しないまま決まった窓への \\![move] は預からずに位置だけ置く（今の大きさで当てる）"
                );
            }
            if let PositionCue::SetSticky { tokens } = &h.cue {
                groups
                    .added
                    .push(sticky_members(tokens).into_iter().collect());
            }
            ready.push(h.cue);
            continue;
        }
        blocked.add(touched);
        held.push_back(h);
    }
    *ended_flows = held
        .iter()
        .filter_map(HeldCue::parallel_flow)
        .filter(|id| ended_flows.contains(id))
        .collect();
    ready
}

/// `move_hold_behind` に出す指令の綴り。主のトークの並べ直しは流れの欄を出さず、記録の綴りを保つ。
fn behind_record(cue: &PositionCue) -> String {
    match cue {
        PositionCue::ResetWindowPos {
            flow: None | Some(FlowId::Main(_)),
        } => "ResetWindowPos".to_owned(),
        _ => format!("{cue:?}"),
    }
}

#[cfg(test)]
#[path = "move_hold_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "move_hold_parallel_tests.rs"]
mod parallel_tests;
