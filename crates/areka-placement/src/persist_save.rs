//! 記憶への送り口（[`PersistWiring`]・[`persist_entries`]・[`forget_entries`]）と、送る束へ足す
//! 隣り合いの印・並べ終えた時点の保存（[`persist_unremembered_char_positions`]）。
//! `persist.rs` から分けた兄弟のファイルで、公開の道は `persist::` のまま。

use std::collections::BTreeSet;

use areka_sylphya::{PersistKey, PersistScope, SylphyaPublisher};
use bevy_ecs::world::World;
use tracing::{debug, info, warn};
use wintf::ecs::WindowPos;

use super::super::chain_finalize::{AdjacencyMark, ChainRect, ScriptPlaced, judge_adjacency};
use super::super::chain_realign::snapshot_char_rects;
use super::super::chain_rule::{ChainRule, ChainView};
use super::super::first_show::awaits_first_show;
use super::super::follow::{Anchored, origin_position};
use super::super::resolver::{Anchor, PointPx, SizePx};
use super::super::seat::{GhostSeatId, in_seat_map, seat_ghost_name};
use super::super::seat_windows::{seat_state, seat_windows};
use super::super::spawn::GhostWindows;
use super::super::sticky_group_ledger::StickyGroupLedger;
use super::{
    RestoredPositionsClamped, adjacency_entry, char_pos_entries, char_pos_to_origin_x,
    saved_form_anchor,
};

// ---------------------------------------------------------------------------
// State Management（PersistWiring）＋保存投函ヘルパ
// ---------------------------------------------------------------------------

/// UI スレッド常駐の保存投函口（席ごとに `GhostSeatMap<PersistWiring>`（NonSend）へ置く）。
///
/// [`SylphyaPublisher`] は `Clone + Send`（内部 `std::sync::mpsc::Sender`）だが `Sync` を仮定せず、
/// UI スレッド専有の規律とも一致するため **NonSend** リソースとして World に持たせる。書く呼び手 3 か所（`persist` のモジュールの doc に並べる。2 か所は [`persist_entries`]、
/// 並べ終えた時点の保存はその本体 `send_entries`）が、この publisher の clone 送信端から保存 entries を
/// 投函する（[`forget_entries`] も同じ）。
pub struct PersistWiring {
    /// sylphya アクターへの変異投函の送信端（`persist_put` の fire-and-forget 投函に用いる）。
    pub publisher: SylphyaPublisher,
}

/// 保存 entries を Ghost 永続スコープへ write-through 投函するフック用ヘルパ。
///
/// 席の [`PersistWiring`] を引き、存在すれば
/// [`SylphyaPublisher::persist_put`]`(PersistScope::Ghost, entries)` を呼ぶ（**Ghost スコープ固定**＝
/// 当該ゴーストスコープのみ）。`persist_put` は fire-and-forget（reply なし）で**非ブロッキング**
/// ——UI スレッドに同期 IO を持ち込まない（write-through の実 IO 確定は sylphya アクタースレッドの領分・
/// commit 失敗は sylphya が `error!`＋`Degraded` に縮退し旧状態を破壊しない）。
///
/// [`PersistWiring`] 不在（例: fallback boot 経路が挿入しなかった場合）は `debug!` ＋ **no-op**で、
/// **panic しない**。`world` は共有参照で足りる（NonSend の読取のみ）——
/// DragEnd フックは `&mut World` を保持するが `&World` へ暗黙 reborrow して渡せる。
pub fn persist_entries(world: &World, seat: GhostSeatId, entries: Vec<(PersistKey, String)>) {
    send_entries(world, seat, entries, &BTreeSet::new(), None);
}

/// [`persist_entries`] の本体。寄せた起動で古い記憶の印を外したら、外したスコープのうち `logged`
/// （呼び手がもう記録した組）に無いものを 1 行に残す（同じ決めを 2 行にしない）。`chain` は呼び手が
/// もう組んだ鎖の見方（`None` なら印を足すときにここで組む）。
fn send_entries(
    world: &World,
    seat: GhostSeatId,
    entries: Vec<(PersistKey, String)>,
    logged: &BTreeSet<usize>,
    chain: Option<&ChainRule>,
) {
    let Some(wiring) = in_seat_map::<PersistWiring>(world, seat) else {
        debug!(
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            entry_count = entries.len(),
            "PersistWiring 不在: 保存投函を no-op（fallback boot 経路の縮退・6.2）"
        );
        return;
    };
    // 印と古い記憶の判定は、実際に書く位置だけから決める。
    let mut entries = entries;
    let mut seated = drop_osuwari_keys(world, seat, &mut entries);
    // 位置を書く束には触れる組の隣り合いの印を足す（書く時機は足さない）。
    let skip = clamped_old_memory(world, seat, &entries);
    let mut entries = adjacency_marks_with(world, seat, entries, chain);
    let mut dropped = BTreeSet::new();
    entries.retain(|(key, _)| match key {
        PersistKey::WindowAdjacent { scope } if skip.contains(&(*scope as usize)) => {
            dropped.insert(*scope as usize);
            false
        }
        _ => true,
    });
    dropped.retain(|scope| !logged.contains(scope));
    if !dropped.is_empty() {
        info!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scopes = ?dropped,
            "記憶の位置を寄せて表示した起動なので、古い記憶へ隣り合いの印を書き足さない"
        );
    }
    // 足した印にもお座りの窓のスコープの印が混ざりうる（書いた窓の鎖の次の窓）。
    seated.extend(drop_osuwari_keys(world, seat, &mut entries));
    if !seated.is_empty() {
        info!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            keys = ?seated,
            "お座りの窓の位置と隣り合いの印は記憶へ書かない"
        );
    }
    if entries.is_empty() {
        return;
    }
    wiring.publisher.persist_put(PersistScope::Ghost, entries);
}

/// 書き込みの時点でお座りの窓のスコープの位置と隣り合いの印の鍵を束から外し、外した鍵を返す
/// （記憶にある前の値は消さない）。
fn drop_osuwari_keys(
    world: &World,
    seat: GhostSeatId,
    entries: &mut Vec<(PersistKey, String)>,
) -> BTreeSet<String> {
    let mut dropped = BTreeSet::new();
    let Some(ghost_windows) = seat_windows(world, seat) else {
        return dropped;
    };
    entries.retain(|(key, _)| {
        let (PersistKey::WindowPos { scope, .. } | PersistKey::WindowAdjacent { scope }) = key
        else {
            return true;
        };
        let seated = ghost_windows
            .char_window(*scope as usize)
            .and_then(|entity| world.get::<Anchored>(entity))
            .is_some_and(|anchored| match anchored.0 {
                Anchor::Osuwari => true,
                Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right | Anchor::Free => false,
            });
        if seated {
            dropped.insert(key.to_canonical_key());
        }
        !seated
    });
    dropped
}

/// 記憶の位置を寄せて表示した起動（[`RestoredPositionsClamped`]）で、印の無い古い記憶のスコープの
/// うち `entries` が位置を書かないもの。並びは寄せた矩形なので、
/// [`persist_entries`] はこのスコープの印を束から外す。寄せずに起動した回は空。
// shortcut: 古い記憶かは起動の時点の台帳で決めるので、この起動でドラッグして印を書いたスコープも、
// 後で隣の窓を動かしたときは印を書き直さない。困る例が出たら、書いたスコープを台帳から外す。
fn clamped_old_memory(
    world: &World,
    seat: GhostSeatId,
    entries: &[(PersistKey, String)],
) -> BTreeSet<usize> {
    let clamped = seat_state::<RestoredPositionsClamped>(world, seat).is_some_and(|c| c.0);
    let Some(ghost_windows) = seat_windows(world, seat).filter(|_| clamped) else {
        return BTreeSet::new();
    };
    ghost_windows
        .scopes()
        .filter(|&scope| {
            is_unmarked_old_memory(ghost_windows, scope)
                && !entries.iter().any(|(key, _)| {
                    matches!(key, PersistKey::WindowPos { scope: s, .. } if *s as usize == scope)
                })
        })
        .collect()
}

/// 記憶から戻したスコープ 1 以上で、覚えた印が無いもの＝印の無い古い記憶。
fn is_unmarked_old_memory(ghost_windows: &GhostWindows, scope: usize) -> bool {
    scope >= 1
        && ghost_windows.default_char_pos(scope).is_none()
        && ghost_windows.remembered_adjacency(scope).is_none()
}

/// 記憶から `keys` を消す送り口（[`persist_entries`] の兄弟・Ghost スコープ固定・fire-and-forget）。
///
/// [`PersistWiring`] 不在は [`persist_entries`] と同じく `debug!` ＋ no-op。消す鍵に隣り合いの印は
/// 足さない（位置を書かないので印の時機ではない）。
pub fn forget_entries(world: &World, seat: GhostSeatId, keys: Vec<PersistKey>) {
    let Some(wiring) = in_seat_map::<PersistWiring>(world, seat) else {
        debug!(
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            key_count = keys.len(),
            "PersistWiring 不在: 鍵を消す投函を no-op（fallback boot 経路の縮退・6.2）"
        );
        return;
    };
    wiring.publisher.persist_remove(PersistScope::Ghost, keys);
}

/// 送る束に窓の位置の鍵（[`PersistKey::WindowPos`]）があれば、触れる組（スコープ k の組と、k より
/// 上の番号で鎖に入る一番近いスコープの組）の隣り合いの印をスコープ n（組の後ろ側）の鍵で束の後ろへ足す。束の中身（位置の値を
/// 含む）は変えない。
///
/// 印は書く時点の画面の並び（各キャラ窓の [`WindowPos`]）で、鎖の規則（`chain_rule`）で決める:
/// n が組（[`StickyGroupLedger`]）に入っているか左右の辺のスコープなら `none`、そうでなければ鎖の
/// 前の窓との [`judge_adjacency`] の結果（隙間 0 だけが隣り合い）。
/// 辺かどうかは、次の起動でも効く descript の値で決める（[`ChainView::Saved`]。台本の
/// 吸着はその回かぎりで、次の起動の読み手の組と合わなくなる）。辺のスコープの隣に付けた窓の並びは
/// 印に残らない（印は鎖の前の窓との組だけ）。鎖の前の窓が無ければログなしで飛ばし、矩形の読めない窓に
/// 触れる組は印を書かず `warn!` を出す。窓の一式（[`GhostWindows`]）そのものが無いときは印を足さず
/// `debug!` を出す。束にもう有る印の鍵は足さない（同じ画面の並びから決めるので値は同じ・1 つにまとめる）。
///
/// `chain` は呼び手がもう組んだ鎖の見方で、`None` なら位置の鍵があるときだけここで組む（1 回の
/// 保存で descript の読めない値の `warn!` を重ねない）。
fn adjacency_marks_with(
    world: &World,
    seat: GhostSeatId,
    mut entries: Vec<(PersistKey, String)>,
    chain: Option<&ChainRule>,
) -> Vec<(PersistKey, String)> {
    let written: BTreeSet<usize> = entries
        .iter()
        .filter_map(|(key, _)| match key {
            PersistKey::WindowPos { scope, .. } => Some(*scope as usize),
            _ => None,
        })
        .collect();
    if written.is_empty() {
        return entries;
    }
    let built;
    let chain = match chain {
        Some(chain) => chain,
        None => {
            built = saved_chain(world, seat);
            &built
        }
    };
    let touched = written
        .iter()
        .flat_map(|&k| std::iter::once(k).chain(chain.next(ChainView::Saved, k)))
        .collect();
    push_adjacency_marks(world, seat, &mut entries, touched, chain);
    entries
}

/// テストの口: 鎖の見方をここで組む [`adjacency_marks_with`]。
#[cfg(test)]
pub(super) fn with_adjacency_marks(
    world: &World,
    seat: GhostSeatId,
    entries: Vec<(PersistKey, String)>,
) -> Vec<(PersistKey, String)> {
    adjacency_marks_with(world, seat, entries, None)
}

/// 印を決める鎖の見方（[`ChainRule`]。辺のスコープかは [`ChainView::Saved`]＝次の起動でも効く
/// descript の揃え方で決め、印は隙間 0 の隣り合いで決める）。並べ直しの材料が無ければ全スコープを
/// 下端として見て、その決めを `debug!` 1 行に残す。
fn saved_chain(world: &World, seat: GhostSeatId) -> ChainRule {
    let chain = ChainRule::of_ghost_windows(world, seat);
    if !chain.has_basis() {
        debug!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "隣り合いの印: 並べ直しの材料（DefaultPlacementBasis）が無いので、全スコープを下端として印を判じる"
        );
    }
    chain
}

/// 組（鎖の前の窓, n）ごとに書く時点の画面の並びから印を決め、スコープ n の鍵で束の後ろへ足し、
/// 足した印を返す（[`adjacency_marks_with`] と古い記憶の書き足しが共有する唯一の決め方）。
/// 決め方と飛ばし方は [`adjacency_marks_with`] の説明のとおり。
fn push_adjacency_marks(
    world: &World,
    seat: GhostSeatId,
    entries: &mut Vec<(PersistKey, String)>,
    pairs: BTreeSet<usize>,
    chain: &ChainRule,
) -> Vec<(usize, AdjacencyMark)> {
    let mut added = Vec::new();
    if pairs.is_empty() {
        return added;
    }
    let Some(ghost_windows) = seat_windows(world, seat) else {
        debug!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            pair_count = pairs.len(),
            "隣り合いの印: 窓の一式（GhostWindows）が無いので印を書かない"
        );
        return added;
    };
    let in_set: BTreeSet<usize> = ghost_windows.scopes().collect();
    let rects = snapshot_char_rects(world, seat);
    let rect = |scope: usize| -> Option<ChainRect> {
        rects.iter().find(|(s, _)| *s == scope).map(|(_, r)| *r)
    };
    let ledger = seat_state::<StickyGroupLedger>(world, seat);
    for n in pairs {
        if n == 0 || !in_set.contains(&n) {
            continue;
        }
        if entries
            .iter()
            .any(|(key, _)| *key == PersistKey::WindowAdjacent { scope: n as u32 })
        {
            continue;
        }
        let mark = if ledger.is_some_and(|l| l.group_of(n as u32).is_some())
            || !chain.joins(ChainView::Saved, n)
        {
            AdjacencyMark::Separate
        } else {
            // 鎖の前の窓。無ければ n は鎖の頭で、印を持たない。
            // shortcut: 辺のスコープの隣に付けた窓の並びは印に残らない（印は鎖の前の窓との組だけ）。
            // 覚えるなら、印に相手のスコープを書き足す（保存の形と sylphya の読みが変わる）。
            let Some(p) = chain.prev(ChainView::Saved, n) else {
                continue;
            };
            let (Some(prev), Some(cur)) = (rect(p), rect(n)) else {
                let unreadable = if rect(n).is_none() { n } else { p };
                warn!(
                    target: "areka::persist::save",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    scope = unreadable,
                    pair_scope = n,
                    "隣り合いの印: キャラ窓の位置か大きさが読めないので、この組の印は書かない"
                );
                continue;
            };
            AdjacencyMark::from_adjacency(judge_adjacency(prev, cur))
        };
        entries.push(adjacency_entry(n as u32, mark));
        added.push((n, mark));
    }
    added
}

/// 並べ終えた時点の保存。
///
/// 起動の最後の並べ直しが済んだ直後と、既定の位置への並べ直し（`reset_pos` の
/// `reset_window_positions`）の後に呼ばれ、記憶に位置が無いキャラクター窓の位置を記憶へ送る。
/// [`GhostWindows`] に居る全スコープを昇順に回り（数を決め打ちしない）、
/// 書くのは次の 4 つを満たすスコープだけ:
///
/// - スコープ 2 以降なら 1 度は表示した（[`ShownOnce`](super::super::first_show::ShownOnce)）。
///   未表示の窓の位置は初めての表示までの仮の位置なので書かない。
/// - 既定の位置 [`GhostWindows::default_char_pos`] が `Some`＝記憶に位置が無い。`None` は
///   記憶から戻したスコープで、位置は書き換えない（寄せ直して表示している場合を含む）。
///   ただし印の無い古い記憶には、画面の並びから決めた隣り合いの印だけを足す
///   （寄せた起動では足さない）。
/// - 今の位置（x・y）が既定の位置と同じ。違うのは並べ終える前にドラッグされた窓（ドラッグの
///   確定が書く）か、SHIORI の移動の指示で動いた窓（その回かぎり）で、どちらも書かない。
///   台本が縦にだけ動かした窓も見逃さないよう x・y の両方で比べる。システムの置き直しは既定の
///   位置を x・y とも一緒に運ぶので（`follow::window_move` の既定の位置の追随）、ふだんの流れで
///   書き漏れは起きない。
/// - 台本の印（`chain_finalize::ScriptPlaced`）が無い。台本の `\![move]` がちょうど既定の位置へ
///   置いた窓は位置では見分けられないので、並べ直しと同じく印で外す。
///
/// 位置は [`WindowPos`] の位置と大きさから読み、ドラッグの確定と同じ [`char_pos_to_origin_x`]
/// で下端の中央の x へ直す。送る鍵は [`PersistKey::WindowPos`] の x・y と、[`persist_entries`] が
/// 足す触れる組の隣り合いの印（寄せた起動の古い記憶の鍵は除く）と、
/// 上の古い記憶の印で、
/// 全スコープの分を 1 つの束にして [`persist_entries`] の本体で 1 回送る（待たない。書き込みの失敗は送った先が
/// 記録し、UI の側へは戻らない＝起動は続く）。読めない窓は `warn!` を出して飛ばし、
/// 残りを書く。書いた・書かなかったは target `areka::persist::save` に残す。
///
/// World は変えず（`&World`）、panic しない。戻す側の [`apply_restored_placements`] は
/// 純関数で World を持たないので、ここへは届かない（寄せ直した位置を書き戻さない構造を保つ）。
pub fn persist_unremembered_char_positions(world: &World, seat: GhostSeatId) {
    if in_seat_map::<PersistWiring>(world, seat).is_none() {
        // 結線は成り立ったが実行系が無い回。スコープごとの行は出さない。
        info!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "並べ終えた時点の保存: 記憶の送り口が無いので書かない"
        );
        return;
    }
    let Some(ghost_windows) = seat_windows(world, seat) else {
        // 並べ直しの直後には起きない（防御）。
        debug!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "並べ終えた時点の保存: GhostWindows が無いので書かない"
        );
        return;
    };

    let mut entries = Vec::new();
    let mut unmarked = BTreeSet::new();
    for scope in ghost_windows.scopes() {
        let Some(default_pos) = ghost_windows.default_char_pos(scope) else {
            if is_unmarked_old_memory(ghost_windows, scope) {
                unmarked.insert(scope);
            }
            info!(
                target: "areka::persist::save",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                "並べ終えた時点の保存: 記憶に位置があるので書かない"
            );
            continue;
        };
        let skip = |missing: &str| {
            warn!(
                target: "areka::persist::save",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                missing,
                "並べ終えた時点の保存: 読めないので飛ばす"
            );
        };
        let Some(entity) = ghost_windows.char_window(scope) else {
            skip("キャラ窓");
            continue;
        };
        if awaits_first_show(world, scope, entity) {
            info!(
                target: "areka::persist::save",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                "並べ終えた時点の保存: まだ 1 度も表示していない窓なので書かない"
            );
            continue;
        }
        let Some(window_pos) = world.get::<WindowPos>(entity) else {
            skip("WindowPos");
            continue;
        };
        let Some(pos) = window_pos.position else {
            skip("位置");
            continue;
        };
        if world.get::<ScriptPlaced>(entity).is_some() {
            info!(
                target: "areka::persist::save",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                "並べ終えた時点の保存: 台本が置いた窓なので書かない"
            );
            continue;
        }
        let current = PointPx { x: pos.x, y: pos.y };
        if current != default_pos {
            info!(
                target: "areka::persist::save",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                current_x = current.x, current_y = current.y,
                default_x = default_pos.x, default_y = default_pos.y,
                "並べ終えた時点の保存: 並べ終える前に動かされたので書かない"
            );
            continue;
        }
        let Some(size) = window_pos.size else {
            skip("大きさ");
            continue;
        };
        // 形は次の起動の読み戻しと同じ descript の向きで決める。
        let Some(anchor) = saved_form_anchor(world, entity) else {
            skip("揃え方");
            continue;
        };
        let char_size = SizePx {
            w: size.width,
            h: size.height,
        };
        // 既定の位置はずれに付いて動くので今の位置で比べ、書くのはずれを引いた元の位置。
        let saved =
            char_pos_to_origin_x(anchor, origin_position(world, entity, current), char_size);
        info!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            char_x = current.x, char_y = current.y,
            saved_x = saved.x, saved_y = saved.y,
            char_w = char_size.w,
            ?anchor,
            "並べ終えた時点の保存: 書いた"
        );
        entries.extend(char_pos_entries(scope as u32, saved));
    }
    // 記憶の位置を寄せて表示した起動の並びは記憶の並びと違うので、印を決めない。
    // 隣の窓の位置を書く束が足す印からは、送り口の本体が外す（ここで記録した組は重ねて記録しない）。
    let mut logged = BTreeSet::new();
    if !unmarked.is_empty()
        && seat_state::<RestoredPositionsClamped>(world, seat).is_some_and(|c| c.0)
    {
        info!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scopes = ?unmarked,
            "並べ終えた時点の保存: 記憶の位置を寄せて表示した起動なので、古い記憶へ隣り合いの印を書き足さない"
        );
        logged = std::mem::take(&mut unmarked);
    }
    if entries.is_empty() && unmarked.is_empty() {
        return;
    }
    // 鎖の見方は 1 回の保存で 1 度だけ組み、送り口の本体へも渡す（読めない値の warn! を重ねない）。
    let chain = saved_chain(world, seat);
    // 古い記憶には位置を書かず、画面の並びから決めた印だけを同じ束へ足す。
    for (scope, mark) in push_adjacency_marks(world, seat, &mut entries, unmarked, &chain) {
        info!(
            target: "areka::persist::save",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            scope,
            mark = %mark.as_str(),
            "並べ終えた時点の保存: 古い記憶に隣り合いの印だけを書き足した"
        );
    }
    if !entries.is_empty() {
        send_entries(world, seat, entries, &logged, Some(&chain));
    }
}
