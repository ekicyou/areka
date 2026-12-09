//! 案 A の owner 確立系——両窓のハンドルが揃った巡に owner を 1 回だけ張る。
//!
//! ペア宣言（[`KeepDirectlyAbove`]）は entity 参照だけの宣言であり、それを Win32 の
//! owner 関係へ落とすのが本モジュールである。確立が済めば「バルーンはキャラのすぐ手前」の
//! 維持は OS の保証へ移り、以後は再断行の要求（[`ReassertZOrder`]）と実機ゲートの判定だけが残る。
//!
//! 宣言・状態・判断・診断記録の語彙は隣の [`zorder_pair`](super::zorder_pair) が持つ。
//! 本モジュールが足すのは**確立の手順**と、失敗を繰り返さないための印
//! （[`OwnerEstablishFailed`]）だけである。
//!
//! 維持系（トリガ→判断→適用→検証）と破棄時の owner 切離しは、いずれも隣の
//! [`zorder_pair_maintain`](super::zorder_pair_maintain) が持つ（後者は
//! `detach_owner_links_for_lost_peers`）。

use bevy_ecs::prelude::*;
use bevy_ecs::system::NonSendMarker;

use super::zorder_chain::pair_released_by_any_chain;
use super::zorder_pair::{
    PairFixDecision, SkipReason, log_owner_establish_failed, log_owner_established,
    measure_window_above, record_decision,
};
use super::{
    KeepDirectlyAbove, OwnerLink, ReassertZOrder, WindowHandle, ZOrderChainPlan, ZOrderPairStrategy,
};
use crate::api::set_window_owner;

// ============================================================================
// OwnerEstablishFailed - 同じハンドルでの再試行を止める印
// ============================================================================

/// owner の確立に失敗したハンドルの組（バルーン窓へ付与）。
///
/// 同一 HWND での再試行は同じ失敗を繰り返すのみでログも二重になるため、確立失敗からの回復は
/// 次の `Added<WindowHandle>` 巡では行わない。その「同一 HWND」を判定するために、
/// **試して失敗したハンドルの組そのもの**を印として残す。窓が作り直されて別のハンドルが
/// 付いた場合は組が変わり、確立をもう一度試みる——抑止しているのは「同じ失敗の繰り返し」で
/// あって「二度と試さないこと」ではない。
/// [`OwnerLink`] を流用しないのは、あちらが**張れた事実**の記録であり、切離しが
/// その有無で対象を選ぶためである。張れなかったペアに [`OwnerLink`] が付くと、
/// 切離しが張っていない owner を外そうとする。
///
/// 公開到達性を持つのは、確立系（`pub` な system）の引数に現れるためだけである。
/// 他クレートから付けることは想定していない（付ける・外すのは本モジュールの手順）。
#[derive(Component, Debug, Clone, Copy)]
pub struct OwnerEstablishFailed {
    /// owner を張ろうとした側（バルーン窓）のハンドル
    pub owned_hwnd: WindowHandle,
    /// owner にしようとした側（キャラ窓）のハンドル
    pub owner_hwnd: WindowHandle,
}

impl PartialEq for OwnerEstablishFailed {
    fn eq(&self, other: &Self) -> bool {
        self.owned_hwnd.as_raw() == other.owned_hwnd.as_raw()
            && self.owner_hwnd.as_raw() == other.owner_hwnd.as_raw()
    }
}

impl Eq for OwnerEstablishFailed {}

// SAFETY: OwnerEstablishFailed は `owned_hwnd`・`owner_hwnd` の 2 つの WindowHandle を持つ。
// 作る: UI スレッド（FrameFinalize の `establish_owner_links` が確立に失敗したとき commands で入れる。`single_threaded_schedules` が
// 13 本のスケジュールを UI スレッドに固定し、係は `NonSendMarker` も取る）。使う: 同じ係だけ（次の巡に今のハンドルの組と比べるだけで、
// Win32 へは渡さない。`par_iter`／`ComputeTaskPool` へ仕事を出さない）。捨てる: UI スレッド（同じ係が別の組で入れ直すか、
// 窓の実体の despawn か、UI スレッドが持つ World と一緒に落ちる）。
// 健全な理由: HWND は所有も破棄の務めも伴わない窓の識別子の値で、欄は作った UI スレッドの外へ出ず、別のスレッドから同時に触られない。
unsafe impl Send for OwnerEstablishFailed {}
// SAFETY: 共有の参照 `&OwnerEstablishFailed` を持つのは UI スレッドの `establish_owner_links` だけ（上と同じスケジュールの固定）で、同時の読みが起きない。
unsafe impl Sync for OwnerEstablishFailed {}

// ============================================================================
// establish_owner_links - 確立系（ハンドルか宣言の付与で駆動）
// ============================================================================

/// 確立前の組の宣言を持つ窓（宣言は付いた巡を見るため `Ref` で読む）。
type DeclarationQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Ref<'static, KeepDirectlyAbove>,
        Option<&'static OwnerEstablishFailed>,
    ),
    Without<OwnerLink>,
>;

/// 案 A: 両窓の OS ハンドルが揃った巡に owner を 1 回だけ張る（冪等）。
///
/// # 何を契機に動くか
///
/// 契機は [`WindowHandle`] と宣言（[`KeepDirectlyAbove`]）の**付与**である
/// （`Added<WindowHandle>` パターン・`register_ghost_windows_click_through` の先例）。
/// ペアの 2 窓へのハンドル付与は同じ巡とは限らない（生成順はバルーン → キャラ）ため、
/// **宣言を持つ窓を毎巡走査し、その巡に宣言かどちらかのハンドルが付いた場合だけ**手順へ入る。
/// 宣言を見るのは、ハンドルの付いた窓に後から宣言を付けた組も張るためである。
/// 付与が無い巡は判断そのものを行わない
/// ——これが「毎フレーム巡回では動かない」（維持系と共通の受動性）の実装である。
///
/// # 手順
///
/// 1. 揃っていなければ理由つきで見送る。理由は 3 通り——相手の実体が既に
///    無い（`PeerMissing`）／まだハンドルが付いていない（`HandleMissing`）／
///    現在のストラテジが案 B で owner を張らない構成である（`StrategyDisabled`）。
/// 2. 揃っていれば `set_window_owner(balloon_hwnd, char_hwnd)` を呼ぶ。
/// 3. 成功: [`OwnerLink`] を付け、初期隣接を確定させるため [`ReassertZOrder`] を 1 発入れ、
///    確立の記録（info）を出す。記録には確立直後に採った「キャラ窓の最も近い可視の手前」の
///    実測を載せる——ここにバルーン窓が現れることが確立の証跡になる。
/// 4. 失敗: error 水準で記録し、同じハンドルの組では再試行しないよう
///    [`OwnerEstablishFailed`] を付ける。窓は現行どおり表示され続ける。
///
/// # 鎖が外させる組は張らない
///
/// 同じフレームの `Update` で公開済みの望む鎖（[`ZOrderChainPlan`]）を直に読み、
/// `pair_released_by_any_chain` が真の組は張らずに `ReleasedByChain` を記録する。
/// 鎖の適用系が後で付ける印 `PairReleased` は読まない——同じ巡に公開された逆転でも、
/// ここで先に張って維持系が直上へ直す形を作らないため。失敗の印も再断行の要求も付けない。
///
/// # 二度張らない仕掛け
///
/// 確立済み（[`OwnerLink`] 保持）のペアはクエリの絞り込みで外れるため、以後どれだけ
/// ハンドル付与の巡が来ても手順へ入らない。
///
/// # UI スレッド固定
///
/// [`NonSendMarker`] を取るのは Win32 を呼ぶためである。この印が付いた system をスケジュール実行器は
/// メインスレッド以外で
/// 走らせない——窓を作ったスレッド以外から窓を触らせないための固定である。
pub fn establish_owner_links(
    _ui_thread: NonSendMarker,
    mut commands: Commands,
    strategy: Option<Res<ZOrderPairStrategy>>,
    // 同じフレームに公開済みの望む鎖（未挿入は鎖なし）。
    chain: Option<Res<ZOrderChainPlan>>,
    declarations: DeclarationQuery,
    // すべての entity に当たるクエリ。`Err` は「その実体がもう無い」、`Ok(None)` は
    // 「実体はあるがハンドルがまだ無い」——見送りの理由を分けるためこの形にする。
    handles: Query<Option<Ref<WindowHandle>>>,
) {
    // ストラテジ未挿入は結線前の状態。既定（案 A）で動く。
    let strategy = strategy.map(|s| *s).unwrap_or_default();
    let chain = chain.as_deref();

    for (entity, declaration, failed) in declarations.iter() {
        let peer = declaration.peer;
        let owned = handles.get(entity).ok().flatten();
        let peer_lookup = handles.get(peer);

        let added = declaration.is_added()
            || owned.as_ref().is_some_and(Ref::is_added)
            || peer_lookup
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .is_some_and(Ref::is_added);
        if !added {
            continue;
        }

        // ストラテジの判定を生存・ハンドルより先に置くのは、案 B では**そもそも owner を
        // 張らない**ためである（[`decide_pair_fix`](super::zorder_pair::decide_pair_fix) は
        // 生存を先に見るが、あちらは是正の判断であり順序の意味が違う）。案 B で相手の不在を
        // 理由に挙げると、owner を張らない本当の理由が記録から消える。案 B では初めの
        // [`ReassertZOrder`] も入れず、z の変化を知らせる仕組みも無いので、組は外から要求が
        // 挿されたときだけ直る。
        if matches!(strategy, ZOrderPairStrategy::ExplicitMaintenance) {
            record_decision(
                entity,
                peer,
                PairFixDecision::Skip(SkipReason::StrategyDisabled),
            );
            continue;
        }

        if chain.is_some_and(|plan| pair_released_by_any_chain(plan, entity, peer)) {
            // 鎖がこの組の 2 枚を連続させない。張れば鎖の適用系が外し直すだけになる。
            record_decision(
                entity,
                peer,
                PairFixDecision::Skip(SkipReason::ReleasedByChain),
            );
            continue;
        }

        let Ok(owner) = peer_lookup else {
            // 相手の実体が既に無い。残る窓には一切書き込まない。
            record_decision(entity, peer, PairFixDecision::Skip(SkipReason::PeerMissing));
            continue;
        };
        let (Some(owned), Some(owner)) = (owned, owner) else {
            // 両方生きているが、まだ片方にハンドルが付いていない。揃った巡で改めて張る。
            record_decision(
                entity,
                peer,
                PairFixDecision::Skip(SkipReason::HandleMissing),
            );
            continue;
        };
        let (owned, owner) = (*owned, *owner);
        let (owned_hwnd, owner_hwnd) = (owned.hwnd(), owner.hwnd());

        // 同じハンドルの組で既に失敗している場合は、もう試さない。記録も足さない——
        // error 水準の失敗記録は同じ entity に対して既に出ており、ここで見送りを重ねると
        // ログの二重化を避けた意味が消える。
        if failed
            == Some(&OwnerEstablishFailed {
                owned_hwnd: owned,
                owner_hwnd: owner,
            })
        {
            continue;
        }

        match set_window_owner(owned_hwnd, owner_hwnd) {
            Ok(()) => {
                // 確立直後の「キャラ窓の最も近い可視の手前」——ここにバルーン窓が居ることが
                // 確立の証跡。実測できなくても確立は成立する。
                let measured_prev = measure_window_above(owner_hwnd);
                commands.entity(entity).insert((
                    OwnerLink { owner_hwnd: owner },
                    // 初期隣接の確定（維持系が消費する一回限りの要求）。確立は窓の
                    // 生成直後・ペアにつき 1 度きりであり、外から挿す口（再表示・
                    // 今は挿す側が無い）もこれより後にしか動かない——ゆえにここでの挿入が
                    // 検証待ちの要求を踏み潰すことはない。
                    ReassertZOrder::default(),
                ));
                log_owner_established(entity, peer, owned_hwnd, owner_hwnd, measured_prev);
            }
            Err(err) => {
                log_owner_establish_failed(entity, &err);
                commands.entity(entity).insert(OwnerEstablishFailed {
                    owned_hwnd: owned,
                    owner_hwnd: owner,
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "zorder_pair_establish_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "zorder_pair_establish_release_tests.rs"]
mod release_tests;
