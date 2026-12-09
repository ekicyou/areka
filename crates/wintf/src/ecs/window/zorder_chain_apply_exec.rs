//! 命令の実行——去る窓の切り離し・帳簿の区間の差し替え・撤去と付与の実行を担う子モジュール。

use bevy_ecs::prelude::*;

use super::super::WindowHandle;
use super::super::zorder_chain::{
    ChainOp, CrossEdge, CrossOwnerLink, ZOrderChainKey, ZOrderChainPlan, log_chain_link_failed,
    log_chain_linked, log_chain_skipped, log_chain_unlink_failed, log_chain_unlinked,
};
use super::super::zorder_chain_diag::{ChainSegment, ChainSkipReason, DetachReason};
use super::os::{hwnd_of, os_clear_owner, os_read_owner, os_set_owner};
use super::{CrossLinkQuery, ExecOutcome, HandleQuery, Unlink, loop_cleared};

/// 所有側の窓が去った繋ぎを外し、外した被所有側の Entity と外し損ねの有無を返す。
///
/// # なぜ所有側だけを見るのか
///
/// OS の破棄カスケードは**所有する窓を壊すと所有される窓も壊す**向きに働く。よって
/// 巻き込みを断つには、所有側が消える前に被所有側の所有関係を外せばよい。被所有側が
/// 先に消える場合は、帳簿（[`CrossOwnerLink`]）もその実体と一緒に消えるので、そもそも
/// ここへ現れない——そして被所有側の破棄は誰も巻き込まない。
///
/// # 外し方は通常の撤去と同じ規律
///
/// 帳簿にあり、かつ**外す前に読んだ現況が帳簿と一致する**ものだけを外す。
/// 食い違えば実行環境を呼ばずに帳簿だけ落とす——ペア機構が張り替えた繋ぎを誤って外すと
/// バルーンがキャラ窓の直上という不変条件を壊すためである。
pub(super) fn detach_cross_owner_links_for_departing(
    commands: &mut Commands,
    links: &CrossLinkQuery,
    handles: &HandleQuery,
) -> (Vec<Entity>, bool) {
    let mut departed = Vec::new();
    let mut missed = false;
    for (owned, link) in links.iter() {
        let owner_gone = match handles.get(link.owner) {
            Ok(Some(_)) => false,
            // 実体は在るがハンドルが外れた／実体ごと消えた。どちらも「窓はもう無い」。
            Ok(None) | Err(_) => true,
        };
        if !owner_gone {
            continue;
        }
        missed |= detach_one(commands, owned, link, DetachReason::Departing).missed;
        departed.push(owned);
    }
    (departed, missed)
}

/// 同じ鍵で相手が同じまま区間だけが変わった繋ぎについて、帳簿の控えを差し替える。
///
/// 同じ 2 枚の隣り合わせが、あるときは後方配置の一部であり、あるときはグループの一部で
/// ある——という付け替えは実際に起こる（未指定だったスコープが、同じ並びのままグループに
/// 名指しされた場合）。所有関係そのものは変わらないので**実行環境は 1 度も呼ばない**が、
/// 控えを放っておくと、後で外したときの記録が古い区間を名乗る。
pub(super) fn refresh_ledger_segments(
    commands: &mut Commands,
    desired: &[(ZOrderChainKey, CrossEdge)],
    current: &[(Entity, CrossOwnerLink)],
) {
    for (key, edge) in desired {
        let Some((_, link)) = current.iter().find(|(owned, _)| *owned == edge.owned) else {
            continue;
        };
        if link.key != *key || link.owner != edge.owner || link.segment == edge.segment {
            continue;
        }
        commands.entity(edge.owned).insert(CrossOwnerLink {
            segment: edge.segment,
            ..*link
        });
    }
}

/// 操作列を順に実行する。
///
/// [`ExecOutcome::acted`] が鍵ごとの後押しの要否そのものである。食い違いによる帳簿の取り下げや
/// ハンドル未取得の見送りは実行環境を呼ばないので、それだけの巡では後押しも出ない
/// ——書いていないものを収める必要は無い。
///
/// [`ExecOutcome::handle_missing`] は、鍵ごとに印を持ち越すかどうかの判断材料である
/// （書けた本数に依らず、載った鍵の印を呼び出し元が戻す）。
///
/// 持ち越しを告げ済みの鍵（[`ChainEntry::carry_announced`](super::super::zorder_chain::ChainEntry)）は、
/// **窓ハンドル待ちの見送りを記録しない**——前の巡と同じ理由で待ち続けているだけだからである
/// （判断そのものは変わらない）。
/// `check_loops` の巡（外し損ねがあった巡）は各付与の直前に輪を確かめる（[`loop_cleared`]）。
pub(super) fn execute_ops(
    commands: &mut Commands,
    ops: &[ChainOp],
    desired: &[(ZOrderChainKey, CrossEdge)],
    current: &[(Entity, CrossOwnerLink)],
    plan: &ZOrderChainPlan,
    handles: &HandleQuery,
    check_loops: bool,
) -> ExecOutcome {
    let mut out = ExecOutcome::default();

    for op in ops {
        match *op {
            ChainOp::Detach { owned, reason } => {
                let Some((_, link)) = current.iter().find(|(recorded, _)| *recorded == owned)
                else {
                    // 帳簿に無いものは外さない（純関数は帳簿からしか撤去を作らないので
                    // ここへは来ないが、来たら黙って通さず見送りとして記録する）。
                    // **印の持ち越しには数えない**——帳簿に無い繋ぎは、待っても現れない。
                    log_chain_skipped(ChainSkipReason::HandleMissing);
                    continue;
                };
                let u = detach_one(commands, owned, link, reason);
                if u.acted {
                    out.acted.insert(link.key);
                }
                out.missed |= u.missed;
            }
            ChainOp::Attach { owned, owner } => {
                // 区間は望む鎖が運んでくる（構造上ここでは復元できない）。
                let wanted = desired
                    .iter()
                    .find(|(_, edge)| edge.owned == owned && edge.owner == owner);
                let segment = wanted.map(|(_, edge)| edge.segment);
                // 鍵も区間と同じく必ず当たる。外れたら鍵 0 へ倒す。
                let key = wanted.map_or(ZOrderChainKey(0), |(key, _)| *key);
                let (Some(owned_hwnd), Some(owner_hwnd)) =
                    (hwnd_of(handles, owned), hwnd_of(handles, owner))
                else {
                    // どちらかの窓ハンドルがまだ取れていない。**この 1 本だけ**を
                    // 理由つきで見送り、残りの繋ぎは張る。
                    out.handle_missing.insert(key);
                    if !plan.chains.get(&key).is_some_and(|e| e.carry_announced) {
                        log_chain_skipped(ChainSkipReason::HandleMissing);
                    }
                    continue;
                };
                if !loop_cleared(check_loops, owned, owner, owned_hwnd, owner_hwnd) {
                    continue;
                }
                out.acted.insert(key);
                match os_set_owner(owned_hwnd, owner_hwnd) {
                    Ok(()) => {
                        commands.entity(owned).insert(CrossOwnerLink {
                            key,
                            owner,
                            owned_hwnd: WindowHandle::new(owned_hwnd),
                            owner_hwnd: WindowHandle::new(owner_hwnd),
                            // `plan_chain_ops` は `desired` に在る繋ぎからしか付与を作らないので、
                            // 本番では上の検索は必ず当たる。外れるのは差分の純関数が壊れたときだけで、
                            // そのとき帳簿を空欄にはできないので後方配置へ倒す。
                            segment: segment.unwrap_or(ChainSegment::Tail),
                        });
                        let members = plan
                            .chains
                            .get(&key)
                            .map_or(&[][..], |entry| &entry.plan.members[..]);
                        let total = members.len();
                        let pos = members
                            .iter()
                            .position(|m| *m == owned)
                            .map_or(0, |i| i + 1);
                        log_chain_linked(
                            segment,
                            owned,
                            owner,
                            Some(owned_hwnd),
                            Some(owner_hwnd),
                            pos,
                            total,
                        );
                    }
                    Err(err) => {
                        // 失敗した繋ぎ 1 本だけを飛ばす。同じ巡で再試行はしない
                        // （同じハンドルへの再試行は同じ失敗を繰り返すだけ）。
                        log_chain_link_failed(segment, Some(owned_hwnd), Some(owner_hwnd), &err);
                    }
                }
            }
        }
    }

    out
}

/// 繋ぎ 1 本を外す（照合 → 撤去 → 帳簿の取り下げ）。書込みを呼んだか（`acted`）と外し損ねを返す。
///
/// **照合は省略できない**——帳簿の控えと現況が食い違うのは、ペア機構が同じ窓の所有関係を
/// 張り替えた場合である。そこで外すと、バルーンがキャラ窓の直上という既存の不変条件
/// を壊す。食い違いでは実行環境を呼ばず、帳簿だけを落として理由を記録する。
pub(super) fn detach_one(
    commands: &mut Commands,
    owned: Entity,
    link: &CrossOwnerLink,
    reason: DetachReason,
) -> Unlink {
    // 読むのも書くのも**帳簿が控えている窓**である。実体側のハンドルが差し替わって
    // いれば、それは自分が書いた窓ではない＝食い違いとして現況の照合で落ちる。
    let hwnd = link.owned_hwnd.hwnd();
    let owner_hwnd = link.owner_hwnd.hwnd();
    let (acted, missed) = match os_read_owner(hwnd) {
        Ok(actual) if actual == owner_hwnd => match os_clear_owner(hwnd) {
            Ok(()) => {
                log_chain_unlinked(
                    Some(link.segment),
                    owned,
                    Some(hwnd),
                    Some(owner_hwnd),
                    reason,
                );
                (true, false)
            }
            Err(err) => {
                log_chain_unlink_failed(Some(hwnd), &err);
                (true, true)
            }
        },
        Ok(_) => {
            // 現況が帳簿と違う。**実行環境は呼ばない**。
            log_chain_unlinked(
                Some(link.segment),
                owned,
                Some(hwnd),
                Some(owner_hwnd),
                DetachReason::Diverged,
            );
            (false, true)
        }
        Err(err) => {
            // 現況が読めなければ「帳簿と一致する」と確かめられない。よって外さない。
            // 読めなかった事実そのものを失敗として残す（黙って諦めない）。
            log_chain_unlink_failed(Some(hwnd), &err);
            (false, true)
        }
    };
    commands.entity(owned).remove::<CrossOwnerLink>();
    Unlink { acted, missed }
}
