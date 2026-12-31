//! 合成シェルが借りた相手ごとの、読み込みの記録。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use areka_emo_atlas::{AtlasTable, BakeError, DecodeError, ElementId, SetId};
use areka_emo_compose::{EmoWorld, NestIssue, ShapeIssue};
use areka_parsers::shell::{ElementPath, LenderId, LenderName, LentFault, RefusedLent, SortOrder};

use super::override_log::{is_own_nest, is_own_shape, log_mistakes, own_nests};
use super::picture::LentClip;
use super::sets::set_of;
use super::{LenderMiss, SetDir, Traced, rings};
use crate::shell_target::alias_file::ALIAS_TXT;

pub(super) const TARGET: &str = "areka_emo_present::shell_target";

/// 相手ごとの記録の材料。
pub(crate) struct LenderLoad<'a> {
    pub traced: &'a Traced,
    pub unfit: &'a [(LenderId, u32)],
    pub over_lines: &'a [(LenderId, u32)],
    /// 合成シェル自身の断った行。
    pub refused: &'a [RefusedLent],
    pub own_dpi: u16,
    pub dirs: &'a [SetDir],
    pub atlas: &'a AtlasTable,
    /// 焼けなかった絵と、その組。
    pub bake_errors: &'a [(SetId, &'a BakeError)],
    /// 読めなかった `region` の画像。
    pub regions: &'a [(ElementPath, String)],
    pub world: &'a EmoWorld,
    pub dangling: &'a BTreeSet<(u32, u32)>,
    pub nest: &'a [NestIssue],
    pub shapes: &'a [ShapeIssue],
    /// 自前の行が切り抜く、相手の画像。
    pub own_clips: &'a [LentClip],
}

/// 相手ごとの記録を出す。相手はフォルダ 1 つを 1 つと数える。
pub(crate) fn log_lenders(load: &LenderLoad<'_>) {
    log_loaded(load);
    log_crowded(load.traced);
    log_unusable(load);
    log_refused(load);
    log_loops(load);
    log_pictures(load);
    log_own_clips(load);
    log_breakage(load);
    log_mistakes(load);
}

/// 読めた相手のフォルダ（`Traced.shells` の添字）ごとの、それを指す借り口の添字。
fn by_shell(traced: &Traced) -> BTreeMap<usize, Vec<usize>> {
    let mut shells: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (at, lender) in traced.lenders.iter().enumerate() {
        if let Ok(borrowed) = &lender.found {
            shells.entry(borrowed.shell).or_default().push(at);
        }
    }
    shells
}

pub(super) fn written(name: &LenderName) -> String {
    let ghost = name.ghost().map(|ghost| format!("{ghost}/"));
    format!("{}{}", ghost.unwrap_or_default(), name.shell())
}

/// 読んだ相手・無い番号・`seriko.dpi` の違い・上限で断ったサーフェス。
fn log_loaded(load: &LenderLoad<'_>) {
    let pixels = picture_pixels(load.atlas);
    let [all_unfit, all_over_lines] =
        [load.unfit, load.over_lines].map(|rows| rows.iter().collect::<BTreeSet<_>>());
    for (shell, entries) in by_shell(load.traced) {
        let read = &load.traced.shells[shell];
        let first = &load.traced.lenders[entries[0]];
        let Ok(located) = first.found.as_ref().map(|borrowed| &borrowed.located) else {
            continue;
        };
        let name = written(&first.name);
        let mut taken: BTreeSet<u32> = BTreeSet::new();
        let mut missing: BTreeSet<u32> = BTreeSet::new();
        let (mut unfit, mut over_lines) = (BTreeSet::new(), BTreeSet::new());
        for at in entries {
            let Ok(borrowed) = &load.traced.lenders[at].found else {
                continue;
            };
            let id = LenderId(at as u32 + 1);
            missing.extend(&borrowed.missing);
            for &n in &borrowed.used {
                let refused = (id, n);
                if all_unfit.contains(&refused) {
                    unfit.insert(n);
                } else if all_over_lines.contains(&refused) {
                    over_lines.insert(n);
                } else {
                    taken.insert(n);
                }
            }
        }
        tracing::info!(
            target: TARGET,
            event = "shell_lender_loaded",
            name = name.as_str(),
            borrower = first.borrower.0.as_str(),
            folder = %located.dir.display(),
            tier = ?located.tier,
            surfaces = taken.len(),
            pixels = pixels.get(&(shell as u32 + 1)).copied().unwrap_or(0),
            "shell: 借りる相手を読んだ"
        );
        if !missing.is_empty() {
            tracing::warn!(
                target: TARGET,
                event = "shell_lender_surface_missing",
                name = name.as_str(),
                surfaces = ?missing,
                "shell: 借りる相手に無い番号は使わない"
            );
        }
        if read.dpi != load.own_dpi {
            tracing::warn!(
                target: TARGET,
                event = "shell_lender_dpi_differs",
                name = name.as_str(),
                own = load.own_dpi,
                lender = read.dpi,
                "shell: seriko.dpi が違う相手の絵を原寸で取り込む"
            );
        }
        for (surfaces, limit) in [(unfit, "番号"), (over_lines, "写す行の数")] {
            if !surfaces.is_empty() {
                tracing::error!(
                    target: TARGET,
                    event = "shell_lender_too_large",
                    name = name.as_str(),
                    surfaces = ?surfaces,
                    limit,
                    "shell: 上限に届いたので借りたサーフェスを使わない"
                );
            }
        }
    }
}

/// 上限に届いたので断った借り口。初めの 1 つだけを書く。
fn log_crowded(traced: &Traced) {
    if let Some(crowded) = &traced.crowded {
        tracing::warn!(
            target: TARGET,
            event = "shell_lender_too_many",
            name = written(&crowded.name),
            borrower = crowded.borrower.as_str(),
            lenders = crowded.lenders,
            limit = crowded.limit,
            "shell: 借りる相手が多すぎるので、この後に見つけた相手を使わない。借りるシェルかスコープを減らすこと"
        );
    }
}

/// 画素の合計（絵の組ごと）。切り抜いた絵は元の絵と重なるので数えない。
fn picture_pixels(atlas: &AtlasTable) -> BTreeMap<u32, u64> {
    let mut pixels = BTreeMap::new();
    for id in (0..atlas.len() as u32).map(ElementId) {
        if !atlas.is_clipped_view(id) {
            let size = atlas.entry(id).original;
            *pixels.entry(atlas.key(id).set.0).or_default() +=
                u64::from(size.w) * u64::from(size.h);
        }
    }
    pixels
}

/// 見つからない相手と読めない相手。
fn log_unusable(load: &LenderLoad<'_>) {
    let mut seen: BTreeSet<(Vec<PathBuf>, String)> = BTreeSet::new();
    for lender in &load.traced.lenders {
        let Err(miss) = &lender.found else {
            continue;
        };
        let name = written(&lender.name);
        match miss {
            LenderMiss::NotFound(miss) => {
                if seen.insert((miss.searched.clone(), name.to_lowercase())) {
                    tracing::warn!(
                        target: TARGET,
                        event = "shell_lender_missing",
                        name = name.as_str(),
                        searched = ?miss.searched,
                        reason = miss.reason,
                        "shell: 借りる相手が見つからない"
                    );
                }
            }
            LenderMiss::Unreadable(unreadable) => {
                if seen.insert((vec![unreadable.path.clone()], String::new())) {
                    tracing::warn!(
                        target: TARGET,
                        event = "shell_lender_missing",
                        name = name.as_str(),
                        file = %unreadable.path.display(),
                        reason = unreadable.error.as_str(),
                        "shell: 借りる相手が読めない"
                    );
                }
            }
        }
    }
}

pub(super) fn fault_reason(fault: LentFault) -> &'static str {
    match fault {
        LentFault::NumericSharedKey => "頭の無い surface.alias の鍵が数字だけ",
        LentFault::NumericBulkPrefix => "まとめ書きの * の前が数字だけ",
        LentFault::BareSharedBulk => "頭の無い surface.alias に鍵が * だけのまとめ書き",
        LentFault::AbsolutePath => "相手の名前が絶対パス",
        LentFault::RelativePath => "相手の名前が . か .. を含む",
        LentFault::TooManySlashes => "相手の名前の / が 2 つ以上",
        LentFault::SideInHeading => "見出しの番号に側が書かれている",
        LentFault::BlankInHeading => "見出しの語と相手の名前が , でなく空白で区切られている",
        LentFault::NameOfLent => "相手だけを指す見出しに name が書かれている",
        LentFault::NotAName => "相手の名前がフォルダ名にならない",
    }
}

pub(super) const SELF_REFERENCE: &str = "相手の名前が借りる側のシェル自身を指す";

/// 断った行と行き先。合成シェルのものは `warn!`、相手の中のものは `debug!`。
fn log_refused(load: &LenderLoad<'_>) {
    macro_rules! refused {
        ($level:ident, $text:expr, $reason:expr $(, $lender:ident)?) => {
            tracing::$level!(
                target: TARGET,
                event = "shell_lender_line_refused",
                $($lender = %$lender.display(),)?
                text = $text,
                reason = $reason,
                "shell: 借りる書き方を断った"
            )
        };
    }
    for row in load.refused {
        refused!(warn, row.text.as_str(), fault_reason(row.fault));
    }
    for read in &load.traced.shells {
        let folder = &read.dir;
        for row in &read.lent.refused {
            refused!(debug, row.text.as_str(), fault_reason(row.fault), folder);
        }
    }
    for (borrower, text) in &load.traced.selves {
        if *borrower == load.traced.own {
            refused!(warn, text.as_str(), SELF_REFERENCE);
        } else {
            refused!(debug, text.as_str(), SELF_REFERENCE);
        }
    }
    for (writer, text, reason) in &load.traced.refused_pictures {
        if *writer == load.traced.own {
            refused!(warn, text.as_str(), *reason);
        } else {
            let folder = Path::new(writer);
            refused!(debug, text.as_str(), *reason, folder);
        }
    }
}

/// まとめ書きの輪と、相手をまたいで戻るサーフェスの輪。同じシェルの組は 1 行だけにする。
fn log_loops(load: &LenderLoad<'_>) {
    let traced = load.traced;
    let shell_of = |at: usize| {
        let borrowed = traced.lenders[at].found.as_ref().ok();
        borrowed.map(|borrowed| borrowed.shell)
    };
    let shells_in = |ring: &[usize]| ring.iter().map(|&at| shell_of(at)).collect::<BTreeSet<_>>();
    let names_in = |ring: &[usize]| {
        let names = ring.iter().chain(ring.first());
        let names: Vec<String> = names.map(|&at| written(&traced.lenders[at].name)).collect();
        names.join(" → ")
    };
    let mut seen = BTreeSet::new();
    for ring in &traced.loops {
        if !seen.insert(shells_in(ring)) {
            continue;
        }
        tracing::warn!(
            target: TARGET,
            event = "shell_lender_cycle",
            shells = names_in(ring),
            "shell: まとめ書きをたどると戻るので、戻る参照を使わない"
        );
    }
    for mut ring in surface_loops(load) {
        ring.dedup_by_key(|at| shell_of(*at));
        if ring.len() > 1 && shell_of(ring[0]) == shell_of(ring[ring.len() - 1]) {
            ring.pop();
        }
        if ring.len() > 1 && seen.insert(shells_in(&ring)) {
            tracing::warn!(
                target: TARGET,
                event = "shell_lender_cycle",
                shells = names_in(&ring),
                "shell: 借りたサーフェスをたどると戻るので、戻る参照を使わない"
            );
        }
    }
}

/// 借りたサーフェスだけを通る輪（`Traced.lenders` の添字の並び）。
fn surface_loops(load: &LenderLoad<'_>) -> Vec<Vec<usize>> {
    let nest = load.nest.iter().filter_map(|issue| match issue {
        NestIssue::Cycle {
            surface, target, ..
        } => Some((*surface, *target)),
        NestIssue::MissingTarget { .. } => None,
    });
    let shapes = load.shapes.iter().filter_map(|issue| match issue {
        ShapeIssue::Cycle {
            surface, target, ..
        } => Some((*surface, *target)),
        _ => None,
    });
    let lenders = load.world.lenders();
    let lent = |id| lenders.lent(id).map(|(lender, _)| lender.0 as usize - 1);
    let cycle: BTreeSet<(u32, u32)> = nest
        .chain(shapes)
        .filter(|&(from, to)| lent(from).is_some() && lent(to).is_some())
        .collect();
    let ends = cycle.iter().flat_map(|&(from, to)| [from, to]);
    let nodes: Vec<u32> = ends.collect::<BTreeSet<_>>().into_iter().collect();
    let edges: Vec<Vec<usize>> = nodes
        .iter()
        .map(|&id| {
            let to = cycle.range((id, 0)..=(id, u32::MAX));
            to.filter_map(|(_, to)| nodes.binary_search(to).ok())
                .collect()
        })
        .collect();
    let rings = rings(&edges).into_iter();
    rings
        .map(|ring| ring.into_iter().filter_map(|n| lent(nodes[n])).collect())
        .collect()
}

/// 自前の行が相手の画像と重ならない矩形で切り抜いたもの。焼く段は合成シェル自身の絵だけを記録する。
fn log_own_clips(load: &LenderLoad<'_>) {
    for own in load.own_clips {
        let set = set_of(load.world.lenders(), own.picture.lender());
        let picture = load.atlas.resolve(set, own.picture.as_str());
        let at = own.picture.lender().0 as usize - 1;
        if !own.clip.is_empty()
            && picture.is_some_and(|picture| load.atlas.clipped(picture, own.clip).is_none())
        {
            tracing::warn!(
                target: TARGET,
                heading = &*own.heading,
                element = own.element,
                name = written(&load.traced.lenders[at].name),
                file = own.picture.as_str(),
                clip = ?own.clip,
                "shell: element定義の --clipping の矩形が相手の画像と重ならないので描かない"
            );
        }
    }
}

/// 相手の読めない絵（`element` も `region` も、相手 1 つにつき 1 行）。
///
/// 相手から借り返した合成シェル自身の絵は、合成シェルの記録が出すので数えない。
fn log_pictures(load: &LenderLoad<'_>) {
    let mut pictures: BTreeMap<usize, BTreeSet<PathBuf>> = BTreeMap::new();
    for &(set, error) in load.bake_errors {
        let BakeError::Decode(DecodeError::NotFound { path } | DecodeError::Decode { path, .. }) =
            error;
        let files = pictures.entry(set.0 as usize).or_default();
        files.insert(path.clone());
    }
    for (file, _) in load.regions {
        let set = set_of(load.world.lenders(), file.lender()).0 as usize;
        let path = load.dirs[set].dir.join(file.as_str());
        pictures.entry(set).or_default().insert(path);
    }
    let shells = by_shell(load.traced);
    for (set, files) in pictures {
        let Some(entries) = set.checked_sub(1).and_then(|shell| shells.get(&shell)) else {
            continue;
        };
        let borrowed = load.traced.lenders[entries[0]].found.as_ref();
        if borrowed.is_ok_and(|b| b.located.key == load.traced.own) {
            continue;
        }
        tracing::warn!(
            target: TARGET,
            event = "shell_lender_picture_unreadable",
            name = written(&load.traced.lenders[entries[0]].name),
            files = ?files,
            "shell: 借りる相手の絵が読めないので描かない"
        );
    }
}

/// 相手の surfaces のファイルの読みと、定義の崩れ。相手の作者の問題なので `debug!` に留める。
fn log_breakage(load: &LenderLoad<'_>) {
    for read in &load.traced.shells {
        let folder = read.dir.display();
        if read.files.read_split_file() {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                files = ?read.files.names,
                "shell: 分けた surfaces のファイルを含めて、この順に読んだ"
            );
        }
        for (path, error) in &read.files.skipped {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                path = %path.display(),
                error = %error,
                "shell: 分けた surfaces のファイルが開けないので飛ばして続ける"
            );
        }
        let surfaces = read.issues.iter();
        let surfaces = surfaces.map(|found| found.issue.message_in(&read.files.names[found.file]));
        let aliases = read.alias_issues.iter();
        let aliases = aliases.map(|issue| issue.message_in(ALIAS_TXT));
        for message in surfaces.chain(aliases) {
            tracing::debug!(target: TARGET, folder = %folder, "{message}");
        }
        for file in &read.outside {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                file = file.as_str(),
                "shell: フォルダの外を指す絵を使わない"
            );
        }
        for line in &read.undrawn {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                heading = line.heading.as_str(),
                element = line.element.as_str(),
                method = line.method.as_str(),
                "shell: areka が描けない描画メソッドの element定義を描かない"
            );
        }
        for (id, adopted, dropped) in &read.duplicates {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                surface_id = *id,
                adopted = adopted.as_str(),
                dropped = ?dropped,
                "shell: 同じ番号へ解決する面の画像が複数在る（ファイル名の辞書順で最小を採用）"
            );
        }
        for file in &read.overflow {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                file = file.as_str(),
                "shell: 数字が面の番号として大きすぎるので面の画像と認めない"
            );
        }
        if !read.shadowed.is_empty() {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                files = ?read.shadowed,
                "shell: 数字だけの element定義を、同じ名前の画像が在ってもサーフェスとして読んだ"
            );
        }
        if !read.unread_rows.is_empty() {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                rows = ?read.unread_rows,
                "shell: 借りる相手の descript.txt の読めない行を使わない"
            );
        }
        if let Some(SortOrder::Other(value)) = &read.shell.animation_sort {
            tracing::debug!(
                target: TARGET,
                folder = %folder,
                value = %value,
                "shell: animation-sort の値が ascend／descend でないので descend として組む"
            );
        }
    }

    // 借りたサーフェスは、相手の名前と相手での番号で書く。
    let lent = |surface| {
        let (lender, n) = load.world.lenders().lent(surface)?;
        let entry = load.traced.lenders.get(lender.0 as usize - 1)?;
        Some((written(&entry.name), n))
    };
    // 写した先の指す番号は代わりの番号なので、相手の定義の側の番号を書く。
    let missing_targets = |surface| -> Option<BTreeSet<u32>> {
        let (lender, n) = load.world.lenders().lent(surface)?;
        let entry = load.traced.lenders.get(lender.0 as usize - 1)?;
        let read = &load.traced.shells[entry.found.as_ref().ok()?.shell];
        let rows = read.dangling.range((n, 0)..=(n, u32::MAX));
        Some(rows.map(|&(_, target)| target).collect())
    };
    let dangling: BTreeSet<u32> = load.dangling.iter().map(|&(surface, _)| surface).collect();
    for surface in dangling {
        if let (Some((name, n)), Some(targets)) = (lent(surface), missing_targets(surface))
            && !targets.is_empty()
        {
            tracing::debug!(
                target: TARGET,
                name,
                surface_id = n,
                targets = ?targets,
                "shell: コマの相手の面が宣言も画像も無い（描かずに続行）"
            );
        }
    }
    for surface in load.world.surface_ids() {
        let Some((name, n)) = lent(surface) else {
            continue;
        };
        let elements = load.world.surface(surface).into_iter();
        for element in elements.flat_map(|master| &master.elements) {
            let set = set_of(load.world.lenders(), element.path.lender());
            let picture = load.atlas.resolve(set, element.path.as_str());
            let is_own = |own: &LentClip| {
                (own.element, Some(own.clip), &own.picture)
                    == (element.layer, element.clip, &element.path)
            };
            // 自前の絵の分は、焼く段が記録する。
            if set != SetId(0)
                && let (Some(clip), Some(picture)) = (element.clip, picture)
                && !clip.is_empty()
                && load.atlas.clipped(picture, clip).is_none()
                && !load.own_clips.iter().any(is_own)
            {
                tracing::debug!(
                    target: TARGET,
                    name = name.as_str(),
                    surface_id = n,
                    element = element.layer,
                    file = element.path.as_str(),
                    ?clip,
                    "shell: element定義の --clipping の矩形が画像と重ならないので描かない"
                );
            }
        }
    }
    let own = own_nests(load);
    for issue in load.nest.iter().filter(|issue| !is_own_nest(&own, issue)) {
        if let Some((name, n)) = lent(nest_surface(issue)) {
            match issue {
                NestIssue::MissingTarget { element, .. } => tracing::debug!(
                    target: TARGET,
                    name,
                    surface = n,
                    element = *element,
                    "shell: element定義が指したサーフェスが無いので置かない"
                ),
                NestIssue::Cycle { element, .. } => tracing::debug!(
                    target: TARGET,
                    name,
                    surface = n,
                    element = *element,
                    "shell: element定義の参照が循環するので、先祖へ戻る参照を置かない"
                ),
            }
        }
    }
    for issue in load
        .shapes
        .iter()
        .filter(|issue| !is_own_shape(load, issue))
    {
        let Some((name, n)) = shape_surface(issue).and_then(lent) else {
            continue;
        };
        match issue {
            ShapeIssue::Cycle {
                animation, pattern, ..
            } => tracing::debug!(
                target: TARGET,
                name,
                surface_id = n,
                animation_id = *animation,
                pattern = *pattern,
                "shell: pattern の参照が循環するので、先祖へ戻る参照を置かない"
            ),
            ShapeIssue::UndrawnPattern {
                animation,
                pattern,
                method,
                ..
            } => tracing::debug!(
                target: TARGET,
                name,
                surface_id = n,
                animation_id = *animation,
                pattern = *pattern,
                method = %method,
                "shell: areka が描けない描画メソッドの pattern を描かない"
            ),
            ShapeIssue::UnknownAnimationSort { .. } => {}
        }
    }
}

/// 入れ子の報告の親のサーフェス。
pub(crate) fn nest_surface(issue: &NestIssue) -> u32 {
    match issue {
        NestIssue::MissingTarget { surface, .. } | NestIssue::Cycle { surface, .. } => *surface,
    }
}

/// 形の誤りのサーフェス（シェル全体の欄なら `None`）。
pub(crate) fn shape_surface(issue: &ShapeIssue) -> Option<u32> {
    match issue {
        ShapeIssue::Cycle { surface, .. } | ShapeIssue::UndrawnPattern { surface, .. } => {
            Some(*surface)
        }
        ShapeIssue::UnknownAnimationSort { .. } => None,
    }
}

#[cfg(test)]
#[path = "shell_weave_log_tests.rs"]
mod tests;
