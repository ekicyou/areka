//! 相手の窓の隣——自分の窓の一式を相手の窓の直上か直下へ置く判断と書き込み・望む順の受け口・確かめる 2 つの系。

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use tracing::{debug, warn};

use super::window_band::{
    RANK_WALK_LIMIT, back_to_front_or_warn, open_ceiling, os_in_band, os_is_other_app, os_next,
    os_top, os_write, write_band,
};
use super::{
    BandOp, StayOnTop, WindowHandle, WindowHidden, WindowId, ZOrderChainKey, ZOrderChainPlan,
};
use crate::bindings::HWND;

/// 相手の窓のどちら側に居るか（手前・奥）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BesideSide {
    Front,
    Back,
}

/// 1 体のゴーストの窓の一式と、その隣に置く相手。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beside {
    /// 一緒に移す窓（キャラクターとバルーンの全部）。
    pub windows: Vec<Entity>,
    /// `None` は相手なし（最前面からの戻しだけを行う）。
    pub target: Option<(WindowId, BesideSide)>,
}

impl Beside {
    /// HWND のある窓。
    fn handles(&self, world: &World) -> impl Iterator<Item = (Entity, HWND)> {
        (self.windows.iter())
            .filter_map(|&window| Some((window, world.get::<WindowHandle>(window)?.hwnd())))
    }

    fn stays_on_top(&self, world: &World) -> bool {
        (self.windows.iter()).any(|&window| world.get::<StayOnTop>(window).is_some())
    }
}

/// 望む前後の順の受け口。1 体のゴーストに 1 項目で、鍵は鎖と同じもの。
#[derive(Resource, Default)]
pub struct WindowBesidePlan {
    items: BTreeMap<ZOrderChainKey, BesideItem>,
}

/// 受け口の 1 項目。
struct BesideItem {
    beside: Beside,
    /// 確かめを頼まれている。
    check: bool,
    /// この巡に鎖の計画が変わった（1 つ目の系が控え、2 つ目の系が倒す）。
    chain_changed: bool,
    /// 前の巡に隠れていた窓。
    hidden: Vec<Entity>,
    /// 前に確かめたとき、書いても望みの順にならなかった。
    unsettled: bool,
}

impl WindowBesidePlan {
    /// 望む前後の順を出す。内容が前と違うときだけ置き換えて確かめを頼む。
    ///
    /// 無い鍵への相手なしは何もしない。相手なしの項目は、最前面からの戻しが済むと消える。
    pub fn publish(&mut self, key: ZOrderChainKey, beside: Beside) {
        match self.items.get_mut(&key) {
            Some(item) if item.beside == beside => {}
            Some(item) => {
                item.beside = beside;
                item.check = true;
                item.unsettled = false;
            }
            None if beside.target.is_none() => {}
            None => {
                let item = BesideItem {
                    beside,
                    check: true,
                    chain_changed: false,
                    hidden: Vec::new(),
                    unsettled: false,
                };
                self.items.insert(key, item);
            }
        }
    }

    /// この鍵の項目があるか。
    pub fn contains(&self, key: ZOrderChainKey) -> bool {
        self.items.contains_key(&key)
    }

    /// 内容は同じまま、確かめだけを頼む。
    pub fn request_check(&mut self, key: ZOrderChainKey) {
        if let Some(item) = self.items.get_mut(&key) {
            item.check = true;
        }
    }

    /// 重なりの変化だけがきっかけの確かめを頼む。
    ///
    /// 書いても望みの順にならなかった項目には何もしない（自分の書き込みでも重なりの変化は
    /// 知らされるので、書き込みと知らせが続いてしまう）。
    pub fn request_order_check(&mut self, key: ZOrderChainKey) {
        if let Some(item) = self.items.get_mut(&key)
            && !item.unsettled
        {
            item.check = true;
        }
    }
}

impl BesideItem {
    /// 隠れていた窓が出ていたら確かめを頼み、今隠れている窓を覚える。
    fn notice_shown(&mut self, world: &World) {
        let is_hidden = |&window: &Entity| world.get::<WindowHidden>(window).is_some();
        self.check |= !self.hidden.iter().all(is_hidden);
        self.hidden.clear();
        let windows = self.beside.windows.iter().copied();
        self.hidden.extend(windows.filter(is_hidden));
    }

    /// 頼まれていれば確かめて直す。項目を残すかを返す。
    fn check(&mut self, world: &World, key: ZOrderChainKey) -> bool {
        let mut windows = (self.beside.windows.iter())
            .filter_map(|&window| world.get_entity(window).ok())
            .peekable();
        if windows.peek().is_none() {
            return false;
        }
        if !self.check || windows.any(|window| !window.contains::<WindowHandle>()) {
            return true;
        }
        let outcome = put_beside(world, key, &self.beside);
        if !self.unsettled {
            outcome.warn(key, &self.beside);
        }
        self.unsettled = outcome.unsettled.is_some();
        if outcome.postponed {
            return true;
        }
        if self.beside.target.is_some() || self.unsettled {
            self.check = false;
            return true;
        }
        // 重なりをたどり切れなかった巡も「直すものなし」になるので、帯の印を直に読んでから消す。
        !self.beside.stays_on_top(world)
            && (self.beside.handles(world)).any(|(_, hwnd)| os_in_band(hwnd) == Some(true))
    }
}

/// 確定段の系：確かめを頼まれた項目と、隠れていた窓が出た項目を直す。
///
/// 鎖の適用より前に走り、鎖の計画が変わった項目を [`recheck_window_beside`] のために控える。
/// 排他の系なので UI スレッドで走る。[`WindowBesidePlan`] が無い World では何もしない。
pub fn apply_window_beside(world: &mut World) {
    retain_items(world, |world, key, item| {
        // 外した鎖は表に残らず、全体の印だけが立つ。
        item.chain_changed = world.get_resource::<ZOrderChainPlan>().is_some_and(|plan| {
            plan.chains
                .get(&key)
                .map_or(plan.dirty, |chain| chain.dirty)
        });
        item.notice_shown(world);
        item.check(world, key)
    });
}

/// 確定段の系：この巡に鎖の計画が変わった項目だけを、鎖の適用の後に確かめ直す。
pub fn recheck_window_beside(world: &mut World) {
    retain_items(world, |world, key, item| {
        if !std::mem::take(&mut item.chain_changed) {
            return true;
        }
        item.check = true;
        item.check(world, key)
    });
}

/// 項目を順に渡し、`false` が返った項目を消す。資源の変化の印は、受け口へ書いた側の分だけを残す。
fn retain_items(
    world: &mut World,
    mut keep: impl FnMut(&World, ZOrderChainKey, &mut BesideItem) -> bool,
) {
    let Some(mut plan) = world.get_resource_mut::<WindowBesidePlan>() else {
        return;
    };
    let mut items = std::mem::take(&mut plan.bypass_change_detection().items);
    items.retain(|&key, item| keep(world, key, item));
    let mut plan = world.resource_mut::<WindowBesidePlan>();
    plan.bypass_change_detection().items = items;
}

/// 測った重なりの 1 枚。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stacked {
    pub(crate) hwnd: HWND,
    pub(crate) kind: StackKind,
    pub(crate) topmost: bool,
}

/// 重なりの中の窓の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StackKind {
    /// 一緒に移す自分の窓
    Own,
    Target,
    /// 見えるほかのアプリの窓
    OtherApp,
    /// 見えない窓・自分のプロセスのほかの窓
    Ignored,
}

/// 前後の順の直し方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BesideMove {
    Keep,
    Band(BandOp),
    /// この窓の直後（1 つ奥）へ置く
    After(HWND),
}

/// 純関数：重なり（手前から奥）と「常に手前」の印から、直すか・どこへ置くかを決める。
///
/// 相手が重なりに居なければ、相手なし（`side` が `None`）と同じに扱う。自分の窓どうしの並びは
/// 見ない（書く側が今の並びを保つ）。
pub(crate) fn decide_beside(
    stack: &[Stacked],
    side: Option<BesideSide>,
    stay_on_top: bool,
) -> BesideMove {
    let is_own = |w: &Stacked| w.kind == StackKind::Own;
    let leftover = !stay_on_top && stack.iter().any(|w| is_own(w) && w.topmost);
    let at = stack.iter().position(|w| w.kind == StackKind::Target);
    let (Some(side), Some(at)) = (side, at) else {
        return if leftover {
            BesideMove::Band(BandOp::Leave)
        } else {
            BesideMove::Keep
        };
    };
    let (before, target, behind) = (&stack[..at], &stack[at], &stack[at + 1..]);
    if stay_on_top && !target.topmost {
        return BesideMove::Keep;
    }
    match side {
        BesideSide::Front => {
            if leftover && !target.topmost {
                return BesideMove::Band(BandOp::Leave);
            }
            if !behind.iter().any(is_own) {
                return BesideMove::Keep;
            }
            match before.iter().rfind(|w| !is_own(w)) {
                Some(previous) if previous.topmost == target.topmost => {
                    BesideMove::After(previous.hwnd)
                }
                _ if target.topmost => BesideMove::Band(BandOp::Enter),
                _ => BesideMove::Band(BandOp::Raise),
            }
        }
        BesideSide::Back => {
            let last_own = behind.iter().rposition(is_own).unwrap_or(0);
            let interrupted = behind[..last_own]
                .iter()
                .any(|w| w.kind == StackKind::OtherApp);
            let outside = target.topmost && behind.iter().any(|w| is_own(w) && !w.topmost);
            if outside || interrupted || before.iter().any(is_own) {
                BesideMove::After(target.hwnd)
            } else {
                BesideMove::Keep
            }
        }
    }
}

/// [`put_beside`] の結果。既定は「直すものが無かった」。
#[derive(Debug, Default)]
pub(crate) struct BesideOutcome {
    /// 断られた挿入位置と、OS のエラー。
    refused: Option<(HWND, windows_core::Error)>,
    /// 書いた後に測り直しても残った直し方。`None` なら望みの順に居る。
    unsettled: Option<BesideMove>,
    /// 上限の窓が消えるまで先へ延ばした。
    postponed: bool,
}

impl BesideOutcome {
    /// 望みどおりに書けなかったことを `warn!` に 1 行残す。
    pub(crate) fn warn(&self, key: ZOrderChainKey, beside: &Beside) {
        let (side, hwnd) = target_fields(beside);
        if let Some((after, error)) = &self.refused {
            warn!(
                event = "window_beside_failed",
                key = key.0,
                ?side,
                hwnd,
                after = format!("0x{:X}", *after as usize),
                code = format!("0x{:08X}", error.code().0),
                "[window_beside] insert position refused"
            );
        } else if let Some(wanted) = self.unsettled {
            warn!(
                event = "window_beside_unsettled",
                key = key.0,
                ?side,
                hwnd,
                ?wanted,
                "[window_beside] order still differs after the write"
            );
        }
    }
}

/// 今の重なりを測り、望みと違うときだけ一式を並びのまま書いて、1 回だけ測り直す。
///
/// 望みどおりにならなかったことは記録せずに返す（同じ記録を繰り返すかは呼ぶ側が決める）。
/// HWND の無い窓は書かない。
pub(crate) fn put_beside(world: &World, key: ZOrderChainKey, beside: &Beside) -> BesideOutcome {
    let own: Vec<(Entity, HWND)> = beside.handles(world).collect();
    let stay_on_top = beside.stays_on_top(world);
    let target = beside.target.map(|(id, _)| id.hwnd());
    let side = beside.target.map(|(_, side)| side);

    let mut stack = measure_stack(&own, target);
    let mut wanted = decide_beside(&stack, side, stay_on_top);
    if wanted == BesideMove::Keep {
        return BesideOutcome::default();
    }
    // 上限の窓の手前へ出てしまう直しは、上限の窓が消えるまで待つ。
    let blocked = |stack: &[Stacked], wanted| {
        let Some(ceiling) = open_ceiling(world, &own) else {
            return false;
        };
        let at = |hwnd| stack.iter().position(|w| w.hwnd == hwnd);
        match wanted {
            // 帯の最上へ出すのは相手が上限の窓より手前に居るときで、その下では相手の手前に出られない。
            BesideMove::Band(BandOp::Enter) => true,
            // 測った範囲に居ない上限の窓（None）は待たない: 自分の窓の全部より奥に居て今も隠れて
            // いるか、測った後に一番手前へ開いたもの。
            BesideMove::After(after) => at(ceiling) > at(after),
            _ => false,
        }
    };
    if blocked(&stack, wanted) {
        return BesideOutcome {
            postponed: true,
            ..BesideOutcome::default()
        };
    }
    // 途中で挿入位置の窓が消えると並びが変わりかけのまま残るので、測り直しても並びは初めのものを使う。
    let ordered = back_to_front_or_warn(&own, |hwnd| stack.iter().position(|w| w.hwnd == hwnd));
    // 帯を出るだけでは、初めから帯の外に居た窓が相手の奥に残るので、もう 1 回だけ書く。
    let writes = match wanted {
        BesideMove::Band(BandOp::Leave) => 2,
        _ => 1,
    };
    let mut refused = None;
    for _ in 0..writes {
        let (done, count) = match wanted {
            BesideMove::Keep => break,
            BesideMove::Band(op) => (wanted, write_band(world, op, &ordered)),
            BesideMove::After(after) => match write_after(&ordered, after) {
                Ok(()) => (wanted, ordered.len()),
                Err((written, error)) => {
                    refused = Some((after, error));
                    let instead = instead_of_after(&stack, side, stay_on_top);
                    let count = match instead {
                        BesideMove::Band(op) => write_band(world, op, &ordered),
                        _ => {
                            rejoin(&ordered[..=written]);
                            0
                        }
                    };
                    (instead, count)
                }
            },
        };
        if done != BesideMove::Keep {
            let (side, hwnd) = target_fields(beside);
            debug!(
                event = "window_beside_applied",
                key = key.0,
                ?side,
                hwnd,
                how = ?done,
                count,
                "[window_beside] applied"
            );
        }
        stack = measure_stack(&own, target);
        wanted = decide_beside(&stack, side, stay_on_top);
    }
    let postponed = blocked(&stack, wanted);
    BesideOutcome {
        refused,
        unsettled: (wanted != BesideMove::Keep && !postponed).then_some(wanted),
        postponed,
    }
}

/// 記録に書く側と相手の番号（相手なしは `-`）。
fn target_fields(beside: &Beside) -> (Option<BesideSide>, String) {
    match beside.target {
        Some((id, side)) => (Some(side), format!("0x{:X}", id.0)),
        None => (None, "-".to_owned()),
    }
}

/// 重なりを手前から、自分の窓の全部と相手の窓が見つかる所まで測る。
fn measure_stack(own: &[(Entity, HWND)], target: Option<HWND>) -> Vec<Stacked> {
    let mut missing = own.len() + usize::from(target.is_some());
    let mut stack = Vec::new();
    let mut current = os_top();
    while let Some(hwnd) = current
        && missing > 0
        && stack.len() < RANK_WALK_LIMIT
    {
        let kind = if own.iter().any(|&(_, w)| w == hwnd) {
            StackKind::Own
        } else if target == Some(hwnd) {
            StackKind::Target
        } else if os_is_other_app(hwnd) {
            StackKind::OtherApp
        } else {
            StackKind::Ignored
        };
        if matches!(kind, StackKind::Own | StackKind::Target) {
            missing -= 1;
        }
        stack.push(Stacked {
            hwnd,
            kind,
            topmost: os_in_band(hwnd) == Some(true),
        });
        current = os_next(hwnd);
    }
    stack
}

/// 奥の窓から順に `after` の直後へ置く。失敗したら残りを書かず、そこまでに書いた窓の数を返す。
fn write_after(
    ordered: &[(Entity, HWND)],
    after: HWND,
) -> Result<(), (usize, windows_core::Error)> {
    for (written, &(_, hwnd)) in ordered.iter().enumerate() {
        os_write(hwnd, after).map_err(|error| (written, error))?;
    }
    Ok(())
}

/// 純関数：挿入位置を断られたときの、窓の番号に頼らない直し方。
fn instead_of_after(stack: &[Stacked], side: Option<BesideSide>, stay_on_top: bool) -> BesideMove {
    let topmost = stack
        .iter()
        .any(|w| w.kind == StackKind::Target && w.topmost);
    match (side, topmost) {
        (Some(BesideSide::Front), true) => BesideMove::Band(BandOp::Enter),
        (Some(BesideSide::Front), false) => BesideMove::Band(BandOp::Raise),
        (_, true) => BesideMove::Keep,
        (_, false) => decide_beside(stack, None, stay_on_top),
    }
}

/// 途中まで移した窓を、移せなかった窓（`ordered` の最後）の奥へ元の並びで戻す。
fn rejoin(ordered: &[(Entity, HWND)]) {
    for pair in ordered.windows(2).rev() {
        let (hwnd, front) = (pair[0].1, pair[1].1);
        if let Err(error) = os_write(hwnd, front) {
            warn!(
                hwnd = format!("0x{:X}", hwnd as usize),
                %error,
                "[window_beside] could not restore the inner order"
            );
        }
    }
}

#[cfg(test)]
#[path = "window_beside_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "window_beside_real_tests.rs"]
mod real_tests;
