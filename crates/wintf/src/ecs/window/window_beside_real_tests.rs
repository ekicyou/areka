//! テストが自分で作った窓どうしで、相手の直上・直下・最前面の相手・最前面からの戻しを確かめる。
//!
//! 主張は自分の窓どうしの前後と帯だけに向ける。ほかのプロセスの窓は測りと書き込みの間にも出入りし、
//! 挿入位置の窓が消えると別の正しい書き方に替わるので、窓を並べ直して決まった回数まで試す。

use windows_core::w;

use super::*;
use crate::api::create_test_window;
use crate::bindings::{
    DestroyWindow, HWND_NOTOPMOST, HWND_TOPMOST, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_VISIBLE,
};
use crate::ecs::window::zorder_pair_test_support::{insert_after, owner_of};

const ATTEMPTS: usize = 20;

/// 自分の窓 2 枚（A が手前）・相手・見張りの窓。落とすと壊す。
struct Windows {
    a: HWND,
    b: HWND,
    target: HWND,
    witness: HWND,
}

impl Windows {
    fn new() -> Self {
        Self::create(false)
    }

    /// 本番のゴーストと同じに、手前の A を奥の B の持ち物にする。
    fn owner_chain() -> Self {
        Self::create(true)
    }

    fn create(owned: bool) -> Self {
        let create = |owner| {
            create_test_window(
                (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as u32,
                WS_POPUP | WS_VISIBLE as u32,
                owner,
                w!("wintf-beside-real"),
            )
        };
        let b = create(None);
        Self {
            a: create(owned.then_some(b)),
            b,
            target: create(None),
            witness: create(None),
        }
    }

    fn all(&self) -> [HWND; 4] {
        [self.a, self.b, self.target, self.witness]
    }

    /// 4 枚を `order`（手前から奥）に並べ、先頭の `topmost` 枚を最前面、残りを最前面でない窓にする。
    fn arrange(&self, order: [HWND; 4], topmost: usize) {
        for hwnd in self.all() {
            insert_after(hwnd, HWND_NOTOPMOST);
        }
        let (front, rest) = order.split_at(topmost);
        for &hwnd in front.iter().rev() {
            insert_after(hwnd, HWND_TOPMOST);
        }
        for pair in rest.windows(2) {
            insert_after(pair[1], pair[0]);
        }
    }

    /// 4 枚の今の並び（手前から奥）と、それぞれが最前面か。
    fn now(&self) -> Vec<(HWND, bool)> {
        let all = self.all();
        std::iter::successors(os_top(), |&hwnd| os_next(hwnd))
            .take(RANK_WALK_LIMIT)
            .filter(|hwnd| all.contains(hwnd))
            .map(|hwnd| (hwnd, os_in_band(hwnd) == Some(true)))
            .collect()
    }

    /// `start` に並べて 1 回直すと `expected` になることを、決まった回数まで試す。
    fn check(
        &self,
        side: Option<BesideSide>,
        start: ([HWND; 4], usize),
        expected: ([HWND; 4], usize),
    ) {
        let mut world = World::new();
        let beside = Beside {
            windows: [self.b, self.a]
                .map(|hwnd| world.spawn(WindowHandle::new(hwnd)).id())
                .to_vec(),
            target: side.map(|side| (WindowId(self.target as isize), side)),
        };
        let as_rows = |(order, topmost): ([HWND; 4], usize)| -> Vec<(HWND, bool)> {
            let row = |(i, hwnd)| (hwnd, i < topmost);
            order.into_iter().enumerate().map(row).collect()
        };
        let (start_rows, expected) = (as_rows(start), as_rows(expected));
        let mut seen = Vec::new();
        for _ in 0..ATTEMPTS {
            self.arrange(start.0, start.1);
            if self.now() != start_rows {
                seen.push("not arranged".to_owned());
                continue;
            }
            let outcome = put_beside(&world, ZOrderChainKey(0), &beside);
            let now = self.now();
            if now == expected {
                return;
            }
            seen.push(format!("{now:?} {outcome:?}"));
        }
        panic!("expected {expected:?}, seen {seen:#?}");
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        for hwnd in self.all() {
            // SAFETY: Win32 境界。自分で作った窓を、作ったスレッドで壊す。
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_windows_go_right_before_a_normal_target() {
    let w = Windows::new();
    let (a, b, t, p) = (w.a, w.b, w.target, w.witness);
    w.check(
        Some(BesideSide::Front),
        ([p, t, a, b], 0),
        ([p, a, b, t], 0),
    );
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_windows_go_right_behind_a_normal_target() {
    let w = Windows::new();
    let (a, b, t, p) = (w.a, w.b, w.target, w.witness);
    w.check(Some(BesideSide::Back), ([a, b, t, p], 0), ([t, a, b, p], 0));
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_windows_join_a_topmost_target_on_either_side() {
    let w = Windows::new();
    let (a, b, t, p) = (w.a, w.b, w.target, w.witness);
    w.check(
        Some(BesideSide::Front),
        ([p, t, a, b], 2),
        ([p, a, b, t], 4),
    );
    w.check(Some(BesideSide::Back), ([t, p, a, b], 2), ([t, a, b, p], 4));
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_windows_return_from_topmost_in_their_order() {
    let w = Windows::new();
    let (a, b, t, p) = (w.a, w.b, w.target, w.witness);
    w.check(None, ([t, a, b, p], 3), ([t, a, b, p], 1));
    w.check(
        Some(BesideSide::Front),
        ([a, b, p, t], 2),
        ([a, b, p, t], 0),
    );
}

#[test]
#[ignore = "GUI: 窓を出し、入力を奪いうる（排他テストの机で --ignored gui_）"]
fn gui_an_owner_chain_goes_to_either_side_in_its_order() {
    let w = Windows::owner_chain();
    let (a, b, t, p) = (w.a, w.b, w.target, w.witness);
    assert_eq!(owner_of(a), Some(b));
    w.check(
        Some(BesideSide::Front),
        ([p, t, a, b], 0),
        ([p, a, b, t], 0),
    );
    w.check(Some(BesideSide::Back), ([a, b, t, p], 0), ([t, a, b, p], 0));
    w.check(
        Some(BesideSide::Front),
        ([p, t, a, b], 2),
        ([p, a, b, t], 4),
    );
    w.check(Some(BesideSide::Back), ([t, p, a, b], 2), ([t, a, b, p], 4));
    w.check(None, ([t, a, b, p], 3), ([t, a, b, p], 1));
}
