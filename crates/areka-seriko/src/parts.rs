//! parts: 部品の時計。
//!
//! 部品＝element定義で置かれた子と、pattern定義が指して今の絵に出ているサーフェス。部品の
//! animation は、そのサーフェスを一番上に表示したときと同じ列（[`AnimationTable::animations`]）を
//! 同じ規則（境界の抽選・[`frame_at`] の進行・`-1` の停止・末尾の保持）で動かす。
//!
//! 時計の入れ物の鍵は (スコープ, 面の種類)、中の鍵は ([`PartKey`], animation の番号)。element定義の子も
//! pattern定義の先も同じ鍵を使うので、同じ番号は 1 つの時計で揃って動く。評価する部品は見える部品と、
//! 一番上と見える部品に置かれた動く絵の子（[`areka_emo_compose::NestTable::visible_films`]）と、見えている
//! 着せ替えの中の取り込んだ絵の子（[`areka_emo_compose::NestTable::visible_imports`]）。見えない部品には触らない（抽選・進行・欄への書き込みのどれもしない）。`Playing` は開始の時刻を
//! 持ち続けるので、見えなかった間も進んでいた扱いになり、戻った刻みに経過から今のコマが決まる。
//!
//! `always`（手書き・動く絵の子・取り込んだ絵の子）は抽選せず乱数も引かない。時計が無ければ評価の時刻で
//! 生まれ、[`always_at`] の答えを欄へ書く（経過 0 と同じなら載せない）。回数つき（`laps` が在る）の時計と
//! 取り込んだ絵の子の時計は、評価のとき見えていなければ捨てる（次に見えたら頭から）。面が隠れたときは
//! [`PartClocks::drop_hidden`] で入れ物 1 つのそれらを全部捨てる。ほかの終わりなしの時計は捨てない。
//!
//! 着せ替えが要る組み合わせ（`bind+always` など）は、着せ替えが有効な間だけこの規則で動く: 有効でなければ始めず、
//! 乱数を引かず、評価のたびに時計を捨てる（[`gate`]）。3 語の起点は、見えた時刻と有効になった時刻の遅い方。
//!
//! `runonce`・`periodic`・`talk` も抽選せず乱数も引かない。評価は 2 段: 新しく見えた部品はその 1 段目の
//! 直後に 2 段目が引き金の状態（[`Armed`]）を構えて判定し、構えてあった（前の評価の終わりに見えていた）
//! 部品は 1 段目が、働きのコマと開始の時刻の順に揃えて判定する（[`fire_part_triggers`]・遅れた
//! 刻みでも止めや周を落とさない・一番上と同じ形）。部品の評価を終えた欄から子への辺をたどるので、
//! 鳴った再生のコマが見せた部品も同じ刻みのうちに出る。見えなくなった部品の 3 語の時計と引き金の状態は捨てる
//! （再び見せたコマが始まった時刻が新しい起点で、途中のコマから始まらない）。窓が閉じたら 3 語の時計は残して
//! 引き金の状態を隠す。表に 3 語が無ければ 2 段目は呼ばず、引き金の状態は生まれない。部品は文字の
//! 数えを持たない: `talk` は、刻みが渡す面の文字の窓を一番上と同じ判定に掛けて鳴る（後から見えた
//! 部品も数え直さない）。
//!
//! 抽選の時計を動かすのは刻み（[`PartClocks::advance`]・以下 `advance`）だけ（働きのコマが始めた・
//! 止めた時計を除く）。面の切り替え・着せ替えの変化の直後は [`PartClocks::refresh`] が抽選せずに
//! 今のコマを求める。`refresh` が書き換えるのは `always` の時計（出来事の時刻で生まれる・回数つきの
//! 見えなくなったものを捨てる）と、3 語の時計（出来事の時刻までの 3 語を刻みと同じに判定する・
//! 見えなくなった部品のものを捨てる）だけ（働きのコマが始めた・止めた時計を除く）。
//! 時計は [`PartClocks::clear`]（その面の種類の表の差し替え）で捨てる。抽選の発火・停止・
//! 末尾での保持の記録は `advance` だけが出す。`always` の時計の誕生と破棄は、生まれた・捨てたところで出す。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::num::NonZeroU32;

use areka_emo_compose::{BindSet, FilmId, PartKey, PatternState};
use areka_sakura::ActorKey;
use dola::TimePoint;

use crate::calls::CallOutcome;
use crate::looper::{log_play_end, put_frame};
use crate::origin::{CellClock, CellHistory, CellView, Replaced};
use crate::pace::Pace;
use crate::state::Slot;
use crate::stop_log::StopCause;
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger, SlotGates};
use crate::timeline::{
    AlwaysView, FrameStatus, LoopRng, always_visible, current_frame_index, elapsed_since, frame_at,
    should_fire, stop_frame, visible_frame,
};
use crate::trigger::{Armed, TalkWindow};

#[path = "parts_trigger.rs"]
mod part_trigger;
use part_trigger::{fire_part_triggers, judge_part};

#[path = "parts_refresh.rs"]
mod part_refresh;

#[path = "parts_calls.rs"]
mod part_calls;
use part_calls::{Draws, advance_anchors, always_start, place, run_part_calls};

#[path = "parts_walk.rs"]
mod part_walk;
pub(crate) use part_walk::TopOrigin;
use part_walk::{OriginInputs, WalkScratch, rebuild, unwrite};

#[path = "parts_drop.rs"]
mod part_drop;
use part_drop::{
    Gate, Transient, close, drop_transient_where, drop_undressed, drop_unseen_transient, gate,
    kept, log_replaced,
};

/// animation 1 本の時計。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PartAnim {
    /// 再生中（開始の時刻）。今のコマは `frame_at(経過)` で求める。
    Playing {
        started_at: TimePoint,
        /// 働きのコマを当て終えた時刻（まだなら `None`）。
        acts_through: Option<TimePoint>,
        /// この再生の待ちの選び（範囲つきの `always` は周の錨も）。
        pace: Pace,
    },
    /// `-1` の無い末尾まで進んで、最後のコマを保っている（抽選の対象）。
    Residual { frame_index: usize },
}

/// 入れ物の中の時計の鍵（部品, animation の番号）。
type ClockKey = (PartKey, u32);

/// (スコープ, 面の種類) の入れ物 1 つ。
#[derive(Default)]
struct Container {
    /// (部品, animation の番号) → 時計。
    clocks: BTreeMap<ClockKey, PartAnim>,
    /// 見えている部品 → 引き金の状態。`runonce`・
    /// `periodic`・`talk` を持つ部品が見えている間だけ在る（部品は文字の数えを持たない）。
    armed: BTreeMap<PartKey, Armed>,
    /// 呼び出しで止めた `always`（面を出すまで始め直さない）。
    stopped: BTreeSet<ClockKey>,
    /// 前の評価の時刻（刻みと、面に入った作り直しでだけ進む・後から見えた部品の起点の下限）。
    evaluated_at: Option<TimePoint>,
}

/// スコープ → 面の種類の 2 段で持つのは、刻みごとにスコープの名前を写さずに引くため。
type Containers = HashMap<ActorKey, HashMap<Slot, Container>>;

/// 部品の欄 `key` の時計 `prior` を時刻 `at` で終えた・置き換えた・外した控えを足す（`always` は
/// その animation が `always` か）。
fn push_part(
    history: &mut CellHistory,
    (part, animation): ClockKey,
    always: bool,
    prior: Option<PartAnim>,
    at: TimePoint,
) {
    history.push(Replaced {
        level: Some(part),
        animation,
        prior: prior.map(|clock| cell_clock(clock, always)),
        prior_view: CellView::Rest,
        at,
    });
}

/// 部品の時計を起点の材料の時計へ写す（`always` はその animation が `always` か）。
fn cell_clock(clock: PartAnim, always: bool) -> CellClock {
    match clock {
        PartAnim::Residual { frame_index } => CellClock::Holding { frame_index },
        PartAnim::Playing {
            started_at, pace, ..
        } if always => CellClock::Always { started_at, pace },
        PartAnim::Playing {
            started_at, pace, ..
        } => CellClock::Play { started_at, pace },
    }
}

/// 記録の欄 `part` に部品を書く形（作者のサーフェスは番号だけ・動く絵の子は `film:番号`・取り込んだ
/// 絵の子は `import:面/animation/位置`）。
pub(crate) struct Label(pub(crate) PartKey);

impl std::fmt::Display for Label {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            PartKey::Surface(id) => write!(f, "{id}"),
            PartKey::Film(FilmId(id)) => write!(f, "film:{id}"),
            PartKey::Import(key) => write!(
                f,
                "import:{}/{}/{}",
                key.surface, key.animation, key.position
            ),
        }
    }
}

/// (スコープ, 面の種類) × (部品, animation の番号) ごとの時計（持ち主は `LoopRuntime`）。
#[derive(Default)]
pub(crate) struct PartClocks {
    /// スコープ → 面の種類 → (部品, animation の番号) → 時計。
    clocks: Containers,
    /// `-1` 以外の負の番号の `warn!` を (スコープ, 面の種類, 部品, animation の番号) ごとに初回だけ
    /// 出した記録。
    warned_negative: HashSet<(ActorKey, Slot, ClockKey)>,
    /// 部品の走査の作業用の列（使い回す）。
    walk: WalkScratch,
    /// 部品 1 つの animation を番号の昇順に回すための添字の列（使い回す）。
    order: Vec<usize>,
    /// この評価で引き金が鳴らした 3 語の時計の鍵（評価の頭で空ける）。
    fired: BTreeSet<ClockKey>,
}

/// 時計 1 本を `now` で見た答え（`advance` と `refresh` で共有）。
enum Look {
    /// 時計が無いか、先頭の待ちの前（コマ無し）。
    Nothing,
    /// このコマを出す（再生中か、保っているコマ）。
    Frame(usize),
    /// `-1` の無い末尾に着いた（このコマを出す。`advance` は `Residual` へ移す）。
    Finished(usize),
    /// 負の番号のコマに着いた（`advance` は時計を消す）。
    Stopped { surface_id: i64 },
}

fn look(anim: &LoopAnimation, clock: Option<PartAnim>, now: TimePoint) -> Look {
    match clock {
        None => Look::Nothing,
        Some(PartAnim::Residual { frame_index }) => Look::Frame(frame_index),
        Some(PartAnim::Playing {
            started_at, pace, ..
        }) => {
            let elapsed = elapsed_since(now, started_at);
            match frame_at(&anim.frames, &pace, elapsed) {
                FrameStatus::Pending => Look::Nothing,
                FrameStatus::Active(i) => Look::Frame(i),
                FrameStatus::FinishedResidual(i) => Look::Finished(i),
                FrameStatus::Stopped => Look::Stopped {
                    surface_id: current_frame_index(&anim.frames, &pace, 0, elapsed)
                        .and_then(|i| stop_frame(&anim.frames, i))
                        .map_or(-1, |i| anim.frames[i].surface_id),
                },
            }
        }
    }
}

/// `always`（`started_at` に始まり選びが `pace`）の時刻 `at` の答えを欄へ書く: 経過 0 のコマと同じなら
/// 載せない／コマならコマ（絵を指すなら子の欄）／何も出さないなら、経過 0 のコマが在るときだけ「消えている」。
fn write_always(
    pattern: &mut PatternState,
    part: PartKey,
    anim: &LoopAnimation,
    laps: Option<NonZeroU32>,
    (pace, started_at): (Pace, TimePoint),
    at: TimePoint,
) {
    // 働きのコマは前の描くコマを残す。`None` は欄に置かない。
    let rest = anim.always_rest(laps);
    match always_visible(&anim.frames, &pace, laps, pace.locate(anim, started_at, at)) {
        now if now == rest => {}
        None => {}
        Some(AlwaysView::Frame(i)) => write(pattern, part, anim, i),
        Some(AlwaysView::Nothing) => {
            // 子のコマは全部が絵を指すので「何も出さない」は来ない（子の欄は「消えている」を持てない）。
            if let PartKey::Surface(id) = part {
                pattern.set_part_blank(id, anim.id);
            }
        }
    }
}

/// `anims` を animation の番号の昇順に回す添字を `order` に入れる。
fn sort_by_id(anims: &[LoopAnimation], order: &mut Vec<usize>) {
    order.clear();
    order.extend(0..anims.len());
    order.sort_unstable_by_key(|&i| anims[i].id);
}

/// [`rebuild`] が部品 1 つに頼む評価の段。
#[derive(Clone, Copy)]
enum Phase {
    /// 1 段目: 抽選・`always`・構えてあった部品の引き金・在る時計の進行（見える扱いになった部品と
    /// 動く絵の子に 1 回ずつ）。
    Evaluate,
    /// 2 段目: 見えると決まった部品を起点 `origin`（部品を見せたコマが始まった時刻）で構え、
    /// `runonce`・`periodic`・`talk` を評価の時刻まで判定する（新しく見えた部品だけ・その部品の 1 段目の直後）。
    Trigger { origin: TimePoint },
}

/// 時計 1 本を `now` まで進めて欄へ書く（刻みの進行。抽選の animation も 3 語も同じ）: 再生中なら
/// 経過から今のコマ・`-1` の無い末尾に着いたら最後のコマを保つ時計へ移す・負の番号のコマに着いたら
/// 時計を消す。コマを書いたら真（時計が無い・先頭の待ちの前・止まったは偽）。終えた時計は `history` に足す。
#[allow(clippy::too_many_arguments)]
fn progress(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    warned_negative: &mut HashSet<(ActorKey, Slot, ClockKey)>,
    pattern: &mut PatternState,
    scope: &ActorKey,
    slot: Slot,
    part: PartKey,
    anim: &LoopAnimation,
    now: TimePoint,
    history: &mut CellHistory,
) -> bool {
    let key = (part, anim.id);
    let label = Label(part);
    // `talk` の再生は文字の到着ごとに起きうるので、終わりの記録は `debug!`（ほかは `info!`・文言は
    // 同じ）。
    let is_talk = matches!(anim.trigger, LoopTrigger::Talk { .. });
    // 開始からの経過で今のコマを決める（見えなかった間も進んでいた扱い）。
    let clock = clocks.get(&key).copied();
    match look(anim, clock, now) {
        Look::Nothing => false,
        Look::Frame(i) => {
            write(pattern, part, anim, i);
            true
        }
        Look::Finished(i) => {
            clocks.insert(key, PartAnim::Residual { frame_index: i });
            push_part(history, key, false, clock, now);
            log_play_end!(
                is_talk,
                scope = scope.as_str(),
                part = %label,
                animation_id = anim.id,
                "seriko: part 末尾残留（最終コマ保持・再抽選対象へ・要件 5.1）"
            );
            write(pattern, part, anim, i);
            true
        }
        Look::Stopped { surface_id } => {
            // `-1` は正典駆動、それ以外の負値は初回だけ warn!（自アニメ停止扱い・他アニメ停止は非駆動）。
            if surface_id != -1 && warned_negative.insert((scope.clone(), slot, key)) {
                tracing::warn!(
                    scope = scope.as_str(),
                    part = %label,
                    animation_id = anim.id,
                    surface_id,
                    "seriko: part `-1` 以外の負 surface（自アニメ停止扱い・他アニメ停止 `-2` は非駆動）"
                );
            }
            clocks.remove(&key);
            push_part(history, key, false, clock, now);
            log_play_end!(
                is_talk,
                scope = scope.as_str(),
                part = %label,
                animation_id = anim.id,
                "seriko: part 停止（負 surface でベース復帰・要件 5.1）"
            );
            false
        }
    }
}

/// コマ `i` を部品 `part` の欄へ書く（動く絵の子と取り込んだ絵の子は子の欄へ）。働きのコマなら `i` 以下で
/// 最後の描くコマを書き、無ければ欄を外す。
fn write(pattern: &mut PatternState, part: PartKey, anim: &LoopAnimation, i: usize) {
    let Some(f) = visible_frame(&anim.frames, i).and_then(|d| anim.frames.get(d)) else {
        unwrite(pattern, part, anim.id);
        return;
    };
    match part {
        PartKey::Surface(id) => put_frame(pattern, Some(id), anim.id, f),
        PartKey::Film(film) => {
            if let Some(picture) = f.picture {
                pattern.set_film(film, picture);
            }
        }
        PartKey::Import(key) => {
            if let Some(picture) = f.picture {
                pattern.set_import_child(key, picture);
            }
        }
    }
}

impl PartClocks {
    /// 刻み 1 回。`scope` の `slot` の面の見える部品を抽選（境界を跨いだ刻みだけ）・進行させ、
    /// `pattern` の部品の欄を今の絵の分で作り直す。`open` が偽（バルーンの窓が閉じている）なら
    /// 時計を作らず（抽選もしない）、今ある抽選の再生・3 語の再生・終わりなしの `always` は進み、回数つきの
    /// 時計は捨て、引き金の状態は隠す。
    ///
    /// `talk` はこの面の文字の窓（一番上の配線が刻み 1 回につき 1 つ作る。表に `talk` が無い面・
    /// 窓が閉じている面では `None`）。見えると決まった部品の `talk` は、この窓を一番上と同じ判定に
    /// 掛けて鳴る＝部品は文字の数えを持たず、面の数えを借りる（後から見えた部品も数え直さない・
    /// 見えなかった間に越えた区切りは後から鳴らない）。数えを進めるのは呼び手（全部の面が窓を読み終えた刻みの最後）。
    ///
    /// 時計を終えた・置き換えた・外した所は `history` に足し、終わりに入れ物の前の評価の時刻を `now` へ進める。
    /// 新しく見えた部品の 3 語は、入れ物の前の評価の時刻（無ければ `now`）を下限に、一番上の欄の時計・
    /// 着せ替えが有効になった時刻 `top` と控えから求めた起点で構える。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn advance(
        &mut self,
        scope: &ActorKey,
        slot: Slot,
        surface_id: u32,
        gates: &SlotGates<'_>,
        table: &AnimationTable,
        now: TimePoint,
        crossed: bool,
        open: bool,
        talk: Option<&TalkWindow<'_>>,
        rng: &mut LoopRng,
        (pick, wait): (&mut LoopRng, &mut LoopRng),
        top: &TopOrigin<'_>,
        history: &mut CellHistory,
        pattern: &mut PatternState,
    ) -> CallOutcome {
        let PartClocks {
            clocks,
            warned_negative,
            walk,
            order,
            fired,
        } = self;
        fired.clear();
        let binds = gates.binds;
        let mut draws = Draws { pick, wait };
        // 名前を写すのは初めて見たスコープのときだけ（毎刻みの写しを避ける・型の doc を見よ）。
        let clocks = match clocks.get_mut(scope) {
            Some(clocks) => clocks,
            None => clocks.entry(scope.clone()).or_default(),
        };
        let container = clocks.entry(slot).or_default();
        if !open {
            close(container, table, scope, slot, Some((&mut *history, now)));
        }
        let inputs = OriginInputs {
            floor: container.evaluated_at.unwrap_or(now),
            now,
            top,
        };
        let Container {
            clocks,
            armed,
            stopped,
            ..
        } = &mut *container;
        // 見える部品の働きのコマの結果（時刻が後の move が勝つ・一番上と合わせるのは呼び手）。
        let mut shift = CallOutcome::default();

        // 部品 1 つの評価（animation の番号の昇順）。引き金 → 働きのコマ →
        // 始まり（抽選・`always`）→ その頭の働きのコマ → コマを置く、の順（時刻の順）。
        let step = |phase: Phase,
                    part: PartKey,
                    pattern: &mut PatternState,
                    clocks: &mut BTreeMap<ClockKey, PartAnim>,
                    history: &mut CellHistory| {
            let anims = table.part_animations(part);
            if let Phase::Trigger { origin } = phase {
                // 構えてあった部品は 1 段目が時刻の順に判定済み。ここは新しく見えた部品だけを構える。
                if armed.contains_key(&part) {
                    return;
                }
                let who = (scope, slot, part);
                let Some((heads, outcome)) = judge_part(
                    armed,
                    clocks,
                    stopped,
                    warned_negative,
                    pattern,
                    anims,
                    who,
                    (origin, now, open),
                    talk,
                    (top, gates),
                    &mut draws,
                    history,
                    fired,
                ) else {
                    return;
                };
                shift = shift.then(outcome);
                // 着せ替えが無効の間に呼ばれた再生は絵に出さない（次の評価が時計を捨てる）。
                for anim in heads.into_iter().filter(|a| a.may_continue(gates)) {
                    // 始まった再生を、開始の時刻からこの刻みまでの経過の分だけ進める。1 段目が書いた
                    // 前の再生のコマは外す＝鳴り直した後は新しい再生の経過だけで決まる。
                    unwrite(pattern, part, anim.id);
                    place(
                        clocks,
                        warned_negative,
                        pattern,
                        scope,
                        slot,
                        part,
                        anim,
                        now,
                        history,
                    );
                }
                return;
            }
            sort_by_id(anims, order);
            // 着せ替えの種類で有効でないものは抽選せず、時計を消す。
            let logged = |a: &LoopAnimation| a.stopped_by_script(gates, &[]);
            drop_undressed(clocks, anims, (scope, part), (now, &logged), history, |a| {
                !kept(a, gates)
            });
            advance_anchors(clocks, part, anims, now);
            // 構えてあった部品の 3 語は、ここで開始の時刻の順に働きのコマと揃えて判定する（呼び出しが
            // 止めた・始めた再生を見て決める・一番上と同じ順）。
            if let Some(state) = armed.get_mut(&part) {
                state.follow(open, now, None);
                let (_, early, _) = fire_part_triggers(
                    state,
                    clocks,
                    stopped,
                    warned_negative,
                    pattern,
                    anims,
                    (scope, slot, part),
                    now,
                    talk,
                    (top, gates),
                    &mut draws,
                    history,
                    fired,
                );
                shift = shift.then(early);
            }
            // 抽選と `always` の前に働きのコマを今の時刻まで当てる（今の時刻に始まる再生に、それより前の
            // 呼び出しを当てない。抽選は呼び出しが始めた・止めた再生を見て引く・一番上と同じ順）。
            let (outcome, _) = run_part_calls(
                clocks, stopped, pattern, scope, slot, part, anims, now, &mut draws, history,
            );
            shift = shift.then(outcome);
            for &i in order.iter() {
                let anim = &anims[i];
                let key = (part, anim.id);
                let label = Label(part);
                let k = match gate(anim, gates) {
                    Gate::Lottery(k) => k,
                    Gate::Off => continue,
                    // `always`: 乱数を引かず、時計が無ければこの時刻で作る。
                    // 窓が閉じている間と、呼び出しで止めた間は作らない（無ければ経過 0）。
                    Gate::Always { laps } => {
                        if !stopped.contains(&key) {
                            always_start(
                                clocks,
                                (part, anim),
                                open.then_some(now),
                                draws.wait,
                                scope,
                                slot,
                                laps.is_some(),
                            );
                        }
                        continue;
                    }
                    // 3 語と呼ばれるだけ: 抽選せず乱数も引かない（始めるかは下の判定か 2 段目）。
                    Gate::Trigger => continue,
                };
                // まだ構えていない部品の先の 1 回は 2 段目が鳴らすので、この評価では抽選しない。
                if anim.once_first && !armed.contains_key(&part) {
                    continue;
                }
                // 境界を跨いだ刻みで再生中でなければ抽選（保っているコマは当たれば捨てる）。
                // 窓が閉じている間は時計を作らないので抽選もしない。見えない間に終わっていた再生は
                // 再生中と見なさない（見え直した刻みで抽選に戻る）。
                let clock = clocks.get(&key).copied();
                let playing = matches!(clock, Some(PartAnim::Playing { .. }))
                    && matches!(look(anim, clock, now), Look::Nothing | Look::Frame(_));
                if crossed && open && !playing && should_fire(k, rng) {
                    push_part(history, key, false, clock, now);
                    clocks.insert(
                        key,
                        PartAnim::Playing {
                            started_at: now,
                            acts_through: None,
                            pace: Pace::start(anim, now, draws.wait),
                        },
                    );
                    tracing::info!(
                        scope = scope.as_str(),
                        part = %label,
                        animation_id = anim.id,
                        k,
                        "seriko: part 抽選発火（再生開始・先頭コマから・要件 5.1）"
                    );
                }
            }
            // 抽選と `always` がこの刻みの時刻に始めた再生の頭の働きのコマを当てる。
            let (outcome, _) = run_part_calls(
                clocks, stopped, pattern, scope, slot, part, anims, now, &mut draws, history,
            );
            shift = shift.then(outcome);
            for &i in order.iter() {
                let anim = &anims[i];
                if kept(anim, gates) {
                    place(
                        clocks,
                        warned_negative,
                        pattern,
                        scope,
                        slot,
                        part,
                        anim,
                        now,
                        history,
                    );
                }
            }
        };

        rebuild(
            table, surface_id, binds, pattern, walk, inputs, clocks, history, step,
        );

        drop_unseen_transient(container, table, scope, slot, walk, fired);
        container.evaluated_at = Some(now);
        shift
    }

    /// 一番上の再生が無い刻みで部品の経路を通すか: `pattern` の絵に見える部品か見える子（動く絵・
    /// 取り込んだ絵）に、動く animation を持つものが在るか（作業用の列を使い回す）。
    ///
    /// 保持している部品の欄に載る番号は見える部品に含まれ（不変条件）、
    /// 欄のコマはその部品の animation のコマなので、「部品の欄が空でない」もこの判定に含まれる。
    pub(crate) fn moving_visible(
        &mut self,
        surface_id: u32,
        binds: &BindSet,
        table: &AnimationTable,
        pattern: &PatternState,
    ) -> bool {
        let nest = table.nest_table();
        let walk = &mut self.walk;
        nest.visible_parts(surface_id, binds, pattern, &mut walk.visible);
        if walk.visible.iter().any(|&p| {
            table
                .animations(p)
                .iter()
                .any(LoopAnimation::moves_by_itself)
        }) {
            return true;
        }
        nest.visible_films(surface_id, &walk.visible, &mut walk.films);
        if walk
            .films
            .iter()
            .any(|&f| !table.part_animations(PartKey::Film(f)).is_empty())
        {
            return true;
        }
        nest.visible_imports(surface_id, &walk.visible, binds, pattern, &mut walk.imports);
        walk.imports
            .iter()
            .any(|&k| !table.part_animations(PartKey::Import(k)).is_empty())
    }

    /// `scope` の `slot` の面の回数つきの時計を全部捨てる（終わりなしと 3 語は残す）。引き金の状態は
    /// 隠す（窓が閉じたのと同じ扱い＝開いた時刻が `periodic` の新しい起点・`runonce` の 1 回は使い済みの
    /// まま）。呼ぶのは窓の新しい出番。
    pub(crate) fn drop_finite(&mut self, scope: &ActorKey, slot: Slot, table: &AnimationTable) {
        if let Some(container) = self.clocks.get_mut(scope).and_then(|c| c.get_mut(&slot)) {
            close(container, table, scope, slot, None);
        }
    }

    /// 面が隠れた（`\s[-1]`・`\b[-1]`）: `scope` の `slot` の面の回数つきの時計・3 語の時計・取り込んだ絵の子の時計を全部捨て、
    /// 引き金の状態と前の評価の時刻も捨てる（面が戻ったら、見えた部品はその時刻から数え直し、`runonce` はもう 1 回
    /// 鳴る）。抽選の時計と終わりなしの時計は
    /// 残す。呼ぶのは面が隠れた後の `LoopRuntime::refresh`。
    pub(crate) fn drop_hidden(&mut self, scope: &ActorKey, slot: Slot, table: &AnimationTable) {
        if let Some(container) = self.clocks.get_mut(scope).and_then(|c| c.get_mut(&slot)) {
            drop_transient_where(
                &mut container.clocks,
                table,
                scope,
                slot,
                Transient::All(StopCause::Hidden),
                |_| true,
                None,
            );
            container.armed.clear();
            container.evaluated_at = None;
        }
    }

    /// 全スコープの `slot` の面の時計と、その面の負の番号の `warn!` の記録を捨てる（その面の種類の
    /// 表の差し替え）。再生中の時計は差し替える前の表 `table_of(スコープ)` で animation ごとに停止を
    /// 記録する。空になったスコープの入れ物も残さない。
    pub(crate) fn clear<'t>(
        &mut self,
        slot: Slot,
        table_of: impl Fn(&ActorKey) -> Option<&'t AnimationTable>,
    ) {
        self.clocks.retain(|scope, slots| {
            if let Some(container) = slots.remove(&slot)
                && let Some(table) = table_of(scope)
            {
                log_replaced(&container, table, scope, slot);
            }
            !slots.is_empty()
        });
        self.warned_negative.retain(|(_, s, _)| *s != slot);
    }

    /// `keep` に無いスコープの時計と負の番号の `warn!` の記録を捨てる。再生中の時計は `table_of(スコープ, 面の種類)`
    /// で animation ごとに「表の差し替えで捨てた」と記録する。
    pub(crate) fn retain_scopes<'t>(
        &mut self,
        keep: &BTreeSet<ActorKey>,
        table_of: impl Fn(&ActorKey, Slot) -> Option<&'t AnimationTable>,
    ) {
        self.clocks.retain(|scope, slots| {
            let kept = keep.contains(scope);
            if !kept {
                for (&slot, container) in slots.iter() {
                    if let Some(table) = table_of(scope, slot) {
                        log_replaced(container, table, scope, slot);
                    }
                }
            }
            kept
        });
        self.warned_negative
            .retain(|(scope, _, _)| keep.contains(scope));
    }

    /// `scope` の `slot` の面で引き金の状態を持つ部品（昇順・テストの観測用）。
    #[cfg(test)]
    pub(crate) fn armed_parts(&self, scope: &ActorKey, slot: Slot) -> Vec<PartKey> {
        self.clocks
            .get(scope)
            .and_then(|slots| slots.get(&slot))
            .map_or(Vec::new(), |c| c.armed.keys().copied().collect())
    }

    /// `scope` のシェルの面の (部品の番号, animation の番号) の時計を引く（テストの観測用）。
    #[cfg(test)]
    pub(crate) fn clock(&self, scope: &ActorKey, part: u32, animation_id: u32) -> Option<PartAnim> {
        self.clock_at(scope, Slot::Shell, PartKey::Surface(part), animation_id)
    }

    /// `scope` の `slot` の面の (部品, animation の番号) の時計を引く（テストの観測用）。
    #[cfg(test)]
    pub(crate) fn clock_at(
        &self,
        scope: &ActorKey,
        slot: Slot,
        part: PartKey,
        animation_id: u32,
    ) -> Option<PartAnim> {
        self.clocks
            .get(scope)?
            .get(&slot)?
            .clocks
            .get(&(part, animation_id))
            .copied()
    }

    /// `scope` の `slot` の面の入れ物の前の評価の時刻（テストの観測用）。
    #[cfg(test)]
    pub(crate) fn evaluated_at(&self, scope: &ActorKey, slot: Slot) -> Option<TimePoint> {
        self.clocks.get(scope)?.get(&slot)?.evaluated_at
    }

    /// 最後の部品の走査で辺の口（`edges_from`）を呼んだ回数（テストの観測用）。
    #[cfg(test)]
    pub(crate) fn walk_edge_calls(&self) -> usize {
        self.walk.edge_calls
    }

    /// どのスコープ・面の種類にも入れ物が無いか（入れ物は `advance`・`refresh` が作る・テストの観測用）。
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.clocks.is_empty()
    }
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "parts_always_tests.rs"]
mod always_tests;

#[cfg(test)]
#[path = "parts_film_tests.rs"]
pub(crate) mod film_tests;

#[cfg(test)]
#[path = "parts_trigger_tests.rs"]
mod trigger_tests;

#[cfg(test)]
#[path = "parts_calls_tests.rs"]
mod calls_tests;

#[cfg(test)]
#[path = "parts_refresh_tests.rs"]
mod refresh_tests;

#[cfg(test)]
#[path = "parts_trigger_talk_tests.rs"]
mod trigger_talk_tests;

#[cfg(test)]
#[path = "parts_bind_import_tests.rs"]
mod bind_import_tests;

#[cfg(test)]
#[path = "parts_bind_tests.rs"]
mod bind_tests;

#[cfg(test)]
#[path = "parts_close_tests.rs"]
mod close_tests;

#[cfg(test)]
#[path = "parts_walk_tests.rs"]
mod walk_tests;

#[cfg(test)]
#[path = "parts_head_call_tests.rs"]
mod head_call_tests;

#[cfg(test)]
#[path = "parts_pace_tests.rs"]
mod pace_tests;
