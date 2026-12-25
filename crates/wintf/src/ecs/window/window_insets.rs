//! 窓を立つ矩形より広げる余白と、OS との境目で足し引きする表。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{PoisonError, RwLock};

use bevy_ecs::prelude::*;
use tracing::{debug, trace};

use crate::bindings::{
    CW_USEDEFAULT, HWND, IsIconic, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WINDOWPOS,
};
use crate::ecs::types::{InsetsPx, Point, RectI};
use crate::win_style::SetWindowPosFlags;

use super::command::{
    SetWindowPosCommand, WindowPosArgs, is_self_initiated, read_back_window_rect, window_pos_args,
};
use super::components::Window;
use super::transition_diag::{ORIGIN_WINDOW_INSETS, WriteTag};
use super::window_handle::WindowHandle;
use super::window_pos::WindowPos;

/// 窓を立つ矩形より広げる幅。付ける窓は枠が無く、`DpiSuggestedRectPolicy::ExternalAuthority` を持つこと。
///
/// 広げるのをやめるときは、外さずに 0 を書く（外した窓は最後の幅のまま残る）。
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowInsets(pub InsetsPx);

/// 窓 1 枚の足し引きの行。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Row {
    /// 求める余白。
    target: InsetsPx,
    /// OS へ書いた余白。
    applied: InsetsPx,
    /// 今の流しで `applied` を替えた窓の、次の指令が失敗したら戻す余白と立つ矩形。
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

/// 窓の余白を表の求める余白と比べ、書けていない窓に位置と大きさの指令を積む系。
///
/// 書き込みの失敗と取っ手の付け替えは [`WindowInsets`] の変化に現れないので、変化の印でなく表と比べる。
/// 配置の指令と [`apply_window_pos_changes`](crate::ecs::graphics::apply_window_pos_changes) の後に、
/// 今の [`WindowPos`] の値で積む。先に積まれた移動だけの指令とは 1 本に合流する。
pub fn apply_window_insets(
    windows: Query<(&WindowHandle, &WindowPos, &WindowInsets), With<Window>>,
) {
    for (&handle, pos, &WindowInsets(insets)) in &windows {
        let (Some(position), Some(size)) = (pos.position, pos.size) else {
            trace!(hwnd = ?handle.hwnd(), "[apply_window_insets] 位置か大きさが無いので積まない");
            continue;
        };
        if position.x == CW_USEDEFAULT || size.width == CW_USEDEFAULT {
            trace!(hwnd = ?handle.hwnd(), "[apply_window_insets] CW_USEDEFAULT なので積まない");
            continue;
        }
        if !needs_command(handle.hwnd(), insets) {
            continue;
        }
        // 最小化の間の `WindowPos` は小さい矩形なので、表を替えずに待ち、元に戻ってから積む。
        if is_minimized(handle.hwnd()) {
            trace!(hwnd = ?handle.hwnd(), "[apply_window_insets] 最小化した窓なので積まない");
            continue;
        }
        let pending = if target(handle.hwnd()) == insets {
            take_retry(handle.hwnd())
        } else {
            set_target(handle.hwnd(), insets)
        };
        if !pending {
            continue;
        }
        debug!(
            hwnd = ?handle.hwnd(),
            ?insets,
            x = position.x,
            y = position.y,
            width = size.width,
            height = size.height,
            "[apply_window_insets] 余白の指令を積む"
        );
        SetWindowPosCommand::enqueue(
            SetWindowPosCommand::new(
                handle,
                position.x,
                position.y,
                size.width,
                size.height,
                SetWindowPosFlags((SWP_NOZORDER | SWP_NOACTIVATE) as u32),
                None,
            )
            .with_tag(WriteTag {
                origin: ORIGIN_WINDOW_INSETS,
                ..WriteTag::UNTAGGED
            }),
        );
    }
}

/// 求める余白。表に無い窓は 0。
fn target(hwnd: HWND) -> InsetsPx {
    ROWS.with_borrow(|rows| rows.get(&hwnd).map_or_else(InsetsPx::default, |r| r.target))
}

/// 余白が表の求める余白と違うか、積み直しの 1 度が残っているか。表は替えない。
fn needs_command(hwnd: HWND, insets: InsetsPx) -> bool {
    ROWS.with_borrow(|rows| match rows.get(&hwnd) {
        Some(row) => row.target != insets || (row.target != row.applied && !row.retried),
        None => insets != InsetsPx::default(),
    })
}

/// 求める余白を替え、積み直しを 1 度だけ許す。書いた余白と違えば `true`。
/// 余白を持ったことの無い窓の 0 では行を作らない。
fn set_target(hwnd: HWND, target: InsetsPx) -> bool {
    ROWS.with_borrow_mut(|rows| {
        if target == InsetsPx::default() && !rows.contains_key(&hwnd) {
            return false;
        }
        let row = rows.entry(hwnd).or_default();
        row.target = target;
        row.retried = false;
        row.target != row.applied
    })
}

/// 求める余白がまだ書けていない窓に、1 度だけ `true` を返す。
fn take_retry(hwnd: HWND) -> bool {
    ROWS.with_borrow_mut(|rows| match rows.get_mut(&hwnd) {
        Some(row) if row.target != row.applied && !row.retried => {
            row.retried = true;
            true
        }
        _ => false,
    })
}

/// 位置と大きさの両方を書く指令か。余白はこの指令でだけ替わる。
fn writes_whole_rect(cmd: &SetWindowPosCommand) -> bool {
    cmd.flags.0 & (SWP_NOMOVE | SWP_NOSIZE) as u32 == 0
}

fn rect_at(x: i32, y: i32, width: i32, height: i32) -> RectI {
    RectI {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    }
}

/// 流す指令が位置と大きさの両方を書く窓の「書いた余白」を求める余白へ替え、立つ矩形を
/// そういう指令の最後の値にする。
///
/// `WM_WINDOWPOSCHANGED` は書き込みの内側で届くので、OS へ書く前に呼ぶ。最小化した窓の指令は
/// 小さい矩形なので、余白を替えない。
pub(crate) fn settle(commands: &[SetWindowPosCommand]) {
    ROWS.with_borrow_mut(|rows| {
        if rows.is_empty() {
            return;
        }
        for cmd in commands {
            if !writes_whole_rect(cmd) {
                continue;
            }
            let hwnd = cmd.hwnd.hwnd();
            let Some(row) = rows.get_mut(&hwnd) else {
                continue;
            };
            if row.target != row.applied {
                if is_minimized(hwnd) {
                    continue;
                }
                row.previous = Some((row.applied, STANDING.get(hwnd)));
                row.applied = row.target;
            } else if row.previous.is_none() {
                continue;
            }
            STANDING.set(hwnd, rect_at(cmd.x, cmd.y, cmd.width, cmd.height));
        }
    });
}

/// 1 本ずつの道で書いた指令の成否を表へ写す。今の流しで余白を替えた窓の、位置と大きさの両方を
/// 書く指令だけを見る。
///
/// まとめての書き込みは成れば全部の窓が新しい余白になるので、写す事が無い。`EndDeferWindowPos` の
/// 失敗では一部の窓が動いた後かもしれず、続く 1 本ずつの書き直しも失敗したら、窓がもう書く値に
/// 居るかを OS に尋ねて決める。
pub(crate) fn note_write(cmd: &SetWindowPosCommand, ok: bool) {
    let hwnd = cmd.hwnd.hwnd();
    let changing =
        ROWS.with_borrow(|rows| rows.get(&hwnd).is_some_and(|row| row.previous.is_some()));
    if !changing || !writes_whole_rect(cmd) {
        return;
    }
    let args = window_pos_args(cmd);
    let written = rect_at(args.x, args.y, args.cx, args.cy);
    if !ok && read_back_window_rect(hwnd) != Some(written) {
        write_failed(hwnd);
        return;
    }
    // 同じ窓の後の指令が失敗したら、ここで書けた余白と矩形へ戻す。
    ROWS.with_borrow_mut(|rows| {
        if let Some(row) = rows.get_mut(&hwnd) {
            let standing = rect_at(cmd.x, cmd.y, cmd.width, cmd.height);
            row.previous = Some((row.applied, Some(standing)));
        }
    });
}

/// 今の流しで替えた「書いた余白」と立つ矩形を、書く前の値へ戻す。替えていない窓では何もしない。
///
/// 1 本ずつの道で、位置と大きさの両方を書く指令が失敗し、窓も動いていないときにだけ呼ぶ。
/// 重なりだけ・位置だけの指令の失敗では呼ばない。1 件も当たらなかった束では [`unsettle`] が呼ぶ。
fn write_failed(hwnd: HWND) {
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

/// 1 件も当たらなかった束のために替えた「書いた余白」を、どの窓でも戻す。
///
/// 続く 1 本ずつの道では、余白の指令より先の指令の知らせが古い窓の矩形で届く。余白は、替える指令を
/// 書く直前に [`settle`] で替え直す。
pub(crate) fn unsettle() {
    let windows: Vec<HWND> = ROWS.with_borrow(|rows| rows.keys().copied().collect());
    windows.into_iter().for_each(write_failed);
}

/// 流しを終える。書く前の値を捨て、求める余白も書いた余白も 0 の窓を両方の表から消す。
///
/// [`settle`] からここまでは入れ子にしないこと。内側の流しが外側の書く前の値を捨てるので、その後の
/// 失敗で戻せなくなる。知らせの受け手は再入の錠を取って流すので、錠を取った流しの内側では入れ子にならない。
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

/// `WM_WINDOWPOSCHANGED` を受けた窓の今の矩形を立つ矩形へ縮め、立つ矩形の表へ写す。
///
/// まとめての書き込みの知らせは全部の指令が当たった後に届き、先の指令や、位置・大きさを書かない指令の
/// 知らせは当たる前の矩形を運ぶ。書いた余白と組になるのは OS が今答える矩形なので、知らせの値は
/// 矩形を読めないときだけ使う。
///
/// 足し引きの表に無い窓で読み直すのは、自分の書き込みの知らせだけである。外からの知らせと、
/// 最小化した窓（OS は画面の外の小さい矩形を送る）では、届いた矩形のまま返す。
pub(crate) fn receive(hwnd: HWND, os: &WINDOWPOS) -> WINDOWPOS {
    let in_table = ROWS.with_borrow(|rows| rows.contains_key(&hwnd));
    if !(in_table || is_self_initiated()) || is_minimized(hwnd) {
        return *os;
    }
    let rect = read_back_window_rect(hwnd).unwrap_or_else(|| rect_at(os.x, os.y, os.cx, os.cy));
    let standing = contract(hwnd, rect);
    note_standing(hwnd, standing);
    WINDOWPOS {
        x: standing.left,
        y: standing.top,
        cx: standing.right - standing.left,
        cy: standing.bottom - standing.top,
        ..*os
    }
}

fn is_minimized(hwnd: HWND) -> bool {
    // SAFETY: Win32 境界。取っ手の値を渡すだけの読みで、無効な取っ手には偽が返る。
    unsafe { IsIconic(hwnd) }.as_bool()
}

/// 窓を両方の表から消す。取っ手の値は OS が使い回すので、窓が無くなるときに必ず呼ぶ。
pub(crate) fn forget(hwnd: HWND) {
    ROWS.with_borrow_mut(|rows| rows.remove(&hwnd));
    STANDING.remove(hwnd);
}

/// 取り出した指令を OS を呼ばずに流す口（本番の経路では呼ばない）。
#[cfg(any(test, feature = "test-support"))]
#[path = "window_insets_test_support.rs"]
pub mod insets_double;

#[cfg(test)]
#[path = "window_insets_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "window_insets_flush_tests.rs"]
mod flush_tests;

#[cfg(test)]
#[path = "window_insets_real_tests.rs"]
mod real_tests;
