//! 帯の働き——ゴーストの窓を、今の並びを保ったまま常に手前の窓の重なり（帯）へ入れる・
//! 帯から出す・今いる帯の最上へ 1 回出す。
//!
//! 状態（オン・オフ）は areka が持ち、ここは窓の印 [`StayOnTop`] と帯の指令の列
//! [`WindowBandQueue`] だけを受け取る。
//!
//! wintf の本番で `HWND_TOPMOST`・`HWND_NOTOPMOST` を書く所は、このファイルのほかに 2 つある:
//! ツールチップ（`tooltip/os.rs`）と、`ZOrder::TopMost`・`ZOrder::NoTopMost` を写す
//! `WindowPos::get_hwnd_insert_after`（`window_pos/mod.rs`。この 2 値を積む本番の呼び手は今は無い）。
//! `zorder_*` の本番ファイルに帯の語が無いことは `zorder_pair_deferred_vocabulary_tests.rs` が見張る。
//!
//! # 帯を当てる手順
//!
//! 3 つの指令はどれも「その窓をその帯の最上へ置く」なので、今の重なりで奥の窓から順に
//! 当てると、最後の並びは当てた順＝元の並びになる。入る・手前へ出すは、上限の窓
//! （[`BandCeiling`]）が在れば帯の最上でなくそのすぐ下へ置く。並びの決まりは同じ。
//! 並べ方は [`back_to_front`]、挿入位置は [`band_insert_after`]、当てた後の確かめは
//! [`expected_band`] の純関数が決める。

use std::cell::Cell;
use std::collections::HashMap;

use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::*;
use tracing::{debug, warn};

use super::WindowHandle;
use super::command::guarded_set_window_pos;
use crate::api::{get_window_long_ptr, is_window_visible};
use crate::bindings::{
    GW_HWNDNEXT, GWL_EXSTYLE, GetTopWindow, GetWindow, GetWindowThreadProcessId, HWND,
    HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
    WS_EX_TOPMOST,
};
use crate::ecs::common::{CachedQuery, with_cached_query};
use crate::win_style::SetWindowPosFlags;

/// この窓は常に手前の帯に居るべき（窓を作るときと HWND が付いた巡に読む）。
///
/// 状態の写しであって正本ではない（正本は areka の常に手前の状態）。
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct StayOnTop;

/// 帯の指令。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandOp {
    /// 帯へ入る（`\![set,windowstate,stayontop]`）
    Enter,
    /// 帯から出る（`\![set,windowstate,!stayontop]`）
    Leave,
    /// 今いる帯の最上へ 1 回出す（`\v`・帯は変えない）
    Raise,
}

/// 帯の指令の列。同じ巡のうちに積まれ、確定段の帯の系が積まれた順に当てて空にする。
#[derive(Resource, Debug, Default)]
pub struct WindowBandQueue {
    ops: Vec<(BandOp, Vec<Entity>)>,
}

impl WindowBandQueue {
    /// 指令を 1 つ、対象の窓の entity の列と一緒に末尾へ積む。
    pub fn push(&mut self, op: BandOp, windows: Vec<Entity>) {
        self.ops.push((op, windows));
    }

    /// 当てていない指令が無いか。
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }
}

/// 帯へ入れる窓・上げる窓が、そのすぐ下に留まる窓（上限の窓）を答える口。無ければ帯の最上へ出す。
///
/// 上限の窓は別のスレッドが出し入れしてよい。書き込みのたびに呼ぶので、待たずに答えること。
#[derive(Resource, Clone, Copy)]
pub struct BandCeiling(pub fn() -> Option<WindowHandle>);

/// 今使える上限の窓。帯の外の窓の下へ入れると帯の印を失うので、帯に居る窓だけを答える。
/// 消えた窓の番号は別のアプリの窓が使い回しうるので、自分のプロセスの窓に限る。
pub(super) fn open_ceiling(world: &World, written: &[(Entity, HWND)]) -> Option<HWND> {
    let hwnd = (world.get_resource::<BandCeiling>()?.0)()?.hwnd();
    let usable = os_in_band(hwnd) == Some(true)
        && os_is_ours(hwnd)
        && written.iter().all(|&(_, own)| own != hwnd);
    usable.then_some(hwnd)
}

/// 純関数：今の重なりの順位（0 が最上）で奥から手前へ並べる。
///
/// 順位が測れない窓は奥の端へ置く（手前の窓の並びを崩さない側へ倒す）。測れない窓どうし・
/// 同じ順位の窓どうしは元の順を保つ。
pub(crate) fn back_to_front(
    windows: &[(Entity, HWND)],
    rank: impl Fn(HWND) -> Option<usize>,
) -> Vec<(Entity, HWND)> {
    let mut keyed: Vec<_> = windows.iter().map(|&w| (rank(w.1), w)).collect();
    // None は Some より前（奥）・Some どうしは順位の大きい（奥の）方が前。sort_by は安定。
    keyed.sort_by(|(a, _), (b, _)| match (a, b) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Less,
        (Some(_), None) => std::cmp::Ordering::Greater,
        (Some(a), Some(b)) => b.cmp(a),
    });
    keyed.into_iter().map(|(_, w)| w).collect()
}

/// 純関数：指令 → 上限の窓が無いときの 1 回目の挿入位置（Enter・Raise = `HWND_TOPMOST`・
/// Leave = `HWND_NOTOPMOST`）。
///
/// Raise は当てる前に帯の外だった窓を、続けて `HWND_NOTOPMOST` で帯の外の最上へ戻す
/// （[`apply_op`]・帯は変えない）。
pub(crate) fn band_insert_after(op: BandOp) -> HWND {
    match op {
        BandOp::Enter | BandOp::Raise => HWND_TOPMOST,
        BandOp::Leave => HWND_NOTOPMOST,
    }
}

/// 純関数：当てた後に帯の印が期待どおりか（Raise は帯を変えないので確かめない＝`None`）。
pub(crate) fn expected_band(op: BandOp) -> Option<bool> {
    match op {
        BandOp::Enter => Some(true),
        BandOp::Leave => Some(false),
        BandOp::Raise => None,
    }
}

/// 順位を測るときに最上から辿る窓の上限（これを超えた先の窓は測れない＝奥の端）。
pub(super) const RANK_WALK_LIMIT: usize = 4096;

/// 確定段の系：列の指令を積まれた順に当て、この巡に HWND が付いた印のある窓を帯へ入れ、
/// 列を空にする。
///
/// 排他の系なので UI スレッド（スケジュールを回すスレッド）で走る。
pub fn apply_window_band(world: &mut World) {
    let ops = world
        .get_resource_mut::<WindowBandQueue>()
        .map(|mut queue| std::mem::take(&mut queue.ops))
        .unwrap_or_default();
    for (op, entities) in ops {
        apply_op(world, op, &entities);
    }

    type Fresh = (Added<WindowHandle>, With<StayOnTop>);
    thread_local! {
        static FRESH: CachedQuery<(Entity, &'static WindowHandle), Fresh> = const { Cell::new(None) };
    }
    // 帯の中に作った窓は帯の最上に出るので、上限の窓があるときは下へ入れ直す。
    // 作る時点で帯に入り損ねた窓の保険も兼ね、どちらでもない窓には書かない。
    let misplaced: Vec<Entity> = with_cached_query(&FRESH, world, |q, world| {
        q.iter(world)
            .filter(|(entity, handle)| {
                let hwnd = handle.hwnd();
                os_in_band(hwnd) != Some(true) || open_ceiling(world, &[(*entity, hwnd)]).is_some()
            })
            .map(|(entity, _)| entity)
            .collect()
    });
    if !misplaced.is_empty() {
        apply_op(world, BandOp::Enter, &misplaced);
    }
}

/// 指令を 1 つ当てる（帯を当てる手順の 1〜3）。
fn apply_op(world: &World, op: BandOp, entities: &[Entity]) {
    let mut targets = Vec::with_capacity(entities.len());
    let mut skipped = 0usize;
    for &entity in entities {
        let Ok(entity_ref) = world.get_entity(entity) else {
            debug!(?entity, ?op, "[window_band] skipped: entity not found");
            skipped += 1;
            continue;
        };
        match entity_ref.get::<WindowHandle>() {
            Some(handle) => targets.push((entity, handle.hwnd())),
            None => {
                debug!(?entity, ?op, "[window_band] skipped: no HWND yet");
                skipped += 1;
            }
        }
    }

    let ranks = measure_ranks(&targets);
    let ordered = back_to_front_or_warn(&targets, |hwnd| ranks.get(&key(hwnd)).copied());
    let applied = write_band(world, op, &ordered);
    debug!(?op, applied, skipped, "[window_band] applied");
}

/// [`back_to_front`] で並べ、順位が測れない窓を `warn!` に残す。
pub(super) fn back_to_front_or_warn(
    windows: &[(Entity, HWND)],
    rank: impl Fn(HWND) -> Option<usize>,
) -> Vec<(Entity, HWND)> {
    for (_, hwnd) in windows {
        if rank(*hwnd).is_none() {
            warn!(
                hwnd = format!("0x{:X}", key(*hwnd)),
                "[window_band] z-order rank not measured, placed at the back"
            );
        }
    }
    back_to_front(windows, rank)
}

/// 指令を `ordered`（奥から手前）の順に書いて帯の印を確かめ、全部の書き込みが通った窓の数を返す。
pub(super) fn write_band(world: &World, op: BandOp, ordered: &[(Entity, HWND)]) -> usize {
    // 裏のプロセスは HWND_TOP では入力先の窓の手前へ出られない（SetWindowPos の注記）。
    // Raise は帯の最上へ上げてから、当てる前に帯の外だった窓を帯の外の最上へ戻す。
    let back_out: Vec<HWND> = match op {
        BandOp::Raise => ordered
            .iter()
            .map(|(_, hwnd)| *hwnd)
            .filter(|hwnd| os_in_band(*hwnd) != Some(true))
            .collect(),
        _ => Vec::new(),
    };
    let mut failed = Vec::new();
    // 1 枚の失敗で止めず、残りの窓を書く。
    let mut fail = |hwnd: HWND, error: windows_core::Error| {
        warn!(hwnd = format!("0x{:X}", key(hwnd)), ?op, %error, "[window_band] SetWindowPos failed");
        failed.push(key(hwnd));
    };
    let edge = band_insert_after(op);
    let ceiling = || match op {
        BandOp::Enter | BandOp::Raise => open_ceiling(world, ordered),
        BandOp::Leave => None,
    };
    // 途中で上限の窓が開くか消えると、窓ごとに挿入位置が違って並びが崩れうる。そのときだけ、
    // 全部をもう 1 回書いて並びを戻す。
    for _ in 0..2 {
        let mut used = Vec::with_capacity(ordered.len());
        for &(_, hwnd) in ordered {
            match write_below(hwnd, edge, ceiling) {
                Ok(insert_after) => used.push(insert_after),
                Err(error) => fail(hwnd, error),
            }
        }
        if used.windows(2).all(|pair| pair[0] == pair[1]) {
            break;
        }
    }
    for &hwnd in &back_out {
        if let Err(error) = os_write(hwnd, HWND_NOTOPMOST) {
            fail(hwnd, error);
        }
    }
    let applied = ordered
        .iter()
        .filter(|(_, hwnd)| !failed.contains(&key(*hwnd)))
        .count();

    if let Some(expected) = expected_band(op) {
        for (_, hwnd) in ordered {
            let actual = os_in_band(*hwnd);
            if actual != Some(expected) {
                warn!(
                    hwnd = format!("0x{:X}", key(*hwnd)),
                    ?op,
                    expected,
                    ?actual,
                    "[window_band] band mismatch after apply"
                );
            }
        }
    }
    applied
}

/// 上限の窓のすぐ下へ、無ければ `edge` へ 1 枚書き、使った挿入位置を返す。
///
/// 上限の窓は別のスレッドが開くので、無いと読んでから書くまでの間に開くと、その手前へ出てしまう。
/// `edge` へ書いた後に読み直し、開いていれば下へ入れ直す。消えていて断られたときも読み直す。
fn write_below(
    hwnd: HWND,
    edge: HWND,
    ceiling: impl Fn() -> Option<HWND>,
) -> windows_core::Result<HWND> {
    let (mut at_edge, mut refused) = (false, None);
    loop {
        match ceiling().filter(|&above| refused != Some(above)) {
            Some(above) => match os_write(hwnd, above) {
                Ok(()) => return Ok(above),
                Err(error) => {
                    debug!(
                        hwnd = format!("0x{:X}", key(hwnd)),
                        above = format!("0x{:X}", key(above)),
                        %error,
                        "[window_band] the window to stay below was refused"
                    );
                    refused = Some(above);
                }
            },
            None if at_edge => return Ok(edge),
            None => {
                os_write(hwnd, edge)?;
                at_edge = true;
            }
        }
    }
}

/// 対象の窓の今の重なりの順位（0 が最上）を、最上の窓から辿って測る。
fn measure_ranks(targets: &[(Entity, HWND)]) -> HashMap<usize, usize> {
    let mut ranks = HashMap::new();
    if targets.is_empty() {
        return ranks;
    }
    let mut current = os_top();
    for rank in 0..RANK_WALK_LIMIT {
        let Some(hwnd) = current else { break };
        if targets.iter().any(|(_, t)| *t == hwnd) {
            ranks.insert(key(hwnd), rank);
            if ranks.len() == targets.len() {
                break;
            }
        }
        current = os_next(hwnd);
    }
    ranks
}

fn key(hwnd: HWND) -> usize {
    hwnd as usize
}

// ============================================================================
// 実行環境への窓口（6 本・テストでは [`band_double`] へ差し替える）
// ============================================================================

/// 最上のトップレベル窓。
pub(super) fn os_top() -> Option<HWND> {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(scripted) = band_double::top() {
        return scripted;
    }
    // SAFETY: Win32 境界。読み取りだけ。
    let top = unsafe { GetTopWindow(std::ptr::null_mut()) };
    (!top.is_null()).then_some(top)
}

/// 生の重なりで 1 つ奥の窓（不可視の窓も含む）。
pub(super) fn os_next(hwnd: HWND) -> Option<HWND> {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(scripted) = band_double::next(hwnd) {
        return scripted;
    }
    // SAFETY: Win32 境界。読み取りだけ。
    let next = unsafe { GetWindow(hwnd, GW_HWNDNEXT as u32) };
    (!next.is_null()).then_some(next)
}

/// 帯の印（`WS_EX_TOPMOST`）を読む。読めなければ `None`。
pub(super) fn os_in_band(hwnd: HWND) -> Option<bool> {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(scripted) = band_double::in_band(hwnd) {
        return scripted;
    }
    get_window_long_ptr(hwnd, GWL_EXSTYLE)
        .ok()
        .map(|style| style as u32 & WS_EX_TOPMOST as u32 != 0)
}

/// 見える、ほかのプロセスの窓か。
pub(super) fn os_is_other_app(hwnd: HWND) -> bool {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(scripted) = band_double::is_other_app(hwnd) {
        return scripted;
    }
    !os_is_ours(hwnd) && is_window_visible(hwnd)
}

/// 自分のプロセスの窓か。
fn os_is_ours(hwnd: HWND) -> bool {
    #[cfg(any(test, feature = "test-support"))]
    if let Some(other_app) = band_double::is_other_app(hwnd) {
        return !other_app;
    }
    let mut process = 0;
    // SAFETY: 渡すのは窓の番号と、呼び出しの間だけ生きる u32。消えた番号では書かれず 0 のまま。
    unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    process == std::process::id()
}

/// 重なりを直に書く（位置・大きさ・活性を変えない）。
pub(super) fn os_write(hwnd: HWND, insert_after: HWND) -> windows_core::Result<()> {
    // 持ち主の並べ直しを止める: 持ち主の 1 回の書き込みは OS の持ち主と持たれ窓の並べ直しに
    // 落とされ、持たれ窓だけが帯へ上がった。窓は 1 枚ずつ自分で書く。
    let flags =
        SetWindowPosFlags((SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER) as u32);
    #[cfg(any(test, feature = "test-support"))]
    if let Some(scripted) = band_double::write(hwnd, insert_after, flags) {
        return scripted;
    }
    // SAFETY: Win32 境界。渡すのは HWND と整数だけ。
    unsafe {
        guarded_set_window_pos(
            WindowHandle::new(hwnd),
            Some(WindowHandle::new(insert_after)),
            0,
            0,
            0,
            0,
            flags,
        )
    }
}

/// 重なりの読み書きを偽の画面で受ける口（本番の経路では呼ばない）。
#[cfg(any(test, feature = "test-support"))]
#[path = "window_band_test_support.rs"]
pub mod band_double;

#[cfg(test)]
#[path = "window_band_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "window_band_ceiling_tests.rs"]
mod ceiling_tests;

#[cfg(test)]
#[path = "window_band_real_tests.rs"]
mod real_tests;

#[cfg(test)]
#[path = "window_band_pipeline_real_tests.rs"]
mod pipeline_real_tests;
