//! 毎 tick の窓の見張りの系の檻。
//!
//! 偽の窓（`Window`＋`CharWindowMarker`）の子に `PointerState` を載せ、注入の時計で系を回す。

use super::super::pointer_test_support::{drain_mouse, world_with_wiring};
use super::super::{MouseWiring, on_char_pointer_moved};
use super::char_watch;
use crate::balloon::test_support::{capture_logs, empty_runtime, headless_runtime_wiring};
use areka_kanade::{ClickButton, HoverEdge, KanadeMsg, MouseEventKind, MouseInput};
use areka_placement::seat::SeatMapForTest as _;
use areka_placement::spawn::CharWindowMarker;
use areka_runtime::hit_region::HitRegion;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::prelude::*;
use dola::TimeSpan;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{MutexGuard, mpsc};
use std::time::Duration;
use wintf::ecs::pointer::{Phase, PointerState, WheelDelta};
use wintf::ecs::world::tick_waker::testing;
use wintf::ecs::{PhysicalPoint, Window};

thread_local! {
    /// 真なら、どの位置も当たり判定「Swap」（止まったまま当たり判定が替わった、を作る）。
    static SWAPPED: Cell<bool> = const { Cell::new(false) };
    /// 真なら、どの位置も当たり判定「無し」（面の替わりで当たりが消えた、を作る）。
    static EMPTIED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn set_surface(swapped: bool, emptied: bool) {
    SWAPPED.with(|s| s.set(swapped));
    EMPTIED.with(|s| s.set(emptied));
}

/// x < 50 → Head、50 ≤ x < 100 → Face、それ以外 → 無し。座標は 2 倍（縮約後と分かるように）。
fn mock(scope: u32, x: i64, y: i64) -> HitRegion {
    let region = if EMPTIED.with(Cell::get) {
        None
    } else if SWAPPED.with(Cell::get) {
        Some("Swap")
    } else if x < 50 {
        Some("Head")
    } else if x < 100 {
        Some("Face")
    } else {
        None
    };
    HitRegion {
        scope,
        region: region.map(str::to_owned),
        surface_point: (x * 2, y * 2),
    }
}

pub(super) struct Rig {
    pub(super) world: World,
    pub(super) rx: mpsc::Receiver<KanadeMsg>,
    pub(super) clock: Rc<Cell<u64>>,
    /// 溜めは起こしの期限を預けるので、プロセスに 1 つの起こしの跡を読む他のテストと順に回す。
    _serial: MutexGuard<'static, ()>,
}

pub(super) fn rig() -> Rig {
    let serial = testing::lock();
    set_surface(false, false);
    let clock = Rc::new(Cell::new(0));
    let c = clock.clone();
    let (world, rx) = world_with_wiring(mock, Box::new(move || c.get()));
    Rig {
        world,
        rx,
        clock,
        _serial: serial,
    }
}

impl Rig {
    /// 偽のキャラ窓と、その子（絵の当たった所）。
    pub(super) fn window(&mut self, scope: usize) -> (Entity, Entity) {
        let win = self
            .world
            .spawn((
                Window::default(),
                (
                    CharWindowMarker { scope },
                    areka_placement::spawn::GhostWindowMarker {
                        seat: areka_placement::seat::GhostSeatId::FIRST,
                    },
                ),
            ))
            .id();
        let child = self.world.spawn(ChildOf(win)).id();
        (win, child)
    }

    /// `e` に `PointerState` を載せる（ホイールは 0）。
    pub(super) fn point(&mut self, e: Entity, x: i32, y: i32) {
        self.point_wheel(e, x, y, 0, 0);
    }

    fn point_wheel(&mut self, e: Entity, x: i32, y: i32, vertical: i16, horizontal: i16) {
        self.world.entity_mut(e).insert(PointerState {
            client_point: PhysicalPoint::new(x, y),
            wheel: WheelDelta {
                vertical,
                horizontal,
            },
            ..Default::default()
        });
    }

    pub(super) fn away(&mut self, e: Entity) {
        self.world.entity_mut(e).remove::<PointerState>();
    }

    pub(super) fn run(&mut self) -> Vec<MouseInput> {
        char_watch(&mut self.world);
        // 本番では FrameFinalize がホイールを 0 に戻す（1 tick だけ有効）。
        let owners: Vec<Entity> = self
            .world
            .query_filtered::<Entity, With<PointerState>>()
            .iter(&self.world)
            .collect();
        for e in owners {
            self.world.get_mut::<PointerState>(e).unwrap().wheel = WheelDelta::default();
        }
        self.drain()
    }

    fn drain(&mut self) -> Vec<MouseInput> {
        drain_mouse(&self.rx)
    }

    pub(super) fn wiring(&self) -> &MouseWiring {
        self.world.first_seat_map::<MouseWiring>().unwrap()
    }
}

pub(super) fn hover(
    scope: u32,
    edge: HoverEdge,
    at: (i64, i64),
    region: Option<&str>,
) -> MouseInput {
    MouseInput {
        scope,
        x: at.0,
        y: at.1,
        region: region.map(str::to_owned),
        kind: MouseEventKind::Hover(edge),
    }
}

fn wheel(scope: u32, delta: i32, at: (i64, i64), region: Option<&str>) -> MouseInput {
    MouseInput {
        scope,
        x: at.0,
        y: at.1,
        region: region.map(str::to_owned),
        kind: MouseEventKind::Wheel { delta },
    }
}

/// 入る順: EnterAll → Enter。A→B は Leave(A) → Enter(B)。出る順: Leave → LeaveAll。
#[test]
fn enter_move_across_and_leave_in_order() {
    let mut r = rig();
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    assert_eq!(
        r.run(),
        vec![
            hover(0, HoverEdge::EnterAll, (20, 10), Some("Head")),
            hover(0, HoverEdge::Enter, (20, 10), Some("Head")),
        ]
    );
    r.point(child, 60, 5);
    assert_eq!(
        r.run(),
        vec![
            hover(0, HoverEdge::Leave, (120, 10), Some("Head")),
            hover(0, HoverEdge::Enter, (120, 10), Some("Face")),
        ]
    );
    r.away(child);
    assert_eq!(
        r.run(),
        vec![
            hover(0, HoverEdge::Leave, (120, 10), Some("Face")),
            hover(0, HoverEdge::LeaveAll, (120, 10), Some("Face")),
        ]
    );
    assert!(r.wiring().hover.is_empty());
}

/// 位置が同じなら何も出ない。止まったまま当たり判定が替わっても、動くまで出ない。
#[test]
fn no_events_without_movement_even_if_region_changes() {
    let mut r = rig();
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    assert_eq!(r.run(), vec![]);
    SWAPPED.with(|s| s.set(true));
    assert_eq!(r.run(), vec![]);
    r.point(child, 11, 5);
    assert_eq!(
        r.run(),
        vec![
            hover(0, HoverEdge::Leave, (22, 10), Some("Head")),
            hover(0, HoverEdge::Enter, (22, 10), Some("Swap")),
        ]
    );
}

/// 窓 2 つは別々: 本体から相方へ移ると、出る窓の出入りが先。
#[test]
fn two_windows_are_separate_and_leaving_window_goes_first() {
    let mut r = rig();
    let (_w0, c0) = r.window(0);
    let (_w1, c1) = r.window(1);
    r.point(c0, 10, 5);
    r.run();
    r.away(c0);
    r.point(c1, 120, 5);
    assert_eq!(
        r.run(),
        vec![
            hover(0, HoverEdge::Leave, (20, 10), Some("Head")),
            hover(0, HoverEdge::LeaveAll, (20, 10), Some("Head")),
            hover(1, HoverEdge::EnterAll, (240, 10), None),
        ]
    );
}

/// 窓を消すと何も送らず、3 つの表の覚えが消える。
#[test]
fn despawned_window_is_forgotten_silently() {
    let mut r = rig();
    let (win, child) = r.window(0);
    r.point_wheel(child, 10, 5, 120, 0);
    r.run();
    r.clock.set(10);
    r.point_wheel(child, 10, 5, 120, 0);
    r.run(); // 溜めが残る
    r.world
        .first_seat_map_mut::<MouseWiring>()
        .expect("最初の席の結線")
        .presses
        .insert(
            (win, ClickButton::Left),
            super::super::click::PressNote {
                double: false,
                by_box: false,
            },
        );
    r.world.despawn(child);
    r.world.despawn(win);
    r.clock.set(200);
    assert_eq!(r.run(), vec![]);
    let w = r.wiring();
    assert!(w.hover.is_empty());
    assert!(w.wheel.is_empty());
    assert!(w.presses.is_empty());
}

/// 窓の外へ出たら右・中・拡張の控えを捨てる（左は残す）。
#[test]
fn leaving_window_discards_side_button_notes() {
    let mut r = rig();
    let (win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    let note = super::super::click::PressNote {
        double: false,
        by_box: false,
    };
    {
        let w = r
            .world
            .first_seat_map_mut::<MouseWiring>()
            .expect("最初の席の結線");
        for b in [
            ClickButton::Left,
            ClickButton::Right,
            ClickButton::Middle,
            ClickButton::XButton1,
            ClickButton::XButton2,
        ] {
            w.presses.insert((win, b), note);
        }
    }
    r.away(child);
    r.run();
    let keys: Vec<_> = r.wiring().presses.keys().copied().collect();
    assert_eq!(keys, vec![(win, ClickButton::Left)]);
}

/// 縦のホイールで送り、横だけでは何も出ない。
#[test]
fn vertical_wheel_sends_horizontal_only_does_not() {
    let mut r = rig();
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.point_wheel(child, 10, 5, 0, 120);
    assert_eq!(r.run(), vec![]);
    r.point_wheel(child, 10, 5, -120, 0);
    assert_eq!(r.run(), vec![wheel(0, -120, (20, 10), Some("Head"))]);
}

/// 文字の層を借りられないと、箱の上の回転かを確かめられないので ERROR を 1 行残し、
/// `OnMouseWheel` へ回す。
#[test]
fn wheel_with_a_runtime_borrow_failure_is_recorded_and_sent_as_mouse_wheel() {
    let mut r = rig();
    let runtime = empty_runtime();
    r.world
        .put_first_seat_map(headless_runtime_wiring(Rc::clone(&runtime)));
    let (_win, child) = r.window(0);
    r.point(child, 10, 5);
    r.run();
    r.point_wheel(child, 10, 5, -120, 0);

    let held = runtime.borrow_mut();
    let mut sent = Vec::new();
    let logs = capture_logs(|| sent = r.run());
    drop(held);
    assert_eq!(sent, vec![wheel(0, -120, (20, 10), Some("Head"))]);
    let failed = logs
        .iter()
        .filter(|l| l.contains("level=ERROR") && l.contains("balloon_runtime_borrow_failed"))
        .count();
    assert_eq!(failed, 1, "{logs:?}");
}

/// 持ち主が窓の entity そのもの（絵の透けた所）ならホイールを送らない。
#[test]
fn wheel_over_transparent_area_is_not_sent() {
    let mut r = rig();
    let (win, _child) = r.window(0);
    r.point(win, 10, 5);
    // 透けた所は当たり判定「無し」として入る。
    assert_eq!(r.run(), vec![hover(0, HoverEdge::EnterAll, (20, 10), None)]);
    r.point_wheel(win, 10, 5, 120, 0);
    assert_eq!(r.run(), vec![]);
    assert!(r.wiring().wheel.is_empty());
}

/// 間隔の中の回転は溜まり、時計を進めた次の回しで回転を待たずに吐き出す。
#[test]
fn pending_wheel_is_flushed_on_a_later_run_after_the_clock_advances() {
    let mut r = rig();
    let (_win, child) = r.window(0);
    r.point_wheel(child, 10, 5, 120, 0);
    let first = r.run();
    assert_eq!(first.last(), Some(&wheel(0, 120, (20, 10), Some("Head"))));
    r.clock.set(30);
    r.point_wheel(child, 10, 5, 120, 0);
    assert_eq!(r.run(), vec![]);
    r.clock.set(60);
    r.point_wheel(child, 10, 5, 240, 0);
    assert_eq!(r.run(), vec![]);
    r.clock.set(99);
    assert_eq!(r.run(), vec![]);
    r.clock.set(100);
    assert_eq!(r.run(), vec![wheel(0, 360, (20, 10), Some("Head"))]);
    assert_eq!(r.run(), vec![]);
}

/// 溜めが残る回しは、残りの間隔の後に起こしの期限を預け直す。
#[test]
fn pending_wheel_arms_the_wake_deadline_for_the_rest_of_the_interval() {
    let mut r = rig();
    let (_win, child) = r.window(0);
    r.point_wheel(child, 10, 5, 120, 0);
    r.run();
    testing::clear();
    r.clock.set(60);
    r.point_wheel(child, 10, 5, 120, 0);
    assert_eq!(r.run(), vec![]);
    assert!(
        testing::due_by(dola::now() + TimeSpan::try_from(Duration::from_millis(40)).unwrap()),
        "残り 40ms の後に起こす"
    );
}

/// ホイールは窓ごとに別々に間引く: A の間隔の中でも B の初回はすぐ送り、A の溜めは A の期限で吐く。
#[test]
fn wheel_is_throttled_per_window() {
    let mut r = rig();
    let (_wa, a) = r.window(0);
    let (_wb, b) = r.window(1);
    let wheels = |v: Vec<MouseInput>| -> Vec<MouseInput> {
        v.into_iter()
            .filter(|i| matches!(i.kind, MouseEventKind::Wheel { .. }))
            .collect()
    };
    r.point_wheel(a, 10, 5, 120, 0);
    assert_eq!(wheels(r.run()), vec![wheel(0, 120, (20, 10), Some("Head"))]);
    r.clock.set(30);
    r.point_wheel(a, 10, 5, 120, 0);
    assert_eq!(wheels(r.run()), vec![], "A は間隔の中なので溜める");
    r.clock.set(40);
    r.away(a);
    r.point_wheel(b, 60, 5, -120, 0);
    assert_eq!(
        wheels(r.run()),
        vec![wheel(1, -120, (120, 10), Some("Face"))],
        "B の間引きは静かなのですぐ送る"
    );
    r.clock.set(50);
    r.point_wheel(b, 60, 5, -240, 0);
    assert_eq!(wheels(r.run()), vec![], "B は B の間隔の中なので溜める");
    r.clock.set(99);
    assert_eq!(r.run(), vec![]);
    r.clock.set(100);
    assert_eq!(
        r.run(),
        vec![wheel(0, 120, (20, 10), Some("Head"))],
        "A だけが A の期限で吐く"
    );
    r.clock.set(139);
    assert_eq!(r.run(), vec![]);
    r.clock.set(140);
    assert_eq!(r.run(), vec![wheel(1, -240, (120, 10), Some("Face"))]);
    assert_eq!(r.run(), vec![]);
}

/// 移動の間引きが閉じていても出入りは出る（系は移動の間引きの状態を読まない）。
#[test]
fn hover_is_not_throttled_by_the_move_throttle() {
    let mut r = rig();
    let (win, child) = r.window(0);
    let moved = |r: &mut Rig, x: i32| {
        r.point(child, x, 5);
        let state = r.world.get::<PointerState>(child).unwrap().clone();
        on_char_pointer_moved(&mut r.world, win, win, &Phase::Bubble(state));
        r.drain().len()
    };
    assert_eq!(moved(&mut r, 10), 1);
    assert_eq!(moved(&mut r, 11), 0, "移動の間引きは閉じている");
    assert_eq!(
        r.run(),
        vec![
            hover(0, HoverEdge::EnterAll, (22, 10), Some("Head")),
            hover(0, HoverEdge::Enter, (22, 10), Some("Head")),
        ]
    );
}

/// 結線の前は何もしない（落ちない）。
#[test]
fn no_wiring_is_a_no_op() {
    let mut world = World::new();
    let win = world
        .spawn((
            Window::default(),
            (
                CharWindowMarker { scope: 0 },
                areka_placement::spawn::GhostWindowMarker {
                    seat: areka_placement::seat::GhostSeatId::FIRST,
                },
            ),
        ))
        .id();
    world.entity_mut(win).insert(PointerState::default());
    char_watch(&mut world);
}
