//! 子のサーフェスの当たり判定の領域を親へ持ち込む。
//!
//! サーフェス S の持ち込み済みの列＝［子から持ち込む分（S の element定義の番号の昇順）］→
//! ［S に直接書かれた領域（転記の並び）］。当たり判定は列を後ろから見るので、S に直接書いた領域が
//! 最前・番号の大きい element定義の子が次になる。
//!
//! 子 C から持ち込む分は、C の持ち込み済みの列のうち S に直接書かれた領域と同じ名前でないものを、
//! 絵と同じに広げ・裏返して（[`crate::hit_map`]）element定義の X,Y だけずらした写し。C の列の並びは変えない。C の列は
//! C 自身の名前で孫の分を落とした結果なので、落とし方は段ごとに当てはまる。
//!
//! たどるのは element定義の辺だけで、合成（`plan.rs`）が飛ばす辺——面の表に無い番号・範囲を超える数・
//! 先祖へ戻る辺——からは持ち込まない。pattern定義の先からも持ち込まない。
//! 記録は出さない（無い番号と循環は [`crate::nesting::NestReport`] が報告する・広がりの予算が尽きたときと、
//! 根をまたいで持ち込む領域の数が [`IMPORT_BUDGET`] を越えたときの `error!` だけ出す）。

use std::collections::{HashMap, HashSet};

use areka_parsers::shell::Collision;
use bevy_ecs::prelude::Component;

use crate::budget::{Budget, VISIT_BUDGET, surface_rows};
use crate::fit::Fit;
use crate::hit_map::{RegionMap, placed};
use crate::lenders::log_surface;
use crate::nesting::ElementKind;
use crate::normalized::SurfaceMaster;
use crate::world::{EmoWorld, Records, SurfaceIndex};

/// 持ち込み済みの当たり判定の列（持ち込みが在るサーフェスにだけ付くコンポーネント）。
///
/// 引くのは [`EmoWorld::hit_regions`]（付いていなければ `SurfaceMaster.collisions`）と
/// [`EmoWorld::hit_region_maps`]。
#[derive(Debug, Clone, Default, PartialEq, Component)]
pub struct HitRegions {
    /// 奥から手前への領域の列。
    pub(crate) list: Vec<Collision>,
    /// `list` の番号と、その `region` の写し（番号の昇順）。
    pub(crate) maps: Vec<(usize, RegionMap)>,
}

impl HitRegions {
    /// 列の前（奥）から `n` 個を落とす。
    fn drop_far(&mut self, n: usize) {
        self.list.drain(..n);
        self.maps.retain_mut(|(at, _)| {
            let kept = *at >= n;
            *at = at.saturating_sub(n);
            kept
        });
    }
}

/// 面の表の全サーフェスを根に 1 回ずつ列を求め、持ち込みが在るサーフェスにだけ [`HitRegions`] を付ける
/// （[`EmoWorld::build_with_images`] の最後と、広げ・裏返した入れ子の行が在るシェルでは大きさの決まる
/// [`EmoWorld::bind_atlas`] の最後で呼ぶ）。持ち込みが 1 つも無いサーフェスには何も付けない。
/// 広がりの予算は根の面 1 つにつき 1 つ（尽きた記録は呼び出し 1 回に 1 行・`records` が `Quiet` なら出さない）。きれいに
/// 終わった面の覚え（[`HitMemo`]）は根の間で 1 つを共有する。根をまたいで持ち込む領域の数と、覚えに
/// 入れる列の長さの合計は、それぞれ [`IMPORT_BUDGET`] 1 つで数える（[`attach_hit_regions_limited`]）。
pub(crate) fn attach_hit_regions(emo: &mut EmoWorld, records: Records) {
    attach_hit_regions_limited(emo, records, IMPORT_BUDGET)
}

/// シェル全体で面に持ち込んで持ち続ける領域の数の上限。根ごとの広がりの予算は 1 つの根の
/// 仕事を抑えるだけで、面の数だけ同じ長さの列を持ち続ける。仮の値で、測り直しの候補。
pub(crate) const IMPORT_BUDGET: usize = 1 << 20;

/// [`attach_hit_regions`] の中身。`limit` は根をまたいで持ち込む領域の数の予算（本番は [`IMPORT_BUDGET`]・
/// テストは小さな数）。残りに収まらない根の面には持ち込みを付けず、後ろの根は残りで続ける（記録は初めの 1 度だけ
/// `error!`・以後は `debug!`・`records` が `Quiet` なら出さない）。覚えに入れる列の長さの合計も同じ
/// `limit` で抑える（[`HitMemo`]）。
pub(crate) fn attach_hit_regions_limited(emo: &mut EmoWorld, records: Records, limit: usize) {
    let mut left = limit;
    let mut found = Vec::new();
    let mut memo = HitMemo::new(limit);
    // 広がりの予算の `error!` は呼び出し 1 回に 1 行（2 根目からは黙らせる・他の読み込みの走査と同じ）。
    let mut reported = !records.emits();
    let mut over_reported = false;
    let lenders = emo.lenders();
    for id in emo.surface_ids() {
        let Some(master) = emo.surface(id) else {
            continue;
        };
        // 借りた面の記録は `debug!` なので、自前の面の「初めの 1 度」に数えない。
        let origin = lenders.origin(id);
        let walk_records = if origin.map_or(reported, |_| !records.emits()) {
            Records::Quiet
        } else {
            Records::Emit
        };
        let mut budget = Budget::with_records(VISIT_BUDGET, walk_records).naming(lenders);
        let regions = regions_of(emo, master, &mut budget, Some(&mut memo));
        reported |= origin.is_none() && budget.reported();
        // 列は［持ち込み］→［直接］なので、長さが違えば持ち込みが在る（根は領域を切り詰めない）。
        let imported = regions.list.len() - master.collisions.len();
        if imported > left {
            // 収まらない根だけを飛ばし、後ろの小さな根は残りで持ち込む。記録は初めの 1 度だけ `error!`。
            if !records.emits() {
                continue;
            }
            if origin.is_some() || !over_reported {
                over_reported |= origin.is_none();
                log_surface!(
                    origin,
                    error,
                    surface_id = id,
                    imported,
                    left,
                    budget = limit,
                    "持ち込む領域の数がシェル全体の予算を越えた: この面には持ち込みを付けない"
                );
            } else {
                tracing::debug!(
                    target: "areka_emo_compose",
                    surface_id = id,
                    imported,
                    left,
                    budget = limit,
                    "持ち込む領域の数がシェル全体の予算を越えた: この面には持ち込みを付けない"
                );
            }
            continue;
        }
        left -= imported;
        if imported > 0 {
            found.push((id, regions));
        }
    }
    let world = emo.world_mut();
    for (id, regions) in found {
        let Some(&entity) = world.resource::<SurfaceIndex>().0.get(&id) else {
            continue;
        };
        world.entity_mut(entity).insert(regions);
    }
}

/// きれいに終わった面（その下で先祖へ戻る辺を捨てず、予算にも断られなかった面）の、入る分と下で予算に数えた数と
/// 持ち込み済みの列。きれいに終わった面の下に循環は無いので、どの経路から入っても答えは同じ。
///
/// 覚えた列は根をまたいで持ち続けるので、覚えに入れる列の長さの合計を根をまたぐ 1 つの予算 `left` から引き、
/// 足りなくなったら以後は何も覚えない（覚えが無いときと同じく入り直すだけ＝答えと記録は変わらない）。
pub(crate) struct HitMemo {
    pub(crate) map: HashMap<u32, (usize, HitRegions)>,
    left: usize,
}

impl HitMemo {
    /// 覚えに入れる列の長さの合計が `limit` までの空の覚え。
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            map: HashMap::new(),
            left: limit,
        }
    }

    /// 面 `id` の答えを覚える。列の長さが残りを越えたら覚えず、以後も覚えない。
    fn insert(&mut self, id: u32, spent: usize, regions: &HitRegions) {
        let len = regions.list.len();
        if len > self.left {
            self.left = 0;
            return;
        }
        self.left -= len;
        self.map.insert(id, (spent, regions.clone()));
    }
}

/// 持ち込みの走査の段: 面と、element の読み位置と、その段で集めた列と、親の element定義の大きさと X,Y と、
/// きれいに終わるかと、この面に入る分（入る 1 ＋面の行）と段の下で予算に数えた数。
struct Level<'a> {
    master: &'a SurfaceMaster,
    /// `master` に直接書かれた領域の名前（段ごとに 1 度だけ作り、持ち込む 1 本ごとに引く）。
    names: HashSet<&'a str>,
    next: usize,
    out: HitRegions,
    fit: Option<Fit>,
    dx: i64,
    dy: i64,
    clean: bool,
    spent: usize,
}

/// `master` を根にした持ち込み済みの列。段のスタックで回し（先祖の確かめは経路の集合）、子の段が終わったら
/// 親に直接書かれた領域と同じ名前を除き、絵と同じに広げ・裏返し、element定義の X,Y を飽和で足して親の列へ足す。予算は入る面 1 つに
/// 「入る 1 ＋面の行の全部（[`surface_rows`]）」（足りなければ入らない）と、子の段から親へ渡す列の
/// 長さ（名前で除く前）を数える。渡す列を予算で切るときは奥（列の前＝持ち込みの奥）から落とし、直接の領域
/// （いちばん手前）を残す。
///
/// `memo` が在れば、きれいに終わった面の答えを覚え、後で同じ面に入るとき予算の残りが「入る分＋下で数えた
/// 数＋覚えた列の長さ」以上ならそれだけ一度に引いて覚えた答えを使う（足りなければ今どおり入る＝答えと記録は
/// 覚えが無いときと同じ）。
pub(crate) fn regions_of(
    world: &EmoWorld,
    master: &SurfaceMaster,
    budget: &mut Budget,
    mut memo: Option<&mut HitMemo>,
) -> HitRegions {
    let root = master.id;
    let mut on_path = HashSet::from([root]);
    let mut levels = vec![Level {
        master,
        names: names_of(master),
        next: 0,
        out: HitRegions::default(),
        fit: None,
        dx: 0,
        dy: 0,
        clean: true,
        spent: surface_rows(master).saturating_add(1),
    }];
    while let Some(level) = levels.last_mut() {
        let parent = level.master;
        // elements は element定義の番号の昇順・同じ番号は書いた順（SurfaceMaster の不変条件）。
        let row = level.next;
        if let Some(element) = parent.elements.get(row) {
            level.next += 1;
            let ElementKind::Surface(c) = element.kind else {
                continue;
            };
            if on_path.contains(&c) {
                level.clean = false;
                continue;
            }
            let Some(child) = world.surface(c) else {
                continue;
            };
            let fit = world.element_fit(parent.id, row);
            let (dx, dy) = element.transform.offset();
            if let Some((n, regions)) = memo.as_deref().and_then(|m| m.map.get(&c))
                && budget.take(n + regions.list.len())
            {
                level.spent = level.spent.saturating_add(n + regions.list.len());
                let child = regions.list.iter().cloned();
                import(
                    &mut level.out,
                    &level.names,
                    child,
                    &regions.maps,
                    fit,
                    (dx, dy),
                );
                continue;
            }
            let rows = surface_rows(child);
            if !budget.enter(rows, "hit_import", root) {
                level.clean = false;
                continue;
            }
            on_path.insert(c);
            levels.push(Level {
                master: child,
                names: names_of(child),
                next: 0,
                out: HitRegions::default(),
                fit,
                dx,
                dy,
                clean: true,
                spent: rows + 1,
            });
            continue;
        }
        // 段が尽きた: ［持ち込み］→［直接］の列にして親へ渡す（根なら答え）。
        let Some(mut done) = levels.pop() else {
            break;
        };
        on_path.remove(&done.master.id);
        // 根でなければ親へ渡す領域の数も予算から引き、足りない分は渡さない。
        let own = &done.master.collisions;
        let total = done.out.list.len() + own.len();
        let carried = if levels.is_empty() {
            total
        } else {
            budget.take_up_to(total, "hit_import", root)
        };
        done.clean &= carried == total;
        // 列は［持ち込み（奥）］→［直接（手前）］。切るときは奥から落とす。
        done.out.list.extend(own.iter().cloned());
        done.out.drop_far(total - carried);
        if done.clean
            && let Some(m) = memo.as_deref_mut()
        {
            m.insert(done.master.id, done.spent, &done.out);
        }
        let Some(up) = levels.last_mut() else {
            return done.out;
        };
        up.spent = up.spent.saturating_add(done.spent).saturating_add(carried);
        up.clean &= done.clean;
        import(
            &mut up.out,
            &up.names,
            done.out.list.into_iter(),
            &done.out.maps,
            done.fit,
            (done.dx, done.dy),
        );
    }
    HitRegions::default()
}

/// 面に直接書かれた領域の名前の集合。
fn names_of(master: &SurfaceMaster) -> HashSet<&str> {
    master.collisions.iter().map(|c| c.name.as_str()).collect()
}

/// 子の列 `list`（`region` の写しは `maps`）のうち親に直接書かれた領域の名前（`own`）と同じ名前でないものを、
/// 大きさと反転 `fit` で写し、element定義の X,Y を飽和で足して親の列 `out` へ足す。
fn import(
    out: &mut HitRegions,
    own: &HashSet<&str>,
    list: impl Iterator<Item = Collision>,
    maps: &[(usize, RegionMap)],
    fit: Option<Fit>,
    offset: (i64, i64),
) {
    let mut maps = maps.iter().peekable();
    for (at, region) in list.enumerate() {
        let map = maps
            .next_if(|(mapped, _)| *mapped == at)
            .map(|&(_, map)| map);
        if own.contains(region.name.as_str()) {
            continue;
        }
        let (shape, map) = placed(region.shape, map, fit, offset);
        out.maps.extend(map.map(|map| (out.list.len(), map)));
        out.list.push(Collision { shape, ..region });
    }
}

#[cfg(test)]
#[path = "hit_import_tests.rs"]
mod tests;
