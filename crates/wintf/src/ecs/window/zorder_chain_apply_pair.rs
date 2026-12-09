//! 組の外しと結び直し——望む鎖が組の 2 枚を連続させない間だけ結び目を外す子モジュール。

use bevy_ecs::prelude::*;

use super::super::WindowHandle;
use super::super::zorder_chain::{
    PairOp, PairReleased, log_chain_link_failed, log_chain_pair_released, log_chain_pair_restored,
    log_chain_unlink_failed,
};
use super::super::zorder_pair::{OwnerLink, PairFixDecision, SkipReason, record_decision};
use super::os::{hwnd_of, os_clear_owner, os_read_owner, os_set_owner};
use super::{HandleQuery, PairQuery, Unlink, loop_cleared};

/// 組の操作列を順に実行する。窓口へ書いたか（後押しの要否）と外し損ねの有無（`missed` を
/// 受け継ぐ）と、結び目を張れた組と窓口へ書いた組の `[バルーン, キャラクター]` を返す。
/// 外しは全部が結び直しより先に並ぶので、結び直しの輪の確かめは組の外し損ねまで含めて判断できる。
pub(super) fn execute_pair_ops(
    commands: &mut Commands,
    ops: &[PairOp],
    pairs: &PairQuery,
    handles: &HandleQuery,
    missed: bool,
) -> (Unlink, Vec<[Entity; 2]>, Vec<[Entity; 2]>) {
    let mut out = Unlink {
        acted: false,
        missed,
    };
    let mut restored = Vec::new();
    let mut touched = Vec::new();
    for op in ops {
        let (PairOp::Release { balloon, peer } | PairOp::Restore { balloon, peer }) = *op;
        let link = pairs.get(balloon).ok().and_then(|(_, _, l, _)| l.copied());
        if matches!(op, PairOp::Release { .. }) {
            let u = release_pair(commands, balloon, peer, link, handles);
            if u.acted {
                touched.push([balloon, peer]);
            }
            out.acted |= u.acted;
            out.missed |= u.missed;
        } else {
            let linked = link.is_some();
            let check = out.missed;
            if restore_pair(
                commands,
                balloon,
                peer,
                linked,
                check,
                handles,
                &mut restored,
            ) {
                touched.push([balloon, peer]);
                out.acted = true;
            }
        }
    }
    (out, restored, touched)
}

/// 組の結び目を外して印を付ける。外す書込みを窓口へ出したら `acted`（読んだだけは数えない）。
///
/// 外すのは、結び目が張られていて、今の持ち主が帳簿（[`OwnerLink`]）と一致したときだけ
/// ——他が書いた関係は壊さない。読めない・食い違う・外せないときは外さずに印だけ付ける。
/// どの道でも帳簿は取り下げる（`OwnerLink` と `PairReleased` は同時に付かない）。
pub(super) fn release_pair(
    commands: &mut Commands,
    balloon: Entity,
    peer: Entity,
    link: Option<OwnerLink>,
    handles: &HandleQuery,
) -> Unlink {
    commands
        .entity(balloon)
        .remove::<OwnerLink>()
        .insert(PairReleased);
    let owned_hwnd = hwnd_of(handles, balloon);
    let (Some(link), Some(hwnd)) = (link, owned_hwnd) else {
        // 結び目が張られていない（または読む窓が無い）——印だけ。
        log_chain_pair_released(
            balloon,
            peer,
            owned_hwnd,
            link.map(|l| l.owner_hwnd.hwnd()),
            false,
        );
        return Unlink::default();
    };
    let owner_hwnd = Some(link.owner_hwnd.hwnd());
    let (acted, missed) = match os_read_owner(hwnd) {
        Ok(actual) if Some(actual) == owner_hwnd => match os_clear_owner(hwnd) {
            Ok(()) => {
                log_chain_pair_released(balloon, peer, Some(hwnd), owner_hwnd, true);
                (true, false)
            }
            Err(err) => {
                log_chain_unlink_failed(Some(hwnd), &err);
                (true, true)
            }
        },
        Ok(_) => {
            // 食い違い。**外さない**（読んだだけ・鎖の撤去の `detach_one` と同じく書いていない）。
            log_chain_pair_released(balloon, peer, Some(hwnd), owner_hwnd, false);
            (false, true)
        }
        Err(err) => {
            log_chain_unlink_failed(Some(hwnd), &err);
            log_chain_pair_released(balloon, peer, Some(hwnd), owner_hwnd, false);
            (false, true)
        }
    };
    Unlink { acted, missed }
}

/// 印を外して組の結び目を張り直す（5 通り）。窓口へ書いたら `true`。
///
/// ⑴ 相手の実体が無い ⑵ どちらかのハンドルが無い（ハンドルが付いた巡に確立系が張る）
/// ⑶ 同じ巡に確立系が既に張っている——の 3 つは窓口を呼ばず印を外すだけ。
/// ⑷ 張れた: 帳簿を付けて `pair-restored`。⑸ 張れない: `link-failed segment=-`（残りは続ける）。
/// `check`（外し損ねの巡）なら張る直前に輪を確かめ、見送った組は結び目なしのまま残す。
pub(super) fn restore_pair(
    commands: &mut Commands,
    balloon: Entity,
    peer: Entity,
    linked: bool,
    check: bool,
    handles: &HandleQuery,
    restored: &mut Vec<[Entity; 2]>,
) -> bool {
    commands.entity(balloon).remove::<PairReleased>();
    let Ok(peer_handle) = handles.get(peer) else {
        record_decision(
            balloon,
            peer,
            PairFixDecision::Skip(SkipReason::PeerMissing),
        );
        return false;
    };
    let (Some(owned_hwnd), Some(owner_hwnd)) =
        (hwnd_of(handles, balloon), peer_handle.map(|h| h.hwnd()))
    else {
        record_decision(
            balloon,
            peer,
            PairFixDecision::Skip(SkipReason::HandleMissing),
        );
        return false;
    };
    if linked || !loop_cleared(check, balloon, peer, owned_hwnd, owner_hwnd) {
        return false;
    }
    match os_set_owner(owned_hwnd, owner_hwnd) {
        Ok(()) => {
            commands.entity(balloon).insert(OwnerLink {
                owner_hwnd: WindowHandle::new(owner_hwnd),
            });
            log_chain_pair_restored(balloon, peer, Some(owned_hwnd), Some(owner_hwnd));
            restored.push([balloon, peer]);
        }
        Err(err) => log_chain_link_failed(None, Some(owned_hwnd), Some(owner_hwnd), &err),
    }
    true
}
