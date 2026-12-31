//! 見張りの止まりの回の檻。
//!
//! 出入りの檻の偽の窓と注入の時計（止まったと見なす時間は 400 ミリ秒）で回し、
//! カーソルの形の押しは受け皿（[`tap_cursor`]）で受ける。

use super::super::MouseWiring;
use super::tests::{Rig, hover, rig, set_surface};
use crate::click::PressNote;
use areka_kanade::ClickButton;
use areka_kanade::HoverEdge;
use areka_placement::seat::SeatMapForTest as _;
use areka_runtime::hold;
use bevy_ecs::prelude::*;
use dola::{TimePoint, TimeSpan};
use std::cell::{Cell, RefCell};
use std::sync::mpsc;
use std::time::Duration;
use wintf::ecs::WindowHidden;
use wintf::ecs::pointer::PointerState;
use wintf::ecs::world::tick_waker::testing;

thread_local! {
    static PUSHED: RefCell<Option<Vec<Entity>>> = const { RefCell::new(None) };
    static HELD_READS: Cell<u32> = const { Cell::new(0) };
    static OS_HELD: Cell<bool> = const { Cell::new(false) };
}

/// 受け皿が据わっていれば形を押した窓を積んで真。
pub(super) fn tap_cursor(window: Entity) -> bool {
    PUSHED.with(|p| p.borrow_mut().as_mut().map(|v| v.push(window)).is_some())
}

fn rest_rig() -> Rig {
    PUSHED.with(|p| *p.borrow_mut() = Some(Vec::new()));
    rig()
}

fn pushed() -> Vec<Entity> {
    PUSHED.with(|p| p.borrow().clone().unwrap_or_default())
}

fn after(ms: u64) -> TimePoint {
    dola::now() + TimeSpan::try_from(Duration::from_millis(ms)).unwrap()
}

/// 当たり判定の上で止まると期限ちょうどに 1 回送り、形を押し、その滞在を使い切る。
#[test]
fn resting_sends_one_hover_at_the_deadline_and_spends_the_stay() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(399);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![]);
    r.clock.set(400);
    assert_eq!(
        r.run(),
        vec![hover(0, HoverEdge::Rest, (20, 10), Some("Head"))]
    );
    assert_eq!(pushed(), vec![win]);
    assert!(r.wiring().hover[&win].rest.spent);
    r.clock.set(10_000);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![win]);
}

/// 待つ間は期限の起こしを預け、送った後は預けない。
#[test]
fn waiting_arms_the_wake_deadline_until_the_send() {
    let mut r = rest_rig();
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    testing::clear();
    r.run();
    assert!(!testing::due_by(after(300)));
    assert!(
        testing::due_by(after(400)),
        "動いた刻みから 400ms 後に起こす"
    );

    r.clock.set(150);
    testing::clear();
    assert_eq!(r.run(), vec![]);
    assert!(!testing::due_by(after(200)));
    assert!(testing::due_by(after(250)), "残り 250ms の後に起こす");

    r.clock.set(400);
    testing::clear();
    assert_eq!(r.run().len(), 1);
    assert!(!testing::due_by(TimePoint::MAX), "送った後は起こさない");
}

/// 送れなくてもその滞在は使い切り、形は押さない。
#[test]
fn a_failed_send_still_spends_the_stay_and_pushes_no_cursor() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    drop(std::mem::replace(&mut r.rx, mpsc::channel().1));
    r.clock.set(400);
    assert_eq!(r.run(), vec![]);
    assert!(r.wiring().hover[&win].rest.spent);
    assert_eq!(pushed(), vec![]);
}

/// どのボタンの押しの旗でも、その滞在では送らない。
#[test]
fn a_press_on_any_button_spends_the_stay() {
    let flags: [fn(&mut PointerState); 5] = [
        |s| s.left_down = true,
        |s| s.right_down = true,
        |s| s.middle_down = true,
        |s| s.xbutton1_down = true,
        |s| s.xbutton2_down = true,
    ];
    for (i, press) in flags.into_iter().enumerate() {
        let mut r = rest_rig();
        let (_win, child) = r.window(0);
        r.point(child, 10, 5);
        r.run();
        r.clock.set(100);
        press(&mut r.world.get_mut::<PointerState>(child).unwrap());
        assert_eq!(r.run(), vec![], "ボタン {i}");
        r.point(child, 10, 5);
        r.clock.set(1_000);
        assert_eq!(r.run(), vec![], "ボタン {i}");
        assert_eq!(pushed(), vec![], "ボタン {i}");
    }
}

/// 本体と相方の窓はそれぞれのスコープで 1 回ずつ送る。
#[test]
fn each_window_sends_once_in_its_own_scope() {
    let mut r = rest_rig();
    let (w0, c0) = r.window(0);
    let (w1, c1) = r.window(1);
    r.point(c0, 10, 5);
    r.point(c1, 60, 5);
    r.run();
    r.clock.set(400);
    let sent = r.run();
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert!(sent.contains(&hover(0, HoverEdge::Rest, (20, 10), Some("Head"))));
    assert!(sent.contains(&hover(1, HoverEdge::Rest, (120, 10), Some("Face"))));
    let mut windows = pushed();
    windows.sort();
    let mut expected = vec![w0, w1];
    expected.sort();
    assert_eq!(windows, expected);
}

fn counting_held() -> bool {
    HELD_READS.with(|c| c.set(c.get() + 1));
    false
}

fn held_reads(r: &mut Rig) -> u32 {
    r.run();
    HELD_READS.with(|c| c.replace(0))
}

/// OS のボタンの状態は当たり判定の中で数えている間だけ読み、当たり判定の外と使い切った後は読まない。
#[test]
fn os_buttons_are_read_only_while_counting_in_a_region() {
    let mut r = rest_rig();
    r.world
        .first_seat_map_mut::<MouseWiring>()
        .unwrap()
        .buttons_held = counting_held;
    let (_win, child) = r.window(0);
    r.point(child, 200, 5);
    r.run();
    HELD_READS.with(|c| c.set(0));
    assert_eq!(held_reads(&mut r), 0, "当たり判定の外");
    r.point(child, 10, 5);
    assert!(held_reads(&mut r) >= 1, "動いた刻み");
    r.clock.set(100);
    assert!(held_reads(&mut r) >= 1, "数えている間");
    r.clock.set(400);
    assert!(held_reads(&mut r) >= 1, "期限の刻み");
    r.clock.set(500);
    assert_eq!(held_reads(&mut r), 0, "使い切った後");
}

/// 動くたびに期限が測り直され、動き続ける間は送らない。動いた刻みは残り 400ms の起こしを預ける。
#[test]
fn continuous_movement_never_sends_and_each_move_restarts_the_wait() {
    let mut r = rest_rig();
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    for i in 1..=20u64 {
        r.clock.set(i * 100);
        r.point(child, 10 + i as i32, 5);
        testing::clear();
        assert_eq!(r.run(), vec![], "{i} 回目");
        assert!(!testing::due_by(after(300)), "{i} 回目");
        assert!(testing::due_by(after(400)), "{i} 回目");
    }
    assert_eq!(pushed(), vec![]);
    r.clock.set(2_399);
    assert_eq!(r.run(), vec![]);
    r.clock.set(2_400);
    assert_eq!(r.run().len(), 1);
}

/// 送った後は同じ当たり判定の中で動いて止まり直しても、もう送らない。
#[test]
fn moving_and_resting_again_in_the_same_region_sends_nothing_more() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(400);
    assert_eq!(r.run().len(), 1);
    r.clock.set(500);
    r.point(child, 12, 5);
    assert_eq!(r.run(), vec![]);
    r.clock.set(900);
    assert_eq!(r.run(), vec![]);
    r.clock.set(5_000);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![win]);
}

/// 窓を出て入り直すと、新しい滞在としてもう 1 回送る。
#[test]
fn leaving_and_reentering_sends_once_more() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(400);
    assert_eq!(r.run().len(), 1);
    r.clock.set(500);
    r.away(child);
    r.run();
    r.clock.set(600);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(999);
    assert_eq!(r.run(), vec![]);
    r.clock.set(1_000);
    assert_eq!(
        r.run(),
        vec![hover(0, HoverEdge::Rest, (20, 10), Some("Head"))]
    );
    assert_eq!(pushed(), vec![win, win]);
    r.clock.set(9_000);
    assert_eq!(r.run(), vec![]);
}

/// 当たり判定の外へ出た後は、期限が来ても送らない。戻れば戻った刻みから数え直す。
#[test]
fn leaving_the_region_before_the_deadline_sends_nothing() {
    let mut r = rest_rig();
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(300);
    r.point(child, 200, 5);
    r.run();
    r.clock.set(1_000);
    assert_eq!(r.run(), vec![]);
    r.point(child, 60, 5);
    r.run();
    r.clock.set(1_399);
    assert_eq!(r.run(), vec![]);
    r.clock.set(1_400);
    assert_eq!(
        r.run(),
        vec![hover(0, HoverEdge::Rest, (120, 10), Some("Face"))]
    );
    assert_eq!(pushed().len(), 1);
}

/// 期限の前に窓を離れれば送らない。
#[test]
fn leaving_the_window_before_the_deadline_sends_nothing() {
    let mut r = rest_rig();
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(300);
    r.away(child);
    r.run();
    r.clock.set(400);
    assert_eq!(r.run(), vec![]);
    r.clock.set(5_000);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![]);
}

/// 当たり判定の無い所と絵の透けた所では、いくら止まっても送らない。
#[test]
fn resting_where_nothing_is_hit_or_on_a_transparent_spot_sends_nothing() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 200, 5);
    r.run();
    r.clock.set(5_000);
    assert_eq!(r.run(), vec![]);
    r.point(win, 10, 5);
    r.run();
    r.clock.set(10_000);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![]);
}

fn os_held() -> bool {
    OS_HELD.with(Cell::get)
}

fn set_os_held(held: bool) {
    OS_HELD.with(|c| c.set(held));
}

fn rest_rig_with_os_buttons() -> Rig {
    let mut r = rest_rig();
    set_os_held(false);
    r.world
        .first_seat_map_mut::<MouseWiring>()
        .unwrap()
        .buttons_held = os_held;
    r
}

/// 押した刻みでその滞在を使い切る。離しても同じ当たり判定では送らず、出て入り直すと送る。
#[test]
fn a_press_spends_the_stay_until_leaving_and_reentering() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(100);
    r.world.get_mut::<PointerState>(child).unwrap().left_down = true;
    assert_eq!(r.run(), vec![]);
    r.point(child, 10, 5);
    r.clock.set(2_000);
    assert_eq!(r.run(), vec![]);
    r.clock.set(2_100);
    r.away(child);
    r.run();
    r.clock.set(2_200);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(2_600);
    assert_eq!(
        r.run(),
        vec![hover(0, HoverEdge::Rest, (20, 10), Some("Head"))]
    );
    assert_eq!(pushed(), vec![win]);
}

/// OS のボタンが押されている間に入った当たり判定では、離しても送らない。
#[test]
fn entering_a_region_with_os_buttons_held_sends_nothing() {
    let mut r = rest_rig_with_os_buttons();
    let (win, child) = r.window(0);
    set_os_held(true);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(400);
    assert_eq!(r.run(), vec![]);
    set_os_held(false);
    r.clock.set(5_000);
    assert_eq!(r.run(), vec![]);
    assert!(r.wiring().hover[&win].rest.spent);
    r.clock.set(5_400);
    assert_eq!(r.run(), vec![]);
    r.clock.set(9_000);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![]);
}

/// areka の押しの控えが残っていても、OS のボタンが離れていれば送る。
#[test]
fn a_leftover_press_record_does_not_block_when_os_buttons_are_released() {
    let mut r = rest_rig_with_os_buttons();
    let (win, child) = r.window(0);
    r.world
        .first_seat_map_mut::<MouseWiring>()
        .unwrap()
        .presses
        .insert(
            (win, ClickButton::Left),
            PressNote {
                double: false,
                by_box: false,
            },
        );
    r.point(child, 10, 5);
    r.run();
    r.clock.set(400);
    assert_eq!(
        r.run(),
        vec![hover(0, HoverEdge::Rest, (20, 10), Some("Head"))]
    );
    assert_eq!(pushed(), vec![win]);
    assert!(
        r.wiring().presses.contains_key(&(win, ClickButton::Left)),
        "控えは消えていない"
    );
}

/// メニューの門が閉じている間は期限を過ぎても送らず、取っ手を落とすと起こしを預け、最初の刻みから 400ms で送る。
#[test]
fn the_menu_gate_defers_the_send_and_opening_it_wakes_the_watch() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    let guard = hold::engage();
    r.clock.set(400);
    assert_eq!(r.run(), vec![]);
    r.clock.set(900);
    assert_eq!(r.run(), vec![]);
    testing::clear();
    drop(guard);
    assert!(testing::due_by(after(50)), "門が開くと起こす");
    r.clock.set(1_000);
    r.run();
    r.clock.set(1_399);
    assert_eq!(r.run(), vec![]);
    r.clock.set(1_400);
    assert_eq!(r.run().len(), 1);
    assert_eq!(pushed(), vec![win]);
}

/// 席を閉じている（muted）間も同じで、開くと起こしを預ける。
#[test]
fn a_muted_seat_defers_the_send_and_unmuting_wakes_the_watch() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.world
        .first_seat_map_mut::<MouseWiring>()
        .unwrap()
        .set_muted(true);
    r.clock.set(900);
    assert_eq!(r.run(), vec![]);
    testing::clear();
    r.world
        .first_seat_map_mut::<MouseWiring>()
        .unwrap()
        .set_muted(false);
    assert!(testing::due_by(after(50)), "開くと起こす");
    r.clock.set(1_000);
    r.run();
    assert_resumes_counting_from_the_first_open_tick_after(&mut r, win);
}

/// 窓が隠れている間も同じで、現れた最初の刻みから数え直す。
#[test]
fn a_hidden_window_defers_the_send_until_it_is_shown_again() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.world.entity_mut(win).insert(WindowHidden);
    r.clock.set(400);
    assert_eq!(r.run(), vec![]);
    r.clock.set(900);
    assert_eq!(r.run(), vec![]);
    r.world.entity_mut(win).remove::<WindowHidden>();
    r.clock.set(1_000);
    r.run();
    assert_resumes_counting_from_the_first_open_tick_after(&mut r, win);
}

fn assert_resumes_counting_from_the_first_open_tick_after(r: &mut Rig, win: Entity) {
    r.clock.set(1_399);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![]);
    r.clock.set(1_400);
    assert_eq!(
        r.run(),
        vec![hover(0, HoverEdge::Rest, (20, 10), Some("Head"))]
    );
    assert_eq!(pushed(), vec![win]);
}

/// 止まったまま面が替わっても数え直さず、送る名前は替わった後の面で引き直した当たり判定。
#[test]
fn a_surface_change_while_resting_keeps_the_deadline_and_sends_the_new_name() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(200);
    set_surface(true, false);
    assert_eq!(r.run(), vec![]);
    r.clock.set(399);
    assert_eq!(r.run(), vec![]);
    r.clock.set(400);
    assert_eq!(
        r.run(),
        vec![hover(0, HoverEdge::Rest, (20, 10), Some("Swap"))]
    );
    assert_eq!(pushed(), vec![win]);
}

/// 面が替わって当たり判定が無くなったら送らない。
#[test]
fn a_surface_change_that_leaves_no_hit_sends_nothing() {
    let mut r = rest_rig();
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(200);
    set_surface(false, true);
    assert_eq!(r.run(), vec![]);
    r.clock.set(400);
    assert_eq!(r.run(), vec![]);
    r.clock.set(5_000);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![]);
}

/// 送った後に面が替わって名前が変わっても、同じ滞在ではもう送らない。
#[test]
fn a_name_change_after_the_send_does_not_send_again() {
    let mut r = rest_rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.clock.set(400);
    assert_eq!(r.run().len(), 1);
    set_surface(true, false);
    r.clock.set(500);
    assert_eq!(r.run(), vec![]);
    r.clock.set(5_000);
    assert_eq!(r.run(), vec![]);
    assert_eq!(pushed(), vec![win]);
}
