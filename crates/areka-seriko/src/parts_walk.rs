//! parts の子: 親が先の部品の走査・欄を 1 つ外す関数。

use areka_emo_compose::{
    BindSet, Cell, FilmId, ImportFrame, ImportKey, PartKey, PatternFrame, PatternState,
};

use super::Phase;
use crate::table::AnimationTable;

/// 部品の欄・動く絵の子の欄・取り込んだ絵の子の欄のうち、`keep(部品, animation の番号)` が偽のものを
/// 外す（サーフェスを指すコマ・取り込んだ絵のコマ・「消えている」・子の絵を残す。欄 1 つを外す口が
/// 無いので、全部を消して残すものを置き直す）。
pub(super) fn retain_cells(pattern: &mut PatternState, keep: impl Fn(PartKey, u32) -> bool) {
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
pub(super) fn rebuild(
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
pub(super) fn unwrite(pattern: &mut PatternState, part: PartKey, id: u32) {
    if pattern.cell(Some(part), id) != Cell::Rest {
        retain_cells(pattern, |key, cell_id| (key, cell_id) != (part, id));
    }
}
