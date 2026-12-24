//! メニューが開いている間の押し・キー・マウスの知らせを SHIORI へ届けない門。

use std::cell::Cell;
use std::marker::PhantomData;
use std::time::Duration;

use wintf::ecs::pointer::PointerState;
use wintf::ecs::window::break_key_run;
use wintf::ecs::world::TickWaker;

const BUTTONS: usize = 5;

thread_local! {
    static HELD: Cell<bool> = const { Cell::new(false) };
    static SWALLOWED: Cell<[bool; BUTTONS]> = const { Cell::new([false; BUTTONS]) };
}

/// 門を閉じる取っ手。落とすと門が開く（飲む印は残す）。
pub struct HoldGuard(PhantomData<*const ()>);

impl Drop for HoldGuard {
    fn drop(&mut self) {
        HELD.with(|h| h.set(false));
        TickWaker::new().wake_after(Duration::ZERO);
    }
}

/// 門を閉じ、押しっぱなしの続きを切る。閉じている門へ重ねて呼ばない（メニューは 1 つ）。
pub fn engage() -> HoldGuard {
    debug_assert!(!is_held(), "hold engaged twice");
    HELD.with(|h| h.set(true));
    break_key_run();
    HoldGuard(PhantomData)
}

/// 門が閉じているか。
pub fn is_held() -> bool {
    HELD.with(Cell::get)
}

fn pressed(state: &PointerState) -> [bool; BUTTONS] {
    [
        state.left_down,
        state.right_down,
        state.middle_down,
        state.xbutton1_down,
        state.xbutton2_down,
    ]
}

fn released(state: &PointerState) -> [bool; BUTTONS] {
    let r = &state.released;
    [r.left, r.right, r.middle, r.xbutton1, r.xbutton2]
}

/// 押しの受け手から呼ぶ。門が閉じていれば押された釦を飲む印に足して true、
/// 開いていれば押された釦の飲む印を消して false。
pub fn note_press(state: &PointerState) -> bool {
    let held = is_held();
    let down = pressed(state);
    SWALLOWED.with(|s| {
        let mut marks = s.get();
        for (mark, d) in marks.iter_mut().zip(down) {
            if d {
                *mark = held;
            }
        }
        s.set(marks);
    });
    held
}

/// 離しの受け手から呼ぶ。離された釦に飲む印があれば消して true（この離しは捨てる）。
pub fn take_swallowed_release(state: &PointerState) -> bool {
    let up = released(state);
    SWALLOWED.with(|s| {
        let mut marks = s.get();
        let mut taken = false;
        for (mark, u) in marks.iter_mut().zip(up) {
            if u && *mark {
                *mark = false;
                taken = true;
            }
        }
        s.set(marks);
        taken
    })
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod tests;
