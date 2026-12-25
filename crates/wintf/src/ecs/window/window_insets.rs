//! 窓を立つ矩形より広げる余白と、OS との境目で足し引きする表。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{PoisonError, RwLock};

use bevy_ecs::prelude::*;

use crate::bindings::{HWND, SWP_NOMOVE, SWP_NOSIZE};
use crate::ecs::types::{InsetsPx, Point, RectI};

use super::command::{SetWindowPosCommand, WindowPosArgs};
use super::window_handle::WindowHandle;

/// 窓を立つ矩形より広げる幅。付ける窓は枠が無く、`DpiSuggestedRectPolicy::ExternalAuthority` を持つこと。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowInsets(pub InsetsPx);

/// 窓 1 枚の足し引きの行。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Row {
    /// 求める余白。
    target: InsetsPx,
    /// OS へ書いた余白。
    applied: InsetsPx,
    /// 今の流しで `applied` を替えた窓の、書く前の余白と立つ矩形。
    previous: Option<(InsetsPx, Option<RectI>)>,
    /// 書けていない余白の指令を積み直したか。
    retried: bool,
}

thread_local! {
    /// 足し引きの表。並列に走るテストの偽の取っ手が同じ値でも混ざらないよう、スレッドごとに持つ。
    static ROWS: RefCell<BTreeMap<HWND, Row>> = const { RefCell::new(BTreeMap::new()) };
}

static STANDING: StandingRects = StandingRects::new();

/// 余白のある窓の立つ矩形の表。鍵は取っ手の番号（`HWND` はスレッドを越えられない）。
struct StandingRects {
    /// `rows` の行の数。書きのロックの中でだけ替えるので、0 と読めたら表は空である。
    len: AtomicUsize,
    rows: RwLock<BTreeMap<usize, RectI>>,
}

impl StandingRects {
    const fn new() -> Self {
        Self {
            len: AtomicUsize::new(0),
            rows: RwLock::new(BTreeMap::new()),
        }
    }

    fn get(&self, hwnd: HWND) -> Option<RectI> {
        if self.len.load(Ordering::Acquire) == 0 {
            return None;
        }
        self.rows
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(hwnd as usize))
            .copied()
    }

    fn set(&self, hwnd: HWND, rect: RectI) {
        let mut rows = self.rows.write().unwrap_or_else(PoisonError::into_inner);
        rows.insert(hwnd as usize, rect);
        self.len.store(rows.len(), Ordering::Release);
    }

    fn remove(&self, hwnd: HWND) {
        if self.len.load(Ordering::Acquire) == 0 {
            return;
        }
        let mut rows = self.rows.write().unwrap_or_else(PoisonError::into_inner);
        rows.remove(&(hwnd as usize));
        self.len.store(rows.len(), Ordering::Release);
    }
}

/// 余白のある窓の立つ矩形（どのスレッドからも読める）。余白の無い窓は `None`。
pub fn standing_rect(window: WindowHandle) -> Option<RectI> {
    STANDING.get(window.hwnd())
}

/// 立つ座標を OS のクライアント座標へ直す。窓を作ったスレッドから呼ぶ。
pub fn standing_to_client(window: WindowHandle, p: Point) -> Point {
    let applied = applied(window.hwnd());
    Point::new(p.x + applied.left, p.y + applied.top)
}

/// OS のクライアント座標を立つ座標へ直す。
pub(crate) fn to_standing_point(hwnd: HWND, p: (i32, i32)) -> (i32, i32) {
    let applied = applied(hwnd);
    (p.0 - applied.left, p.1 - applied.top)
}

/// 立つ矩形の左上を、OS の窓の左上へ直す。
pub(crate) fn to_os_origin(hwnd: HWND, p: (i32, i32)) -> (i32, i32) {
    let applied = applied(hwnd);
    (p.0 - applied.left, p.1 - applied.top)
}

/// 立つ矩形の書込引数を OS の窓の引数へ広げる。位置か大きさを書かない側は触らない。
pub(crate) fn expand(mut args: WindowPosArgs) -> WindowPosArgs {
    let applied = applied(args.hwnd);
    if args.flags.0 & SWP_NOMOVE as u32 == 0 {
        args.x -= applied.left;
        args.y -= applied.top;
    }
    if args.flags.0 & SWP_NOSIZE as u32 == 0 {
        args.cx += applied.left + applied.right;
        args.cy += applied.top + applied.bottom;
    }
    args
}

/// OS の窓の矩形を立つ矩形へ縮める。
pub(crate) fn contract(hwnd: HWND, os: RectI) -> RectI {
    let applied = applied(hwnd);
    RectI {
        left: os.left + applied.left,
        top: os.top + applied.top,
        right: os.right - applied.right,
        bottom: os.bottom - applied.bottom,
    }
}

/// OS へ書いた余白。表に無い窓は 0。
fn applied(hwnd: HWND) -> InsetsPx {
    ROWS.with_borrow(|rows| {
        rows.get(&hwnd)
            .map_or_else(InsetsPx::default, |r| r.applied)
    })
}

/// 求める余白を替え、積み直しを 1 度だけ許す。余白を持ったことの無い窓の 0 では行を作らない。
pub(crate) fn set_target(hwnd: HWND, target: InsetsPx) {
    ROWS.with_borrow_mut(|rows| {
        if target == InsetsPx::default() && !rows.contains_key(&hwnd) {
            return;
        }
        let row = rows.entry(hwnd).or_default();
        row.target = target;
        row.retried = false;
    });
}

/// 求める余白がまだ書けていない窓に、1 度だけ `true` を返す。
pub(crate) fn take_retry(hwnd: HWND) -> bool {
    ROWS.with_borrow_mut(|rows| match rows.get_mut(&hwnd) {
        Some(row) if row.target != row.applied && !row.retried => {
            row.retried = true;
            true
        }
        _ => false,
    })
}

/// 流す指令が位置と大きさの両方を書く窓の「書いた余白」を求める余白へ替える。
///
/// `WM_WINDOWPOSCHANGED` は書き込みの内側で届くので、OS へ書く前に呼ぶ。
pub(crate) fn settle(commands: &[SetWindowPosCommand]) {
    ROWS.with_borrow_mut(|rows| {
        if rows.is_empty() {
            return;
        }
        for cmd in commands {
            if cmd.flags.0 & (SWP_NOMOVE | SWP_NOSIZE) as u32 != 0 {
                continue;
            }
            let hwnd = cmd.hwnd.hwnd();
            let Some(row) = rows.get_mut(&hwnd) else {
                continue;
            };
            if row.target == row.applied {
                continue;
            }
            row.previous = Some((row.applied, STANDING.get(hwnd)));
            row.applied = row.target;
            STANDING.set(
                hwnd,
                RectI {
                    left: cmd.x,
                    top: cmd.y,
                    right: cmd.x + cmd.width,
                    bottom: cmd.y + cmd.height,
                },
            );
        }
    });
}

/// 今の流しで替えた「書いた余白」と立つ矩形を、書く前の値へ戻す。替えていない窓では何もしない。
pub(crate) fn write_failed(hwnd: HWND) {
    ROWS.with_borrow_mut(|rows| {
        let Some(row) = rows.get_mut(&hwnd) else {
            return;
        };
        let Some((applied, standing)) = row.previous.take() else {
            return;
        };
        row.applied = applied;
        match standing {
            Some(rect) => STANDING.set(hwnd, rect),
            None => STANDING.remove(hwnd),
        }
    });
}

/// 流しを終える。書く前の値を捨て、求める余白も書いた余白も 0 の窓を両方の表から消す。
pub(crate) fn finish() {
    ROWS.with_borrow_mut(|rows| {
        rows.retain(|&hwnd, row| {
            row.previous = None;
            let keep = row.target != InsetsPx::default() || row.applied != InsetsPx::default();
            if !keep {
                STANDING.remove(hwnd);
            }
            keep
        });
    });
}

/// OS から届いた立つ矩形を写す。足し引きの表に無い窓の行は作らない（消した窓を復活させない）。
pub(crate) fn note_standing(hwnd: HWND, rect: RectI) {
    if ROWS.with_borrow(|rows| rows.contains_key(&hwnd)) {
        STANDING.set(hwnd, rect);
    }
}

/// 窓を両方の表から消す。取っ手の値は OS が使い回すので、窓が無くなるときに必ず呼ぶ。
pub(crate) fn forget(hwnd: HWND) {
    ROWS.with_borrow_mut(|rows| rows.remove(&hwnd));
    STANDING.remove(hwnd);
}

#[cfg(test)]
#[path = "window_insets_tests.rs"]
mod tests;
