//! 後押し 1 回と、その直後の重なりの実測を担う子モジュール。

use crate::bindings::HWND;
use bevy_ecs::prelude::*;

use super::super::zorder_chain::{log_chain_settled, log_chain_skipped, nudge_command};
use super::super::zorder_chain_diag::ChainSkipReason;
use super::HandleQuery;
use super::os::{hwnd_of, os_measure_front, os_nudge, os_raw_next};

/// 鎖全体へ後押しを 1 回出し、**その直後に**重なりを実測して 1 行へ載せる。
///
/// 後押しの形は [`nudge_command`] が固定している（**鎖の根を錨＝1 つ手前の窓の直後へ**
/// 差し直す・参照するのは自分の窓 2 枚だけ。錨の直後が既に根の巡だけ挿入位置を先頭へ
/// 切り替える）。窓が 2 枚未満なら後押しを出さない
/// ——張るべき繋ぎも無く、収めるものが無いためである。その場合も理由つきの見送りを
/// 記録する（黙って諦めない）。
pub(super) fn nudge_and_measure(members: &[Entity], handles: &HandleQuery) {
    let declared: Vec<HWND> = members
        .iter()
        .filter_map(|m| hwnd_of(handles, *m))
        .collect();

    // 挿入位置の 2 択に使う現況——**錨（根の 1 つ手前）の生の 1 つ奥**を、指令を組む
    // 直前に 1 度だけ読む（[`nudge_command`] の「挿入位置は 2 択」を参照）。窓が
    // 2 枚未満のときは読まない（後押しそのものが出ない）。
    let anchor_next = declared
        .len()
        .checked_sub(2)
        .and_then(|at| os_raw_next(declared[at]));

    let Some(cmd) = nudge_command(&declared, anchor_next) else {
        log_chain_skipped(ChainSkipReason::TooFewPresent);
        return;
    };

    let nudge_ok = os_nudge(&cmd).is_ok();
    // **後押しの直後**に測る。
    // 間に他の書込を挟むと、測った並びが何の結果なのかが事後に決められなくなる。
    let measured = measure_chain_order(&declared);

    log_chain_settled(
        Some(cmd.hwnd.hwnd()),
        cmd.hwnd_insert_after.map(super::WindowHandle::hwnd),
        &declared,
        &measured,
        Some(nudge_ok),
    );
}

/// 鎖の窓が実際にどの順に並んでいるかを、手前から奥へ実測する。
///
/// 既存の前面走査（[`measure_windows_in_front`]）をそのまま流用する——**実行環境上で
/// 非表示の窓は列に入らない**ので、既定の IME 窓のような不可視の隣が挟まっても結果が
/// 動かない。走査は鎖の最も奥の窓を起点に手前へ辿り、出会った窓のうち鎖の要素だけを拾う。
///
/// 戻り値は手前から奥の順であり、最後の要素は起点そのものである。走査が失敗ないし
/// 打切りになった場合は拾えたところまでを返す（走査側が理由を記録する）。
pub(super) fn measure_chain_order(declared: &[HWND]) -> Vec<HWND> {
    let Some(root) = declared.last().copied() else {
        return Vec::new();
    };
    let mut measured: Vec<HWND> = os_measure_front(root)
        .into_iter()
        .filter(|found| declared.contains(found))
        .collect();
    // 走査は起点から手前へ進むので、拾った順は奥から手前である。宣言と同じ向き
    // （手前から奥）へ揃えてから起点を末尾へ置く。
    measured.reverse();
    measured.push(root);
    measured
}
