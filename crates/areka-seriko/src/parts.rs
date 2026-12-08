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
use dola::{TimePoint, TimeSpan};

use crate::calls::CallOutcome;
use crate::looper::{log_play_end, put_frame};
use crate::origin::{CellClock, CellHistory, CellView, Replaced};
// shortcut: 部品の再生は静止の選び（全部のコマを最小）で読む、部品の再生が選びを持ったら置き換える
use crate::pace::Pace;
use crate::state::Slot;
use crate::stop_log::{StopCause, log_part_stop, log_part_unshown};
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger};
use crate::timeline::{
    AlwaysView, FrameStatus, LoopRng, always_visible, current_frame_index, elapsed_since, frame_at,
    lap_of, should_fire, stop_frame, visible_frame,
};
use crate::trigger::{Armed, TalkWindow};

#[path = "parts_trigger.rs"]
mod part_trigger;
use part_trigger::{fire_part_triggers, judge_part};

#[path = "parts_refresh.rs"]
mod part_refresh;

#[path = "parts_calls.rs"]
mod part_calls;
use part_calls::{place, run_part_calls};

#[path = "parts_walk.rs"]
mod part_walk;
pub(crate) use part_walk::TopOrigin;
use part_walk::{OriginInputs, WalkScratch, rebuild, unwrite};

/// animation 1 本の時計。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PartAnim {
    /// 再生中（開始の時刻）。今のコマは `frame_at(経過)` で求める。
    Playing {
        started_at: TimePoint,
        /// 働きのコマを当て終えた時刻（まだなら `None`）。
        acts_through: Option<TimePoint>,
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
        PartAnim::Playing { started_at, .. } if always => CellClock::Always { started_at },
        PartAnim::Playing { started_at, .. } => CellClock::Play { started_at },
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
        Some(PartAnim::Playing { started_at, .. }) => {
            let elapsed = elapsed_since(now, started_at);
            match frame_at(&anim.frames, &Pace::REST, elapsed) {
                FrameStatus::Pending => Look::Nothing,
                FrameStatus::Active(i) => Look::Frame(i),
                FrameStatus::FinishedResidual(i) => Look::Finished(i),
                FrameStatus::Stopped => Look::Stopped {
                    surface_id: current_frame_index(&anim.frames, &Pace::REST, 0, elapsed)
                        .and_then(|i| stop_frame(&anim.frames, i))
                        .map_or(-1, |i| anim.frames[i].surface_id),
                },
            }
        }
    }
}

/// 着せ替えの番人の答え。
enum Gate {
    /// 抽選する（頻度 K）。
    Lottery(u32),
    /// `always`（抽選しない・乱数を引かない）。
    Always { laps: Option<NonZeroU32> },
    /// `runonce`・`periodic`・`talk`（抽選しない・乱数を引かない・着せ替えに依らない）。始めるかは引き金の判定（構えてあれば 1 段目・
    /// 新しく見えたなら 2 段目）が決める。呼ばれるだけ（`CallOnly`）もここ: 判定は選ばないので自分では
    /// 始めず、呼ばれて在る時計だけを着せ替えに依らず進める。
    Trigger,
    /// 対象外（`bind+random` で `binds` に無い）。
    Off,
}

fn gate(anim: &LoopAnimation, binds: &BindSet) -> Gate {
    match anim.trigger {
        LoopTrigger::Random { k } => Gate::Lottery(k),
        LoopTrigger::BindRandom { k } if binds.contains(anim.id) => Gate::Lottery(k),
        LoopTrigger::BindRandom { .. } => Gate::Off,
        LoopTrigger::Always { laps, .. } => Gate::Always { laps },
        LoopTrigger::Runonce
        | LoopTrigger::Periodic { .. }
        | LoopTrigger::Talk { .. }
        | LoopTrigger::CallOnly => Gate::Trigger,
    }
}

/// 一時的な時計のうち 3 語の時計も捨てるか。
#[derive(Clone, Copy)]
enum Transient {
    /// 3 語も捨てる（再生中の 3 語は理由つきで停止を記録する）。
    All(StopCause),
    /// 3 語は残す（窓の閉じ・新しい出番）。
    KeepWords,
}

/// 再生中の時計を animation ごとに「表の差し替えで捨てた」と記録する。
fn log_replaced(container: &Container, table: &AnimationTable, scope: &ActorKey, slot: Slot) {
    for (&(part, id), clock) in &container.clocks {
        if let PartAnim::Playing { .. } = clock
            && let Some(anim) = table.part_animations(part).iter().find(|a| a.id == id)
        {
            log_part_stop(
                StopCause::TableReplaced,
                scope,
                slot,
                part,
                id,
                &anim.trigger,
            );
        }
    }
}

/// 入れ物 1 つの「見えなくなったら捨てる時計」（回数つきの `always`・3 語・取り込んだ絵の子）のうち、
/// `drop(部品)` が真のものを捨てる（`which` が `KeepWords` なら 3 語は残す）。抽選の時計と、取り込んだ
/// 絵の子でない終わりなしの `always` の時計は残す。`record` が在れば捨てた時計をその時刻で控えに足す。
fn drop_transient_where(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
    which: Transient,
    drop: impl Fn(PartKey) -> bool,
    mut record: Option<(&mut CellHistory, TimePoint)>,
) {
    let keep = |(part, id): ClockKey, clock: &PartAnim| {
        if !drop(part) {
            return true;
        }
        // 子は終わりなしの `always` でも捨てる種類なので、回数の有無の分岐より前で決める。
        if let PartKey::Import(_) = part {
            tracing::debug!(
                scope = scope.as_str(),
                slot = ?slot,
                part = %Label(part),
                animation_id = id,
                "seriko: part 着せ替えの取り込んだ絵の時計を捨てた"
            );
            return false;
        }
        let Some(anim) = table.part_animations(part).iter().find(|a| a.id == id) else {
            return true;
        };
        if matches!(anim.trigger, LoopTrigger::Always { laps: Some(_), .. }) {
            tracing::debug!(
                scope = scope.as_str(),
                slot = ?slot,
                part = %Label(part),
                animation_id = id,
                "seriko: part 回数つきの時計を捨てた"
            );
        } else if anim.trigger.is_word() {
            let Transient::All(cause) = which else {
                return true;
            };
            if let PartAnim::Playing { .. } = clock {
                log_part_stop(cause, scope, slot, part, id, &anim.trigger);
                return false;
            }
            tracing::debug!(
                scope = scope.as_str(),
                slot = ?slot,
                part = %Label(part),
                animation_id = id,
                "seriko: part 引き金の時計を捨てた"
            );
        } else {
            return true;
        }
        false
    };
    clocks.retain(|&key, clock| {
        let kept = keep(key, clock);
        if !kept && let Some((history, at)) = record.as_mut() {
            let anim = table.part_animations(key.0).iter().find(|a| a.id == key.1);
            let always = anim.is_none_or(|a| matches!(a.trigger, LoopTrigger::Always { .. }));
            push_part(history, key, always, Some(*clock), *at);
        }
        kept
    });
}

/// `always` の経過 `elapsed` の答えを欄へ書く: 経過 0 のコマと同じなら載せない／
/// コマならコマ（絵を指すなら子の欄）／何も出さないなら、経過 0 のコマが在るときだけ「消えている」。
fn write_always(
    pattern: &mut PatternState,
    part: PartKey,
    anim: &LoopAnimation,
    period: TimeSpan,
    laps: Option<NonZeroU32>,
    elapsed: TimeSpan,
) {
    // 働きのコマは前の描くコマを残す。`None` は欄に置かない。
    let rest = always_visible(&anim.frames, &Pace::REST, laps, (0, TimeSpan::ZERO));
    match always_visible(&anim.frames, &Pace::REST, laps, lap_of(elapsed, period)) {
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

/// `always` の時計の開始の時刻。時計が無ければ `at` で作る（生まれたら `debug!`）。`at` が
/// 無い（窓が閉じている）ときは作らず `None`（経過 0＝欄に載せない）。
fn always_start(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    key: ClockKey,
    at: Option<TimePoint>,
    scope: &ActorKey,
    slot: Slot,
    finite: bool,
) -> Option<TimePoint> {
    if let Some(PartAnim::Playing { started_at, .. }) = clocks.get(&key) {
        return Some(*started_at);
    }
    let at = at?;
    clocks.insert(
        key,
        PartAnim::Playing {
            started_at: at,
            acts_through: None,
        },
    );
    tracing::debug!(
        scope = scope.as_str(),
        slot = ?slot,
        part = %Label(key.0),
        animation_id = key.1,
        finite,
        "seriko: part always の時計が生まれた"
    );
    Some(at)
}

/// 回数つきの時計・3 語の時計・取り込んだ絵の子の時計のうち、今の絵（走査の答えの見える部品・見える子）に
/// 見えていないものを捨てる（次に見えたら頭から）。見えなくなった部品の引き金の状態も捨てる
/// （再び見せたコマが始まった時刻が新しい起点）。
fn drop_unseen_transient(
    container: &mut Container,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
    walk: &WalkScratch,
    fired: &BTreeSet<ClockKey>,
) {
    let seen = |part: PartKey| match part {
        PartKey::Surface(id) => walk.visible.binary_search(&id).is_ok(),
        PartKey::Film(film) => walk.films.binary_search(&film).is_ok(),
        PartKey::Import(key) => walk.imports.binary_search(&key).is_ok(),
    };
    // 走査では評価した部品が見える部品なので、ここを通るのは走査の形が崩れたときだけ。
    // 記録はこの 1 行だけ（下の捨て方の停止の記録を重ねない）。
    for &(part, id) in fired {
        if !seen(part)
            && container.clocks.contains_key(&(part, id))
            && let Some(anim) = table.part_animations(part).iter().find(|a| a.id == id)
        {
            log_part_unshown(scope, slot, part, id, &anim.trigger);
            container.clocks.remove(&(part, id));
        }
    }
    drop_transient_where(
        &mut container.clocks,
        table,
        scope,
        slot,
        Transient::All(StopCause::Unseen),
        |part| !seen(part),
        None,
    );
    container.armed.retain(|&part, _| seen(part));
}

/// 窓が閉じた: 回数つきの時計と取り込んだ絵の子の時計を全部捨て、引き金の状態を隠す（閉じている間は
/// 回数つきの時計が無く、欄は経過 0 へ戻る）。3 語の時計は残して開始からの経過で進める（一番上と同じ）。
/// 3 語は閉じている間は鳴らず、開いた時刻が `periodic` の新しい起点になる。`runonce` の 1 回は使い済みのまま。
/// `record` が在れば捨てた時計をその時刻で控えに足す。
fn close(
    container: &mut Container,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
    record: Option<(&mut CellHistory, TimePoint)>,
) {
    drop_transient_where(
        &mut container.clocks,
        table,
        scope,
        slot,
        Transient::KeepWords,
        |_| true,
        record,
    );
    container.armed.values_mut().for_each(Armed::hide);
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
        binds: &BindSet,
        table: &AnimationTable,
        now: TimePoint,
        crossed: bool,
        open: bool,
        talk: Option<&TalkWindow<'_>>,
        rng: &mut LoopRng,
        pick: &mut LoopRng,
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
                    pick,
                    history,
                    fired,
                ) else {
                    return;
                };
                shift = shift.then(outcome);
                for anim in heads {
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
            for &i in order.iter() {
                let anim = &anims[i];
                if matches!(gate(anim, binds), Gate::Off)
                    && let Some(prior) = clocks.remove(&(part, anim.id))
                {
                    push_part(history, (part, anim.id), false, Some(prior), now);
                    tracing::info!(
                        scope = scope.as_str(),
                        part = %Label(part),
                        animation_id = anim.id,
                        "seriko: part bind から外れた ID の再生を停止（保持コマ除去・要件 5.12）"
                    );
                }
            }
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
                    pick,
                    history,
                    fired,
                );
                shift = shift.then(early);
            }
            // 抽選と `always` の前に働きのコマを今の時刻まで当てる（今の時刻に始まる再生に、それより前の
            // 呼び出しを当てない。抽選は呼び出しが始めた・止めた再生を見て引く・一番上と同じ順）。
            let (outcome, _) = run_part_calls(
                clocks, stopped, pattern, scope, slot, part, anims, now, pick, history,
            );
            shift = shift.then(outcome);
            for &i in order.iter() {
                let anim = &anims[i];
                let key = (part, anim.id);
                let label = Label(part);
                let k = match gate(anim, binds) {
                    Gate::Lottery(k) => k,
                    Gate::Off => continue,
                    // `always`: 乱数を引かず、時計が無ければこの時刻で作る。
                    // 窓が閉じている間と、呼び出しで止めた間は作らない（無ければ経過 0）。
                    Gate::Always { laps } => {
                        if !stopped.contains(&key) {
                            let at = open.then_some(now);
                            always_start(clocks, key, at, scope, slot, laps.is_some());
                        }
                        continue;
                    }
                    // 3 語と呼ばれるだけ: 抽選せず乱数も引かない（始めるかは下の判定か 2 段目）。
                    Gate::Trigger => continue,
                };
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
                clocks, stopped, pattern, scope, slot, part, anims, now, pick, history,
            );
            shift = shift.then(outcome);
            for &i in order.iter() {
                let anim = &anims[i];
                if !matches!(gate(anim, binds), Gate::Off) {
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
#[path = "parts_close_tests.rs"]
mod close_tests;

#[cfg(test)]
#[path = "parts_walk_tests.rs"]
mod walk_tests;

#[cfg(test)]
#[path = "parts_head_call_tests.rs"]
mod head_call_tests;
