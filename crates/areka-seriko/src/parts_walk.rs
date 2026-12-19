//! parts の子: 親が先の部品の走査・欄を 1 つ外す関数。

use std::collections::{BTreeMap, BTreeSet};

use areka_emo_compose::{BindSet, FilmId, ImportKey, NestEdge, NestTable, PartKey, PatternState};
use dola::TimePoint;

use super::{ClockKey, PartAnim, Phase, cell_clock};
use crate::origin::{CellClock, CellClocks, CellHistory, CellView, held_since, origin_of};
use crate::table::{AnimationTable, LoopAnimation, LoopTrigger};
use crate::trigger::BindsOn;

/// 一番上の欄の今の時計を引く口（animation の番号と一番上の欄 → 時計）。
pub(crate) type TopClocks<'a> = &'a dyn Fn(u32, &PatternState) -> Option<CellClock>;

/// 一番上の側の起点の材料。
pub(crate) struct TopOrigin<'a> {
    /// 一番上の欄の時計。
    pub(crate) clock: TopClocks<'a>,
    /// 有効な着せ替えの番号 → 有効になった時刻の控え（バルーンの面は `None`）。
    pub(crate) binds_on: Option<&'a BindsOn>,
    /// 窓が今の名前に乗った時刻（乗っていなければ `None`）。
    pub(crate) hovered: Option<TimePoint>,
    /// 離れた名前が見た目の組へ貸していた組の番号（これで止めた再生は記録に出さない）。
    pub(crate) hover_lent: &'a [u32],
}

/// 起点の材料（走査の外から渡す）。
pub(super) struct OriginInputs<'a> {
    /// 下限（刻みは入れ物の前の評価の時刻、無ければ今の時刻。出来事は出来事の時刻）。
    pub(super) floor: TimePoint,
    /// 評価の時刻（置く絵の時刻）。
    pub(super) now: TimePoint,
    /// 一番上の欄の時計と、着せ替えが有効になった時刻。
    pub(super) top: &'a TopOrigin<'a>,
}

/// 一番上と部品の欄の今の時計と、この評価の控え。
struct Clocks<'a> {
    table: &'a AnimationTable,
    top: TopClocks<'a>,
    pattern: &'a PatternState,
    parts: &'a BTreeMap<ClockKey, PartAnim>,
    history: &'a CellHistory,
}

impl CellClocks for Clocks<'_> {
    fn clock(&self, level: Option<PartKey>, animation: u32) -> Option<CellClock> {
        let Some(part) = level else {
            return (self.top)(animation, self.pattern);
        };
        let always = self
            .table
            .part_animations(part)
            .iter()
            .any(|a| a.id == animation && matches!(a.trigger, LoopTrigger::Always { .. }));
        self.parts
            .get(&(part, animation))
            .map(|&clock| cell_clock(clock, always))
    }

    fn history(&self) -> &CellHistory {
        self.history
    }
}

/// 辺 `edge` の先 `target` が、辺を決める欄の見え方 `v` で見えるか（① は欄に依らない）。
fn edge_holds(edge: NestEdge, anim: &LoopAnimation, target: u32, v: CellView) -> bool {
    match edge {
        NestEdge::Element => true,
        NestEdge::Bind { .. } => !matches!(v, CellView::Frame(_)),
        NestEdge::AlwaysRest { .. } => v == CellView::Rest,
        NestEdge::Frame { .. } => {
            matches!(v, CellView::Frame(d) if anim.frames.get(d).is_some_and(|f| {
                f.picture.is_none() && f.surface_id == i64::from(target) && f.method.is_implemented()
            }))
        }
    }
}

/// 面 `surface`（一番上は `top`）から `target` への辺 `edge` の起点。辺を決める欄の animation が表に
/// 無ければ、時計の無い欄と同じく「載っていない」が続いていると読む。
#[allow(clippy::too_many_arguments)]
fn edge_origin(
    nest: &NestTable,
    table: &AnimationTable,
    top: u32,
    surface: u32,
    target: u32,
    edge: NestEdge,
    parent: Option<TimePoint>,
    inputs: &OriginInputs<'_>,
    clocks: &dyn CellClocks,
) -> TimePoint {
    let level = (surface != top).then_some(PartKey::Surface(surface));
    let (NestEdge::Bind { animation }
    | NestEdge::AlwaysRest { animation }
    | NestEdge::Frame { animation }) = edge
    else {
        return origin_of(inputs.floor, parent, None);
    };
    let held = match table.animations(surface).iter().find(|a| a.id == animation) {
        Some(anim) => held_since(
            anim,
            clocks.clock(level, animation),
            clocks.history(),
            level,
            inputs.now,
            |v| edge_holds(edge, anim, target, v),
        ),
        None => matches!(edge, NestEdge::Frame { .. }).then_some(inputs.now),
    };
    // 着せ替えの先の辺は、着せ替えが有効になった時刻より前には成り立たない。
    let held = match edge {
        NestEdge::Bind { animation } => held.max(
            inputs
                .top
                .binds_on
                .and_then(|on| on.get(&animation))
                .map(|on| on.at),
        ),
        NestEdge::AlwaysRest { animation } if nest.is_gated_bind(surface, animation) => held.max(
            inputs
                .top
                .binds_on
                .and_then(|on| on.get(&animation))
                .map(|on| on.at),
        ),
        _ => held,
    };
    origin_of(inputs.floor, parent, held)
}

/// 部品の走査の作業用の入れ物（刻みごとの確保を避けて使い回す）。
#[derive(Default)]
pub(super) struct WalkScratch {
    /// 見える部品（走査の終わりに昇順）。
    pub(super) visible: Vec<u32>,
    /// 見える動く絵の子（昇順）。
    pub(super) films: Vec<FilmId>,
    /// 見える取り込んだ絵の子（昇順）。
    pub(super) imports: Vec<ImportKey>,
    /// 見えると分かった部品（評価済みと未評価の両方）。
    known: BTreeSet<u32>,
    /// 見えると分かった未評価の部品（番号の昇順に取り出す）→ 起点。
    pending: BTreeMap<u32, TimePoint>,
    /// element定義の子をたどる積み。
    stack: Vec<u32>,
    /// 最後の走査で `edges_from` を呼んだ回数。
    #[cfg(test)]
    pub(super) edge_calls: usize,
    /// 走査の答えと突き合わせる見える部品。
    #[cfg(test)]
    expected: Vec<u32>,
}

/// `target` と、その element定義の子を推移的に起点 `origin` で「見えると分かった」に入れる（一番上と
/// 評価済みの部品は入れない）。未評価の部品は起点が早くなるときだけ替える。
fn know(
    nest: &NestTable,
    top: u32,
    target: u32,
    origin: TimePoint,
    known: &mut BTreeSet<u32>,
    pending: &mut BTreeMap<u32, TimePoint>,
    stack: &mut Vec<u32>,
) {
    stack.push(target);
    while let Some(part) = stack.pop() {
        if part == top {
            continue;
        }
        if known.insert(part) {
            pending.insert(part, origin);
        } else if let Some(o) = pending.get_mut(&part)
            && origin < *o
        {
            *o = origin;
        } else {
            continue;
        }
        if let Some(parts) = nest.parts(part) {
            stack.extend_from_slice(&parts.children);
        }
    }
}

/// 部品の欄を空にし、親を評価してからその欄で子への辺をたどる 1 回の走査で作り直す。
///
/// 一番上の欄から辺の先を数え、見えると分かった未評価の部品のうち番号の最も小さいものから 1 つずつ
/// 1 段目の `step` を回す。表に `runonce`・`periodic`・`talk` が在れば、続けてその部品に 2 段目の `step`
/// を起点つきで回す（構えてあった部品は呼び手が素通しする）。その後でその部品の評価を終えた欄から
/// 辺の先を数える＝親のコマが置き換えた先は数えず、評価もしない。起点は辺の先が分かった時に
/// max(下限, 親の起点, 辺を決める欄が辺を成り立たせ続けている区間の頭) で求め、取り出す前に別の辺で
/// 届いたら早い方へ替える（element定義の子は区間の頭を持たず親の起点を継ぐ）。element定義の子は親が見えると分かった時に推移的に
/// 入れる（親のコマに依らない）。各面の辺は 1 度だけ数える。
///
/// 最後に、一番上と見える部品に置かれた動く絵の子を番号の昇順に、続けて見えている着せ替えの中の
/// 取り込んだ絵の子を昇順に 1 段目の `step` へ渡す（子は element を持たないので見える部品を増やさない）。
/// 終わったとき `scratch` の `visible`・`films`・`imports` は今の絵の見える部品・見える子。
#[allow(clippy::too_many_arguments)]
pub(super) fn rebuild(
    table: &AnimationTable,
    surface_id: u32,
    binds: &BindSet,
    pattern: &mut PatternState,
    scratch: &mut WalkScratch,
    inputs: OriginInputs<'_>,
    clocks: &mut BTreeMap<ClockKey, PartAnim>,
    history: &mut CellHistory,
    mut step: impl FnMut(
        Phase,
        PartKey,
        &mut PatternState,
        &mut BTreeMap<ClockKey, PartAnim>,
        &mut CellHistory,
    ),
) {
    pattern.clear_parts();
    let nest = table.nest_table();
    let has_triggers = table.has_triggers();
    // `clear` は根の葉を捨て、次の刻みで確保し直す。1 つずつ抜けば根の葉は残る（11 件を超えて伸びる時は確保する）。
    scratch.known.retain(|_| false);
    scratch.pending.retain(|_, _| false);
    #[cfg(test)]
    {
        scratch.edge_calls = 0;
    }
    let (mut surface, mut parent) = (surface_id, None);
    loop {
        #[cfg(test)]
        {
            scratch.edge_calls += 1;
        }
        let view = Clocks {
            table,
            top: inputs.top.clock,
            pattern,
            parts: clocks,
            history,
        };
        let WalkScratch {
            known,
            pending,
            stack,
            ..
        } = &mut *scratch;
        nest.edges_from(surface, surface_id, binds, pattern, |target, edge| {
            // 起点は 2 段目だけが使い、下限より早くはならない。
            let settled = match pending.get(&target) {
                Some(&o) => !has_triggers || o <= inputs.floor,
                None => known.contains(&target),
            };
            if settled {
                return;
            }
            let origin = if has_triggers {
                edge_origin(
                    nest, table, surface_id, surface, target, edge, parent, &inputs, &view,
                )
            } else {
                inputs.floor
            };
            know(nest, surface_id, target, origin, known, pending, stack);
        });
        let Some((part, origin)) = scratch.pending.pop_first() else {
            break;
        };
        step(
            Phase::Evaluate,
            PartKey::Surface(part),
            pattern,
            clocks,
            history,
        );
        if has_triggers {
            step(
                Phase::Trigger { origin },
                PartKey::Surface(part),
                pattern,
                clocks,
                history,
            );
        }
        (surface, parent) = (part, Some(origin));
    }
    let WalkScratch {
        visible,
        films,
        imports,
        known,
        ..
    } = scratch;
    visible.clear();
    visible.extend(known.iter().copied());
    #[cfg(test)]
    {
        let expected = &mut scratch.expected;
        nest.visible_parts(surface_id, binds, pattern, expected);
        assert_eq!(
            visible, expected,
            "走査で見えると分かった部品と、終えた欄の見える部品が食い違う"
        );
    }

    nest.visible_films(surface_id, visible, films);
    for &film in films.iter() {
        step(
            Phase::Evaluate,
            PartKey::Film(film),
            pattern,
            clocks,
            history,
        );
    }
    nest.visible_imports(surface_id, visible, binds, pattern, imports);
    for &key in imports.iter() {
        step(
            Phase::Evaluate,
            PartKey::Import(key),
            pattern,
            clocks,
            history,
        );
    }
}

/// 部品 `part` の animation `id` の欄を「載っていない」へ戻す（載っていなければ何もしない・ほかの欄は写さない）。
pub(super) fn unwrite(pattern: &mut PatternState, part: PartKey, id: u32) {
    pattern.remove_cell(Some(part), id);
}
