//! parts の子: 親が先の部品の走査・欄を 1 つ外す関数。

use std::collections::BTreeSet;

use areka_emo_compose::{BindSet, FilmId, ImportKey, NestTable, PartKey, PatternState};

use super::Phase;
use crate::table::AnimationTable;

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
    /// 見えると分かった未評価の部品（番号の昇順に取り出す）。
    pending: BTreeSet<u32>,
    /// element定義の子をたどる積み。
    stack: Vec<u32>,
    /// 最後の走査で `edges_from` を呼んだ回数。
    #[cfg(test)]
    pub(super) edge_calls: usize,
}

/// `target` と、その element定義の子を推移的に「見えると分かった」に入れる（一番上と既知の部品は入れない）。
fn know(
    nest: &NestTable,
    top: u32,
    target: u32,
    known: &mut BTreeSet<u32>,
    pending: &mut BTreeSet<u32>,
    stack: &mut Vec<u32>,
) {
    stack.push(target);
    while let Some(part) = stack.pop() {
        if part == top || !known.insert(part) {
            continue;
        }
        pending.insert(part);
        if let Some(parts) = nest.parts(part) {
            stack.extend_from_slice(&parts.children);
        }
    }
}

/// 部品の欄を空にし、親を評価してからその欄で子への辺をたどる 1 回の走査で作り直す。
///
/// 一番上の欄から辺の先を数え、見えると分かった未評価の部品のうち番号の最も小さいものから 1 つずつ
/// 1 段目の `step` を回す。表に `runonce`・`periodic`・`talk` が在れば、続けてその部品に 2 段目の `step`
/// を回す（構えてあった部品は呼び手が素通しする）。その後でその部品の評価を終えた欄から辺の先を数える
/// ＝親のコマが置き換えた先は数えず、評価もしない。element定義の子は親が見えると分かった時に推移的に
/// 入れる（親のコマに依らない）。各面の辺は 1 度だけ数える。
///
/// 最後に、一番上と見える部品に置かれた動く絵の子を番号の昇順に、続けて見えている着せ替えの中の
/// 取り込んだ絵の子を昇順に 1 段目の `step` へ渡す（子は element を持たないので見える部品を増やさない）。
/// 終わったとき `scratch` の `visible`・`films`・`imports` は今の絵の見える部品・見える子。
pub(super) fn rebuild(
    table: &AnimationTable,
    surface_id: u32,
    binds: &BindSet,
    pattern: &mut PatternState,
    scratch: &mut WalkScratch,
    mut step: impl FnMut(Phase, PartKey, &mut PatternState),
) {
    pattern.clear_parts();
    let nest = table.nest_table();
    let has_triggers = table.has_triggers();
    scratch.known.clear();
    scratch.pending.clear();
    #[cfg(test)]
    {
        scratch.edge_calls = 0;
    }
    let mut surface = surface_id;
    loop {
        #[cfg(test)]
        {
            scratch.edge_calls += 1;
        }
        nest.edges_from(surface, surface_id, binds, pattern, |target, _| {
            know(
                nest,
                surface_id,
                target,
                &mut scratch.known,
                &mut scratch.pending,
                &mut scratch.stack,
            )
        });
        let Some(part) = scratch.pending.pop_first() else {
            break;
        };
        step(Phase::Evaluate, PartKey::Surface(part), pattern);
        if has_triggers {
            step(Phase::Trigger, PartKey::Surface(part), pattern);
        }
        surface = part;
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
        let mut expected = Vec::new();
        nest.visible_parts(surface_id, binds, pattern, &mut expected);
        assert_eq!(
            *visible, expected,
            "走査で見えると分かった部品と、終えた欄の見える部品が食い違う"
        );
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

/// 部品 `part` の animation `id` の欄を「載っていない」へ戻す（載っていなければ何もしない・ほかの欄は写さない）。
pub(super) fn unwrite(pattern: &mut PatternState, part: PartKey, id: u32) {
    pattern.remove_cell(Some(part), id);
}
