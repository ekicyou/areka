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
//! `runonce`・`periodic`・`talk` も抽選せず乱数も引かない。評価は 2 段: 2 段目が「見えると決まった
//! 部品」に引き金の状態（[`Armed`]）を構えて判定し、構えてあった（前の評価の終わりに見えていた）
//! 部品は 1 段目が、働きのコマと開始の時刻の順に揃えて判定する（[`fire_part_triggers`]・遅れた
//! 刻みでも止めや周を落とさない・一番上と同じ形）。鳴った再生のコマが別の部品を見せたら 1 段目へ
//! 戻り、同じ刻みのうちに子のコマまで出す。見えなくなった部品の 3 語の時計と引き金の状態は捨てる
//! （再び見えた刻みが新しい起点で、途中のコマから始まらない）。窓が閉じたら 3 語の時計を捨てて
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

use areka_emo_compose::{
    BindSet, Cell, FilmId, ImportFrame, ImportKey, PartKey, PatternFrame, PatternState,
};
use areka_sakura::ActorKey;
use dola::{TimePoint, TimeSpan};

use crate::calls::CallOutcome;
use crate::looper::{log_play_end, put_frame};
use crate::state::Slot;
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger};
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
use part_calls::{place, run_part_calls};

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
}

/// スコープ → 面の種類の 2 段で持つのは、刻みごとにスコープの名前を写さずに引くため。
type Containers = HashMap<ActorKey, HashMap<Slot, Container>>;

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
    /// `visible_parts` の作業用の列（刻みごとの確保を避けて使い回す）。
    visible: Vec<u32>,
    /// `visible_films` の作業用の列（使い回す）。
    films: Vec<FilmId>,
    /// `visible_imports` の作業用の列（使い回す）。
    imports: Vec<ImportKey>,
    /// その刻みで評価した部品の番号（昇順・使い回す）。
    evaluated: Vec<u32>,
    /// 部品 1 つの animation を番号の昇順に回すための添字の列（使い回す）。
    order: Vec<usize>,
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
            match frame_at(&anim.frames, elapsed) {
                FrameStatus::Pending => Look::Nothing,
                FrameStatus::Active(i) => Look::Frame(i),
                FrameStatus::FinishedResidual(i) => Look::Finished(i),
                FrameStatus::Stopped => Look::Stopped {
                    surface_id: current_frame_index(&anim.frames, elapsed)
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

/// 入れ物 1 つの「見えなくなったら捨てる時計」（回数つきの `always`・3 語・取り込んだ絵の子）のうち、
/// `drop(部品)` が真のものを捨てる（捨てたら `debug!`）。抽選の時計と、取り込んだ絵の子でない終わりなしの
/// `always` の時計は残す。
fn drop_transient_where(
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
    drop: impl Fn(PartKey) -> bool,
) {
    clocks.retain(|&(part, id), _| {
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
    let rest = always_visible(&anim.frames, period, laps, TimeSpan::ZERO);
    match always_visible(&anim.frames, period, laps, elapsed) {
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

/// 回数つきの時計・3 語の時計・取り込んだ絵の子の時計のうち、今の絵（見える部品 `visible`・見える子
/// `films`・`imports`）に見えていないものを捨てる（次に見えたら頭から）。見えなくなった部品の引き金の状態も捨てる
/// （再び見えた刻みが新しい起点）。
fn drop_unseen_transient(
    container: &mut Container,
    table: &AnimationTable,
    scope: &ActorKey,
    slot: Slot,
    visible: &[u32],
    films: &[FilmId],
    imports: &[ImportKey],
) {
    let seen = |part: PartKey| match part {
        PartKey::Surface(id) => visible.binary_search(&id).is_ok(),
        PartKey::Film(film) => films.binary_search(&film).is_ok(),
        PartKey::Import(key) => imports.binary_search(&key).is_ok(),
    };
    drop_transient_where(&mut container.clocks, table, scope, slot, |part| {
        !seen(part)
    });
    container.armed.retain(|&part, _| seen(part));
}

/// 窓が閉じた: 回数つきの時計・3 語の時計・取り込んだ絵の子の時計を全部捨て、引き金の状態を隠す（閉じている間は回数つきの
/// 時計が無く、欄は経過 0 へ戻る。3 語は閉じている間は鳴らず、開いた時刻が `periodic` の新しい起点に
/// なる。`runonce` の 1 回は使い済みのまま）。
fn close(container: &mut Container, table: &AnimationTable, scope: &ActorKey, slot: Slot) {
    drop_transient_where(&mut container.clocks, table, scope, slot, |_| true);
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
    /// 2 段目: 見えると決まった部品を構え、`runonce`・`periodic`・`talk` を判定する（新しく見えた
    /// 部品だけ）。再生が始まったら真。
    Trigger,
}

/// 部品の欄・動く絵の子の欄・取り込んだ絵の子の欄のうち、`keep(部品, animation の番号)` が偽のものを
/// 外す（サーフェスを指すコマ・取り込んだ絵のコマ・「消えている」・子の絵を残す。欄 1 つを外す口が
/// 無いので、全部を消して残すものを置き直す）。
fn retain_cells(pattern: &mut PatternState, keep: impl Fn(PartKey, u32) -> bool) {
    enum Kept {
        Frame(PatternFrame),
        Imported(ImportFrame),
        Blank,
        Picture(u32),
    }
    let kept: Vec<(PartKey, u32, Kept)> = pattern
        .cells()
        .filter_map(|(key, id, cell)| {
            let key = key.filter(|&key| keep(key, id))?;
            let cell = match cell {
                Cell::Frame(f) => Kept::Frame(f.clone()),
                Cell::Blank => Kept::Blank,
                Cell::Imported(f) => Kept::Imported(f),
                Cell::Picture(picture) => Kept::Picture(picture),
                Cell::Rest => return None,
            };
            Some((key, id, cell))
        })
        .collect();
    pattern.clear_parts();
    for (key, id, cell) in kept {
        match (key, cell) {
            (PartKey::Surface(p), Kept::Frame(f)) => pattern.set_part(p, id, f),
            (PartKey::Surface(p), Kept::Imported(f)) => pattern.set_part_import(p, id, f),
            (PartKey::Surface(p), Kept::Blank) => pattern.set_part_blank(p, id),
            (PartKey::Film(film), Kept::Picture(picture)) => pattern.set_film(film, picture),
            (PartKey::Import(key), Kept::Picture(picture)) => {
                pattern.set_import_child(key, picture)
            }
            // `cells` は子の欄を絵としてだけ、部品の欄を絵以外としてだけ返す。
            (PartKey::Surface(_), Kept::Picture(_))
            | (
                PartKey::Film(_) | PartKey::Import(_),
                Kept::Frame(_) | Kept::Imported(_) | Kept::Blank,
            ) => {}
        }
    }
}

/// 部品の欄を空にし、見える部品が増えなくなるまで［求める → 未評価を番号の昇順に 1 段目の `step`］を
/// 回す。評価済みの集合は増えるだけなので必ず止まる。
///
/// 表に `runonce`・`periodic`・`talk` が在るときだけ、ここで 2 段目へ進む: 見えると決まった部品のうち、この評価で
/// まだ判定していないものに 2 段目の `step` を回す。再生が始まったら（そのコマが別の部品を見せうる
/// ので）1 段目へ戻り、新しく見えた部品を評価してから、その部品を判定する＝同じ評価のうちに子まで
/// 出る。部品 1 つを 2 度判定しない（判定済みの集合も増えるだけなので必ず止まる）。1 段目の評価を
/// 受けただけで見えると決まらなかった部品は、2 段目に来ない。
///
/// 次に、同じ刻みの後の回で見えなくなった部品（着せ替えのコマが pattern0 を置き換えた先など）の
/// コマを欄から外す。見えない部品の辺は `visible_parts` がたどらないので、外しても `visible` は
/// 変わらない（部品の欄の番号は `visible` に含まれる）。最後に、一番上と
/// 見える部品に置かれた動く絵の子を番号の昇順に、続けて見えている着せ替えの中の取り込んだ絵の子を
/// 昇順に 1 段目の `step` へ渡す（子は element を持たないので見える部品を増やさない）。終わったとき
/// `visible`・`films`・`imports` は今の絵の見える部品・見える子。
#[allow(clippy::too_many_arguments)]
fn rebuild(
    table: &AnimationTable,
    surface_id: u32,
    binds: &BindSet,
    pattern: &mut PatternState,
    visible: &mut Vec<u32>,
    evaluated: &mut Vec<u32>,
    films: &mut Vec<FilmId>,
    imports: &mut Vec<ImportKey>,
    mut step: impl FnMut(Phase, PartKey, &mut PatternState) -> bool,
) {
    pattern.clear_parts();
    evaluated.clear();
    let nest = table.nest_table();
    // この評価で 2 段目を済ませた部品（昇順）。
    let mut judged: Vec<u32> = Vec::new();
    loop {
        nest.visible_parts(surface_id, binds, pattern, visible);
        let mut added = false;
        for &part in visible.iter() {
            let Err(at) = evaluated.binary_search(&part) else {
                continue;
            };
            evaluated.insert(at, part);
            added = true;
            step(Phase::Evaluate, PartKey::Surface(part), pattern);
        }
        if added {
            continue;
        }
        if !table.has_triggers() {
            break;
        }
        let mut started = false;
        for &part in visible.iter() {
            let Err(at) = judged.binary_search(&part) else {
                continue;
            };
            judged.insert(at, part);
            started |= step(Phase::Trigger, PartKey::Surface(part), pattern);
        }
        if !started {
            break;
        }
    }

    if evaluated.len() > visible.len() {
        retain_cells(pattern, |key, _| match key {
            PartKey::Surface(p) => visible.binary_search(&p).is_ok(),
            PartKey::Film(_) | PartKey::Import(_) => false,
        });
    }

    nest.visible_films(surface_id, visible, films);
    for &film in films.iter() {
        step(Phase::Evaluate, PartKey::Film(film), pattern);
    }
    nest.visible_imports(surface_id, visible, binds, pattern, imports);
    for &key in imports.iter() {
        step(Phase::Evaluate, PartKey::Import(key), pattern);
    }
}

/// 部品 `part` の animation `id` の欄を「載っていない」へ戻す（載っていなければ何もしない）。
fn unwrite(pattern: &mut PatternState, part: PartKey, id: u32) {
    if pattern.cell(Some(part), id) != Cell::Rest {
        retain_cells(pattern, |key, cell_id| (key, cell_id) != (part, id));
    }
}

/// 時計 1 本を `now` まで進めて欄へ書く（刻みの進行。抽選の animation も 3 語も同じ）: 再生中なら
/// 経過から今のコマ・`-1` の無い末尾に着いたら最後のコマを保つ時計へ移す・負の番号のコマに着いたら
/// 時計を消す。コマを書いたら真（時計が無い・先頭の待ちの前・止まったは偽）。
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
) -> bool {
    let key = (part, anim.id);
    let label = Label(part);
    // `talk` の再生は文字の到着ごとに起きうるので、終わりの記録は `debug!`（ほかは `info!`・文言は
    // 同じ）。
    let is_talk = matches!(anim.trigger, LoopTrigger::Talk { .. });
    // 開始からの経過で今のコマを決める（見えなかった間も進んでいた扱い）。
    match look(anim, clocks.get(&key).copied(), now) {
        Look::Nothing => false,
        Look::Frame(i) => {
            write(pattern, part, anim, i);
            true
        }
        Look::Finished(i) => {
            clocks.insert(key, PartAnim::Residual { frame_index: i });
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
    /// 時計を作らず（抽選もしない）、今ある抽選の再生と終わりなしの `always` は進み、回数つきの時計と
    /// 3 語の時計は捨て、引き金の状態は隠す。
    ///
    /// `talk` はこの面の文字の窓（一番上の配線が刻み 1 回につき 1 つ作る。表に `talk` が無い面・
    /// 窓が閉じている面では `None`）。見えると決まった部品の `talk` は、この窓を一番上と同じ判定に
    /// 掛けて鳴る＝部品は文字の数えを持たず、面の数えを借りる（後から見えた部品も数え直さない・
    /// 見えなかった間に越えた区切りは後から鳴らない）。数えを進めるのは呼び手（全部の面が窓を読み終えた刻みの最後）。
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
        pattern: &mut PatternState,
    ) -> CallOutcome {
        let PartClocks {
            clocks,
            warned_negative,
            visible,
            films,
            imports,
            evaluated,
            order,
        } = self;
        // 名前を写すのは初めて見たスコープのときだけ（毎刻みの写しを避ける・型の doc を見よ）。
        let clocks = match clocks.get_mut(scope) {
            Some(clocks) => clocks,
            None => clocks.entry(scope.clone()).or_default(),
        };
        let container = clocks.entry(slot).or_default();
        if !open {
            close(container, table, scope, slot);
        }
        let Container {
            clocks,
            armed,
            stopped,
        } = &mut *container;
        // 見える部品の働きのコマの結果（時刻が後の move が勝つ・一番上と合わせるのは呼び手）。
        let mut shift = CallOutcome::default();

        // 部品 1 つの評価（animation の番号の昇順）。引き金 → 働きのコマ →
        // 始まり（抽選・`always`）→ その頭の働きのコマ → コマを置く、の順（時刻の順）。
        let step = |phase: Phase, part: PartKey, pattern: &mut PatternState| {
            let anims = table.part_animations(part);
            if let Phase::Trigger = phase {
                // 構えてあった部品は 1 段目が時刻の順に判定済み。ここは新しく見えた部品だけを構える。
                if armed.contains_key(&part) {
                    return false;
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
                    (now, open),
                    talk,
                    pick,
                ) else {
                    return false;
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
                    );
                }
                return true;
            }
            sort_by_id(anims, order);
            // 着せ替えの種類で有効でないものは抽選せず、時計を消す。
            for &i in order.iter() {
                let anim = &anims[i];
                if matches!(gate(anim, binds), Gate::Off)
                    && clocks.remove(&(part, anim.id)).is_some()
                {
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
                );
                shift = shift.then(early);
            }
            // 抽選と `always` の前に働きのコマを今の時刻まで当てる（今の時刻に始まる再生に、それより前の
            // 呼び出しを当てない。抽選は呼び出しが始めた・止めた再生を見て引く・一番上と同じ順）。
            let (outcome, _) = run_part_calls(
                clocks, stopped, pattern, scope, slot, part, anims, now, pick,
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
                clocks, stopped, pattern, scope, slot, part, anims, now, pick,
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
                    );
                }
            }
            false
        };

        rebuild(
            table, surface_id, binds, pattern, visible, evaluated, films, imports, step,
        );

        drop_unseen_transient(container, table, scope, slot, visible, films, imports);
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
        nest.visible_parts(surface_id, binds, pattern, &mut self.visible);
        if self.visible.iter().any(|&p| {
            table
                .animations(p)
                .iter()
                .any(LoopAnimation::moves_by_itself)
        }) {
            return true;
        }
        nest.visible_films(surface_id, &self.visible, &mut self.films);
        if self
            .films
            .iter()
            .any(|&f| !table.part_animations(PartKey::Film(f)).is_empty())
        {
            return true;
        }
        nest.visible_imports(surface_id, &self.visible, binds, pattern, &mut self.imports);
        self.imports
            .iter()
            .any(|&k| !table.part_animations(PartKey::Import(k)).is_empty())
    }

    /// `scope` の `slot` の面の回数つきの時計を全部捨てる（終わりなしは残す）。3 語の時計も
    /// 捨て、引き金の状態は隠す（窓が閉じたのと同じ扱い＝開いた時刻が `periodic` の新しい起点・
    /// `runonce` の 1 回は使い済みのまま）。呼ぶのは窓の新しい出番。
    pub(crate) fn drop_finite(&mut self, scope: &ActorKey, slot: Slot, table: &AnimationTable) {
        if let Some(container) = self.clocks.get_mut(scope).and_then(|c| c.get_mut(&slot)) {
            close(container, table, scope, slot);
        }
    }

    /// 面が隠れた（`\s[-1]`・`\b[-1]`）: `scope` の `slot` の面の回数つきの時計・3 語の時計・取り込んだ絵の子の時計を全部捨て、
    /// 引き金の状態も捨てる（面が戻ったら、見えた部品はその時刻から数え直し、`runonce` はもう 1 回
    /// 鳴る）。抽選の時計と終わりなしの時計は
    /// 残す。呼ぶのは面が隠れた後の `LoopRuntime::refresh`。
    pub(crate) fn drop_hidden(&mut self, scope: &ActorKey, slot: Slot, table: &AnimationTable) {
        if let Some(container) = self.clocks.get_mut(scope).and_then(|c| c.get_mut(&slot)) {
            drop_transient_where(&mut container.clocks, table, scope, slot, |_| true);
            container.armed.clear();
        }
    }

    /// 全スコープの `slot` の面の時計と、その面の負の番号の `warn!` の記録を捨てる（その面の種類の
    /// 表の差し替え）。空になったスコープの
    /// 入れ物も残さない。
    pub(crate) fn clear(&mut self, slot: Slot) {
        self.clocks.retain(|_, slots| {
            slots.remove(&slot);
            !slots.is_empty()
        });
        self.warned_negative.retain(|(_, s, _)| *s != slot);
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
