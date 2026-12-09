//! 所有の鎖——**計画の受け口・帳簿・差分の純判断・後押しの選定・記録の唯一の出口**。
//!
//! ここに在るのは**判断だけ**であり、Win32 の呼び出しも World の走査も 1 つも無い（それは後続の
//! 適用系 `zorder_chain_apply` の担当である）。分けてあるのは、鎖の組み替えの導出を実機も
//! 実ディスプレイも無しに全分岐固定できる形にするためである。
//!
//! # 望む状態と現況の 2 つしか持たない
//!
//! 状態は [`ZOrderChainPlan`]（望む鎖・areka が公開する）と [`CrossOwnerLink`] の集合
//! （現況＝実際に OS へ書いた繋ぎ）の 2 つだけである。**OS の z 順そのものは
//! 状態として持たない**——持てば周期的な観測が要り、繰り返しの観測と是正へ逆戻りする。維持は
//! 「所有される窓は所有者より手前」という OS の不変条件へ委ねる。
//!
//! # areka の型は 1 つも載せない
//!
//! `wintf → areka` の import は禁止（既存規律）なので、鎖の型は**こちらで定義し areka が
//! 組む**。よって欄に載せられるのは Entity と HWND と正準表記の文字列だけであり、スコープや
//! 窓種別の知識は areka 側に閉じる。既存の `KeepDirectlyAbove` と同じ分界である。
//!
//! # 記録の出口をここへ集約する理由
//!
//! `tracing` の既定の出力先は**呼び出し元の module path** である。行を組む純関数
//! （[`zorder_chain_diag`](super::zorder_chain_diag)）の側からマクロを撃つと、出力先が
//! 行組立の層の名前になる。記録の関数を 1 つのファイルに集めて固定するために、
//! 鎖系 7 語の**マクロ呼出はこの 1 ファイルに集約**し、出力先を
//! `wintf::ecs::window::zorder_chain` の 1 本に揃える。
//!
//! 例外は保全語彙 2 語（`[zorder-group] applied`／`rejected`）で、記録は
//! `zorder_chain_diag.rs` に置いてある。出力先は `…::zorder_chain_diag` になるが、
//! 実機サインオフの `RUST_LOG` 指定 `wintf::ecs::window::zorder_chain=debug` は
//! **前方一致**でこれを点灯させ、`signoff-scan.ps1` は出力先の文字列を 1 つも読まない
//! （判定はタグの字面で行う）。2 つの住処が実際に分かれていることは
//! 兄弟テストが捕捉した行の出力先で固定している。

use std::collections::BTreeMap;

use super::window_handle::WindowHandle;
use crate::bindings::HWND;
use bevy_ecs::prelude::*;
use tracing::{debug, error, warn};

use super::zorder_chain_diag::{
    ChainSegment, ChainSkipReason, DetachReason, LinkRefusedReason, absent_line, contested_line,
    link_failed_line, link_refused_line, linked_line, pair_released_line, pair_restored_line,
    settled_line, skipped_line, unlink_failed_line, unlinked_line,
};
use super::{SetWindowPosCommand, WindowPos, ZOrder};

// ============================================================================
// 鎖の計画——areka が組み、wintf が適用する
// ============================================================================

/// 手前側の窓が奥側の窓に所有される 1 本の関係。
///
/// 向きを取り違えると鎖が逆さまになるため、欄の名前で向きを固定する——
/// `owned` が**手前**、`owner` が**奥**である（OS の不変条件「所有される窓は所有者より
/// 手前」がそのまま並びになる）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CrossEdge {
    /// 所有される窓（手前側）。
    pub owned: Entity,
    /// 所有する窓（奥側）。
    pub owner: Entity,
    /// この繋ぎが属する鎖の区間——台帳のグループ（`gN`・登記順）か、どのグループにも
    /// 属さないスコープの後方配置（`tail`）か。
    ///
    /// **記録のためだけの欄である**。所有関係を書く
    /// 手順はこの値を 1 度も読まない。それでも計画に載せるのは、区間を知っているのは
    /// 台帳を持つ側（areka）だけであり、鎖を適用する側からは**構造上復元できない**
    /// ためである——列は「グループの連結＋後方配置」に畳まれており、境界が消える。
    pub segment: ChainSegment,
}

/// 全窓の鎖 1 本ぶんの計画（areka が構築し、wintf が適用する）。
///
/// `members` はグループの連結（登記順・先に登記されたほど手前）＋未指定スコープの
/// 後方配置（スコープ ID 昇順）を、**実在する窓だけへ射影した**列である。
///
/// # 組の結び目との受け持ちの分け方
///
/// `members` は全窓を手前から並べた列であり、（バルーン, その `KeepDirectlyAbove` の相手）が
/// 連続する組は組の結び目が受け持つ（`cross_edges` に載らない）。連続しない組（逆転・
/// 非隣接）は、この計画が有効な間、鎖の適用系が結び目を外す（[`pair_released_by_any_chain`]）。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ChainPlan {
    /// 手前から奥へ並べた、実在する窓の Entity 列（射影後）。末尾が鎖の根。
    pub members: Vec<Entity>,
    /// 鎖が張る横断 edge（`members` の連続対のうち、同一スコープのペア対でないもの）。
    pub cross_edges: Vec<CrossEdge>,
    /// 窓が存在しなかった宣言要素——**宣言したグループの ID・種別の字・スコープの組**
    /// （`(0, 'b', 0)`／`(1, 's', 1)`。記録の材料）。
    ///
    /// 文字列で持たないのは、合成が毎フレーム走るからである。正準表記（`b0`）は
    /// 記録の行を組むときだけ作る（[`log_chain_absent`]）。
    ///
    /// ID を伴うのは、記録行（`[zorder-chain] absent group_id= element=`）が
    /// 「どのグループの宣言が空振りしたか」を単独で読めなければならないからである。
    /// 後方配置のスコープは誰も宣言していないので、ここには 1 度も現れない。
    pub absent: Vec<(u32, char, u32)>,
}

/// 鎖を見分ける鍵。wintf にとって意味は無く、鎖の持ち主（areka）が値を決める。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ZOrderChainKey(pub u64);

/// 鍵 1 つぶんの鎖の項目。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ChainEntry {
    /// 望む鎖。
    pub plan: ChainPlan,
    /// この鍵の内容が変わった（または付与を持ち越している）。
    pub dirty: bool,
    /// 窓ハンドル待ちの見送りを既に記録した。同じ待ちが続く間は記録を繰り返さない。
    pub carry_announced: bool,
}

/// areka が公開する「望む鎖」。wintf 側の唯一の受け口。
///
/// 鎖は鍵ごとに独立に持つ。表が空なら既定状態（指定ゼロ＝1 命令も出さない）。
#[derive(Resource, Default)]
pub struct ZOrderChainPlan {
    /// 鍵から鎖への表。
    pub chains: BTreeMap<ZOrderChainKey, ChainEntry>,
    /// 内容が変わったことを示す。適用系が読んだら false へ戻す。ただし窓ハンドル待ちの付与が
    /// 1 本でも残る巡は、書けた本数に依らず true へ戻す（持ち越し）。
    pub dirty: bool,
}

impl ZOrderChainPlan {
    /// 鍵の鎖を出す。`None` はその鍵を外す（ほかの鍵は残す）。
    pub fn publish(&mut self, key: ZOrderChainKey, plan: Option<ChainPlan>) {
        match plan {
            Some(plan) => {
                let entry = self.chains.entry(key).or_default();
                entry.plan = plan;
                entry.dirty = true;
            }
            None => {
                if self.chains.remove(&key).is_none() {
                    return;
                }
            }
        }
        self.dirty = true;
    }
}

/// 鎖 1 本だけを鍵 0 に載せた受け口（試験の組み立て用）。
#[cfg(test)]
pub(crate) fn one_chain_plan(chain: Option<ChainPlan>, dirty: bool) -> ZOrderChainPlan {
    let mut plan = ZOrderChainPlan::default();
    plan.publish(ZOrderChainKey(0), chain);
    for entry in plan.chains.values_mut() {
        entry.dirty = dirty;
    }
    plan.dirty = dirty;
    plan
}

/// 鎖が張った横断 edge の帳簿（**被所有側**の Entity に付く）。
///
/// 被所有側に付けるのは、`clear_window_owner` が被所有側だけを引数に取るからである
/// （撤去の主語と帳簿の住処が同じになる）。`owner_hwnd` は**張った時点で実際に書き込んだ
/// 値**であり、撤去の前に `GetWindow(GW_OWNER)` の現況と突き合わせるために控える——
/// 食い違うときに撤去すると、ペア機構が張り替えた繋ぎを誤って外し、バルーン直上
/// を壊す。
#[derive(Component, Clone, Copy, Debug)]
pub struct CrossOwnerLink {
    /// 張った鎖の鍵。差分はこの鍵の鎖とだけ比べ、鍵が表から消えたら外す。
    pub key: ZOrderChainKey,
    /// 所有する窓（奥側）の Entity。
    pub owner: Entity,
    /// 所有される窓（手前側）の窓ハンドル。
    pub owned_hwnd: WindowHandle,
    /// 張った時点で書き込んだ owner の窓ハンドル。撤去前の照合に使う。
    pub owner_hwnd: WindowHandle,
    /// 張った時点でこの繋ぎが属していた区間（撤去の記録に載せる）。
    ///
    /// 撤去は「グループが解けた」「窓が去った」といった、区間そのものが既に消えている
    /// 局面で起きる。そのとき望む鎖から区間を引くことはできないので、**張ったときの値を
    /// 帳簿が控える**。望む鎖が同じ繋ぎを別の区間へ付け替えたときは、実行環境を呼ばずに
    /// 控えだけを差し替える（適用系の帰属の更新）。
    pub segment: ChainSegment,
}

impl PartialEq for CrossOwnerLink {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.owner == other.owner
            && self.owned_hwnd.as_raw() == other.owned_hwnd.as_raw()
            && self.owner_hwnd.as_raw() == other.owner_hwnd.as_raw()
            && self.segment == other.segment
    }
}

impl Eq for CrossOwnerLink {}

// SAFETY: CrossOwnerLink は `owned_hwnd`・`owner_hwnd` の 2 つの WindowHandle を持つ。
// 作る: UI スレッド（FrameFinalize の `apply_zorder_chain` の `execute_ops`・`refresh_ledger_segments` が commands で入れる。
// `single_threaded_schedules` が 13 本のスケジュールを UI スレッドに固定し、係は `NonSendMarker` も取る）。使う: 同じ係だけ
// （`detach_cross_owner_links_for_departing`・`detach_one` が Win32 へ渡し、`plan_keyed_chain_ops` が写しを比べる。
// `par_iter`／`ComputeTaskPool` へ仕事を出さない）。捨てる: UI スレッド（`detach_one` が commands で外すか、窓の実体の despawn か、
// UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: HWND は所有も破棄の務めも伴わない窓の識別子の値で、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for CrossOwnerLink {}
// SAFETY: 共有の参照 `&CrossOwnerLink` を持つのは UI スレッドの `apply_zorder_chain` だけ（上と同じスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for CrossOwnerLink {}

// ============================================================================
// 差分の純判断——必ず「全ての撤去が先・全ての付与が後」
// ============================================================================

/// 鎖へ出すべき操作 1 つ。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ChainOp {
    /// 先に外す。
    Detach {
        /// 所有される窓（手前側）＝帳簿の住処。
        owned: Entity,
        /// 外す理由（記録に載る）。
        reason: DetachReason,
    },
    /// 次に張る。
    Attach {
        /// 所有される窓（手前側）。
        owned: Entity,
        /// 所有する窓（奥側）。
        owner: Entity,
    },
}

/// 望む edge 列と現況の帳簿から、出すべき操作列を導く（純関数）。
///
/// 返り値は必ず **すべての [`ChainOp::Detach`] が先・すべての [`ChainOp::Attach`] が後**
/// である。混ぜると、外す前に張った窓が
/// 一時的に 2 つの所有者を主張する形になり、途中状態で鎖が分岐する。
///
/// # ここで出る撤去の理由は 2 つだけ
///
/// - [`DetachReason::Teardown`]: 望む鎖にその窓の繋ぎがもう無い（解除・後方配置の撤去）
/// - [`DetachReason::Rechain`]: 同じ窓の相手が別の窓へ変わる（スプライス）
///
/// 残る 2 つは**この純関数では決まらない**——[`DetachReason::Departing`] は窓が去る事実
/// （帳簿より前の段で判る）、[`DetachReason::Diverged`] は撤去の直前に読んだ OS の現況と
/// 帳簿の食い違い（Win32 を読まないと判らない）であり、どちらも適用系が決める。
///
/// # 望む列に同じ窓が 2 度現れたら先頭に近い方だけを採る
///
/// 前提（`compose_chain` の不変条件）が満たされていればこの形は来ない。それでも
/// **構造で潰してある**のは、ここが「同じ窓へ 2 つの所有者を主張する」＝禁じている
/// 星形・分岐が生まれうる唯一の場所だからである。手前側を残すのは、鎖が手前から
/// 奥へ並ぶ列であり、先に現れた繋ぎの方が鎖の頭に近いためである。
pub(crate) fn plan_chain_ops(
    desired: &[CrossEdge],
    current: &[(Entity, CrossOwnerLink)],
) -> Vec<ChainOp> {
    // 同じ被所有側の重複は先頭を優先して畳む。
    let mut wanted: Vec<CrossEdge> = Vec::with_capacity(desired.len());
    for edge in desired {
        if wanted.iter().any(|kept| kept.owned == edge.owned) {
            continue;
        }
        wanted.push(*edge);
    }

    let wanted_owner_of = |owned: Entity| {
        wanted
            .iter()
            .find(|edge| edge.owned == owned)
            .map(|edge| edge.owner)
    };
    let held_owner_of = |owned: Entity| {
        current
            .iter()
            .find(|(recorded, _)| *recorded == owned)
            .map(|(_, link)| link.owner)
    };

    let mut ops: Vec<ChainOp> = current
        .iter()
        .filter_map(|(owned, link)| match wanted_owner_of(*owned) {
            Some(owner) if owner == link.owner => None,
            Some(_) => Some(ChainOp::Detach {
                owned: *owned,
                reason: DetachReason::Rechain,
            }),
            None => Some(ChainOp::Detach {
                owned: *owned,
                reason: DetachReason::Teardown,
            }),
        })
        .collect();

    ops.extend(wanted.iter().filter_map(|edge| {
        if held_owner_of(edge.owned) == Some(edge.owner) {
            return None;
        }
        Some(ChainOp::Attach {
            owned: edge.owned,
            owner: edge.owner,
        })
    }));

    ops
}

/// 鎖をまたいで同じ窓に触れたために張らない繋ぎ。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct LostEdge {
    /// 負けた鎖の鍵。
    pub key: ZOrderChainKey,
    /// 張らない繋ぎ。
    pub edge: CrossEdge,
    /// 取り合った窓。
    pub window: Entity,
    /// 窓を取った（小さい）鍵。
    pub winner: ZOrderChainKey,
}

/// 鍵つきの望む繋ぎと、鎖をまたいで負けた繋ぎ。
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct KeyedEdges {
    /// 張る繋ぎ（鍵の昇順・鎖の中は計画の順）。
    pub kept: Vec<(ZOrderChainKey, CrossEdge)>,
    /// 張らない繋ぎ。
    pub lost: Vec<LostEdge>,
}

/// 全部の鎖の望む繋ぎを集める（純関数）。
///
/// 同じ窓が 2 つの鎖の `members` に現れたら、小さい鍵の鎖が窓を取る。大きい鍵の鎖の繋ぎの
/// うち取られた窓に触れるもの（所有する側でもされる側でも）は張らない——張れば 1 つの窓が
/// 2 つの持ち主を主張するか、1 つの窓から鎖が枝分かれする。
pub(crate) fn keyed_edges(plan: &ZOrderChainPlan) -> KeyedEdges {
    fn taken_by(
        claimed: &[(Entity, ZOrderChainKey)],
        window: Entity,
    ) -> Option<(Entity, ZOrderChainKey)> {
        claimed.iter().find(|(w, _)| *w == window).copied()
    }
    let mut claimed: Vec<(Entity, ZOrderChainKey)> = Vec::new();
    let mut out = KeyedEdges::default();
    for (&key, entry) in &plan.chains {
        for edge in &entry.plan.cross_edges {
            match taken_by(&claimed, edge.owned).or_else(|| taken_by(&claimed, edge.owner)) {
                Some((window, winner)) => out.lost.push(LostEdge {
                    key,
                    edge: *edge,
                    window,
                    winner,
                }),
                None => out.kept.push((key, *edge)),
            }
        }
        for &window in &entry.plan.members {
            if taken_by(&claimed, window).is_none() {
                claimed.push((window, key));
            }
        }
    }
    out
}

/// 鍵ごとの差分を導く（純関数）。
///
/// 鍵ごとに、その鍵の望む繋ぎとその鍵の帳簿だけを [`plan_chain_ops`] で比べる。望む繋ぎに
/// 現れない鍵の帳簿（表から外れた鍵）は全部外す。返り値は鍵をまたいでも
/// **すべての撤去が先・すべての付与が後**である。
pub(crate) fn plan_keyed_chain_ops(
    kept: &[(ZOrderChainKey, CrossEdge)],
    current: &[(Entity, CrossOwnerLink)],
) -> Vec<ChainOp> {
    let mut keys: Vec<ZOrderChainKey> = kept
        .iter()
        .map(|(key, _)| *key)
        .chain(current.iter().map(|(_, link)| link.key))
        .collect();
    keys.sort();
    keys.dedup();

    let (mut detaches, mut attaches) = (Vec::new(), Vec::new());
    for key in keys {
        let desired: Vec<CrossEdge> = kept
            .iter()
            .filter(|(k, _)| *k == key)
            .map(|(_, edge)| *edge)
            .collect();
        let held: Vec<(Entity, CrossOwnerLink)> = current
            .iter()
            .filter(|(_, link)| link.key == key)
            .copied()
            .collect();
        for op in plan_chain_ops(&desired, &held) {
            match op {
                ChainOp::Detach { .. } => detaches.push(op),
                ChainOp::Attach { .. } => attaches.push(op),
            }
        }
    }
    detaches.extend(attaches);
    detaches
}

// ============================================================================
// 組の結び目の外しと結び直し——望む鎖が組の 2 枚を連続させない間だけ外す
// ============================================================================

/// 組の結び目を鎖のために外している印（バルーン窓＝`KeepDirectlyAbove` を持つ窓へ付く）。
///
/// 値を持たない——「外している」という事実だけを記録する。付ける・外すのは鎖の適用系だけ。
/// 公開到達性は鎖の適用系の引数に現れるためだけ（`OwnerEstablishFailed` と同じ）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PairReleased;

/// 1 本の鎖がこの組の結び目を外させるか（純関数・[`pair_released_by_any_chain`] の 1 本ぶん）。
///
/// 真になるのは、鎖が在り、バルーンとキャラクターの両方が `members` に居て、キャラクターが
/// バルーンのすぐ奥（次の要素）に居ないときだけ。
pub(crate) fn pair_released_by_chain(
    chain: Option<&ChainPlan>,
    balloon: Entity,
    peer: Entity,
) -> bool {
    let Some(chain) = chain else {
        return false;
    };
    let Some(at) = chain.members.iter().position(|e| *e == balloon) else {
        return false;
    };
    chain.members.contains(&peer) && chain.members.get(at + 1) != Some(&peer)
}

/// どれかの鎖がこの組の結び目を外させるか（純関数・判定の唯一の所在）。
///
/// 組の系（確立・維持・沈降の観測）と鎖の適用系はすべてこれを呼ぶ——1 本の鎖だけを見る所が
/// 残ると、ある鎖が外した組を別の所が張り直す往復が生まれる。
pub fn pair_released_by_any_chain(plan: &ZOrderChainPlan, balloon: Entity, peer: Entity) -> bool {
    plan.chains
        .values()
        .any(|entry| pair_released_by_chain(Some(&entry.plan), balloon, peer))
}

/// 組 1 つの現況（鎖の適用系が World から集める）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PairState {
    /// バルーン（`KeepDirectlyAbove` を持つ窓）。
    pub balloon: Entity,
    /// その相手のキャラクター。
    pub peer: Entity,
    /// [`PairReleased`] が付いているか。
    pub released: bool,
}

/// 組へ出すべき操作 1 つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PairOp {
    /// 結び目を外し、印を付ける（結び目が張られていなければ印だけ）。
    Release { balloon: Entity, peer: Entity },
    /// 印を外し、結び目を張り直す（張れなければ印だけ外す）。
    Restore { balloon: Entity, peer: Entity },
}

/// 組の現況と望む鎖から操作列を導く（純関数）。
///
/// 全部の [`PairOp::Release`] が先・全部の [`PairOp::Restore`] が後で、各群の中はバルーンの
/// `Entity` の昇順（決定論）。印の有無が望み（[`pair_released_by_any_chain`]）と一致する組には
/// 操作を出さない。鎖が 1 本も無ければ外す組は 0 で、印の付いた組は全部結び直す。
pub(crate) fn plan_pair_ops(plan: &ZOrderChainPlan, pairs: &[PairState]) -> Vec<PairOp> {
    let mut release: Vec<&PairState> = Vec::new();
    let mut restore: Vec<&PairState> = Vec::new();
    for pair in pairs {
        match (
            pair_released_by_any_chain(plan, pair.balloon, pair.peer),
            pair.released,
        ) {
            (true, false) => release.push(pair),
            (false, true) => restore.push(pair),
            _ => {}
        }
    }
    release.sort_by_key(|p| p.balloon);
    restore.sort_by_key(|p| p.balloon);
    release
        .into_iter()
        .map(|p| PairOp::Release {
            balloon: p.balloon,
            peer: p.peer,
        })
        .chain(restore.into_iter().map(|p| PairOp::Restore {
            balloon: p.balloon,
            peer: p.peer,
        }))
        .collect()
}

/// 持ち主を辿る回数の上限。これで着かなければ輪とみなす（読みが返す関係が途中で
/// 書き換わっても、辿りが終わらない形にしない）。
pub(crate) const OWNER_WALK_LIMIT: usize = 64;

/// 付与が持ち主の輪を作るかの確かめの答え。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnerLoopCheck {
    /// 持ち主の無い窓に着いた（張ってよい）。
    Clear,
    /// 所有側に出会った、または上限を超えた（張ると輪になる）。
    Loop,
    /// 辿る途中で持ち主が読めなかった。
    Unreadable,
}

/// 付与 `owned ← owner` が持ち主の輪を作らないか（純関数・読む口は引数）。
///
/// `owner` から持ち主を辿り、`owned` に出会えば `Loop`、持ち主の無い窓（null）に着けば
/// `Clear`、読めなければ `Unreadable`。読むのは上限 [`OWNER_WALK_LIMIT`] 回までで、
/// それで着かなければ `Loop`。
pub(crate) fn check_owner_loop(
    owned: HWND,
    owner: HWND,
    read_owner: &mut dyn FnMut(HWND) -> windows_core::Result<HWND>,
) -> OwnerLoopCheck {
    let mut at = owner;
    for _ in 0..OWNER_WALK_LIMIT {
        if at == owned {
            return OwnerLoopCheck::Loop;
        }
        match read_owner(at) {
            Err(_) => return OwnerLoopCheck::Unreadable,
            Ok(next) if next.is_null() => return OwnerLoopCheck::Clear,
            Ok(next) => at = next,
        }
    }
    OwnerLoopCheck::Loop
}

// ============================================================================
// 後押しの選定——自分の窓 2 枚しか参照しない（動かすのは鎖の根）
// ============================================================================

/// 後押しの指令を組む（純関数）。
///
/// 表示中の窓の owner を張り替えても、それだけでは重なりが動かない。収めるには Z を伴う
/// 指令を 1 回だけ出す必要がある。その形を
/// **鎖の根（`members` の末尾）を、その 1 つ手前の窓（`members[len-2]`・以下「錨」）の
/// 直後へ差し直す**に固定する。
///
/// # なぜ動かすのは根なのか
///
/// Windows が鎖全体を並べ直すのは、**所有する窓が動いたとき**である——所有される窓は
/// 所有者より手前という不変条件を保つため、所有側を動かすと被所有側が引き連れられ、
/// それが鎖の奥から手前へ再帰的に伝わる。鎖の中で「所有していて、かつ誰にも所有されて
/// いない」のは根だけであり、逆に**先頭は誰も所有していない**。
///
/// 「先頭を 2 番目の直後へ」という形は、先頭が何も所有していないため
/// **その 1 枚が動くだけ**で鎖は並び直らない。しかも指令の意味は「先頭を 2 番目の**奥**へ」
/// であり、望む並びとは逆である。24 通りの始点すべてで実測した結果は
/// **0/24**（＝1 度も収まらない）であった。収まって見えるのは、スレッド既定の
/// 不可視 IME 窓がたまたま先頭に所有されていた配置に限る。
///
/// # 挿入位置は 2 択（現況を 1 度だけ読む）
///
/// `SetWindowPos` は「要求した位置が現在位置と同じ」なら重なりを 1 ミリも動かさない。
/// よって錨の直後が既に根であるとき、素直な形は**完全な空振り**になる。そこで
/// **その 1 度きりの判定にだけ**、錨の生の 1 つ奥（`anchor_next`）を使う:
///
/// - `anchor_next != Some(root)` → 挿入位置は**錨**（望む関係そのものを主張する形）
/// - `anchor_next == Some(root)` → 挿入位置は**先頭**（`members[0]`）
///
/// 2 つの要求が同時に空振りすることはない——根の生の 1 つ手前は高々 1 枚であり、
/// 鎖が 3 枚以上なら錨と先頭は別の窓だからである。よって
/// **どちらか一方は必ず本物の位置変更になる**。これは「Windows が隣接時に省略する」という
/// 未文書の性質に賭ける形ではなく、「要求位置が現在位置と違えば Z は動く」という
/// `SetWindowPos` の基本の性質だけに乗る形である。
///
/// 窓が 2 枚のときは錨と先頭が同じ窓になり、2 択は 1 つに畳まれる。そのとき空振りする
/// のは「根が先頭の直後に居る」＝**既に望む並びである**場合だけなので、収めるものが無い。
///
/// 現況を読むのは書く直前の 1 度だけで、出す指令の形を選ぶためである（周期的な観測と是正
/// ではない）。既存の撤去経路（`detach_one` が外す前に `GWLP_HWNDPARENT` を読む）と同じ
/// 規律で、読んだ値は控えず、次の巡へ持ち越さない。
///
/// # 他の形を選んではならない
///
/// - `SWP_NOZORDER`（触るだけ）は再整列を起こさない
/// - `GW_HWNDPREV` で得た「いま自分の 1 つ手前にいる窓」を挿入位置に渡す形は、その窓が
///   **他プロセスのもの**でありうる。読み取りと書き込みの間にそれが消えると
///   `SetWindowPos` が黙って失敗し、鎖が収まらない
/// - `HWND_TOP`／`HWND_BOTTOM` の絶対帯指定は、グループの絶対位置を無用に動かす
///
/// いずれの禁じ手も「指令が名指しする窓が `members` の外から来る」形で現れる。兄弟テストは
/// 指令に現れる窓ハンドルを列挙して `members` の部分集合であることを主張しており、
/// 差し替えた瞬間に赤くなる。
///
/// # 位置・寸法を運ぶ欄がそもそも無い
///
/// 指令は位置も寸法も持たない [`WindowPos`] から組む。よって
/// `SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE` は「フラグを立て忘れない」ではなく
/// **組み立て方から従う**（既存ペア機構の `pair_fix_command` と同じ規律）。
///
/// # 積まずに返す
///
/// 返すのは値であって、[`SetWindowPosCommand::enqueue`] の遅延キューへは積まない。
/// 理由は 2 つ——⑴ 組み替えの**直後に実測**した重なりを記録するため、遅延バッチでは
/// 同じ巡で測れない。⑵ 積む側は内部で起床の印を立てるので、通せば
/// 「書いたあとに次の巡を促す」形になり、退役させた反復是正が裏口から戻る。
///
/// `members.len() < 2` のときは後押しを出さない（張るべき繋ぎも 1 本も無い）。
pub(crate) fn nudge_command(
    members: &[HWND],
    anchor_next: Option<HWND>,
) -> Option<SetWindowPosCommand> {
    let anchor_at = members.len().checked_sub(2)?;
    let root = *members.last()?;
    let anchor = members[anchor_at];
    // 錨の直後が既に根なら、同じ要求は Z を 1 ミリも動かさない。先頭を挿入位置に採る
    // （鎖が 3 枚以上なら錨と先頭は別の窓なので、こちらは必ず本物の位置変更になる）。
    let insert_after = if anchor_next == Some(root) {
        members[0]
    } else {
        anchor
    };

    let pos = WindowPos {
        zorder: ZOrder::InsertAfter(WindowHandle::new(insert_after)),
        position: None,
        size: None,
        no_activate: true,
        ..WindowPos::new()
    };
    Some(SetWindowPosCommand::new(
        WindowHandle::new(root),
        0,
        0,
        0,
        0,
        pos.build_flags_for_system(),
        pos.get_hwnd_insert_after(),
    ))
}

// ============================================================================
// 記録の出口——鎖系 7 語のマクロ呼出はここだけ
// ============================================================================

// 以下 7 本は行組立を 1 つも持たない——本文は
// [`zorder_chain_diag`](super::zorder_chain_diag) の純関数の戻り値をそのまま載せる。
// 組立を二重に持つと、片方だけが書式を変えたときに実機の手順が静かに嘘になる。

/// 繋いだ事実を記録する（debug）。
pub(crate) fn log_chain_linked(
    segment: Option<ChainSegment>,
    owned: Entity,
    owner: Entity,
    owned_hwnd: Option<HWND>,
    owner_hwnd: Option<HWND>,
    pos: usize,
    total: usize,
) {
    debug!(
        "{}",
        linked_line(segment, owned, owner, owned_hwnd, owner_hwnd, pos, total)
    );
}

/// 外した事実を記録する（debug）。
pub(crate) fn log_chain_unlinked(
    segment: Option<ChainSegment>,
    owned: Entity,
    owned_hwnd: Option<HWND>,
    owner_hwnd: Option<HWND>,
    reason: DetachReason,
) {
    debug!(
        "{}",
        unlinked_line(segment, owned, owned_hwnd, owner_hwnd, reason)
    );
}

/// 収まった事実を記録する（debug）。
///
/// 鎖全体につき 1 行である。宣言（`declared=`）と後押しの直後の実測（`measured=`）を
/// 同じ 1 行に載せるのは、分けると「指令は出したが効かなかった」の判定が 2 行の突合に
/// なり、過去に同型の誤診を生んでいるためである。
pub(crate) fn log_chain_settled(
    nudged_hwnd: Option<HWND>,
    insert_after: Option<HWND>,
    declared: &[HWND],
    measured: &[HWND],
    nudge_ok: Option<bool>,
) {
    debug!(
        "{}",
        settled_line(nudged_hwnd, insert_after, declared, measured, nudge_ok)
    );
}

/// 宣言された要素の窓が不在だった事実を記録する（debug）。
///
/// 鎖系 7 語のうち、**これだけは areka から呼ばれる**——不在は「宣言と在庫の食い違い」
/// であり、それを知っているのは台帳と在庫を持つ側だからである。よって保全語彙 2 語
/// （[`log_group_applied`](super::zorder_chain_diag::log_group_applied) 等）と同じく
/// crate の外へ開いてある。出力先は本モジュールのまま（記録の関数をこのファイルに揃える）。
/// 呼び手は指令消化の相（`areka-runtime` の `frame/zorder_drain.rs`）であり、材料は
/// [`ChainPlan::absent`] が `(group_id, kind, scope)` の組で運ぶ。同じ内容が続く間は
/// 1 度だけ出す（連呼の抑止は呼び手側の控えが持つ）。
pub fn log_chain_absent(group_id: u32, kind: char, scope: u32) {
    debug!("{}", absent_line(group_id, kind, scope));
}

/// 見送りを理由つきで記録する（debug）。
///
/// 理由の無い見送りを作れないよう、引数は [`ChainSkipReason`] の 1 つに限ってある。
pub(crate) fn log_chain_skipped(reason: ChainSkipReason) {
    debug!("{}", skipped_line(reason));
}

/// 張り失敗を記録する（error）。
///
/// 失敗した繋ぎ 1 本だけを飛ばして残りは張る、というのが裁定である。よってこの行は
/// 「どの区間のどの対が張れなかったか」を単独で読めなければならない。
pub(crate) fn log_chain_link_failed(
    segment: Option<ChainSegment>,
    owned_hwnd: Option<HWND>,
    owner_hwnd: Option<HWND>,
    error: &windows_core::Error,
) {
    error!(
        "{}",
        link_failed_line(segment, owned_hwnd, owner_hwnd, error)
    );
}

/// 外し失敗を記録する（error）。
pub(crate) fn log_chain_unlink_failed(owned_hwnd: Option<HWND>, error: &windows_core::Error) {
    error!("{}", unlink_failed_line(owned_hwnd, error));
}

// 組の受け渡しの 3 語（`pair-released`／`pair-restored`／`link-refused`）も、出力先を
// 本モジュールの 1 本に保つためここから撃つ。行の組立は同じく `zorder_chain_diag`。

/// 組の結び目を外した事実を記録する（debug）。
pub(crate) fn log_chain_pair_released(
    entity: Entity,
    peer: Entity,
    owned_hwnd: Option<HWND>,
    owner_hwnd: Option<HWND>,
    unlinked: bool,
) {
    debug!(
        "{}",
        pair_released_line(entity, peer, owned_hwnd, owner_hwnd, unlinked)
    );
}

/// 外していた組の結び目を張り直した事実を記録する（debug）。
pub(crate) fn log_chain_pair_restored(
    entity: Entity,
    peer: Entity,
    owned_hwnd: Option<HWND>,
    owner_hwnd: Option<HWND>,
) {
    debug!(
        "{}",
        pair_restored_line(entity, peer, owned_hwnd, owner_hwnd)
    );
}

/// 鎖をまたいで同じ窓に触れたため、大きい鍵の繋ぎを張らなかった事実を記録する（warn）。
pub(crate) fn log_chain_contested(
    window: Entity,
    winner: ZOrderChainKey,
    loser: ZOrderChainKey,
    edge: &CrossEdge,
) {
    warn!("{}", contested_line(window, winner, loser, edge));
}

/// 持ち主の輪を作る付与を見送った事実を記録する（error）。
pub(crate) fn log_chain_link_refused(
    owned: Entity,
    owner: Entity,
    owned_hwnd: Option<HWND>,
    owner_hwnd: Option<HWND>,
    reason: LinkRefusedReason,
) {
    error!(
        "{}",
        link_refused_line(owned, owner, owned_hwnd, owner_hwnd, reason)
    );
}

#[cfg(test)]
#[path = "zorder_chain_tests.rs"]
mod zorder_chain_tests;

#[cfg(test)]
#[path = "zorder_chain_release_tests.rs"]
mod zorder_chain_release_tests;

#[cfg(test)]
#[path = "zorder_chain_keyed_tests.rs"]
mod zorder_chain_keyed_tests;
