//! 所有の鎖の**適用系**——差分を実行環境へ書き、後押しを 1 回出し、直後に実測して記録する。
//!
//! 判断そのものは [`zorder_chain`](super::zorder_chain) の純関数が持ち、ここに在るのは
//! **「決まった操作を実行環境へ書く」ことと「書いた事実を記録する」こと**だけである。
//!
//! # 1 巡の手順
//!
//! 1. **去る窓の切離し**——所有側の窓が消えた繋ぎを、破棄に先立って外す。
//!    ここだけは望む鎖の変化と無関係に走る（下の「なぜ差分の門より前に置くのか」）
//! 2. [`plan_keyed_chain_ops`] で鍵ごとの差分を得る（鍵をまたいでも**撤去がすべて先・付与がすべて後**）
//! 3. 各撤去: **外す前に現況の所有者を読み**、帳簿の控えと一致するときだけ外す。
//!    食い違えば実行環境を呼ばずに帳簿だけ落とす
//! 3a. 組の外し・組の結び直し（[`plan_pair_ops`]）——望む鎖が
//!    組の 2 枚を連続させない間は組の結び目を外して印 [`PairReleased`] を付け、連続へ戻れば
//!    張り直して印を外す。**鎖の撤去の後・鎖の付与の前**に置くので、撤去が全部先・付与が
//!    全部後の規律が組の結び目まで広がり、途中で持ち主の輪ができない
//! 4. 各付与: 所有関係を張る。失敗した繋ぎは**その 1 本だけ**飛ばし、残りは張る。
//!    1・3・3a に外し損ねがあった巡だけ、付与と組の結び直しの直前に持ち主の輪を確かめ、
//!    輪になる・辿れないならその 1 本だけ張らずに `link-refused` を記録する
//! 5. 実際に操作が走った巡（鎖か組のどちらかが窓口を呼んだ巡）だけ、**動いた鍵の鎖ごとに**
//!    **後押しを 1 回**（[`nudge_command`]）。名指すのはその鎖の窓だけである。どの鎖の
//!    `members` にも居ない結び直した組（鎖を外した鍵の組）は、組ごとに 1 回。
//!    挿入位置の 2 択のため、指令を組む直前に**現況を 1 度だけ**読む（周期的な観測ではない）
//! 6. 後押しの**直後に**重なりを実測し、宣言と実測を同じ 1 行へ載せる
//! 7. 変化の印を落とす。**追加の起床は要求しない**
//!
//! # 促しの呼び出しを持たない
//!
//! 本モジュールは `tick_wake` にも [`SetWindowPosCommand::enqueue`] にも触れない。
//! 積む経路は内部で起床の印を立てるので、後押しをそこへ通せば「書いたあとに次の巡を促す」
//! 形になり、実機で NO-GO になった反復是正の機構が裏口から戻る。後押しは
//! `guarded_set_window_pos` を**直に**呼ぶ——⑴組み替えの直後に実測した重なりを記録するため、
//! 遅延バッチでは同じ巡で測れない。⑵挿入位置は「錨（根の 1 つ手前）か
//! 先頭」という生の相対位置であり、同じバッチの他の指令がその窓を動かすと
//! 意味が変わる。この不在は兄弟テストが**対照つきで**字面から固定している。
//!
//! # 後押しに観測札（`WriteTag`）は付けない
//!
//! **直に書く経路へ札を付ける前例は本番に在る**——`window_proc/window_pos.rs` の `WM_DPICHANGED` は
//! `guarded_set_window_pos` の直呼びに対して `WriteRecord { stage: WriteStage::Sync, .. }`
//! を自分で組み、`WriteTag { origin: ORIGIN_DPI_SUGGESTED, .. }` を明示している。
//! よって「札はキュー経由でしか付かない」は事実ではない。それでも後押しには付けない:
//!
//! - `guarded_set_window_pos` の引数に札の載る欄が無い。付けるなら
//!   [`SetWindowPosCommand`] の欄ではなく、上の前例のように**この場で書込レコードを
//!   自分で組む**ことになる。それは DPI 遷移の観測系（`transition_diag`）へこの系の
//!   語彙を 1 つ足す工事であり、位置・寸法を扱う経路には触れないという境界から
//!   離れる
//! - 鎖側の観測は `[zorder-chain] settled` の 5 欄（差し直した窓・挿入位置・宣言・実測・
//!   後押しの成否）で閉じており、実機サインオフもこの 1 行だけを読む。加えて
//!   `guarded_set_window_pos` は札の有無によらず窓書込 1 行（`via="SetWindowPos"`）を
//!   必ず出すので、「いつ・どの窓へ書いたか」は札なしでも追える
//!
//! 札を活かすためだけに遅延キューへ通すのは、退役させた反復是正の形そのものである。
//!
//! # なぜ去る窓の切離しを差分の門より前に置くのか
//!
//! 望む鎖に変化が無ければ 1 命令も出さない——これは**組み替え**の話である。
//! 一方で「破棄に先立って外す」は、窓が去るという**別の出来事**への応答で
//! ある。窓が去ってから望む鎖が組み直されて公開されるまでには少なくとも 1 巡の間が
//! あり、その間に `DestroyWindow` が走ると OS の破棄カスケードが鎖の下流を巻き込む。
//! よって切離しだけは印を待たない。**去る窓が 1 枚も無ければ、この段は実行環境を
//! 1 度も呼ばない**ので、「変化が無ければ無操作」は割れない。
//!
//! # 実行環境の窓口は 6 つに絞ってある
//!
//! [`os_read_owner`]／[`os_clear_owner`]／[`os_set_owner`]／[`os_raw_next`]／[`os_nudge`]／
//! [`os_measure_front`] の 6 本だけが実行環境へ触る。決定論テストはこの 6 本を台本つきの
//! 替え玉へ差し替えて 1 巡を丸ごと踏む（`command.rs` の
//! `with_forced_batch_begin_failure` と同じ、`#[cfg(test)]` の札で倒す形）。本番のビルドに
//! 替え玉は 1 バイトも入らない。
//!
//! # 区間（`segment=`）は望む鎖が運んでくる
//!
//! 記録は「**どのグループの**どの窓を、どの窓のすぐ手前に位置づけたか」を載せる。
//! グループの境界は連結された列からは**構造上復元できない**（`members` は「グループの
//! 連結＋後方配置」に畳まれており、どこで切れていたかが残らない）ので、区間は
//! [`CrossEdge::segment`] として計画に載って届く。付与ではその値を、撤去では
//! **帳簿が張った時点で控えた値**（[`CrossOwnerLink::segment`]）を記録へ載せる
//! ——撤去が起きる局面では望む鎖から区間を引けないためである。
//! 不在要素も同じ理由でグループ ID を伴って届く（[`ChainPlan::absent`]）。

use std::collections::BTreeSet;

use bevy_ecs::prelude::*;
use bevy_ecs::system::NonSendMarker;
use windows::Win32::Foundation::HWND;

use super::WindowHandle;
#[cfg(test)]
use super::command::SetWindowPosCommand;
use super::zorder_chain::{
    ChainEntry, ChainOp, CrossOwnerLink, OwnerLoopCheck, PairReleased, PairState, ZOrderChainKey,
    ZOrderChainPlan, check_owner_loop, keyed_edges, log_chain_contested, log_chain_link_refused,
    log_chain_skipped, plan_keyed_chain_ops, plan_pair_ops,
};
use super::zorder_chain_diag::{ChainSkipReason, LinkRefusedReason};
use super::zorder_pair::{KeepDirectlyAbove, OwnerLink};

#[path = "zorder_chain_apply_exec.rs"]
mod exec;
#[path = "zorder_chain_apply_nudge.rs"]
mod nudge;
#[path = "zorder_chain_apply_os.rs"]
mod os;
#[path = "zorder_chain_apply_pair.rs"]
mod pair;

use exec::{detach_cross_owner_links_for_departing, execute_ops, refresh_ledger_segments};
use nudge::nudge_and_measure;
use os::os_read_owner;
use pair::execute_pair_ops;

// ============================================================================
// クエリの形
// ============================================================================

/// 鎖が張った繋ぎの帳簿をひと通り見るためのクエリ（帳簿は被所有側に付く）。
type CrossLinkQuery<'w, 's> = Query<'w, 's, (Entity, &'static CrossOwnerLink)>;

/// すべての entity に当たるクエリ（実体の生存と窓ハンドルの有無を分けて読むための形）。
///
/// `Err` は実体が消えた（despawn された）こと、`Ok(None)` は実体は在るが OS のハンドルが
/// まだ／もう無いことを意味する。既存ペア機構の `HandleQuery` と同じ形である。
type HandleQuery<'w, 's> = Query<'w, 's, Option<&'static WindowHandle>>;

/// 組（バルーン窓と、その `KeepDirectlyAbove` の相手）の現況を見るクエリ。
///
/// 鎖の帳簿のクエリとは別の欄を読むので交わらない。
type PairQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static KeepDirectlyAbove,
        Option<&'static OwnerLink>,
        Option<&'static PairReleased>,
    ),
>;

// ============================================================================
// 適用系（system）
// ============================================================================

/// 鎖の適用系: 去る窓を切離し、差分を書き、後押しを 1 回出し、直後に実測して記録する。
///
/// # UI スレッド固定
///
/// [`NonSendMarker`] を取るのは Win32（所有関係の読み書き・後押し・前面走査）を呼ぶため
/// である。この印が付いた system をスケジュール実行器はメインスレッド以外で走らせない。
///
/// # 記録を残さないまま諦めない
///
/// 見送り・食い違い・失敗のいずれの経路にも記録がある——見送りは
/// `[zorder-chain] skipped reason=`、食い違いは `[zorder-chain] unlinked reason=Diverged`、
/// 失敗は `[zorder-chain] link-failed`／`unlink-failed` である。記録を出さない巡は 2 つだけで、
/// どちらも諦めではない:
///
/// - **印が立っていない巡**——仕事が無い
/// - **持ち越しを続けている巡**——[`ChainEntry::carry_announced`](super::ChainEntry) のとおり、
///   同じ理由で待ち続けている間は最初の 1 回だけ出す
///
/// どちらも「毎巡出すと記録が氾濫し、実機のログ判定が使い物にならなくなる」ことへの配慮で
/// ある。`zorder_drain.rs` の `report_absent_elements`（**前回と内容が違うときだけ出す**）と
/// 同じ姿勢である。
pub fn apply_zorder_chain(
    _ui_thread: NonSendMarker,
    mut commands: Commands,
    plan: Option<ResMut<ZOrderChainPlan>>,
    links: CrossLinkQuery,
    pairs: PairQuery,
    handles: HandleQuery,
) {
    // 去る窓の切離しは印を待たない（module doc「なぜ差分の門より前に置くのか」）。
    let (departed, departing_missed) =
        detach_cross_owner_links_for_departing(&mut commands, &links, &handles);

    let Some(mut plan) = plan else {
        return;
    };
    // 望む鎖に変化が無ければ何もしない。全体の印は鍵ごとの印の論理和（鍵を外した巡は全体の印だけが立つ）。
    if !plan.dirty && !plan.chains.values().any(|entry| entry.dirty) {
        return;
    }
    plan.dirty = false;
    for entry in plan.chains.values_mut() {
        entry.dirty = false;
    }

    // 表が空なら既定状態へ戻す公開（解除）——望む繋ぎはゼロであり、帳簿の全件が撤去される。
    let edges = keyed_edges(&plan);
    for lost in &edges.lost {
        log_chain_contested(lost.window, lost.winner, lost.key, &lost.edge);
    }
    let desired = edges.kept;

    // 現況の帳簿。⑴で外した分は差し引く——`Commands` の除去はこの system の終了後に
    // 適用されるため、クエリはまだ古い姿を返す。
    let current: Vec<(Entity, CrossOwnerLink)> = links
        .iter()
        .filter(|(owned, _)| !departed.contains(owned))
        .map(|(owned, link)| (owned, *link))
        .collect();

    let ops = plan_keyed_chain_ops(&desired, &current);
    // 相手が同じまま区間だけが変わった繋ぎは、実行環境を呼ばずに帳簿の控えだけ
    // 差し替える（撤去の記録に載る区間が古いままにならないようにする）。
    refresh_ledger_segments(&mut commands, &desired, &current);

    let pair_states: Vec<PairState> = pairs
        .iter()
        .map(|(balloon, decl, _, released)| PairState {
            balloon,
            peer: decl.peer,
            released: released.is_some(),
        })
        .collect();
    let pair_ops = plan_pair_ops(&plan, &pair_states);

    if ops.is_empty() && pair_ops.is_empty() {
        log_chain_skipped(ChainSkipReason::NoChange);
        // ここも待ちの出口である——直前で `dirty` を落としており、持ち越しは終わっている。
        // 武装し直さないと、以降の待ちが無記録になる。待ちの出口は 2 つ（待ちの付与が残らない巡と、
        // この「出す操作が無い」巡）で、2 つとも武装し直す。
        for entry in plan.chains.values_mut() {
            entry.carry_announced = false;
        }
        return;
    }

    // 鎖の撤去 → 組の外し → 組の結び直し → 鎖の付与。`plan_chain_ops` は撤去を全部先に
    // 並べるので、最初の付与の位置で 2 つに割れば、組の操作を撤去と付与の間へ挟める。
    let split = ops
        .iter()
        .position(|op| matches!(op, ChainOp::Attach { .. }))
        .unwrap_or(ops.len());
    let detached = execute_ops(
        &mut commands,
        &ops[..split],
        &desired,
        &current,
        &plan,
        &handles,
        false,
    );
    // 外し損ね（外せない・食い違い・読めない）が 1 本でもあった巡だけ、結び直しと付与の
    // 各 1 本の直前に持ち主の輪を確かめる（正常な巡の窓口の呼び出しは 1 回も増えない）。
    let missed = departing_missed || detached.missed;
    let (pair, restored, touched) =
        execute_pair_ops(&mut commands, &pair_ops, &pairs, &handles, missed);
    let attached = execute_ops(
        &mut commands,
        &ops[split..],
        &desired,
        &current,
        &plan,
        &handles,
        pair.missed,
    );
    // 持ち越しの判断は**鎖の操作の結果だけ**で行う——組の操作の分で持ち越しが解けると、
    // ハンドルが揃っても鎖が永久に書かれない。組の印の付け外しは上で済んでいる。
    let mut acted = detached.acted;
    acted.extend(attached.acted);
    let mut handle_missing = detached.handle_missing;
    handle_missing.extend(attached.handle_missing);
    // 窓ハンドル待ちの付与が 1 本でも残る巡は印を戻す（書けた本数には依らない）。窓ハンドルは
    // entity より遅れて付く（`areka_placement::spawn` の `Added<WindowHandle>`）ので、計画は HWND 生成より
    // 前に公開されうる。ここで印を落とすと、あとからハンドルが現れても計画の内容は変わらず
    // 再公開されないので、印は二度と立たず残りの繋ぎが永久に張られない。
    //
    // 重なりを 1 度も読まず、まだ適用していない付与を持ち越すだけなので、毎巡の観測と是正ではない。
    // 書けた分は次の巡には帳簿に載って差分に現れず、待っている間は実行環境を呼ばない。
    // 待ちの無い巡は記録を武装し直す（次に待ち始めたらまた 1 回出す）。印も武装も鍵ごと。
    for (key, entry) in plan.chains.iter_mut() {
        let waiting = handle_missing.contains(key);
        entry.dirty = waiting;
        entry.carry_announced = waiting;
    }
    plan.dirty = plan.chains.values().any(|entry| entry.dirty);
    // 後押しの要否は鎖と組のどちらかが窓口を呼んだかで決める。どちらも呼ばなかった巡
    // （ハンドル未取得・食い違いだけ）は後押しを出す根拠が無い。
    if !acted.is_empty() || pair.acted {
        nudge_round(&plan, &acted, &touched, &restored, &handles);
    }
}

/// 後押しの出し分け: 動いた鍵の鎖ごとに 1 回。鍵が動いたとは、その鍵の撤去か付与が窓口を
/// 呼んだか、窓口を呼んだ組の窓がその鎖に居ることである（動いていない鍵の窓は名指さない）。
/// どの鎖にも居ない結び直した組は、組ごとに `[バルーン, キャラクター]` へ同じ後押しを当てる
/// ——ほかの鍵の後押しに任せると取りこぼす。1 回も出せなければ窓が 2 枚未満の見送り
/// `TooFewPresent` を記録する。
fn nudge_round(
    plan: &ZOrderChainPlan,
    acted: &BTreeSet<ZOrderChainKey>,
    touched: &[[Entity; 2]],
    restored: &[[Entity; 2]],
    handles: &HandleQuery,
) {
    fn holds(entry: &ChainEntry, pair: &[Entity; 2]) -> bool {
        pair.iter().any(|w| entry.plan.members.contains(w))
    }
    let mut nudged = false;
    for (key, entry) in &plan.chains {
        if acted.contains(key) || touched.iter().any(|pair| holds(entry, pair)) {
            nudge_and_measure(&entry.plan.members, handles);
            nudged = true;
        }
    }
    for pair in restored {
        if !plan.chains.values().any(|entry| holds(entry, pair)) {
            nudge_and_measure(pair, handles);
            nudged = true;
        }
    }
    if !nudged {
        nudge_and_measure(&[], handles);
    }
}

/// 外しの結果（窓口へ書いたか・外し損ね＝外せない／食い違い／読めないがあったか）。
#[derive(Clone, Copy, Default)]
struct Unlink {
    acted: bool,
    missed: bool,
}

/// 外し損ねの巡だけ、付与 `owned ← owner` の直前に持ち主の輪を確かめる。
/// 張ってよければ `true`。輪になる・辿れないなら張らずに `link-refused` を記録して `false`。
/// 読むのは窓口 [`os_read_owner`] だけである。
fn loop_cleared(check: bool, owned: Entity, owner: Entity, owned_h: HWND, owner_h: HWND) -> bool {
    if !check {
        return true;
    }
    let reason = match check_owner_loop(owned_h, owner_h, &mut os_read_owner) {
        OwnerLoopCheck::Clear => return true,
        OwnerLoopCheck::Loop => LinkRefusedReason::Loop,
        OwnerLoopCheck::Unreadable => LinkRefusedReason::Unreadable,
    };
    log_chain_link_refused(owned, owner, Some(owned_h), Some(owner_h), reason);
    false
}

// ============================================================================
// 差分の実行
// ============================================================================

/// 操作列を実行した結果。
#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct ExecOutcome {
    /// 実行環境を 1 度でも呼んだ鍵（＝その鍵の後押しの要否）。
    acted: BTreeSet<ZOrderChainKey>,
    /// 窓ハンドルがまだ取れていないために見送った**付与**が 1 つでもあった鍵。
    handle_missing: BTreeSet<ZOrderChainKey>,
    /// 撤去に外し損ね（外せない・食い違い・読めない）が 1 本でもあった。
    missed: bool,
}

// ============================================================================
// 決定論テスト用の替え玉（`#[cfg(test)]`・本番のビルドには 1 バイトも入らない）
// ============================================================================

/// 実行環境の 6 つの窓口を台本つきで置き換える器。
///
/// 実窓を使わずに 1 巡を丸ごと踏むための道具である（実窓の檻は下の `zorder_chain_order_*_tests`）。
/// `command.rs` の `with_forced_batch_begin_failure` と同じ、`#[cfg(test)]` の
/// スレッドローカルで倒す形をとる。
#[cfg(test)]
#[path = "zorder_chain_apply_test_support.rs"]
pub(crate) mod double;

#[cfg(test)]
#[path = "zorder_chain_apply_tests.rs"]
mod zorder_chain_apply_tests;

/// 1 巡の組の外しと結び直しの檻（替え玉で窓口の呼び出し列を固定する）。
#[cfg(test)]
#[path = "zorder_chain_apply_release_tests.rs"]
mod zorder_chain_apply_release_tests;

/// 鍵つきの複数の鎖の巡の檻（鍵ごとの後押しと印を替え玉で固定する）。
#[cfg(test)]
#[path = "zorder_chain_apply_keyed_tests.rs"]
mod zorder_chain_apply_keyed_tests;

/// 実窓での最終形の檻（替え玉を据えないので、上の 6 つの窓口はそのまま Win32 を呼ぶ）。
#[cfg(test)]
#[path = "zorder_chain_order_tests.rs"]
mod zorder_chain_order_tests;

/// 実窓での出入りの檻（解除・スプライス・破棄の非連動）。
///
/// 兄弟の [`zorder_chain_order_tests`] と足場を共有するため別ファイルに分けてある
/// ——1 ファイル 1,000 行未満という共通制約に従う。
#[cfg(test)]
#[path = "zorder_chain_order_lifecycle_tests.rs"]
mod zorder_chain_order_lifecycle_tests;

/// 実窓での**縛らないもの**の檻（鎖の外どうしの相対順・既定状態＝非強制）。
///
/// 兄弟 2 本と足場を共有するため別ファイルに分けてある——1 ファイル 1,000 行未満という
/// 共通制約に従う。
#[cfg(test)]
#[path = "zorder_chain_order_outsider_tests.rs"]
mod zorder_chain_order_outsider_tests;

/// 実窓での逆転・非隣接の重なりと、解除で組へ戻る檻。
#[cfg(test)]
#[path = "zorder_chain_order_inversion_tests.rs"]
mod zorder_chain_order_inversion_tests;
